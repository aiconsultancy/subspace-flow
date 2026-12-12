//! Live GitHub Actions runner poller: fetches real workflow runs and job/step
//! statuses via the authenticated `gh` CLI and overlays them onto local YAML
//! DAGs (or synthesizes a DAG directly from the live run).

use std::collections::HashMap;
use std::process::Command;

use serde::Deserialize;

use crate::spaces::workflow_yaml::{JobDoc, JobStatus, NodeKind, StepDoc, WorkflowDoc};

#[derive(Debug, Clone)]
pub struct LiveRunSnapshot {
    pub repo: String,
    pub workflow_name: String,
    pub run_status: String,
    pub conclusion: Option<String>,
    pub html_url: Option<String>,
    pub run_index: usize,
    pub total_runs: usize,
    pub doc: WorkflowDoc,
    pub statuses: HashMap<String, JobStatus>,
}

#[derive(Debug, Deserialize)]
struct RunsResponse {
    #[serde(default)]
    workflow_runs: Vec<GhWorkflowRun>,
}

#[derive(Debug, Deserialize)]
struct GhWorkflowRun {
    id: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    status: String,
    conclusion: Option<String>,
    #[serde(default)]
    head_branch: String,
    #[serde(default)]
    event: String,
    #[serde(default)]
    run_number: u64,
    #[serde(default)]
    html_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct JobsResponse {
    #[serde(default)]
    jobs: Vec<GhJob>,
}

#[derive(Debug, Deserialize)]
struct GhJob {
    id: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    status: String,
    conclusion: Option<String>,
    #[serde(default)]
    labels: Vec<String>,
    started_at: Option<String>,
    completed_at: Option<String>,
    #[serde(default)]
    steps: Vec<GhStep>,
}

#[derive(Debug, Deserialize)]
struct GhStep {
    #[serde(default)]
    name: String,
    #[serde(default)]
    status: String,
    conclusion: Option<String>,
}

/// Fetch the `run_index`-th recent GitHub Actions run (0 = newest active/executed)
/// for `repo` (`owner/repo`) using `gh` CLI (with `curl` fallback for public repos).
pub fn fetch_live_workflow_run(
    repo: &str,
    run_index: usize,
    local_workflows: &[WorkflowDoc],
) -> Result<LiveRunSnapshot, String> {
    let trimmed = repo.trim();
    if !trimmed.contains('/') {
        return Err("Enter a repository as owner/repo (e.g. astral-sh/ruff)".to_string());
    }

    let runs_json = run_gh_api(&format!("repos/{trimmed}/actions/runs?per_page=10"))?;
    let runs: RunsResponse = serde_json::from_str(&runs_json)
        .map_err(|err| format!("Failed to parse GitHub runs response: {err}"))?;

    let ordered = order_candidate_runs(&runs.workflow_runs);
    if ordered.is_empty() {
        return Err(format!("No GitHub Actions runs found for {trimmed}"));
    }
    let total_runs = ordered.len();
    let picked_idx = run_index % total_runs;
    let run = ordered[picked_idx];

    let jobs_json = run_gh_api(&format!(
        "repos/{trimmed}/actions/runs/{}/jobs?per_page=30",
        run.id
    ))?;
    let jobs_resp: JobsResponse = serde_json::from_str(&jobs_json)
        .map_err(|err| format!("Failed to parse GitHub jobs response: {err}"))?;

    Ok(build_snapshot(
        trimmed,
        run,
        picked_idx,
        total_runs,
        &jobs_resp.jobs,
        local_workflows,
    ))
}

fn find_gh_binary() -> &'static str {
    for candidate in ["/opt/homebrew/bin/gh", "/usr/local/bin/gh"] {
        if std::path::Path::new(candidate).is_file() {
            return candidate;
        }
    }
    "gh"
}

fn run_gh_api(endpoint: &str) -> Result<String, String> {
    // 1. Prefer authenticated `gh` CLI (supports private repos and high rate limits).
    let gh_bin = find_gh_binary();
    if let Ok(output) = Command::new(gh_bin).args(["api", endpoint]).output()
        && output.status.success()
        && let Ok(body) = String::from_utf8(output.stdout)
    {
        return Ok(body);
    }

    // 2. Fallback to GitHub REST API via `/usr/bin/curl` for public repos when `gh`
    //    is unavailable or running in an isolated environment without gh auth.
    let url = format!("https://api.github.com/{endpoint}");
    let output = Command::new("/usr/bin/curl")
        .args([
            "-sfL",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: subspace-flow",
            &url,
        ])
        .output()
        .map_err(|err| format!("Failed to reach GitHub API via gh/curl: {err}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let msg = stderr.lines().next().unwrap_or("GitHub API request failed");
        return Err(msg.trim().to_string());
    }

    String::from_utf8(output.stdout)
        .map_err(|err| format!("Invalid UTF-8 from GitHub API: {err}"))
}

fn order_candidate_runs(runs: &[GhWorkflowRun]) -> Vec<&GhWorkflowRun> {
    let mut active: Vec<&GhWorkflowRun> = Vec::new();
    let mut executed: Vec<&GhWorkflowRun> = Vec::new();
    let mut rest: Vec<&GhWorkflowRun> = Vec::new();

    for r in runs {
        if r.status == "in_progress" || r.status == "queued" || r.status == "waiting" {
            active.push(r);
        } else if !matches!(r.conclusion.as_deref(), Some("action_required" | "skipped")) {
            executed.push(r);
        } else {
            rest.push(r);
        }
    }

    active.extend(executed);
    if active.is_empty() {
        rest
    } else {
        active
    }
}

fn map_gh_job_status(job: &GhJob) -> JobStatus {
    match job.status.as_str() {
        "queued" | "requested" | "pending" => JobStatus::Queued,
        "waiting" => JobStatus::WaitingApproval,
        "in_progress" => {
            let done = job
                .steps
                .iter()
                .filter(|s| s.status == "completed")
                .count();
            let pct = (done * 100)
                .checked_div(job.steps.len())
                .map(|v| v.clamp(12, 95) as u8)
                .unwrap_or(35);
            JobStatus::Running { progress: pct }
        }
        "completed" => match job.conclusion.as_deref() {
            Some("success" | "neutral" | "skipped") => JobStatus::Passed,
            Some("failure" | "timed_out" | "cancelled" | "action_required") => JobStatus::Failed,
            _ => JobStatus::Passed,
        },
        _ => JobStatus::Queued,
    }
}

fn format_step_badge(step: &GhStep) -> String {
    match step.status.as_str() {
        "completed" => match step.conclusion.as_deref() {
            Some("success") => "done".to_string(),
            Some("failure") => "failed".to_string(),
            Some("skipped") => "skipped".to_string(),
            Some(other) => other.to_string(),
            None => "done".to_string(),
        },
        "in_progress" => "running".to_string(),
        "queued" => "queued".to_string(),
        other => other.to_string(),
    }
}

fn format_job_duration(job: &GhJob) -> String {
    if job.status == "in_progress" {
        return "running…".to_string();
    }
    if job.status == "queued" {
        return "queued".to_string();
    }
    let (Some(start), Some(end)) = (job.started_at.as_deref(), job.completed_at.as_deref()) else {
        return format!("{} steps", job.steps.len());
    };
    let (Some(s0), Some(s1)) = (parse_iso_seconds(start), parse_iso_seconds(end)) else {
        return format!("{} steps", job.steps.len());
    };
    let secs = s1.saturating_sub(s0);
    if secs >= 60 {
        format!("{}m {:02}s", secs / 60, secs % 60)
    } else {
        format!("{secs}s")
    }
}

fn parse_iso_seconds(ts: &str) -> Option<u64> {
    // Minimal parser for "YYYY-MM-DDTHH:MM:SSZ" -> seconds within month-day-hour-min-sec
    let (_, time_part) = ts.split_once('T')?;
    let clean = time_part.trim_end_matches('Z');
    let mut parts = clean.split(':');
    let h: u64 = parts.next()?.parse().ok()?;
    let m: u64 = parts.next()?.parse().ok()?;
    let s: u64 = parts.next()?.split('.').next()?.parse().ok()?;
    let day_str = ts.get(8..10)?;
    let day: u64 = day_str.parse().ok()?;
    Some(day * 86_400 + h * 3_600 + m * 60 + s)
}

fn build_snapshot(
    repo: &str,
    run: &GhWorkflowRun,
    run_index: usize,
    total_runs: usize,
    gh_jobs: &[GhJob],
    local_workflows: &[WorkflowDoc],
) -> LiveRunSnapshot {
    let run_label = if run.name.is_empty() {
        format!("Run #{}", run.run_number)
    } else {
        format!("{} #{}", run.name, run.run_number)
    };
    let branch = if run.head_branch.is_empty() {
        "main".to_string()
    } else {
        run.head_branch.clone()
    };
    let event = if run.event.is_empty() {
        "push".to_string()
    } else {
        run.event.clone()
    };

    // If a local YAML matches `run.path`, overlay live job statuses directly onto its DAG!
    let matching_local = local_workflows
        .iter()
        .find(|w| !run.path.is_empty() && w.file == run.path);

    let (doc, statuses) = if let Some(base) = matching_local {
        overlay_live_onto_local(repo, run, gh_jobs, base)
    } else {
        synthesize_live_doc(repo, run, &run_label, &branch, &event, gh_jobs)
    };

    LiveRunSnapshot {
        repo: repo.to_string(),
        workflow_name: run_label,
        run_status: run.status.clone(),
        conclusion: run.conclusion.clone(),
        html_url: run.html_url.clone(),
        run_index,
        total_runs,
        doc,
        statuses,
    }
}

fn overlay_live_onto_local(
    repo: &str,
    run: &GhWorkflowRun,
    gh_jobs: &[GhJob],
    base: &WorkflowDoc,
) -> (WorkflowDoc, HashMap<String, JobStatus>) {
    let mut doc = base.clone();
    doc.title = format!("{repo} · {} #{}", run.name, run.run_number);
    doc.trigger_summary = format!(
        "LIVE {} on {} ({}) · status: {}",
        run.event, run.head_branch, run.path, run.status
    );

    let mut statuses = HashMap::new();
    for job in &mut doc.jobs {
        if job.kind == NodeKind::Trigger {
            job.title = format!("{} · {}", run.event, run.head_branch);
            statuses.insert(job.id.clone(), JobStatus::Passed);
            continue;
        }
        let matched = gh_jobs.iter().find(|gj| {
            gj.name.eq_ignore_ascii_case(&job.id)
                || gj.name.eq_ignore_ascii_case(&job.title)
                || gj
                    .name
                    .to_ascii_lowercase()
                    .starts_with(&job.id.to_ascii_lowercase())
        });
        if let Some(gj) = matched {
            let status = map_gh_job_status(gj);
            statuses.insert(job.id.clone(), status);
            job.duration = format_job_duration(gj);
            if let Some(label) = gj.labels.first() {
                job.runner = label.clone();
            }
            if !gj.steps.is_empty() {
                job.steps = gj
                    .steps
                    .iter()
                    .take(8)
                    .map(|s| StepDoc {
                        name: s.name.clone(),
                        duration: format_step_badge(s),
                    })
                    .collect();
            }
        } else {
            statuses.insert(job.id.clone(), JobStatus::Queued);
        }
    }

    (doc, statuses)
}

fn synthesize_live_doc(
    repo: &str,
    run: &GhWorkflowRun,
    run_label: &str,
    branch: &str,
    event: &str,
    gh_jobs: &[GhJob],
) -> (WorkflowDoc, HashMap<String, JobStatus>) {
    let mut jobs = Vec::new();
    let mut statuses = HashMap::new();

    jobs.push(JobDoc {
        id: "trigger".to_string(),
        title: format!("{event} · {branch}"),
        runner: format!("run #{}", run.run_number),
        duration: run.status.clone(),
        kind: NodeKind::Trigger,
        x: 20.0,
        y: 175.0,
        needs: Vec::new(),
        steps: vec![StepDoc {
            name: format!("Repo {repo} · workflow {}", run.name),
            duration: run.status.clone(),
        }],
        initial_status: JobStatus::Passed,
    });
    statuses.insert("trigger".to_string(), JobStatus::Passed);

    let max_jobs = gh_jobs.len().min(12);
    let per_col = 4usize;

    for (idx, gj) in gh_jobs.iter().take(max_jobs).enumerate() {
        let col = 1 + (idx / per_col);
        let row = idx % per_col;
        let x = 20.0 + (col as f32) * 335.0;
        let y = 32.0 + (row as f32) * 164.0;
        let job_id = format!("job-{}", gj.id);
        let status = map_gh_job_status(gj);
        let runner = gj
            .labels
            .first()
            .cloned()
            .unwrap_or_else(|| "github-hosted".to_string());
        let steps: Vec<StepDoc> = if gj.steps.is_empty() {
            vec![StepDoc {
                name: format!("Status: {}", gj.status),
                duration: format_job_duration(gj),
            }]
        } else {
            gj.steps
                .iter()
                .take(8)
                .map(|s| StepDoc {
                    name: s.name.clone(),
                    duration: format_step_badge(s),
                })
                .collect()
        };

        jobs.push(JobDoc {
            id: job_id.clone(),
            title: gj.name.clone(),
            runner,
            duration: format_job_duration(gj),
            kind: NodeKind::Job,
            x,
            y,
            needs: vec!["trigger".to_string()],
            steps,
            initial_status: status,
        });
        statuses.insert(job_id, status);
    }

    let default_selected = jobs
        .get(1)
        .map(|j| j.id.clone())
        .unwrap_or_else(|| "trigger".to_string());

    let doc = WorkflowDoc {
        file: if run.path.is_empty() {
            format!("{repo} (live)")
        } else {
            run.path.clone()
        },
        title: format!("{repo} · {run_label}"),
        trigger_summary: format!(
            "LIVE {event} on {branch} · status: {} ({} jobs)",
            run.status,
            gh_jobs.len()
        ),
        default_selected,
        from_disk: false,
        jobs,
    };

    (doc, statuses)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_live_github_run_and_in_progress_steps() {
        let runs_json = r#"{
            "workflow_runs": [
                {
                    "id": 999,
                    "name": "CI",
                    "path": ".github/workflows/ci.yml",
                    "status": "in_progress",
                    "conclusion": null,
                    "head_branch": "main",
                    "event": "push",
                    "run_number": 42
                }
            ]
        }"#;
        let jobs_json = r#"{
            "jobs": [
                {
                    "id": 101,
                    "name": "lint",
                    "status": "completed",
                    "conclusion": "success",
                    "labels": ["ubuntu-latest"],
                    "started_at": "2026-12-12T17:50:00Z",
                    "completed_at": "2026-12-12T17:50:34Z",
                    "steps": [
                        {"name": "Checkout", "status": "completed", "conclusion": "success"}
                    ]
                },
                {
                    "id": 102,
                    "name": "build",
                    "status": "in_progress",
                    "conclusion": null,
                    "labels": ["macos-15"],
                    "started_at": "2026-12-12T17:51:00Z",
                    "completed_at": null,
                    "steps": [
                        {"name": "Checkout", "status": "completed", "conclusion": "success"},
                        {"name": "Compile", "status": "in_progress", "conclusion": null}
                    ]
                }
            ]
        }"#;

        let runs: RunsResponse = serde_json::from_str(runs_json).expect("runs");
        let jobs: JobsResponse = serde_json::from_str(jobs_json).expect("jobs");
        let ordered = order_candidate_runs(&runs.workflow_runs);
        let run = ordered.first().copied().expect("best run");
        let snap = build_snapshot("octo/demo", run, 0, ordered.len(), &jobs.jobs, &[]);

        assert_eq!(snap.workflow_name, "CI #42");
        assert_eq!(snap.doc.jobs.len(), 3);
        assert_eq!(snap.statuses.get("job-101"), Some(&JobStatus::Passed));
        assert_eq!(
            snap.statuses.get("job-102"),
            Some(&JobStatus::Running { progress: 50 })
        );
    }
}
