//! GitHub Workflows Visualizer Space: renders `.github/workflows/*.yml` CI/CD
//! pipelines (both rich built-in presets and real YAML files parsed from disk)
//! as interactive DAGs with live wave execution, approval gates, and a per-job
//! Steps & YAML Inspector.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui_flow::{
    BackgroundPattern, EdgeType, FlowEdge, FlowNode, FlowState, HandleDef, HandlePosition,
    MarkerType, Viewport,
};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    div, px, rgb,
};
use subspace_framework::dashboard::action::{self, Intent};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp, Tokens};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    ACCENT_AMBER, ACCENT_BLUE, ACCENT_EMERALD, ACCENT_ROSE, DEFAULT_FIT_HEIGHT,
    DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, FlowSpaceCore, STANDARD_KEYS, canvas_shell,
    dashboard_key_context, flow_status, info_banner, node_display_label, tb,
};
use crate::spaces::workflow_live::{LiveRunSnapshot, RunSelection, fetch_live_workflow_run};
use crate::spaces::workflow_yaml::{
    JobDoc, JobStatus, NodeKind, StepDoc, WorkflowDoc, discover_local_workflows,
};

pub const ID: &str = "workflows";
const DEFAULT_LIVE_REPO: &str = "astral-sh/ruff";

fn builtin_job(
    [id, title, runner, duration]: [&str; 4],
    (kind, x, y, initial_status): (NodeKind, f32, f32, JobStatus),
    needs: &[&str],
    steps: &[(&str, &str)],
) -> JobDoc {
    JobDoc {
        id: id.into(),
        title: title.into(),
        runner: runner.into(),
        duration: duration.into(),
        kind,
        x,
        y,
        needs: needs.iter().map(|&s| s.into()).collect(),
        steps: steps
            .iter()
            .map(|&(name, dur)| StepDoc {
                name: name.into(),
                duration: dur.into(),
                status: None,
            })
            .collect(),
        initial_status,
    }
}

fn builtin_workflows() -> Vec<WorkflowDoc> {
    use JobStatus as S;
    use NodeKind as K;
    vec![
        WorkflowDoc {
            file: ".github/workflows/ci-release.yml".into(),
            title: "CI & Release Pipeline".into(),
            trigger_summary: "on: push (main) · pull_request".into(),
            default_selected: "build-linux".into(),
            from_disk: false,
            supports_live_overlay: false,
            jobs: vec![
                builtin_job(
                    ["trigger", "push · main", "event: push", "0s"],
                    (K::Trigger, 20.0, 230.0, S::Passed),
                    &[],
                    &[("Commit pushed to main", "0s")],
                ),
                builtin_job(
                    ["lint", "Lint & Format", "ubuntu-latest", "34s"],
                    (K::Job, 295.0, 45.0, S::Passed),
                    &["trigger"],
                    &[
                        ("Checkout repository", "3s"),
                        ("Setup Rust 1.100", "8s"),
                        ("cargo fmt --check", "5s"),
                        ("cargo clippy -- -D warnings", "18s"),
                    ],
                ),
                builtin_job(
                    [
                        "unit-tests",
                        "Unit & Integration Tests",
                        "ubuntu-latest",
                        "1m 12s",
                    ],
                    (K::Job, 295.0, 230.0, S::Passed),
                    &["trigger"],
                    &[
                        ("Checkout repository", "3s"),
                        ("Restore cargo cache", "9s"),
                        ("cargo nextest run --workspace", "51s"),
                        ("Upload coverage report", "9s"),
                    ],
                ),
                builtin_job(
                    [
                        "security-audit",
                        "Security & SBOM Scan",
                        "ubuntu-latest",
                        "29s",
                    ],
                    (K::Job, 295.0, 415.0, S::Passed),
                    &["trigger"],
                    &[
                        ("Checkout repository", "3s"),
                        ("cargo audit --deny warnings", "14s"),
                        ("Generate CycloneDX SBOM", "12s"),
                    ],
                ),
                builtin_job(
                    ["build-macos", "Build (macos-arm64)", "macos-15", "2m 04s"],
                    (K::Job, 615.0, 125.0, S::Passed),
                    &["lint", "unit-tests"],
                    &[
                        ("Checkout repository", "4s"),
                        ("Install Apple Silicon target", "11s"),
                        ("cargo build --release", "1m 38s"),
                        ("Upload .dmg artifact", "11s"),
                    ],
                ),
                builtin_job(
                    [
                        "build-linux",
                        "Build (ubuntu-x64)",
                        "ubuntu-latest",
                        "1m 18s",
                    ],
                    (K::Job, 615.0, 335.0, S::Running { progress: 68 }),
                    &["lint", "unit-tests"],
                    &[
                        ("Checkout repository", "3s"),
                        ("Restore sccache", "7s"),
                        ("cargo build --release", "58s"),
                        ("Upload AppImage artifact", "10s"),
                    ],
                ),
                builtin_job(
                    [
                        "approval-gate",
                        "Production Approval",
                        "env: production",
                        "waiting",
                    ],
                    (K::ApprovalGate, 935.0, 230.0, S::WaitingApproval),
                    &["build-macos", "build-linux", "security-audit"],
                    &[
                        ("Required reviewer: @release-team", "pending"),
                        ("Verify signed artifact checksums", "pending"),
                    ],
                ),
                builtin_job(
                    ["deploy-release", "Publish Release", "ubuntu-latest", "42s"],
                    (K::Job, 1260.0, 230.0, S::Queued),
                    &["approval-gate"],
                    &[
                        ("Download release artifacts", "8s"),
                        ("Create GitHub Release tag", "12s"),
                        ("Update Homebrew tap", "16s"),
                        ("Post summary to #releases", "6s"),
                    ],
                ),
            ],
        },
        WorkflowDoc {
            file: ".github/workflows/deploy-k8s.yml".into(),
            title: "Kubernetes Staging → Prod".into(),
            trigger_summary: "on: workflow_dispatch (v2.4.0)".into(),
            default_selected: "e2e-playwright".into(),
            from_disk: false,
            supports_live_overlay: false,
            jobs: vec![
                builtin_job(
                    ["dispatch", "dispatch · v2.4.0", "event: manual", "0s"],
                    (K::Trigger, 20.0, 210.0, S::Passed),
                    &[],
                    &[("Triggered manually with tag=v2.4.0", "0s")],
                ),
                builtin_job(
                    [
                        "docker-build",
                        "Build & Push OCI Image",
                        "ubuntu-latest",
                        "1m 24s",
                    ],
                    (K::Job, 310.0, 210.0, S::Passed),
                    &["dispatch"],
                    &[
                        ("Docker Buildx setup", "8s"),
                        ("Build multi-arch image", "58s"),
                        ("Push to ghcr.io", "18s"),
                    ],
                ),
                builtin_job(
                    ["deploy-staging", "Deploy Staging", "env: staging", "38s"],
                    (K::Job, 640.0, 100.0, S::Passed),
                    &["docker-build"],
                    &[("Helm upgrade staging", "22s"), ("Wait for rollout", "16s")],
                ),
                builtin_job(
                    ["trivy-scan", "Trivy Image Scan", "ubuntu-latest", "26s"],
                    (K::Job, 640.0, 320.0, S::Passed),
                    &["docker-build"],
                    &[
                        ("Scan container layers", "19s"),
                        ("Upload SARIF report", "7s"),
                    ],
                ),
                builtin_job(
                    [
                        "e2e-playwright",
                        "Playwright E2E Suite",
                        "ubuntu-latest",
                        "1m 46s",
                    ],
                    (K::Job, 970.0, 100.0, S::Running { progress: 52 }),
                    &["deploy-staging"],
                    &[
                        ("Install Chromium", "18s"),
                        ("Run 48 browser specs", "1m 14s"),
                        ("Upload trace artifacts", "14s"),
                    ],
                ),
                builtin_job(
                    [
                        "prod-gate",
                        "Prod Rollout Gate",
                        "env: production",
                        "waiting",
                    ],
                    (K::ApprovalGate, 970.0, 320.0, S::WaitingApproval),
                    &["e2e-playwright", "trivy-scan"],
                    &[("Required reviewer: @sre-oncall", "pending")],
                ),
                builtin_job(
                    [
                        "deploy-prod",
                        "Canary → 100% Prod",
                        "env: production",
                        "55s",
                    ],
                    (K::Job, 1310.0, 210.0, S::Queued),
                    &["prod-gate"],
                    &[
                        ("Shift 10% canary traffic", "15s"),
                        ("Verify SLO error budget", "20s"),
                        ("Promote 100% rollout", "20s"),
                    ],
                ),
            ],
        },
    ]
}

#[derive(Clone)]
struct SharedWorkflowRuntime {
    workflows: Vec<WorkflowDoc>,
    sources: Vec<WorkflowSource>,
    active_index: usize,
    statuses: HashMap<String, JobStatus>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WorkflowSource {
    Local,
    Live,
    Simulation,
}

impl SharedWorkflowRuntime {
    fn new(workflows: Vec<WorkflowDoc>, active_index: usize) -> Self {
        let mut statuses = HashMap::new();
        if let Some(doc) = workflows.get(active_index) {
            for job in &doc.jobs {
                statuses.insert(job.id.clone(), job.initial_status);
            }
        }
        Self {
            sources: vec![WorkflowSource::Local; workflows.len()],
            workflows,
            active_index,
            statuses,
        }
    }

    fn active(&self) -> &WorkflowDoc {
        &self.workflows[self.active_index]
    }

    fn source(&self) -> WorkflowSource {
        self.sources[self.active_index]
    }

    fn simulate_copy(&mut self) {
        if self.source() == WorkflowSource::Simulation {
            return;
        }
        let mut doc = self.active().clone();
        doc.title = format!("Simulation · {}", doc.title);
        doc.from_disk = false;
        for job in &mut doc.jobs {
            job.duration = "simulated".into();
            for step in &mut job.steps {
                step.status = None;
                step.duration = "simulated".into();
            }
        }
        self.active_index = self.workflows.len();
        self.workflows.push(doc);
        self.sources.push(WorkflowSource::Simulation);
    }

    fn has_waiting_simulated_gate(&self) -> bool {
        self.source() == WorkflowSource::Simulation
            && self.active().jobs.iter().any(|job| {
                job.kind == NodeKind::ApprovalGate
                    && self.status(&job.id) == JobStatus::WaitingApproval
            })
    }

    fn approve_simulated_gates(&mut self) -> bool {
        if self.source() != WorkflowSource::Simulation {
            return false;
        }
        let ids: Vec<_> = self
            .active()
            .jobs
            .iter()
            .filter(|job| {
                job.kind == NodeKind::ApprovalGate
                    && self.status(&job.id) == JobStatus::WaitingApproval
            })
            .map(|job| job.id.clone())
            .collect();
        let changed = !ids.is_empty();
        for id in ids {
            self.statuses.insert(id, JobStatus::Passed);
        }
        changed
    }

    fn set_simulated_job_status(&mut self, id: &str, status: JobStatus) -> bool {
        if self.source() != WorkflowSource::Simulation
            || !self
                .find_job(id)
                .is_some_and(|job| job.kind == NodeKind::Job)
        {
            return false;
        }
        self.statuses.insert(id.to_string(), status);
        true
    }

    fn apply_live_doc(
        &mut self,
        repo: &str,
        doc: WorkflowDoc,
        statuses: HashMap<String, JobStatus>,
    ) -> bool {
        if self.source() == WorkflowSource::Simulation {
            return false;
        }
        let slot = self
            .workflows
            .iter()
            .enumerate()
            .position(|(index, workflow)| {
                self.sources[index] == WorkflowSource::Live
                    && workflow.title.starts_with(&format!("{repo} ·"))
            });
        self.active_index = match slot {
            Some(index) => {
                self.workflows[index] = doc;
                index
            }
            None => {
                self.workflows.push(doc);
                self.sources.push(WorkflowSource::Live);
                self.workflows.len() - 1
            }
        };
        self.statuses = statuses;
        true
    }

    fn status(&self, id: &str) -> JobStatus {
        self.statuses.get(id).copied().unwrap_or(JobStatus::Unknown)
    }

    fn find_job(&self, id: &str) -> Option<&JobDoc> {
        self.active().jobs.iter().find(|job| job.id == id)
    }

    fn reset_statuses_for(&mut self, index: usize) {
        self.active_index = index;
        self.statuses.clear();
        let jobs = self.workflows[index].jobs.clone();
        for job in jobs {
            self.statuses.insert(job.id, job.initial_status);
        }
    }
}

#[derive(Default)]
struct LiveState {
    polling: bool,
    run_index: usize,
    run_id: Option<u64>,
    repo: Option<String>,
    run_ids: Vec<u64>,
    total_runs: usize,
    run_url: Option<String>,
    status: Option<String>,
    task: Option<gpui_kit::Task<()>>,
}

impl LiveState {
    fn clear(&mut self, status: Option<String>) {
        self.polling = false;
        self.task = None;
        self.run_url = None;
        self.run_id = None;
        self.repo = None;
        self.run_ids.clear();
        self.status = status;
    }
}

pub struct WorkflowsSpace {
    core: FlowSpaceCore,
    runtime: Rc<RefCell<SharedWorkflowRuntime>>,
    simulating: bool,
    sim_task: Option<gpui_kit::Task<()>>,
    live: LiveState,
    repo_input: Entity<InputState>,
    _repo_sub: Subscription,
    show_inspector: bool,
    show_empty_statuses: bool,
    reveal_return: Option<RevealReturn>,
}

struct RevealReturn {
    viewport: Viewport,
    selection: Vec<gpui_flow::NodeId>,
    edges: Vec<gpui_flow::EdgeId>,
    focus: Option<gpui_flow::FocusedElement>,
}

impl RevealReturn {
    fn capture(state: &FlowState) -> Self {
        Self {
            viewport: state.viewport,
            selection: state
                .nodes
                .iter()
                .filter(|node| node.selected)
                .map(|node| node.id.clone())
                .collect(),
            edges: state
                .edges
                .iter()
                .filter(|edge| edge.selected)
                .map(|edge| edge.id.clone())
                .collect(),
            focus: state.focused_element.clone(),
        }
    }

    fn restore(self, state: &mut FlowState) {
        for node in &mut state.nodes {
            node.selected = self.selection.contains(&node.id);
        }
        for edge in &mut state.edges {
            edge.selected = self.edges.contains(&edge.id);
        }
        state.focused_element = self.focus;
        state.animate_viewport_to(self.viewport, 180);
    }
}

impl WorkflowsSpace {
    fn build_graph(
        doc: &WorkflowDoc,
        runtime: &SharedWorkflowRuntime,
    ) -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let mut nodes = Vec::with_capacity(doc.jobs.len());
        let mut edges = Vec::new();

        for job in &doc.jobs {
            let (node_type, width, height, handles) = match job.kind {
                NodeKind::Trigger => (
                    "gh_trigger",
                    172.0,
                    76.0,
                    vec![HandleDef::source(HandlePosition::Right)],
                ),
                NodeKind::Job => (
                    "gh_job",
                    206.0,
                    88.0,
                    vec![
                        HandleDef::target(HandlePosition::Left),
                        HandleDef::source(HandlePosition::Right),
                    ],
                ),
                NodeKind::ApprovalGate => (
                    "gh_gate",
                    216.0,
                    84.0,
                    vec![
                        HandleDef::target(HandlePosition::Left),
                        HandleDef::source(HandlePosition::Right),
                    ],
                ),
            };

            let mut node = FlowNode::new(job.id.clone(), job.x, job.y)
                .label(job.title.clone())
                .node_type(node_type)
                .size(width, height)
                .handles(handles);
            if job.id == doc.default_selected {
                node.selected = true;
            }
            nodes.push(node);

            let dst_status = runtime.status(&job.id);
            for dep in &job.needs {
                let src_status = runtime.status(dep);
                let (color, animated) = edge_visual_for_statuses(src_status, dst_status);
                let edge_id = format!("needs-{dep}-{}", job.id);
                let edge = FlowEdge::new(edge_id, dep.clone(), job.id.clone())
                    .edge_type(EdgeType::SmoothStep {
                        border_radius: 12.0,
                        offset: 24.0,
                    })
                    .color(color)
                    .stroke_width(2.2)
                    .animated(animated)
                    .particle(animated)
                    .marker_end(MarkerType::ArrowClosed);
                edges.push(edge);
            }
        }

        (nodes, edges)
    }

    fn sync_edges_from_runtime(&self, cx: &mut Context<Self>) {
        let rt = self.runtime.borrow();
        let doc = rt.active();
        self.core.state.update(cx, |state, cx| {
            for job in &doc.jobs {
                let dst_status = rt.status(&job.id);
                for dep in &job.needs {
                    let (color, animated) = edge_visual_for_statuses(rt.status(dep), dst_status);
                    let edge_id: SharedString = format!("needs-{dep}-{}", job.id).into();
                    state.set_edge_color(&edge_id, Some(color));
                    state.set_edge_animated(&edge_id, animated);
                    state.set_edge_particle(&edge_id, animated);
                }
            }
            cx.notify();
        });
        self.core.flow.update(cx, |_, cx| cx.notify());
    }

    fn load_workflow(&mut self, index: usize, cx: &mut Context<Self>) {
        self.simulating = false;
        self.sim_task = None;
        self.live.clear(None);
        self.reveal_return = None;
        let (nodes, edges) = {
            let mut rt = self.runtime.borrow_mut();
            rt.reset_statuses_for(index);
            Self::build_graph(rt.active(), &rt)
        };
        self.core.state.update(cx, |state, cx| {
            state.push_undo();
            state.set_nodes(nodes);
            state.set_edges(edges);
            state.set_viewport(Viewport {
                x: 18.0,
                y: 112.0,
                zoom: 0.68,
            });
            cx.notify();
        });
        cx.notify();
    }

    fn apply_live_snapshot(&mut self, snap: LiveRunSnapshot, cx: &mut Context<Self>) {
        let banner = live_snapshot_banner(&snap);
        let (nodes, edges) = {
            let mut rt = self.runtime.borrow_mut();
            if !rt.apply_live_doc(&snap.repo, snap.doc, snap.statuses) {
                return;
            }
            Self::build_graph(rt.active(), &rt)
        };
        let same_run = self.live.run_id == Some(snap.run_id)
            && self.live.repo.as_deref() == Some(snap.repo.as_str());
        self.live.status = Some(banner);
        self.live.run_id = Some(snap.run_id);
        self.live.repo = Some(snap.repo.clone());
        self.live.run_ids = snap.run_ids;
        self.live.run_index = snap.run_index;
        self.live.total_runs = snap.total_runs;
        self.live.run_url = snap.html_url;
        if !same_run {
            self.reveal_return = None;
        }

        self.core.state.update(cx, |state, cx| {
            replace_live_graph(state, nodes, edges, same_run);
            cx.notify();
        });
        self.core.flow.update(cx, |_, cx| cx.notify());
        cx.notify();
    }

    fn requested_repo(&self, cx: &App) -> String {
        let repo = self.repo_input.read(cx).value().trim().to_string();
        if repo.is_empty() {
            DEFAULT_LIVE_REPO.to_string()
        } else {
            repo
        }
    }

    fn start_live_polling(&mut self, cx: &mut Context<Self>) {
        let repo = self.requested_repo(cx);
        let selection = match (self.live.repo.as_deref(), self.live.run_id) {
            (Some(previous), Some(id)) if previous == repo => RunSelection::Id(id),
            _ => RunSelection::Recent(0),
        };
        self.start_live_selection(selection, cx);
    }

    fn start_live_selection(&mut self, selection: RunSelection, cx: &mut Context<Self>) {
        self.simulating = false;
        self.sim_task = None;
        // A deliberate live action exits the simulation before accepting snapshots.
        if self.runtime.borrow().source() == WorkflowSource::Simulation {
            let index = self
                .runtime
                .borrow()
                .sources
                .iter()
                .position(|source| *source == WorkflowSource::Live);
            self.load_workflow(index.unwrap_or(0), cx);
        }
        self.live.polling = true;
        let repo = self.requested_repo(cx);
        self.live.status = Some(format!("Syncing live GitHub Actions run for {repo}…"));
        cx.notify();

        self.live.task = Some(cx.spawn(async move |weak, cx| {
            let mut selection = selection;
            loop {
                let repo_clone = repo.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move { fetch_live_workflow_run(&repo_clone, selection) })
                    .await;
                if let Ok(snapshot) = &result {
                    selection = RunSelection::Id(snapshot.run_id);
                }

                let keep_going = weak.update(cx, |this, cx| {
                    if !this.live.polling {
                        return false;
                    }
                    match result {
                        Ok(snap) => this.apply_live_snapshot(snap, cx),
                        Err(err) => {
                            this.live.status = Some(format!("Live sync error: {err}"));
                            cx.notify();
                        }
                    }
                    true
                });

                match keep_going {
                    Ok(true) => {}
                    Ok(false) | Err(_) => break,
                }

                cx.background_executor().timer(Duration::from_secs(5)).await;
            }
        }));
    }

    fn toggle_live_polling(&mut self, cx: &mut Context<Self>) {
        if self.live.polling {
            self.live.polling = false;
            self.live.task = None;
            self.live.status = Some("Live polling paused".to_string());
            cx.notify();
        } else {
            self.start_live_polling(cx);
        }
    }

    fn spawn_sim_loop(&mut self, cx: &mut Context<Self>) {
        self.sim_task = Some(cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(140))
                    .await;
                let keep_going = weak.update(cx, |this, cx| {
                    if !this.simulating {
                        return false;
                    }
                    let alive = this.step_simulation(cx);
                    if !alive {
                        this.simulating = false;
                    }
                    cx.notify();
                    alive
                });
                match keep_going {
                    Ok(true) => {}
                    Ok(false) | Err(_) => break,
                }
            }
        }));
    }

    fn start_simulation(&mut self, cx: &mut Context<Self>) {
        self.live.clear(Some(
            "SIMULATION · local copy; no changes are sent to GitHub".into(),
        ));
        self.reveal_return = None;
        self.simulating = true;
        {
            let mut rt = self.runtime.borrow_mut();
            rt.simulate_copy();
            let jobs = rt.active().jobs.clone();
            for job in &jobs {
                let initial = match job.kind {
                    NodeKind::Trigger => JobStatus::Passed,
                    NodeKind::Job => {
                        let only_trigger_dep = !job.needs.is_empty()
                            && job.needs.iter().all(|dep| {
                                jobs.iter()
                                    .any(|j| j.id == *dep && j.kind == NodeKind::Trigger)
                            });
                        if only_trigger_dep {
                            JobStatus::Running { progress: 18 }
                        } else {
                            JobStatus::Queued
                        }
                    }
                    NodeKind::ApprovalGate => JobStatus::Queued,
                };
                rt.statuses.insert(job.id.clone(), initial);
            }
        }
        self.sync_edges_from_runtime(cx);
        self.spawn_sim_loop(cx);
        cx.notify();
    }

    fn approve_waiting_gates(&mut self, cx: &mut Context<Self>) {
        let changed = self.runtime.borrow_mut().approve_simulated_gates();
        if changed {
            self.simulating = true;
            self.sync_edges_from_runtime(cx);
            self.spawn_sim_loop(cx);
            cx.notify();
        }
    }

    fn step_simulation(&mut self, cx: &mut Context<Self>) -> bool {
        if self.runtime.borrow().source() != WorkflowSource::Simulation {
            return false;
        }
        let mut any_active = false;
        let mut changed = false;

        {
            let mut rt = self.runtime.borrow_mut();
            let jobs = rt.active().jobs.clone();
            let snapshot = rt.statuses.clone();

            for job in &jobs {
                let current = snapshot.get(&job.id).copied().unwrap_or(JobStatus::Queued);
                match current {
                    JobStatus::Passed
                    | JobStatus::Failed
                    | JobStatus::Unknown
                    | JobStatus::Neutral
                    | JobStatus::Skipped => {}
                    JobStatus::Running { progress } => {
                        any_active = true;
                        let next_pct = progress.saturating_add(28);
                        if next_pct >= 100 {
                            rt.statuses.insert(job.id.clone(), JobStatus::Passed);
                        } else {
                            rt.statuses
                                .insert(job.id.clone(), JobStatus::Running { progress: next_pct });
                        }
                        changed = true;
                    }
                    JobStatus::WaitingApproval => {}
                    JobStatus::Queued => {
                        let deps_passed = job
                            .needs
                            .iter()
                            .all(|dep| snapshot.get(dep).copied() == Some(JobStatus::Passed));
                        if deps_passed {
                            let next_status = match job.kind {
                                NodeKind::Trigger => JobStatus::Passed,
                                NodeKind::Job => JobStatus::Running { progress: 22 },
                                NodeKind::ApprovalGate => JobStatus::WaitingApproval,
                            };
                            rt.statuses.insert(job.id.clone(), next_status);
                            changed = true;
                            any_active = true;
                        }
                    }
                }
            }
        }

        if changed {
            self.sync_edges_from_runtime(cx);
        }
        any_active
    }

    fn reveal_failed_job(&mut self, cx: &mut Context<Self>) {
        let id = {
            let rt = self.runtime.borrow();
            failed_job_to_reveal(&rt, self.core.state.read(cx))
        };
        let Some(id) = id else { return };
        self.core.state.update(cx, |state, cx| {
            if self.reveal_return.is_none() {
                self.reveal_return = Some(RevealReturn::capture(state));
            }
            reveal_job(state, &id);
            cx.notify();
        });
        self.core.flow.update(cx, |_, cx| cx.notify());
        cx.notify();
    }

    fn return_from_reveal(&mut self, cx: &mut Context<Self>) {
        let Some(location) = self.reveal_return.take() else {
            return;
        };
        self.core.state.update(cx, |state, cx| {
            location.restore(state);
            cx.notify();
        });
        self.core.flow.update(cx, |_, cx| cx.notify());
        cx.notify();
    }

    fn render_steps_inspector(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let selected_id = self
            .core
            .state
            .read(cx)
            .selected_node_id()
            .map(|id| id.to_string());
        let rt = self.runtime.borrow();
        let doc = rt.active();
        let job_id = selected_id.unwrap_or_else(|| doc.default_selected.clone());
        let Some(job) = rt.find_job(&job_id).or_else(|| doc.jobs.first()) else {
            return div().into_any_element();
        };
        let status = rt.status(&job.id);
        let accent = status.accent();
        let is_simulation = rt.source() == WorkflowSource::Simulation;
        let is_waiting = is_simulation
            && job.kind == NodeKind::ApprovalGate
            && status == JobStatus::WaitingApproval;

        let needs_text = if job.needs.is_empty() {
            "none declared / unavailable".to_string()
        } else {
            format!("[{}]", job.needs.join(", "))
        };

        let mut steps_col = v_flex().gap_1p5();
        let step_count = job.steps.len().max(1);
        for (idx, step) in job.steps.iter().enumerate() {
            let step_status = step.status.unwrap_or_else(|| match status {
                JobStatus::Passed => JobStatus::Passed,
                JobStatus::Queued => JobStatus::Queued,
                JobStatus::WaitingApproval => JobStatus::WaitingApproval,
                JobStatus::Failed => {
                    if idx + 1 == step_count {
                        JobStatus::Failed
                    } else {
                        JobStatus::Passed
                    }
                }
                JobStatus::Running { progress } => {
                    let completed_steps = ((progress as usize) * step_count) / 100;
                    if idx < completed_steps {
                        JobStatus::Passed
                    } else if idx == completed_steps {
                        JobStatus::Running { progress }
                    } else {
                        JobStatus::Queued
                    }
                }
                JobStatus::Unknown | JobStatus::Neutral | JobStatus::Skipped => status,
            });

            steps_col = steps_col.child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(tokens.bg)
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(step_status.accent()))
                                    .child(step_status.glyph()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(tokens.fg)
                                    .child(step.name.clone()),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(tokens.muted)
                            .child(step.duration.clone()),
                    ),
            );
        }

        let yaml_snippet = format!(
            "jobs:\n  {}:\n    runs-on: {}\n    needs: {}",
            job.id, job.runner, needs_text
        );
        let source_tag = if doc.from_disk {
            "PARSED FROM DISK YAML"
        } else {
            "JOB INSPECTOR"
        };

        let mut summary_row = v_flex().gap_1();
        for (label, count) in status_summary(&rt, self.show_empty_statuses) {
            summary_row = summary_row.child(
                h_flex()
                    .justify_between()
                    .text_xs()
                    .text_color(tokens.fg)
                    .child(label)
                    .child(
                        div()
                            .w(px(32.0))
                            .text_right()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(count.to_string()),
                    ),
            );
        }
        summary_row = summary_row.child(
            action::toolbar_button(
                "wf-empty-statuses",
                IconName::List,
                if self.show_empty_statuses {
                    "Hide empty statuses"
                } else {
                    "Show all statuses"
                },
                (Intent::Neutral, true),
                cx,
            )
            .latched(self.show_empty_statuses)
            .on_click(cx.listener(|this, _, _, cx| {
                this.show_empty_statuses = !this.show_empty_statuses;
                cx.notify();
            })),
        );

        let mut panel = v_flex()
            .id("wf-steps-inspector")
            .w(px(296.0))
            .h_full()
            .overflow_y_scroll()
            .p_3()
            .gap_3()
            .bg(tokens.pane)
            .border_l_1()
            .border_color(tokens.line)
            .child(summary_row)
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(tokens.muted)
                                    .child(source_tag),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_full()
                                    .bg(rgb(accent))
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(0xffffff))
                                    .child(status.label()),
                            ),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(tokens.fg_strong)
                            .child(job.title.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(tokens.muted)
                            .child(format!("{} · {}", doc.file, job.runner)),
                    ),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tokens.muted)
                            .child(format!("STEPS ({})", job.steps.len())),
                    )
                    .child(steps_col),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tokens.muted)
                            .child("WORKFLOW YAML"),
                    )
                    .child(
                        div()
                            .p_2()
                            .rounded_md()
                            .bg(tokens.bg)
                            .border_1()
                            .border_color(tokens.line)
                            .text_xs()
                            .text_color(tokens.muted)
                            .child(yaml_snippet),
                    ),
            );

        if is_waiting {
            panel = panel.child(
                inspector_pill(
                    "wf-approve-gate-btn",
                    rgb(ACCENT_EMERALD).into(),
                    rgb(0xffffff).into(),
                    "Approve simulated gate",
                )
                .on_click(cx.listener(|this, _, _, cx| this.approve_waiting_gates(cx))),
            );
        } else if is_simulation && job.kind == NodeKind::Job {
            let selected_job_id = job.id.clone();
            let (btn_label, btn_color, next_status) = match status {
                JobStatus::Failed => (
                    "Re-run simulated job",
                    ACCENT_BLUE,
                    JobStatus::Running { progress: 15 },
                ),
                JobStatus::Queued
                | JobStatus::Running { .. }
                | JobStatus::WaitingApproval
                | JobStatus::Passed
                | JobStatus::Unknown
                | JobStatus::Neutral
                | JobStatus::Skipped => ("Simulate Job Failure", ACCENT_ROSE, JobStatus::Failed),
            };
            panel = panel.child(
                inspector_pill(
                    "wf-job-action-btn",
                    rgb(btn_color).into(),
                    rgb(0xffffff).into(),
                    btn_label,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this
                        .runtime
                        .borrow_mut()
                        .set_simulated_job_status(&selected_job_id, next_status)
                    {
                        return;
                    }
                    if let JobStatus::Running { .. } = next_status {
                        this.simulating = true;
                        this.spawn_sim_loop(cx);
                    }
                    this.sync_edges_from_runtime(cx);
                    cx.notify();
                })),
            );
        }

        if let Some(ref run_url) = self.live.run_url {
            let url_to_open = run_url.clone();
            panel = panel.child(
                inspector_pill(
                    "wf-open-github-btn",
                    tokens.bg,
                    tokens.fg_strong,
                    "Open Run on GitHub ↗",
                )
                .border_1()
                .border_color(tokens.line)
                .on_click(move |_, _, _| {
                    let _ = std::process::Command::new("/usr/bin/open")
                        .arg(&url_to_open)
                        .spawn();
                }),
            );
        }

        panel.into_any_element()
    }
}

fn inspector_pill(
    id: &'static str,
    bg: Hsla,
    fg: Hsla,
    label: &'static str,
) -> Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .px_3()
        .py_1p5()
        .rounded_md()
        .bg(bg)
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg)
        .cursor_pointer()
        .child(label)
}

fn live_snapshot_banner(snap: &LiveRunSnapshot) -> String {
    let conclusion = snap
        .conclusion
        .as_deref()
        .map(|c| format!(" · {c}"))
        .unwrap_or_default();
    format!(
        "LIVE {} · {} ({}{conclusion}) · run {}/{} · polling 5s · {}",
        snap.repo,
        snap.workflow_name,
        snap.run_status,
        snap.run_index + 1,
        snap.total_runs,
        snap.doc.trigger_summary
    )
}

fn status_summary(rt: &SharedWorkflowRuntime, include_empty: bool) -> Vec<(&'static str, usize)> {
    [
        ("Failed", JobStatus::Failed),
        ("Running", JobStatus::Running { progress: 0 }),
        ("Waiting for approval", JobStatus::WaitingApproval),
        ("Queued", JobStatus::Queued),
        ("Passed", JobStatus::Passed),
        ("Skipped", JobStatus::Skipped),
        ("Neutral", JobStatus::Neutral),
        ("Unknown", JobStatus::Unknown),
    ]
    .into_iter()
    .filter_map(|(label, status)| {
        let count = rt
            .active()
            .jobs
            .iter()
            .filter(|job| {
                job.kind != NodeKind::Trigger
                    && std::mem::discriminant(&rt.status(&job.id))
                        == std::mem::discriminant(&status)
            })
            .count();
        (include_empty || count > 0).then_some((label, count))
    })
    .collect()
}

fn job_is_visible(state: &FlowState, node: &FlowNode) -> bool {
    let (width, height) = state
        .canvas_size()
        .unwrap_or((DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT));
    let (node_width, node_height) = node.dimensions();
    let x = state.viewport.x + node.position.x * state.viewport.zoom;
    let y = state.viewport.y + node.position.y * state.viewport.zoom;
    x >= 16.0
        && y >= 16.0
        && x + node_width * state.viewport.zoom <= width - 16.0
        && y + node_height * state.viewport.zoom <= height - 16.0
}

fn failed_job_to_reveal(
    rt: &SharedWorkflowRuntime,
    state: &FlowState,
) -> Option<gpui_flow::NodeId> {
    rt.active()
        .jobs
        .iter()
        .filter(|job| job.kind != NodeKind::Trigger && rt.status(&job.id) == JobStatus::Failed)
        .filter_map(|job| state.get_node(&job.id.clone().into()))
        .find(|node| !node.hidden && !job_is_visible(state, node))
        .map(|node| node.id.clone())
}

fn reveal_job(state: &mut FlowState, id: &gpui_flow::NodeId) {
    let Some(node) = state.get_node(id) else {
        return;
    };
    let (width, height) = state
        .canvas_size()
        .unwrap_or((DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT));
    let (node_width, node_height) = node.dimensions();
    let zoom = state
        .viewport
        .zoom
        .min((width - 32.0).max(1.0) / node_width)
        .min((height - 32.0).max(1.0) / node_height)
        .clamp(state.min_zoom, state.max_zoom);
    let target = Viewport {
        x: width / 2.0 - (node.position.x + node_width / 2.0) * zoom,
        y: height / 2.0 - (node.position.y + node_height / 2.0) * zoom,
        zoom,
    };
    for node in &mut state.nodes {
        node.selected = &node.id == id;
    }
    for edge in &mut state.edges {
        edge.selected = false;
    }
    state.focused_element = Some(gpui_flow::FocusedElement::Node(id.clone()));
    state.animate_viewport_to(target, 180);
}

fn replace_live_graph(
    state: &mut FlowState,
    mut nodes: Vec<FlowNode>,
    mut edges: Vec<FlowEdge>,
    same_run: bool,
) {
    if same_run
        && nodes.len() == state.nodes.len()
        && edges.len() == state.edges.len()
        && nodes
            .iter()
            .zip(&state.nodes)
            .all(|(next, previous)| next.id == previous.id)
        && edges.iter().zip(&state.edges).all(|(next, previous)| {
            next.id == previous.id
                && next.source == previous.source
                && next.target == previous.target
                && next.source_handle == previous.source_handle
                && next.target_handle == previous.target_handle
        })
    {
        for (previous, next) in state.nodes.iter_mut().zip(nodes) {
            previous.label = next.label;
        }
        for (previous, next) in state.edges.iter_mut().zip(edges) {
            previous.color = next.color;
            previous.animated = next.animated;
            previous.particle = next.particle;
        }
        return;
    }
    if same_run {
        for node in &mut nodes {
            match state.get_node(&node.id) {
                Some(previous) => {
                    node.selected = previous.selected;
                    node.position = previous.position;
                }
                None => node.selected = false,
            }
        }
        for edge in &mut edges {
            if let Some(previous) = state.edges.iter().find(|previous| previous.id == edge.id) {
                edge.selected = previous.selected;
                edge.waypoints = previous.waypoints.clone();
            }
        }
    }
    let pan = state.pan_drag;
    let transition = state.viewport_transition;
    let focus = state.focused_element.clone();
    state.set_nodes(nodes);
    state.set_edges(edges);
    if same_run {
        state.pan_drag = pan;
        state.viewport_transition = transition;
        state.focused_element = focus.filter(|focus| match focus {
            gpui_flow::FocusedElement::Node(id) => state.get_node(id).is_some(),
            gpui_flow::FocusedElement::Edge(id) => state.edges.iter().any(|edge| &edge.id == id),
        });
    }
}

fn edge_visual_for_statuses(src: JobStatus, dst: JobStatus) -> (u32, bool) {
    match dst {
        JobStatus::Running { .. } => (ACCENT_BLUE, true),
        JobStatus::WaitingApproval => (ACCENT_AMBER, true),
        JobStatus::Failed => (ACCENT_ROSE, false),
        JobStatus::Passed => (ACCENT_EMERALD, false),
        JobStatus::Unknown | JobStatus::Neutral | JobStatus::Skipped => (dst.accent(), false),
        JobStatus::Queued => match src {
            JobStatus::Passed => (ACCENT_BLUE, false),
            JobStatus::Running { .. } => (ACCENT_BLUE, true),
            JobStatus::Failed => (ACCENT_ROSE, false),
            JobStatus::Queued
            | JobStatus::WaitingApproval
            | JobStatus::Unknown
            | JobStatus::Neutral
            | JobStatus::Skipped => (0x64748b, false),
        },
    }
}

fn render_workflow_node(
    node: &FlowNode,
    runtime: &SharedWorkflowRuntime,
    zoom: f32,
    cx: &App,
) -> AnyElement {
    let tokens = Tokens::current(cx);
    let status = runtime.status(node.id.as_ref());
    let job = runtime.find_job(node.id.as_ref());
    let accent = status.accent();
    let kind = job.map(|j| j.kind).unwrap_or(NodeKind::Job);
    let runner = job
        .map(|j| j.runner.clone())
        .unwrap_or_else(|| "ubuntu-latest".to_string());
    let duration = job
        .map(|j| j.duration.clone())
        .unwrap_or_else(|| "—".to_string());
    let step_count = job.map(|j| j.steps.len()).unwrap_or(0);

    let accent_hsla: gpui_kit::Hsla = rgb(accent).into();
    let border_color = if node.selected {
        rgb(ACCENT_BLUE).into()
    } else if kind == NodeKind::ApprovalGate {
        accent_hsla
    } else {
        tokens.line
    };

    let header_tag = match kind {
        NodeKind::Trigger => "TRIGGER",
        NodeKind::Job => status.label(),
        NodeKind::ApprovalGate => "APPROVAL GATE",
    };
    let text_size = px((12.0 * zoom).max(8.0));
    let padding = px((8.0 * zoom).max(3.0));

    let mut card = v_flex()
        .size_full()
        .overflow_hidden()
        .line_height(px((15.0 * zoom).max(10.0)))
        .px(padding)
        .py(px(4.0 * zoom))
        .gap(px(2.0 * zoom))
        .rounded_lg()
        .bg(tokens.pane)
        .border_1()
        .border_l_4()
        .border_color(border_color)
        .shadow_sm();
    if zoom < 0.5 {
        return card
            .justify_center()
            .child(
                div()
                    .truncate()
                    .text_size(text_size)
                    .text_color(rgb(accent))
                    .child(node_display_label(node)),
            )
            .into_any_element();
    }
    card = card
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .text_size(text_size)
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(accent))
                                .child(status.glyph()),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(text_size)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(accent))
                                .child(header_tag),
                        ),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(text_size)
                        .text_color(tokens.muted)
                        .child(duration),
                ),
        )
        .child(
            div()
                .truncate()
                .text_size(text_size)
                .font_weight(FontWeight::BOLD)
                .text_color(tokens.fg_strong)
                .child(node_display_label(node)),
        )
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .truncate()
                        .px(px(3.0 * zoom))
                        .rounded_sm()
                        .bg(tokens.bg)
                        .text_size(text_size)
                        .text_color(tokens.muted)
                        .child(runner),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(text_size)
                        .text_color(tokens.muted)
                        .child(format!("{step_count} steps")),
                ),
        );

    if let JobStatus::Running { progress } = status {
        let pct = (progress as f32).clamp(6.0, 100.0);
        card = card.child(
            div()
                .w_full()
                .h(px(4.0))
                .rounded_full()
                .bg(tokens.bg)
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(px((node.dimensions().0 * zoom - 2.0 * padding.as_f32())
                            .max(0.0)
                            * pct
                            / 100.0))
                        .rounded_full()
                        .bg(rgb(ACCENT_BLUE)),
                ),
        );
    }

    card.into_any_element()
}

impl EventEmitter<DashboardEvent> for WorkflowsSpace {}

impl Focusable for WorkflowsSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.core.focus.clone()
    }
}

impl Render for WorkflowsSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = self.core.sync_theme(cx);
        let (title, subtitle) = {
            let rt = self.runtime.borrow();
            let doc = rt.active();
            let sub = self
                .live
                .status
                .clone()
                .unwrap_or_else(|| match rt.source() {
                    WorkflowSource::Simulation => {
                        "SIMULATION · local copy; no changes are sent to GitHub".into()
                    }
                    WorkflowSource::Live => {
                        format!("READ-ONLY · {} · polling paused", doc.trigger_summary)
                    }
                    WorkflowSource::Local => format!(
                        "{} · Inspect a job, simulate a copy, or poll a GitHub run.",
                        doc.trigger_summary
                    ),
                });
            (format!("GitHub Actions · {}", doc.title), sub)
        };
        let mut banner = h_flex().items_center().flex_wrap().gap_2().child(
            div()
                .flex_1()
                .min_w_0()
                .child(info_banner(&title, &subtitle, &tokens)),
        );
        if failed_job_to_reveal(&self.runtime.borrow(), self.core.state.read(cx)).is_some() {
            banner = banner.child(tb(
                "wf-reveal-failed",
                IconName::Search,
                "Reveal failed job",
                "Reveal failed job and keep a return location",
                false,
                |this: &mut Self, cx| this.reveal_failed_job(cx),
                cx,
            ));
        }
        if self.reveal_return.is_some() {
            banner = banner.child(tb(
                "wf-return",
                IconName::ArrowLeft,
                "Return",
                "Return to the view and selection from before revealing the failure",
                false,
                |this: &mut Self, cx| this.return_from_reveal(cx),
                cx,
            ));
        }

        let canvas = canvas_shell(
            self.core.flow.clone(),
            self.core.controls.clone(),
            self.core.minimap.clone(),
            Some(banner.into_any_element()),
            &tokens,
        );

        let mut root = h_flex()
            .size_full()
            .child(div().flex_1().h_full().child(canvas));
        if self.show_inspector {
            root = root.child(self.render_steps_inspector(&tokens, cx));
        }

        root.key_context(dashboard_key_context(cx.platform_info().os, Self::ID))
            .track_focus(&self.core.focus)
    }
}

impl Dashboard for WorkflowsSpace {
    const ID: &'static str = ID;
    const TITLE: &'static str = "GitHub Workflows";
    const DESCRIPTION: &'static str = "Visualize GitHub Actions .github/workflows/*.yml DAGs (presets & real disk YAML) with live simulation";

    fn settings() -> BoardSettings {
        BoardSettings {
            description: "Visualizes GitHub Actions workflows as interactive DAGs, including real .github/workflows/*.yml files parsed directly from disk with topological auto-layout.",
            ..Default::default()
        }
    }

    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut workflows = builtin_workflows();
        workflows.extend(discover_local_workflows());
        let initial_rt = SharedWorkflowRuntime::new(workflows, 0);
        let (nodes, edges) = Self::build_graph(initial_rt.active(), &initial_rt);
        let runtime = Rc::new(RefCell::new(initial_rt));

        let repo_input = cx.new(|cx| {
            let mut input = InputState::new(window, cx).placeholder("owner/repo");
            input.set_value(DEFAULT_LIVE_REPO, window, cx);
            input
        });
        let repo_sub = cx.subscribe(
            &repo_input,
            |this, _input, event: &InputEvent, cx| match event {
                InputEvent::PressEnter { .. } => this.start_live_polling(cx),
                InputEvent::Change | InputEvent::Focus | InputEvent::Blur => {}
            },
        );

        let render_runtime = runtime.clone();
        let core = FlowSpaceCore::new(
            nodes,
            edges,
            |s| {
                s.set_viewport(Viewport {
                    x: 18.0,
                    y: 112.0,
                    zoom: 0.68,
                });
            },
            move |graph, state| {
                let render_state = state.clone();
                graph
                    .no_node_chrome()
                    .bg_pattern(BackgroundPattern::Dots)
                    .default_renderer(move |node, _w, cx| {
                        render_workflow_node(
                            node,
                            &render_runtime.borrow(),
                            render_state.read(cx).viewport.zoom,
                            cx,
                        )
                    })
            },
            cx,
        );

        Self {
            core,
            runtime,
            simulating: false,
            sim_task: None,
            live: LiveState::default(),
            repo_input,
            _repo_sub: repo_sub,
            show_inspector: true,
            show_empty_statuses: false,
            reveal_return: None,
        }
    }

    fn render_toolbar(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (next_idx, next_title, next_disk_idx, disk_count, is_disk) = {
            let rt = self.runtime.borrow();
            let next_idx = (rt.active_index + 1) % rt.workflows.len();
            let disk_indices: Vec<usize> = rt
                .workflows
                .iter()
                .enumerate()
                .filter_map(|(i, w)| w.from_disk.then_some(i))
                .collect();
            let next_disk = disk_indices
                .iter()
                .copied()
                .find(|&i| i > rt.active_index)
                .or_else(|| disk_indices.first().copied());
            (
                next_idx,
                rt.workflows[next_idx].title.clone(),
                next_disk,
                disk_indices.len(),
                rt.active().from_disk,
            )
        };

        let mut row = h_flex()
            .items_center()
            .gap_1()
            .child(
                div()
                    .w(px(160.0))
                    .child(Input::new(&self.repo_input).small()),
            )
            .child(tb(
                "wf-live-poll",
                IconName::RefreshCw,
                if self.live.polling {
                    "Live: 5s"
                } else {
                    "Live Poll"
                },
                "Poll live GitHub Actions run status every 5s via gh CLI",
                self.live.polling,
                |this: &mut Self, cx| this.toggle_live_polling(cx),
                cx,
            ));

        if self.live.polling && self.live.total_runs > 1 {
            row = row.child(tb(
                "wf-next-run",
                IconName::ChevronRight,
                format!("Run {}/{}", self.live.run_index + 1, self.live.total_runs),
                "Switch to the next recent GitHub Actions run",
                false,
                |this: &mut Self, cx| {
                    if this.live.repo.as_deref() != Some(this.requested_repo(cx).as_str()) {
                        this.start_live_polling(cx);
                        return;
                    }
                    let next = (this.live.run_index + 1) % this.live.run_ids.len().max(1);
                    if let Some(id) = this.live.run_ids.get(next).copied() {
                        this.start_live_selection(RunSelection::Id(id), cx);
                    }
                },
                cx,
            ));
        }

        row = row.child(tb(
            "wf-simulate",
            IconName::Play,
            if self.simulating {
                "Running…"
            } else {
                "Simulate copy"
            },
            "Simulate a local copy. Live runs are read-only; polling stops for the copy.",
            self.simulating,
            |this: &mut Self, cx| this.start_simulation(cx),
            cx,
        ));
        if self.runtime.borrow().has_waiting_simulated_gate() {
            row = row.child(tb(
                "wf-approve",
                IconName::Check,
                "",
                "Approve a waiting simulated gate. This does not approve anything on GitHub.",
                false,
                |this: &mut Self, cx| this.approve_waiting_gates(cx),
                cx,
            ));
        }
        if let Some(disk_idx) = next_disk_idx {
            row = row.child(tb(
                "wf-disk-yaml",
                IconName::FileText,
                format!("YAML ({disk_count})"),
                "Load real .github/workflows/*.yml parsed from local workspace",
                is_disk,
                move |this: &mut Self, cx| this.load_workflow(disk_idx, cx),
                cx,
            ));
        }

        Some(
            row.child(tb(
                "wf-switch",
                IconName::GitBranch,
                "Workflow",
                format!("Next workflow: {next_title}"),
                false,
                move |this: &mut Self, cx| this.load_workflow(next_idx, cx),
                cx,
            ))
            .child(tb(
                "wf-inspector",
                IconName::PanelRight,
                "",
                if self.show_inspector {
                    "Hide Steps"
                } else {
                    "Show Steps"
                },
                self.show_inspector,
                |this: &mut Self, cx| {
                    this.show_inspector = !this.show_inspector;
                    cx.notify();
                },
                cx,
            ))
            .child(tb(
                "wf-fit",
                IconName::Maximize2,
                "",
                "Fit workflow DAG in view",
                false,
                |this: &mut Self, cx| {
                    this.core.state.update(cx, |s, cx| {
                        s.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT);
                        cx.notify();
                    });
                    cx.notify();
                },
                cx,
            ))
            .into_any_element(),
        )
    }

    fn status(&self, cx: &App) -> Option<SharedString> {
        let rt = self.runtime.borrow();
        let (passed, total) = rt
            .active()
            .jobs
            .iter()
            .filter(|job| job.kind != NodeKind::Trigger)
            .fold((0, 0), |(passed, total), job| {
                (
                    passed + usize::from(rt.status(&job.id) == JobStatus::Passed),
                    total + 1,
                )
            });
        let base = flow_status(&self.core.state, cx);
        let live_tag = if self.live.polling { " · LIVE 5s" } else { "" };
        Some(format!("{base} · {passed}/{total} jobs passed{live_tag}").into())
    }

    fn keys(&self) -> &'static [KeyHelp] {
        STANDARD_KEYS
    }

    fn reload(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let idx = self.runtime.borrow().active_index;
        self.load_workflow(idx, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulation_is_a_separate_copy_without_live_step_results() {
        let mut rt = SharedWorkflowRuntime::new(builtin_workflows(), 0);
        rt.sources[0] = WorkflowSource::Live;
        rt.workflows[0].jobs[1].steps[0].status = Some(JobStatus::Failed);
        rt.simulate_copy();
        assert_eq!(rt.source(), WorkflowSource::Simulation);
        assert!(rt.active().title.starts_with("Simulation · "));
        assert!(
            rt.active()
                .jobs
                .iter()
                .flat_map(|job| &job.steps)
                .all(|step| step.status.is_none())
        );
        assert_eq!(
            rt.workflows[0].jobs[1].steps[0].status,
            Some(JobStatus::Failed)
        );
        assert_eq!(rt.sources[0], WorkflowSource::Live);
        assert!(rt.has_waiting_simulated_gate());
        rt.reset_statuses_for(0);
        assert!(!rt.has_waiting_simulated_gate());
        assert_eq!(rt.source(), WorkflowSource::Live);
    }

    #[test]
    fn live_runs_reject_local_actions_and_polls_cannot_overwrite_a_simulation() {
        let mut rt = SharedWorkflowRuntime::new(builtin_workflows(), 0);
        let mut doc = rt.active().clone();
        doc.title = "owner/repo · CI".into();
        let statuses = rt.statuses.clone();
        assert!(rt.apply_live_doc("owner/repo", doc.clone(), statuses.clone()));
        assert!(!rt.approve_simulated_gates());
        assert!(!rt.set_simulated_job_status("lint", JobStatus::Failed));
        assert_eq!(rt.status("approval-gate"), JobStatus::WaitingApproval);
        assert_eq!(rt.status("lint"), JobStatus::Passed);
        rt.simulate_copy();
        assert!(rt.set_simulated_job_status("lint", JobStatus::Failed));
        assert!(rt.approve_simulated_gates());
        assert!(!rt.apply_live_doc("owner/repo", doc, statuses));
        assert_eq!(rt.source(), WorkflowSource::Simulation);
        assert_eq!(rt.status("lint"), JobStatus::Failed);
        assert_eq!(rt.status("approval-gate"), JobStatus::Passed);
    }

    #[test]
    fn status_counts_name_active_categories_and_reveal_empty_categories_on_demand() {
        let mut rt = SharedWorkflowRuntime::new(builtin_workflows(), 0);
        rt.statuses.insert("lint".into(), JobStatus::Skipped);
        assert_eq!(
            status_summary(&rt, false),
            vec![
                ("Running", 1),
                ("Waiting for approval", 1),
                ("Queued", 1),
                ("Passed", 3),
                ("Skipped", 1),
            ]
        );
        let all = status_summary(&rt, true);
        assert_eq!(all.len(), 8);
        assert!(all.contains(&("Failed", 0)));
        assert_eq!(all.iter().map(|(_, count)| count).sum::<usize>(), 7);
    }

    #[test]
    fn reveal_targets_only_offscreen_failures_and_return_restores_view_and_selection() {
        let mut rt = SharedWorkflowRuntime::new(builtin_workflows(), 0);
        rt.statuses.insert("lint".into(), JobStatus::Failed);
        let (nodes, edges) = WorkflowsSpace::build_graph(rt.active(), &rt);
        let mut state = FlowState::new(nodes, edges);
        state.set_viewport(Viewport {
            x: 0.0,
            y: 120.0,
            zoom: 1.0,
        });
        assert!(failed_job_to_reveal(&rt, &state).is_none());
        rt.statuses
            .insert("deploy-release".into(), JobStatus::Failed);
        state.edges[0].selected = true;
        state.focused_element = Some(gpui_flow::FocusedElement::Node("build-linux".into()));
        let bookmark = RevealReturn::capture(&state);
        let id = failed_job_to_reveal(&rt, &state).unwrap();
        assert_eq!(id.as_ref(), "deploy-release");
        reveal_job(&mut state, &id);
        assert_eq!(state.selected_node_id(), Some(id.clone()));
        assert!(state.edges.iter().all(|edge| !edge.selected));
        assert_eq!(
            state.focused_element,
            Some(gpui_flow::FocusedElement::Node(id))
        );
        let transition = state.viewport_transition.unwrap();
        assert_eq!(transition.duration_ms, 180);
        state.step_viewport_transition(transition.started_at + Duration::from_millis(180));
        let node = state.get_node(&"deploy-release".into()).unwrap();
        assert!(job_is_visible(&state, node));
        bookmark.restore(&mut state);
        let transition = state.viewport_transition.unwrap();
        state.step_viewport_transition(transition.started_at + Duration::from_millis(180));
        assert_eq!(state.viewport.x, 0.0);
        assert_eq!(state.viewport.y, 120.0);
        assert_eq!(state.viewport.zoom, 1.0);
        assert_eq!(state.selected_node_id(), Some("build-linux".into()));
        assert!(state.edges[0].selected);
        assert_eq!(
            state.focused_element,
            Some(gpui_flow::FocusedElement::Node("build-linux".into()))
        );
        assert_eq!(state.undo_depth(), 0);
    }

    #[test]
    fn live_banner_exposes_unavailable_dependencies() {
        let mut doc = builtin_workflows().remove(0);
        doc.trigger_summary = "LIVE push on main · dependencies unavailable".into();
        let snapshot = LiveRunSnapshot {
            run_id: 42,
            run_ids: vec![42],
            repo: "owner/repo".into(),
            workflow_name: "CI #42".into(),
            run_status: "completed".into(),
            conclusion: Some("success".into()),
            html_url: None,
            run_index: 0,
            total_runs: 1,
            doc,
            statuses: HashMap::new(),
        };
        let banner = live_snapshot_banner(&snapshot);
        assert!(banner.contains("dependencies unavailable"));
        assert!(banner.contains("owner/repo"));
        assert!(banner.contains("CI #42"));
        assert!(banner.contains("completed · success"));
    }

    #[test]
    fn status_only_poll_keeps_an_in_progress_pan_and_refreshes_edge_style() {
        let nodes = vec![
            FlowNode::new("build", 0.0, 0.0),
            FlowNode::new("test", 200.0, 0.0),
        ];
        let edge = FlowEdge::new("dependency", "build", "test").color(ACCENT_BLUE);
        let mut state = FlowState::new(nodes.clone(), vec![edge.clone()]);
        state.pan_drag = Some(gpui_flow::PanDragState {
            start_mouse: (100.0, 80.0),
            start_viewport: (25.0, 15.0),
        });
        state.edges[0].selected = true;
        replace_live_graph(&mut state, nodes, vec![edge.color(ACCENT_EMERALD)], true);
        assert_eq!(state.pan_drag.unwrap().start_mouse, (100.0, 80.0));
        assert!(state.edges[0].selected);
        assert_eq!(state.edges[0].color, Some(ACCENT_EMERALD));
    }

    #[test]
    fn polling_same_run_retains_viewport_selection_and_positions() {
        let mut node = FlowNode::new("build", 400.0, 300.0);
        node.selected = true;
        let mut state = FlowState::new(vec![node], vec![]);
        state.min_zoom = 0.25;
        state.set_viewport(Viewport {
            x: -83.0,
            y: 142.0,
            zoom: 1.37,
        });
        state.pan_drag = Some(gpui_flow::PanDragState {
            start_mouse: (100.0, 80.0),
            start_viewport: (-83.0, 142.0),
        });
        state.focused_element = Some(gpui_flow::FocusedElement::Node("build".into()));
        state.animate_viewport_to(
            Viewport {
                x: -150.0,
                y: 100.0,
                zoom: 1.37,
            },
            180,
        );
        replace_live_graph(
            &mut state,
            vec![
                FlowNode::new("build", 20.0, 30.0),
                FlowNode::new("test", 90.0, 30.0),
            ],
            vec![],
            true,
        );
        assert_eq!(state.viewport.x, -83.0);
        assert_eq!(state.viewport.y, 142.0);
        assert_eq!(state.viewport.zoom, 1.37);
        assert_eq!(state.pan_drag.unwrap().start_mouse, (100.0, 80.0));
        assert!(state.viewport_transition.is_some());
        assert_eq!(
            state.focused_element,
            Some(gpui_flow::FocusedElement::Node("build".into()))
        );
        let node = state.get_node(&"build".into()).unwrap();
        assert!(node.selected);
        assert_eq!(node.position.x, 400.0);
        assert_eq!(node.position.y, 300.0);
        assert!(!state.get_node(&"test".into()).unwrap().selected);

        replace_live_graph(
            &mut state,
            vec![FlowNode::new("build", 20.0, 30.0)],
            vec![],
            false,
        );
        assert_eq!(state.viewport.x, -83.0);
        assert_eq!(state.viewport.y, 142.0);
        assert_eq!(state.viewport.zoom, 1.37);
        assert!(!state.nodes[0].selected);
        assert_eq!(state.nodes[0].position.x, 20.0);

        state.min_zoom = 1.0;
        state.translate_extent = Some(((-10.0, -20.0), (10.0, 20.0)));
        replace_live_graph(
            &mut state,
            vec![FlowNode::new("build", 20.0, 30.0)],
            vec![],
            false,
        );
        assert_eq!(state.viewport.x, -83.0);
        assert_eq!(state.viewport.y, 142.0);
        assert_eq!(state.viewport.zoom, 1.37);
    }
}
