//! Live GitHub Actions runner poller: fetches real workflow runs and job/step
//! statuses via the authenticated `gh` CLI and overlays them onto revision-pinned
//! YAML DAGs (or shows independent jobs when dependencies are unavailable).

use std::collections::HashMap;
use std::process::Command;
use std::sync::{Mutex, OnceLock};

use serde::Deserialize;

use crate::spaces::workflow_yaml::{
    JobDoc, JobStatus, NodeKind, StepDoc, WorkflowDoc, parse_github_workflow_yaml,
};

#[derive(Clone, Copy, Debug)]
pub enum RunSelection {
    Recent(usize),
    Id(u64),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct WorkflowRevision {
    repo: String,
    path: String,
    sha: String,
}

#[derive(Default)]
struct WorkflowCache {
    docs: Mutex<HashMap<WorkflowRevision, WorkflowDoc>>,
}

#[derive(Debug, Clone)]
pub struct LiveRunSnapshot {
    pub run_id: u64,
    pub run_ids: Vec<u64>,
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
    run_attempt: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    head_sha: String,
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

/// Resolve an initial list position once, then poll by immutable run ID.
pub fn fetch_live_workflow_run(
    repo: &str,
    selection: RunSelection,
) -> Result<LiveRunSnapshot, String> {
    static CACHE: OnceLock<WorkflowCache> = OnceLock::new();
    fetch_live_workflow_run_with(
        repo,
        selection,
        CACHE.get_or_init(WorkflowCache::default),
        run_gh_api_with_accept,
    )
}

fn fetch_live_workflow_run_with(
    repo: &str,
    selection: RunSelection,
    cache: &WorkflowCache,
    mut fetch: impl FnMut(&str, &str) -> Result<String, String>,
) -> Result<LiveRunSnapshot, String> {
    let trimmed = repo.trim();
    let parts: Vec<_> = trimmed.split('/').collect();
    if parts.len() != 2
        || parts.iter().any(|part| {
            part.is_empty()
                || !part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
                || *part == "."
                || *part == ".."
        })
    {
        return Err("Enter a repository as owner/repo (e.g. astral-sh/ruff)".to_string());
    }

    let runs_json = fetch(
        &format!("repos/{trimmed}/actions/runs?per_page=10"),
        "application/vnd.github+json",
    )?;
    let mut runs: RunsResponse = serde_json::from_str(&runs_json)
        .map_err(|err| format!("Failed to parse GitHub runs response: {err}"))?;

    if let RunSelection::Id(id) = selection
        && !runs.workflow_runs.iter().any(|run| run.id == id)
    {
        let json = fetch(
            &format!("repos/{trimmed}/actions/runs/{id}"),
            "application/vnd.github+json",
        )?;
        let run: GhWorkflowRun = serde_json::from_str(&json)
            .map_err(|err| format!("Failed to parse selected GitHub run: {err}"))?;
        if run.id != id {
            return Err("GitHub returned a different run".to_string());
        }
        runs.workflow_runs.push(run);
    }
    let ordered = order_candidate_runs(&runs.workflow_runs);
    if ordered.is_empty() {
        return Err(format!("No GitHub Actions runs found for {trimmed}"));
    }
    let total_runs = ordered.len();
    let picked_idx = selected_run_index(&ordered, selection)
        .ok_or_else(|| "Selected GitHub run is no longer available".to_string())?;
    let run = ordered[picked_idx];
    if run.run_attempt == 0 {
        return Err("GitHub run is missing its attempt number".to_string());
    }

    let jobs = fetch_all_jobs(trimmed, run.id, run.run_attempt, |endpoint| {
        fetch(endpoint, "application/vnd.github+json")
    })?;
    // Never use a same-path file from an unrelated checkout or another revision.
    let revision = fetch_revision_workflow(trimmed, run, cache, &mut fetch);

    let mut snapshot = build_snapshot(
        trimmed,
        run,
        picked_idx,
        total_runs,
        &jobs,
        revision.as_ref(),
    );
    snapshot.run_ids = ordered.iter().map(|run| run.id).collect();
    Ok(snapshot)
}

fn selected_run_index(runs: &[&GhWorkflowRun], selection: RunSelection) -> Option<usize> {
    match selection {
        RunSelection::Recent(index) => (!runs.is_empty()).then(|| index % runs.len()),
        RunSelection::Id(id) => runs.iter().position(|run| run.id == id),
    }
}

fn fetch_all_jobs(
    repo: &str,
    run_id: u64,
    run_attempt: u64,
    mut fetch: impl FnMut(&str) -> Result<String, String>,
) -> Result<Vec<GhJob>, String> {
    let mut jobs = Vec::new();
    for page in 1.. {
        let json = fetch(&format!(
            "repos/{repo}/actions/runs/{run_id}/attempts/{run_attempt}/jobs?per_page=100&page={page}"
        ))?;
        let response: JobsResponse = serde_json::from_str(&json)
            .map_err(|err| format!("Failed to parse GitHub jobs response: {err}"))?;
        let count = response.jobs.len();
        jobs.extend(response.jobs);
        if count < 100 {
            return Ok(jobs);
        }
    }
    unreachable!("unbounded page iterator")
}

fn workflow_revision(repo: &str, run: &GhWorkflowRun) -> Option<WorkflowRevision> {
    let path = match run.path.split_once('@') {
        Some((path, metadata_ref)) => {
            if metadata_ref.is_empty()
                || metadata_ref
                    .chars()
                    .any(|c| c.is_whitespace() || c.is_control() || "@?#".contains(c))
            {
                return None;
            }
            path
        }
        None => &run.path,
    };
    let filename = path.strip_prefix(".github/workflows/")?;
    if !(filename.ends_with(".yml") || filename.ends_with(".yaml"))
        || !filename
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
        || run.head_sha.len() != 40
        || !run.head_sha.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return None;
    }
    Some(WorkflowRevision {
        repo: repo.to_ascii_lowercase(),
        path: path.to_string(),
        sha: run.head_sha.to_ascii_lowercase(),
    })
}

fn revision_endpoint(revision: &WorkflowRevision) -> String {
    format!(
        "repos/{}/contents/{}?ref={}",
        revision.repo, revision.path, revision.sha
    )
}

fn fetch_revision_workflow(
    repo: &str,
    run: &GhWorkflowRun,
    cache: &WorkflowCache,
    fetch: &mut impl FnMut(&str, &str) -> Result<String, String>,
) -> Option<WorkflowDoc> {
    let revision = workflow_revision(repo, run)?;
    if let Some(doc) = cache.docs.lock().ok()?.get(&revision).cloned() {
        return Some(doc);
    }
    let endpoint = revision_endpoint(&revision);
    let yaml = fetch(&endpoint, "application/vnd.github.raw+json").ok()?;
    let mut doc = parse_github_workflow_yaml(&revision.path, &yaml)?;
    doc.from_disk = false;
    cache.docs.lock().ok()?.insert(revision, doc.clone());
    Some(doc)
}

fn find_gh_binary() -> &'static str {
    for candidate in ["/opt/homebrew/bin/gh", "/usr/local/bin/gh"] {
        if std::path::Path::new(candidate).is_file() {
            return candidate;
        }
    }
    "gh"
}

fn run_gh_api_with_accept(endpoint: &str, accept: &str) -> Result<String, String> {
    // 1. Prefer authenticated `gh` CLI (supports private repos and high rate limits).
    let gh_bin = find_gh_binary();
    let accept = format!("Accept: {accept}");
    if let Ok(output) = Command::new(gh_bin)
        .args(["api", endpoint, "-H", &accept])
        .output()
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
            &accept,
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

    String::from_utf8(output.stdout).map_err(|err| format!("Invalid UTF-8 from GitHub API: {err}"))
}

fn order_candidate_runs(runs: &[GhWorkflowRun]) -> Vec<&GhWorkflowRun> {
    let mut active: Vec<&GhWorkflowRun> = Vec::new();
    let mut executed: Vec<&GhWorkflowRun> = Vec::new();
    let mut rest: Vec<&GhWorkflowRun> = Vec::new();

    for r in runs {
        if r.status == "in_progress" || r.status == "queued" || r.status == "waiting" {
            active.push(r);
        } else {
            match r.conclusion.as_deref() {
                Some("action_required" | "skipped") => rest.push(r),
                // Unknown conclusions are still selectable.
                Some(_) | None => executed.push(r),
            }
        }
    }

    active.extend(executed);
    active.extend(rest);
    active
}

fn map_gh_job_status(job: &GhJob) -> JobStatus {
    match job.status.as_str() {
        "queued" | "requested" | "pending" => JobStatus::Queued,
        "waiting" => JobStatus::WaitingApproval,
        "in_progress" => {
            let done = job.steps.iter().filter(|s| s.status == "completed").count();
            let pct = (done * 100)
                .checked_div(job.steps.len())
                .map(|v| v.clamp(12, 95) as u8)
                .unwrap_or(35);
            JobStatus::Running { progress: pct }
        }
        "completed" => match job.conclusion.as_deref() {
            Some("success") => JobStatus::Passed,
            Some("neutral") => JobStatus::Neutral,
            Some("skipped") => JobStatus::Skipped,
            Some("failure" | "timed_out" | "cancelled" | "action_required") => JobStatus::Failed,
            // GitHub may add new conclusion values.
            Some(_) | None => JobStatus::Unknown,
        },
        // GitHub may add new states.
        _ => JobStatus::Unknown,
    }
}

fn format_step_badge(step: &GhStep) -> String {
    match step.status.as_str() {
        "completed" => match step.conclusion.as_deref() {
            Some("success") => "done".to_string(),
            Some("failure") => "failed".to_string(),
            Some("skipped") => "skipped".to_string(),
            Some(other) => other.to_string(),
            None => "unknown".to_string(),
        },
        "in_progress" => "running".to_string(),
        "queued" => "queued".to_string(),
        other => other.to_string(),
    }
}

fn map_gh_step_status(step: &GhStep) -> JobStatus {
    match step.status.as_str() {
        "completed" => match step.conclusion.as_deref() {
            Some("success") => JobStatus::Passed,
            Some("neutral") => JobStatus::Neutral,
            Some("skipped") => JobStatus::Skipped,
            Some("failure" | "timed_out" | "cancelled" | "action_required") => JobStatus::Failed,
            // GitHub may add new conclusion values.
            Some(_) | None => JobStatus::Unknown,
        },
        "in_progress" => JobStatus::Running { progress: 50 },
        "queued" | "pending" => JobStatus::Queued,
        // GitHub may add new states.
        _ => JobStatus::Unknown,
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
    // GitHub's UTC timestamps, including optional fractional seconds.
    let (date, time) = ts.strip_suffix('Z')?.split_once('T')?;
    let mut date = date.split('-');
    let year: u64 = date.next()?.parse().ok()?;
    let month: usize = date.next()?.parse().ok()?;
    let day: u64 = date.next()?.parse().ok()?;
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let months = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if year == 0
        || year > 9999
        || !(1..=12).contains(&month)
        || day == 0
        || day > months[month - 1]
        || date.next().is_some()
    {
        return None;
    }
    let mut time = time.split(':');
    let hour: u64 = time.next()?.parse().ok()?;
    let minute: u64 = time.next()?.parse().ok()?;
    let second: u64 = time.next()?.split('.').next()?.parse().ok()?;
    if hour > 23 || minute > 59 || second > 59 || time.next().is_some() {
        return None;
    }
    let year = year - 1;
    let days = year * 365 + year / 4 - year / 100
        + year / 400
        + months[..month - 1].iter().sum::<u64>()
        + day
        - 1;
    Some(days * 86_400 + hour * 3_600 + minute * 60 + second)
}

fn build_snapshot(
    repo: &str,
    run: &GhWorkflowRun,
    run_index: usize,
    total_runs: usize,
    gh_jobs: &[GhJob],
    revision_workflow: Option<&WorkflowDoc>,
) -> LiveRunSnapshot {
    let run_label = if run.name.is_empty() {
        format!("Run #{}", run.run_number)
    } else {
        format!("{} #{}", run.name, run.run_number)
    };
    let branch = if run.head_branch.is_empty() {
        "unknown branch".to_string()
    } else {
        run.head_branch.clone()
    };
    let event = if run.event.is_empty() {
        "unknown event".to_string()
    } else {
        run.event.clone()
    };

    // Job names are not job IDs. Only use an unambiguous exact name mapping.
    let matching_revision = revision_workflow.filter(|doc| {
        doc.supports_live_overlay
            && gh_jobs.iter().all(|gj| {
                doc.jobs
                    .iter()
                    .filter(|job| job.kind != NodeKind::Trigger && job.title == gj.name)
                    .count()
                    == 1
                    && gh_jobs.iter().filter(|other| other.name == gj.name).count() == 1
            })
    });

    let (doc, statuses) = if let Some(base) = matching_revision {
        overlay_live_onto_revision(repo, run, gh_jobs, base)
    } else {
        synthesize_live_doc(repo, run, &run_label, &branch, &event, gh_jobs)
    };

    LiveRunSnapshot {
        run_id: run.id,
        run_ids: vec![run.id],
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

fn overlay_live_onto_revision(
    repo: &str,
    run: &GhWorkflowRun,
    gh_jobs: &[GhJob],
    base: &WorkflowDoc,
) -> (WorkflowDoc, HashMap<String, JobStatus>) {
    let mut doc = base.clone();
    doc.title = format!("{repo} · {} #{}", run.name, run.run_number);
    doc.trigger_summary = format!(
        "LIVE {} on {} ({} @ {}) · status: {}",
        run.event, run.head_branch, run.path, run.head_sha, run.status
    );

    let mut statuses = HashMap::new();
    for job in &mut doc.jobs {
        if job.kind == NodeKind::Trigger {
            job.title = format!("{} · {}", run.event, run.head_branch);
            statuses.insert(job.id.clone(), JobStatus::Passed);
            continue;
        }
        let matched = gh_jobs.iter().find(|gj| gj.name == job.title);
        if let Some(gj) = matched {
            let status = map_gh_job_status(gj);
            statuses.insert(job.id.clone(), status);
            job.initial_status = status;
            job.duration = format_job_duration(gj);
            if let Some(label) = gj.labels.first() {
                job.runner = label.clone();
            }
            job.steps = gj
                .steps
                .iter()
                .map(|s| StepDoc {
                    name: s.name.clone(),
                    duration: format_step_badge(s),
                    status: Some(map_gh_step_status(s)),
                })
                .collect();
        } else {
            statuses.insert(job.id.clone(), JobStatus::Unknown);
            job.initial_status = JobStatus::Unknown;
            job.duration = "unknown".to_string();
            job.steps.clear();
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
            status: Some(JobStatus::Passed),
        }],
        initial_status: JobStatus::Passed,
    });
    statuses.insert("trigger".to_string(), JobStatus::Passed);

    let per_col = 4usize;

    for (idx, gj) in gh_jobs.iter().enumerate() {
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
                status: Some(status),
            }]
        } else {
            gj.steps
                .iter()
                .map(|s| StepDoc {
                    name: s.name.clone(),
                    duration: format_step_badge(s),
                    status: Some(map_gh_step_status(s)),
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
            needs: Vec::new(),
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
            "LIVE {event} on {branch} · status: {} ({} jobs) · dependencies unavailable",
            run.status,
            gh_jobs.len()
        ),
        default_selected,
        from_disk: false,
        supports_live_overlay: false,
        jobs,
    };

    (doc, statuses)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(id: u64, status: &str, conclusion: Option<&str>) -> GhWorkflowRun {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "status": status,
            "conclusion": conclusion,
            "path": ".github/workflows/ci.yml",
            "head_sha": "a".repeat(40),
        }))
        .unwrap()
    }

    fn job(id: u64, name: &str, status: &str, conclusion: Option<&str>) -> GhJob {
        serde_json::from_value(serde_json::json!({
            "id": id, "name": name, "status": status, "conclusion": conclusion
        }))
        .unwrap()
    }

    #[test]
    fn selected_run_survives_new_runs_and_status_reordering() {
        let runs = [
            run(3, "completed", Some("success")),
            run(2, "in_progress", None),
            run(1, "completed", Some("skipped")),
        ];
        let ordered = order_candidate_runs(&runs);
        assert_eq!(
            ordered.iter().map(|run| run.id).collect::<Vec<_>>(),
            vec![2, 3, 1]
        );
        let initial = selected_run_index(&ordered, RunSelection::Recent(0)).unwrap();
        let selection = RunSelection::Id(ordered[initial].id);

        let runs = [
            run(4, "in_progress", None),
            run(3, "in_progress", None),
            run(2, "completed", Some("success")),
            run(1, "completed", Some("skipped")),
        ];
        let ordered = order_candidate_runs(&runs);
        let selected = selected_run_index(&ordered, selection).unwrap();
        assert_eq!(selected, 2);
        assert_eq!(ordered[selected].id, 2);
        assert!(selected_run_index(&ordered, RunSelection::Id(99)).is_none());
    }

    #[test]
    fn revision_source_is_scoped_to_repository_and_commit() {
        let mut run = run(1, "completed", Some("success"));
        assert_eq!(
            revision_endpoint(&workflow_revision("owner/first", &run).unwrap()),
            format!(
                "repos/owner/first/contents/.github/workflows/ci.yml?ref={}",
                "a".repeat(40)
            )
        );
        run.head_sha = "b".repeat(40);
        assert_eq!(
            revision_endpoint(&workflow_revision("other/second", &run).unwrap()),
            format!(
                "repos/other/second/contents/.github/workflows/ci.yml?ref={}",
                "b".repeat(40)
            )
        );
        run.head_sha.clear();
        assert!(workflow_revision("owner/first", &run).is_none());
    }

    #[test]
    fn workflow_path_metadata_never_changes_the_revision_lookup() {
        let mut run = run(42, "completed", Some("success"));
        run.path = ".github/workflows/build.yml@refs/heads/main".into();
        assert_eq!(
            revision_endpoint(&workflow_revision("Owner/Repo", &run).unwrap()),
            format!(
                "repos/owner/repo/contents/.github/workflows/build.yml?ref={}",
                "a".repeat(40)
            )
        );
        for path in [
            ".github/workflows/build.yml@",
            ".github/workflows/build.yml@main?ref=other",
            ".github/workflows/../build.yml@main",
            ".github/workflows/build.yml@main\n",
        ] {
            run.path = path.into();
            assert!(workflow_revision("owner/repo", &run).is_none(), "{path}");
        }
    }

    #[test]
    fn parsed_workflows_are_cached_only_for_their_immutable_identity() {
        let cache = WorkflowCache::default();
        let mut run = run(42, "completed", Some("success"));
        run.path = ".github/workflows/build.yml@main".into();
        let mut requests = Vec::new();
        let mut fetch = |endpoint: &str, _: &str| {
            requests.push(endpoint.to_string());
            Ok("jobs:\n  build:\n    runs-on: ubuntu-latest\n".to_string())
        };
        let doc = fetch_revision_workflow("Owner/Repo", &run, &cache, &mut fetch).unwrap();
        assert_eq!(doc.file, ".github/workflows/build.yml");
        run.path = ".github/workflows/build.yml@other-branch".into();
        let doc = fetch_revision_workflow("owner/repo", &run, &cache, &mut fetch).unwrap();
        assert_eq!(doc.jobs.len(), 2);
        fetch_revision_workflow("another/repo", &run, &cache, &mut fetch).unwrap();
        run.path = ".github/workflows/test.yml@main".into();
        fetch_revision_workflow("owner/repo", &run, &cache, &mut fetch).unwrap();
        run.head_sha = "b".repeat(40);
        fetch_revision_workflow("owner/repo", &run, &cache, &mut fetch).unwrap();
        assert_eq!(
            requests,
            vec![
                format!(
                    "repos/owner/repo/contents/.github/workflows/build.yml?ref={}",
                    "a".repeat(40)
                ),
                format!(
                    "repos/another/repo/contents/.github/workflows/build.yml?ref={}",
                    "a".repeat(40)
                ),
                format!(
                    "repos/owner/repo/contents/.github/workflows/test.yml?ref={}",
                    "a".repeat(40)
                ),
                format!(
                    "repos/owner/repo/contents/.github/workflows/test.yml?ref={}",
                    "b".repeat(40)
                ),
            ]
        );

        run.head_sha = "c".repeat(40);
        assert!(
            fetch_revision_workflow("owner/repo", &run, &cache, &mut |_, _| Err(
                "unavailable".into()
            ))
            .is_none()
        );
        assert!(
            fetch_revision_workflow("owner/repo", &run, &cache, &mut |_, _| Ok(
                "not workflow YAML".into()
            ))
            .is_none()
        );
        assert!(
            fetch_revision_workflow("owner/repo", &run, &cache, &mut |_, _| {
                Ok("jobs:\n  build:\n    runs-on: ubuntu-latest\n".into())
            })
            .is_some()
        );
    }

    #[test]
    fn static_matrix_or_reusable_names_do_not_receive_live_dependency_overlays() {
        for config in [
            "    strategy:\n      matrix:\n        os: [linux, macos]\n",
            "    uses: owner/repo/.github/workflows/child.yml@main\n",
        ] {
            let yaml = format!("jobs:\n  build:\n{config}  test:\n    needs: build\n");
            let doc = parse_github_workflow_yaml("ci.yml", &yaml).unwrap();
            let jobs = [
                job(1, "build", "completed", Some("success")),
                job(2, "test", "queued", None),
            ];
            let snapshot = build_snapshot(
                "owner/repo",
                &run(42, "in_progress", None),
                0,
                1,
                &jobs,
                Some(&doc),
            );
            assert!(snapshot.doc.jobs.iter().all(|job| job.needs.is_empty()));
            assert!(
                snapshot
                    .doc
                    .trigger_summary
                    .contains("dependencies unavailable")
            );
        }
    }

    #[test]
    fn fetch_uses_run_revision_and_does_not_switch_when_selected_run_leaves_recent_list() {
        let sha = "b".repeat(40);
        let snapshot = fetch_live_workflow_run_with(
            "other/repo",
            RunSelection::Id(42),
            &WorkflowCache::default(),
            |endpoint, accept| match endpoint {
                "repos/other/repo/actions/runs?per_page=10" => Ok(serde_json::json!({
                    "workflow_runs": [{"id": 99, "status": "in_progress"}]
                })
                .to_string()),
                "repos/other/repo/actions/runs/42" => Ok(serde_json::json!({
                    "id": 42, "status": "completed", "conclusion": "success",
                    "path": ".github/workflows/ci.yml@main", "head_sha": sha, "run_attempt": 3
                })
                .to_string()),
                "repos/other/repo/actions/runs/42/attempts/3/jobs?per_page=100&page=1" => {
                    Ok(serde_json::json!({"jobs": [
                        {"id": 1, "name": "build", "status": "completed", "conclusion": "success"},
                        {"id": 2, "name": "test", "status": "completed", "conclusion": "success"}
                    ]})
                    .to_string())
                }
                _ => {
                    assert_eq!(
                        endpoint,
                        format!("repos/other/repo/contents/.github/workflows/ci.yml?ref={sha}")
                    );
                    assert_eq!(accept, "application/vnd.github.raw+json");
                    Ok(
                        "jobs:\n  build:\n    runs-on: ubuntu-latest\n  test:\n    needs: build\n"
                            .into(),
                    )
                }
            },
        )
        .unwrap();
        assert_eq!(snapshot.run_id, 42);
        assert_eq!(snapshot.run_ids, vec![99, 42]);
        assert_eq!(snapshot.run_index, 1);
        assert_eq!(snapshot.statuses["build"], JobStatus::Passed);
        assert_eq!(
            snapshot
                .doc
                .jobs
                .iter()
                .find(|job| job.id == "test")
                .unwrap()
                .needs,
            vec!["build"]
        );

        let snapshot = fetch_live_workflow_run_with(
            "other/repo",
            RunSelection::Id(42),
            &WorkflowCache::default(),
            |endpoint, _| {
                if endpoint.contains("/contents/") {
                    return Err("revision unavailable".into());
                }
                if endpoint.contains("/jobs?") {
                    return Ok(serde_json::json!({"jobs": [
                        {"id": 1, "name": "build", "status": "completed", "conclusion": "success"}
                    ]})
                    .to_string());
                }
                Ok(serde_json::json!({"workflow_runs": [{
                    "id": 42, "path": ".github/workflows/ci.yml", "head_sha": sha, "run_attempt": 3
                }]})
                .to_string())
            },
        )
        .unwrap();
        assert!(snapshot.doc.jobs.iter().all(|job| job.needs.is_empty()));
        assert!(
            snapshot
                .doc
                .trigger_summary
                .contains("dependencies unavailable")
        );
    }

    #[test]
    fn jobs_are_paginated_and_not_truncated_in_the_graph() {
        let mut pages = Vec::new();
        let jobs = fetch_all_jobs("owner/repo", 42, 3, |endpoint| {
            pages.push(endpoint.to_string());
            let ids = match pages.len() {
                1 => 1..=100,
                2 => 101..=102,
                _ => panic!("unexpected page"),
            };
            let jobs: Vec<_> = ids
                .map(|id| {
                    serde_json::json!({
                        "id": id, "name": format!("job-{id}"), "status": "completed",
                        "conclusion": "success"
                    })
                })
                .collect();
            Ok(serde_json::json!({"jobs": jobs}).to_string())
        })
        .unwrap();
        assert_eq!(
            pages,
            vec![
                "repos/owner/repo/actions/runs/42/attempts/3/jobs?per_page=100&page=1",
                "repos/owner/repo/actions/runs/42/attempts/3/jobs?per_page=100&page=2",
            ]
        );
        assert_eq!(jobs.len(), 102);
        let snapshot = build_snapshot(
            "owner/repo",
            &run(42, "completed", Some("success")),
            0,
            1,
            &jobs,
            None,
        );
        assert_eq!(snapshot.doc.jobs.len(), 103);
        assert!(snapshot.doc.jobs.iter().all(|job| job.needs.is_empty()));
        assert_eq!(snapshot.statuses["job-102"], JobStatus::Passed);
    }

    #[test]
    fn pagination_failure_is_not_shown_as_a_complete_run() {
        let mut page = 0;
        let result = fetch_all_jobs("owner/repo", 42, 3, |_| {
            page += 1;
            if page == 2 {
                return Err("page unavailable".to_string());
            }
            Ok(serde_json::json!({"jobs": (1..=100).map(|id| {
                serde_json::json!({"id": id})
            }).collect::<Vec<_>>()})
            .to_string())
        });
        assert_eq!(result.unwrap_err(), "page unavailable");
    }

    #[test]
    fn completed_jobs_and_steps_do_not_invent_success() {
        for (conclusion, expected) in [
            (Some("success"), JobStatus::Passed),
            (Some("neutral"), JobStatus::Neutral),
            (Some("skipped"), JobStatus::Skipped),
            (Some("failure"), JobStatus::Failed),
            (Some("new-conclusion"), JobStatus::Unknown),
            (None, JobStatus::Unknown),
        ] {
            assert_eq!(
                map_gh_job_status(&job(1, "build", "completed", conclusion)),
                expected
            );
            let step = GhStep {
                name: "build".into(),
                status: "completed".into(),
                conclusion: conclusion.map(str::to_string),
            };
            assert_eq!(map_gh_step_status(&step), expected);
        }
        assert_eq!(
            map_gh_job_status(&job(1, "build", "new-status", None)),
            JobStatus::Unknown
        );
    }

    #[test]
    fn exact_unambiguous_revision_jobs_receive_statuses_and_dependencies() {
        let doc = parse_github_workflow_yaml(
            ".github/workflows/ci.yml",
            r#"
name: CI
jobs:
  build:
    name: Compile
    runs-on: ubuntu-latest
  test:
    needs: build
    runs-on: ubuntu-latest
"#,
        )
        .unwrap();
        let run = run(42, "in_progress", None);
        let jobs = vec![job(1, "Compile", "completed", Some("success"))];
        let snapshot = build_snapshot("owner/repo", &run, 0, 1, &jobs, Some(&doc));
        assert_eq!(snapshot.statuses["build"], JobStatus::Passed);
        assert_eq!(snapshot.statuses["test"], JobStatus::Unknown);
        assert_eq!(
            snapshot
                .doc
                .jobs
                .iter()
                .find(|job| job.id == "test")
                .unwrap()
                .needs,
            vec!["build"]
        );

        // A prefix/matrix name or duplicate name cannot establish a job ID.
        for jobs in [
            vec![job(1, "build (linux)", "completed", Some("success"))],
            vec![
                job(1, "Compile", "completed", Some("success")),
                job(2, "Compile", "completed", Some("failure")),
            ],
        ] {
            let snapshot = build_snapshot("owner/repo", &run, 0, 1, &jobs, Some(&doc));
            assert!(snapshot.doc.jobs.iter().all(|job| job.needs.is_empty()));
            assert!(!snapshot.statuses.contains_key("build"));
        }
    }

    #[test]
    fn durations_cross_calendar_boundaries() {
        for (start, end) in [
            ("2026-01-31T23:59:50Z", "2026-02-01T00:00:20Z"),
            ("2026-12-31T23:59:50Z", "2027-01-01T00:00:20Z"),
            ("2024-02-29T23:59:50Z", "2024-03-01T00:00:20Z"),
        ] {
            assert_eq!(
                parse_iso_seconds(end).unwrap() - parse_iso_seconds(start).unwrap(),
                30
            );
        }
    }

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
        let snap = build_snapshot("octo/demo", run, 0, ordered.len(), &jobs.jobs, None);

        assert_eq!(snap.workflow_name, "CI #42");
        assert_eq!(snap.doc.jobs.len(), 3);
        assert_eq!(snap.statuses.get("job-101"), Some(&JobStatus::Passed));
        assert_eq!(
            snap.statuses.get("job-102"),
            Some(&JobStatus::Running { progress: 50 })
        );
    }
}
