//! Lightweight GitHub Actions `.github/workflows/*.yml` parser, topological DAG
//! auto-layouter, and local workspace workflow file scanner.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobStatus {
    Queued,
    Running { progress: u8 },
    WaitingApproval,
    Passed,
    Failed,
    Unknown,
    Neutral,
    Skipped,
}

impl JobStatus {
    pub fn label(self) -> &'static str {
        match self {
            JobStatus::Queued => "QUEUED",
            JobStatus::Running { .. } => "RUNNING",
            JobStatus::WaitingApproval => "APPROVAL",
            JobStatus::Passed => "PASSED",
            JobStatus::Failed => "FAILED",
            JobStatus::Unknown => "UNKNOWN",
            JobStatus::Neutral => "NEUTRAL",
            JobStatus::Skipped => "SKIPPED",
        }
    }

    pub fn accent(self) -> u32 {
        match self {
            JobStatus::Queued => 0x64748b,
            JobStatus::Running { .. } => 0x3b82f6,
            JobStatus::WaitingApproval => 0xf59e0b,
            JobStatus::Passed => 0x10b981,
            JobStatus::Failed => 0xf43f5e,
            JobStatus::Unknown | JobStatus::Neutral | JobStatus::Skipped => 0x64748b,
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            JobStatus::Queued => "○",
            JobStatus::Running { .. } => "●",
            JobStatus::WaitingApproval => "⏸",
            JobStatus::Passed => "✓",
            JobStatus::Failed => "✗",
            JobStatus::Unknown => "?",
            JobStatus::Neutral => "−",
            JobStatus::Skipped => "⊘",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    Trigger,
    Job,
    ApprovalGate,
}

#[derive(Clone, Debug)]
pub struct StepDoc {
    pub name: String,
    pub duration: String,
    pub status: Option<JobStatus>,
}

#[derive(Clone, Debug)]
pub struct JobDoc {
    pub id: String,
    pub title: String,
    pub runner: String,
    pub duration: String,
    pub kind: NodeKind,
    pub x: f32,
    pub y: f32,
    pub needs: Vec<String>,
    pub steps: Vec<StepDoc>,
    pub initial_status: JobStatus,
}

#[derive(Clone, Debug)]
pub struct WorkflowDoc {
    pub file: String,
    pub title: String,
    pub trigger_summary: String,
    pub default_selected: String,
    pub from_disk: bool,
    pub supports_live_overlay: bool,
    pub jobs: Vec<JobDoc>,
}

/// Discover real `.github/workflows/*.yml` files from sibling repositories.
pub fn discover_local_workflows() -> Vec<WorkflowDoc> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    let candidates = [
        PathBuf::from(".github/workflows"),
        PathBuf::from("../subspace/main/.github/workflows"),
        PathBuf::from("../gpui-flow/.github/workflows"),
        PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../subspace/main/.github/workflows"
        )),
    ];
    for path in candidates {
        if path.is_dir() && !dirs.iter().any(|d| same_canonical(d, &path)) {
            dirs.push(path);
        }
    }

    let mut found: Vec<(String, PathBuf)> = Vec::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default();
            if ext == "yml" || ext == "yaml" {
                let file_name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("workflow.yml")
                    .to_string();
                found.push((file_name, path));
            }
        }
    }

    // Prefer multi-job release workflows first so the DAG is immediately rich.
    found.sort_by(|a, b| a.0.cmp(&b.0));

    let mut docs = Vec::new();
    for (name, path) in found {
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        let display_path = format!(".github/workflows/{name}");
        if let Some(doc) = parse_github_workflow_yaml(&display_path, &content) {
            docs.push(doc);
        }
    }
    docs.sort_by_key(|a| std::cmp::Reverse(a.jobs.len()));
    docs
}

fn same_canonical(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a == b,
    }
}

/// Parse a GitHub Actions workflow YAML string into a laid-out `WorkflowDoc`.
pub fn parse_github_workflow_yaml(file_label: &str, yaml: &str) -> Option<WorkflowDoc> {
    let mut workflow_name: Option<String> = None;
    let mut triggers: Vec<String> = Vec::new();
    let mut raw_jobs: Vec<RawJob> = Vec::new();
    let mut supports_live_overlay = true;

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Section {
        Top,
        On,
        Jobs,
    }

    let mut section = Section::Top;
    let mut current_job: Option<RawJob> = None;
    let mut in_needs_list = false;
    let mut in_steps = false;
    let mut in_block_scalar_indent: Option<usize> = None;

    for raw_line in yaml.lines() {
        let trimmed_end = raw_line.trim_end();
        let trimmed = trimmed_end.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = raw_line.len() - raw_line.trim_start_matches(' ').len();

        if let Some(block_indent) = in_block_scalar_indent {
            if indent > block_indent {
                continue;
            }
            in_block_scalar_indent = None;
        }

        if indent == 0 {
            in_needs_list = false;
            in_steps = false;
            if let Some(job) = current_job.take() {
                raw_jobs.push(job);
            }
            if let Some(rest) = trimmed.strip_prefix("name:") {
                let val = strip_yaml_quotes(rest);
                if !val.is_empty() {
                    workflow_name = Some(val);
                }
                section = Section::Top;
            } else if let Some(rest) = trimmed.strip_prefix("on:") {
                let val = rest.trim();
                if !val.is_empty() {
                    for ev in parse_inline_list(val) {
                        if !triggers.contains(&ev) {
                            triggers.push(ev);
                        }
                    }
                }
                section = Section::On;
            } else if trimmed == "jobs:" {
                section = Section::Jobs;
            } else {
                section = Section::Top;
            }
            continue;
        }

        match section {
            Section::Top => {}
            Section::On => {
                if indent == 2 {
                    if let Some((key, _)) = trimmed.split_once(':') {
                        let ev = strip_yaml_quotes(key);
                        if !ev.is_empty() && !triggers.contains(&ev) {
                            triggers.push(ev);
                        }
                    } else if let Some(rest) = trimmed.strip_prefix("- ") {
                        let ev = strip_yaml_quotes(rest);
                        if !ev.is_empty() && !triggers.contains(&ev) {
                            triggers.push(ev);
                        }
                    }
                }
            }
            Section::Jobs => {
                if indent == 2 && trimmed.ends_with(':') {
                    in_needs_list = false;
                    in_steps = false;
                    if let Some(job) = current_job.take() {
                        raw_jobs.push(job);
                    }
                    let job_id = trimmed.trim_end_matches(':').trim().to_string();
                    current_job = Some(RawJob {
                        id: job_id,
                        title: None,
                        runner: "ubuntu-latest".to_string(),
                        environment: None,
                        needs: Vec::new(),
                        steps: Vec::new(),
                    });
                } else if let Some(ref mut job) = current_job {
                    if indent == 4 {
                        in_needs_list = false;
                        in_steps = false;
                        // A matrix or reusable workflow is not one runtime job.
                        // Without expansion metadata we cannot establish its edges.
                        if trimmed.starts_with("strategy:") || trimmed.starts_with("uses:") {
                            supports_live_overlay = false;
                        }
                        if let Some(rest) = trimmed.strip_prefix("name:") {
                            let val = strip_yaml_quotes(rest);
                            if !val.is_empty() {
                                job.title = Some(val);
                            }
                        } else if let Some(rest) = trimmed.strip_prefix("runs-on:") {
                            let val = strip_yaml_quotes(rest);
                            if !val.is_empty() {
                                job.runner = val;
                            }
                        } else if let Some(rest) = trimmed.strip_prefix("environment:") {
                            let val = strip_yaml_quotes(rest);
                            job.environment = Some(if val.is_empty() {
                                "protected".to_string()
                            } else {
                                val
                            });
                        } else if let Some(rest) = trimmed.strip_prefix("needs:") {
                            let val = rest.trim();
                            if val.is_empty() {
                                in_needs_list = true;
                            } else {
                                job.needs.extend(parse_inline_list(val));
                            }
                        } else if trimmed == "steps:" {
                            in_steps = true;
                        }
                    } else if in_needs_list && indent >= 6 {
                        if let Some(rest) = trimmed.strip_prefix("- ") {
                            let dep = strip_yaml_quotes(rest);
                            if !dep.is_empty() {
                                job.needs.push(dep);
                            }
                        }
                    } else if in_steps && indent >= 6 {
                        if trimmed.ends_with('|') || trimmed.ends_with('>') {
                            in_block_scalar_indent = Some(indent);
                        }
                        if let Some(rest) = trimmed.strip_prefix("- name:") {
                            let step_name = strip_yaml_quotes(rest);
                            if !step_name.is_empty() {
                                job.steps.push(step_name);
                            }
                        } else if let Some(rest) = trimmed.strip_prefix("- uses:") {
                            let action = strip_yaml_quotes(rest);
                            let short = action.split('@').next().unwrap_or(&action).trim();
                            if !short.is_empty() {
                                job.steps.push(format!("uses: {short}"));
                            }
                        } else if let Some(rest) = trimmed.strip_prefix("name:")
                            && indent == 8
                        {
                            let step_name = strip_yaml_quotes(rest);
                            if !step_name.is_empty() {
                                job.steps.push(step_name);
                            }
                        }
                    }
                }
            }
        }
    }

    if let Some(job) = current_job.take() {
        raw_jobs.push(job);
    }

    if raw_jobs.is_empty() {
        return None;
    }

    let trigger_text = if triggers.is_empty() {
        "workflow_dispatch".to_string()
    } else {
        triggers.join(" · ")
    };

    // Topological depth calculation (column 0 = trigger, column 1+ = jobs)
    let job_ids: Vec<String> = raw_jobs.iter().map(|j| j.id.clone()).collect();
    // Unsupported/dynamic dependencies must not silently become trigger edges.
    if raw_jobs
        .iter()
        .any(|job| job.needs.iter().any(|dep| !job_ids.contains(dep)))
    {
        return None;
    }
    let mut depths: HashMap<String, usize> = HashMap::new();
    for _ in 0..=raw_jobs.len() {
        for job in &raw_jobs {
            let dep_depth = job
                .needs
                .iter()
                .filter(|d| job_ids.contains(*d))
                .filter_map(|d| depths.get(d).copied())
                .max()
                .unwrap_or(0);
            let next_depth = dep_depth + 1;
            depths
                .entry(job.id.clone())
                .and_modify(|d| *d = (*d).max(next_depth))
                .or_insert(next_depth);
        }
    }

    let mut columns: HashMap<usize, Vec<usize>> = HashMap::new();
    for (idx, job) in raw_jobs.iter().enumerate() {
        let col = depths.get(&job.id).copied().unwrap_or(1);
        columns.entry(col).or_default().push(idx);
    }

    let mut jobs: Vec<JobDoc> = Vec::with_capacity(raw_jobs.len() + 1);
    jobs.push(JobDoc {
        id: "trigger".to_string(),
        title: trigger_text.clone(),
        runner: "event: github".to_string(),
        duration: "unknown".to_string(),
        kind: NodeKind::Trigger,
        x: 20.0,
        y: 175.0,
        needs: Vec::new(),
        steps: vec![StepDoc {
            name: format!("Triggered by {trigger_text}"),
            duration: "unknown".to_string(),
            status: None,
        }],
        initial_status: JobStatus::Unknown,
    });

    for (idx, raw) in raw_jobs.iter().enumerate() {
        let col = depths.get(&raw.id).copied().unwrap_or(1);
        let col_items = &columns[&col];
        let row = col_items.iter().position(|&i| i == idx).unwrap_or(0);
        let total_rows = col_items.len();
        let x = 20.0 + (col as f32) * 335.0;
        let start_y = 220.0 - ((total_rows.saturating_sub(1)) as f32) * 86.0;
        let y = (start_y + (row as f32) * 172.0).max(28.0);

        let needs: Vec<String> = {
            let valid: Vec<String> = raw
                .needs
                .iter()
                .filter(|d| job_ids.contains(*d))
                .cloned()
                .collect();
            if valid.is_empty() {
                vec!["trigger".to_string()]
            } else {
                valid
            }
        };

        let kind = if raw.environment.is_some() {
            NodeKind::ApprovalGate
        } else {
            NodeKind::Job
        };

        let steps: Vec<StepDoc> = if raw.steps.is_empty() {
            vec![StepDoc {
                name: "Run workflow job".to_string(),
                duration: "unknown".to_string(),
                status: None,
            }]
        } else {
            raw.steps
                .iter()
                .take(6)
                .map(|s| StepDoc {
                    name: s.clone(),
                    duration: "unknown".to_string(),
                    status: None,
                })
                .collect()
        };

        let initial_status = JobStatus::Unknown;

        jobs.push(JobDoc {
            id: raw.id.clone(),
            title: raw.title.clone().unwrap_or_else(|| raw.id.clone()),
            runner: raw
                .environment
                .as_ref()
                .map(|env| format!("env: {env}"))
                .unwrap_or_else(|| raw.runner.clone()),
            duration: format!("{} steps", steps.len()),
            kind,
            x,
            y,
            needs,
            steps,
            initial_status,
        });
    }

    let default_selected = raw_jobs
        .first()
        .map(|j| j.id.clone())
        .unwrap_or_else(|| "trigger".to_string());

    Some(WorkflowDoc {
        file: file_label.to_string(),
        title: workflow_name.unwrap_or_else(|| file_label.to_string()),
        trigger_summary: format!("on: {trigger_text} (parsed live from disk YAML)"),
        default_selected,
        from_disk: true,
        supports_live_overlay,
        jobs,
    })
}

struct RawJob {
    id: String,
    title: Option<String>,
    runner: String,
    environment: Option<String>,
    needs: Vec<String>,
    steps: Vec<String>,
}

fn strip_yaml_quotes(s: &str) -> String {
    let without_comment = s.split(" #").next().unwrap_or(s).trim();
    without_comment
        .trim_matches('"')
        .trim_matches('\'')
        .trim()
        .to_string()
}

fn parse_inline_list(raw: &str) -> Vec<String> {
    let trimmed = raw.split(" #").next().unwrap_or(raw).trim();
    if let Some(inner) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        inner
            .split(',')
            .map(strip_yaml_quotes)
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        let single = strip_yaml_quotes(trimmed);
        if single.is_empty() {
            Vec::new()
        } else {
            vec![single]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_yaml_has_unknown_execution_state_and_rejects_dynamic_dependencies() {
        let yaml = "jobs:\n  build:\n    runs-on: ubuntu-latest\n";
        let doc = parse_github_workflow_yaml("ci.yml", yaml).unwrap();
        assert!(
            doc.jobs
                .iter()
                .all(|job| job.initial_status == JobStatus::Unknown)
        );
        assert!(
            doc.jobs
                .iter()
                .flat_map(|job| &job.steps)
                .all(|step| step.duration == "unknown")
        );
        assert!(
            parse_github_workflow_yaml(
                "ci.yml",
                "jobs:\n  build:\n    needs: ${{ inputs.jobs }}\n"
            )
            .is_none()
        );
    }

    #[test]
    fn matrix_and_reusable_jobs_keep_static_dependencies_without_live_overlay() {
        let doc = parse_github_workflow_yaml(
            "ci.yml",
            "jobs:\n  build:\n    strategy:\n      matrix:\n        os: [linux, macos]\n  publish:\n    needs: build\n    uses: owner/repo/.github/workflows/publish.yml@main\n",
        ).unwrap();
        assert!(doc.from_disk);
        assert!(!doc.supports_live_overlay);
        assert_eq!(doc.jobs.len(), 3);
        assert_eq!(
            doc.jobs
                .iter()
                .find(|job| job.id == "publish")
                .unwrap()
                .needs,
            vec!["build"]
        );
    }

    #[test]
    fn parses_real_github_workflow_dag() {
        let yaml = r#"
name: CI Pipeline
on:
  push:
    branches: [main]
  pull_request:
jobs:
  lint:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: Run clippy
        run: cargo clippy
  test:
    runs-on: macos-15
    needs: lint
    steps:
      - name: Run tests
        run: cargo test
  deploy:
    runs-on: ubuntu-latest
    environment: production
    needs: [lint, test]
    steps:
      - name: Publish release
        run: ./deploy.sh
"#;
        let doc = parse_github_workflow_yaml(".github/workflows/ci.yml", yaml)
            .expect("should parse workflow");
        assert_eq!(doc.title, "CI Pipeline");
        assert_eq!(doc.jobs.len(), 4);
        let deploy = doc.jobs.iter().find(|j| j.id == "deploy").expect("deploy");
        assert_eq!(deploy.kind, NodeKind::ApprovalGate);
        assert_eq!(deploy.needs, vec!["lint", "test"]);
        assert!(deploy.x > doc.jobs.iter().find(|j| j.id == "test").unwrap().x);
    }
}
