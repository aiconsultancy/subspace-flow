//! GitHub Workflows Visualizer Space: renders `.github/workflows/*.yml` CI/CD
//! pipelines as interactive DAGs with live wave-by-wave execution, animated
//! dependency edges, approval gates, and a per-job Steps Inspector.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui_flow::{
    BackgroundPattern, Controls, EdgeType, FlowEdge, FlowGraph, FlowNode, FlowState, HandleDef,
    HandlePosition, MarkerType, Minimap, Viewport,
};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, rgb,
};
use subspace_framework::dashboard::action::{self, Intent};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp, Tokens};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    ACCENT_AMBER, ACCENT_BLUE, ACCENT_EMERALD, ACCENT_ROSE, DEFAULT_FIT_HEIGHT,
    DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, STANDARD_KEYS, canvas_shell, dashboard_key_context,
    flow_status, info_banner, node_display_label, sync_flow_theme,
};

pub const ID: &str = "workflows";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JobStatus {
    Queued,
    Running { progress: u8 },
    WaitingApproval,
    Passed,
    Failed,
}

impl JobStatus {
    fn label(self) -> &'static str {
        match self {
            JobStatus::Queued => "QUEUED",
            JobStatus::Running { .. } => "RUNNING",
            JobStatus::WaitingApproval => "APPROVAL",
            JobStatus::Passed => "PASSED",
            JobStatus::Failed => "FAILED",
        }
    }

    fn accent(self) -> u32 {
        match self {
            JobStatus::Queued => 0x64748b,
            JobStatus::Running { .. } => ACCENT_BLUE,
            JobStatus::WaitingApproval => ACCENT_AMBER,
            JobStatus::Passed => ACCENT_EMERALD,
            JobStatus::Failed => ACCENT_ROSE,
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            JobStatus::Queued => "○",
            JobStatus::Running { .. } => "●",
            JobStatus::WaitingApproval => "⏸",
            JobStatus::Passed => "✓",
            JobStatus::Failed => "✗",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NodeKind {
    Trigger,
    Job,
    ApprovalGate,
}

#[derive(Clone, Debug)]
struct StepSpec {
    name: &'static str,
    duration: &'static str,
}

#[derive(Clone, Debug)]
struct JobSpec {
    id: &'static str,
    title: &'static str,
    runner: &'static str,
    duration: &'static str,
    kind: NodeKind,
    x: f32,
    y: f32,
    needs: &'static [&'static str],
    steps: &'static [StepSpec],
    initial_status: JobStatus,
}

struct WorkflowPreset {
    file: &'static str,
    title: &'static str,
    trigger_summary: &'static str,
    default_selected: &'static str,
    jobs: &'static [JobSpec],
}

const PRESETS: &[WorkflowPreset] = &[
    WorkflowPreset {
        file: ".github/workflows/ci-release.yml",
        title: "CI & Release Pipeline",
        trigger_summary: "on: push (main) · pull_request",
        default_selected: "build-linux",
        jobs: &[
            JobSpec {
                id: "trigger",
                title: "push · main",
                runner: "event: push",
                duration: "0s",
                kind: NodeKind::Trigger,
                x: 20.0,
                y: 175.0,
                needs: &[],
                steps: &[StepSpec {
                    name: "Commit 81e185f pushed to main",
                    duration: "0s",
                }],
                initial_status: JobStatus::Passed,
            },
            JobSpec {
                id: "lint",
                title: "Lint & Format",
                runner: "ubuntu-latest",
                duration: "34s",
                kind: NodeKind::Job,
                x: 240.0,
                y: 35.0,
                needs: &["trigger"],
                steps: &[
                    StepSpec { name: "Checkout repository", duration: "3s" },
                    StepSpec { name: "Setup Rust 1.100", duration: "8s" },
                    StepSpec { name: "cargo fmt --check", duration: "5s" },
                    StepSpec { name: "cargo clippy -- -D warnings", duration: "18s" },
                ],
                initial_status: JobStatus::Passed,
            },
            JobSpec {
                id: "unit-tests",
                title: "Unit & Integration Tests",
                runner: "ubuntu-latest",
                duration: "1m 12s",
                kind: NodeKind::Job,
                x: 240.0,
                y: 175.0,
                needs: &["trigger"],
                steps: &[
                    StepSpec { name: "Checkout repository", duration: "3s" },
                    StepSpec { name: "Restore cargo cache", duration: "9s" },
                    StepSpec { name: "cargo nextest run --workspace", duration: "51s" },
                    StepSpec { name: "Upload coverage report", duration: "9s" },
                ],
                initial_status: JobStatus::Passed,
            },
            JobSpec {
                id: "security-audit",
                title: "Security & SBOM Scan",
                runner: "ubuntu-latest",
                duration: "29s",
                kind: NodeKind::Job,
                x: 240.0,
                y: 315.0,
                needs: &["trigger"],
                steps: &[
                    StepSpec { name: "Checkout repository", duration: "3s" },
                    StepSpec { name: "cargo audit --deny warnings", duration: "14s" },
                    StepSpec { name: "Generate CycloneDX SBOM", duration: "12s" },
                ],
                initial_status: JobStatus::Passed,
            },
            JobSpec {
                id: "build-macos",
                title: "Build (macos-arm64)",
                runner: "macos-15",
                duration: "2m 04s",
                kind: NodeKind::Job,
                x: 520.0,
                y: 85.0,
                needs: &["lint", "unit-tests"],
                steps: &[
                    StepSpec { name: "Checkout repository", duration: "4s" },
                    StepSpec { name: "Install Apple Silicon target", duration: "11s" },
                    StepSpec { name: "cargo build --release", duration: "1m 38s" },
                    StepSpec { name: "Upload .dmg artifact", duration: "11s" },
                ],
                initial_status: JobStatus::Passed,
            },
            JobSpec {
                id: "build-linux",
                title: "Build (ubuntu-x64)",
                runner: "ubuntu-latest",
                duration: "1m 18s",
                kind: NodeKind::Job,
                x: 520.0,
                y: 245.0,
                needs: &["lint", "unit-tests"],
                steps: &[
                    StepSpec { name: "Checkout repository", duration: "3s" },
                    StepSpec { name: "Restore sccache", duration: "7s" },
                    StepSpec { name: "cargo build --release", duration: "58s" },
                    StepSpec { name: "Upload AppImage artifact", duration: "10s" },
                ],
                initial_status: JobStatus::Running { progress: 68 },
            },
            JobSpec {
                id: "approval-gate",
                title: "Production Approval",
                runner: "env: production",
                duration: "waiting",
                kind: NodeKind::ApprovalGate,
                x: 775.0,
                y: 175.0,
                needs: &["build-macos", "build-linux", "security-audit"],
                steps: &[
                    StepSpec { name: "Required reviewer: @release-team", duration: "pending" },
                    StepSpec { name: "Verify signed artifact checksums", duration: "pending" },
                ],
                initial_status: JobStatus::WaitingApproval,
            },
            JobSpec {
                id: "deploy-release",
                title: "Publish Release",
                runner: "ubuntu-latest",
                duration: "42s",
                kind: NodeKind::Job,
                x: 1040.0,
                y: 175.0,
                needs: &["approval-gate"],
                steps: &[
                    StepSpec { name: "Download release artifacts", duration: "8s" },
                    StepSpec { name: "Create GitHub Release tag", duration: "12s" },
                    StepSpec { name: "Update Homebrew tap", duration: "16s" },
                    StepSpec { name: "Post summary to #releases", duration: "6s" },
                ],
                initial_status: JobStatus::Queued,
            },
        ],
    },
    WorkflowPreset {
        file: ".github/workflows/deploy-k8s.yml",
        title: "Kubernetes Staging → Prod",
        trigger_summary: "on: workflow_dispatch (v2.4.0)",
        default_selected: "e2e-playwright",
        jobs: &[
            JobSpec {
                id: "dispatch",
                title: "dispatch · v2.4.0",
                runner: "event: manual",
                duration: "0s",
                kind: NodeKind::Trigger,
                x: 20.0,
                y: 160.0,
                needs: &[],
                steps: &[StepSpec {
                    name: "Triggered by @jack with tag=v2.4.0",
                    duration: "0s",
                }],
                initial_status: JobStatus::Passed,
            },
            JobSpec {
                id: "docker-build",
                title: "Build & Push OCI Image",
                runner: "ubuntu-latest",
                duration: "1m 24s",
                kind: NodeKind::Job,
                x: 240.0,
                y: 160.0,
                needs: &["dispatch"],
                steps: &[
                    StepSpec { name: "Docker Buildx setup", duration: "8s" },
                    StepSpec { name: "Build multi-arch image", duration: "58s" },
                    StepSpec { name: "Push to ghcr.io", duration: "18s" },
                ],
                initial_status: JobStatus::Passed,
            },
            JobSpec {
                id: "deploy-staging",
                title: "Deploy Staging",
                runner: "env: staging",
                duration: "38s",
                kind: NodeKind::Job,
                x: 500.0,
                y: 90.0,
                needs: &["docker-build"],
                steps: &[
                    StepSpec { name: "Helm upgrade staging", duration: "22s" },
                    StepSpec { name: "Wait for rollout", duration: "16s" },
                ],
                initial_status: JobStatus::Passed,
            },
            JobSpec {
                id: "trivy-scan",
                title: "Trivy Image Scan",
                runner: "ubuntu-latest",
                duration: "26s",
                kind: NodeKind::Job,
                x: 500.0,
                y: 235.0,
                needs: &["docker-build"],
                steps: &[
                    StepSpec { name: "Scan container layers", duration: "19s" },
                    StepSpec { name: "Upload SARIF report", duration: "7s" },
                ],
                initial_status: JobStatus::Passed,
            },
            JobSpec {
                id: "e2e-playwright",
                title: "Playwright E2E Suite",
                runner: "ubuntu-latest",
                duration: "1m 46s",
                kind: NodeKind::Job,
                x: 760.0,
                y: 90.0,
                needs: &["deploy-staging"],
                steps: &[
                    StepSpec { name: "Install Chromium", duration: "18s" },
                    StepSpec { name: "Run 48 browser specs", duration: "1m 14s" },
                    StepSpec { name: "Upload trace artifacts", duration: "14s" },
                ],
                initial_status: JobStatus::Running { progress: 52 },
            },
            JobSpec {
                id: "prod-gate",
                title: "Prod Rollout Gate",
                runner: "env: production",
                duration: "waiting",
                kind: NodeKind::ApprovalGate,
                x: 760.0,
                y: 235.0,
                needs: &["e2e-playwright", "trivy-scan"],
                steps: &[StepSpec {
                    name: "Required reviewer: @sre-oncall",
                    duration: "pending",
                }],
                initial_status: JobStatus::WaitingApproval,
            },
            JobSpec {
                id: "deploy-prod",
                title: "Canary → 100% Prod",
                runner: "env: production",
                duration: "55s",
                kind: NodeKind::Job,
                x: 1030.0,
                y: 165.0,
                needs: &["prod-gate"],
                steps: &[
                    StepSpec { name: "Shift 10% canary traffic", duration: "15s" },
                    StepSpec { name: "Verify SLO error budget", duration: "20s" },
                    StepSpec { name: "Promote 100% rollout", duration: "20s" },
                ],
                initial_status: JobStatus::Queued,
            },
        ],
    },
];

#[derive(Clone)]
struct SharedWorkflowRuntime {
    preset_index: usize,
    statuses: HashMap<String, JobStatus>,
}

impl SharedWorkflowRuntime {
    fn from_preset(preset_index: usize) -> Self {
        let preset = &PRESETS[preset_index];
        let mut statuses = HashMap::new();
        for job in preset.jobs {
            statuses.insert(job.id.to_string(), job.initial_status);
        }
        Self {
            preset_index,
            statuses,
        }
    }

    fn status(&self, id: &str) -> JobStatus {
        self.statuses
            .get(id)
            .copied()
            .unwrap_or(JobStatus::Queued)
    }

    fn find_job(&self, id: &str) -> Option<&'static JobSpec> {
        PRESETS[self.preset_index]
            .jobs
            .iter()
            .find(|job| job.id == id)
    }
}

pub struct WorkflowsSpace {
    focus: FocusHandle,
    state: Entity<FlowState>,
    flow: Entity<FlowGraph>,
    controls: Entity<Controls>,
    minimap: Entity<Minimap>,
    runtime: Rc<RefCell<SharedWorkflowRuntime>>,
    simulating: bool,
    auto_approve_in_sim: bool,
    gate_wait_steps: u8,
    sim_task: Option<gpui_kit::Task<()>>,
    show_inspector: bool,
}

impl WorkflowsSpace {
    fn build_graph(preset: &WorkflowPreset, runtime: &SharedWorkflowRuntime) -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let mut nodes = Vec::with_capacity(preset.jobs.len());
        let mut edges = Vec::new();

        for job in preset.jobs {
            let (node_type, width, height, handles) = match job.kind {
                NodeKind::Trigger => (
                    "gh_trigger",
                    185.0,
                    78.0,
                    vec![HandleDef::source(HandlePosition::Right)],
                ),
                NodeKind::Job => (
                    "gh_job",
                    220.0,
                    92.0,
                    vec![
                        HandleDef::target(HandlePosition::Left),
                        HandleDef::source(HandlePosition::Right),
                    ],
                ),
                NodeKind::ApprovalGate => (
                    "gh_gate",
                    236.0,
                    88.0,
                    vec![
                        HandleDef::target(HandlePosition::Left),
                        HandleDef::source(HandlePosition::Right),
                    ],
                ),
            };

            let mut node = FlowNode::new(job.id, job.x, job.y)
                .label(job.title)
                .node_type(node_type)
                .size(width, height)
                .handles(handles);
            if job.id == preset.default_selected {
                node.selected = true;
            }
            nodes.push(node);

            let dst_status = runtime.status(job.id);
            for dep in job.needs {
                let src_status = runtime.status(dep);
                let (color, animated) = edge_visual_for_statuses(src_status, dst_status);
                let edge_id = format!("needs-{dep}-{}", job.id);
                edges.push(
                    FlowEdge::new(edge_id, *dep, job.id)
                        .edge_type(EdgeType::SmoothStep {
                            border_radius: 12.0,
                            offset: 24.0,
                        })
                        .color(color)
                        .stroke_width(2.2)
                        .animated(animated)
                        .marker_end(MarkerType::ArrowClosed),
                );
            }
        }

        (nodes, edges)
    }

    fn sync_edges_from_runtime(&self, cx: &mut Context<Self>) {
        let rt = self.runtime.borrow();
        let preset = &PRESETS[rt.preset_index];
        self.state.update(cx, |state, cx| {
            for job in preset.jobs {
                let dst_status = rt.status(job.id);
                for dep in job.needs {
                    let src_status = rt.status(dep);
                    let (color, animated) = edge_visual_for_statuses(src_status, dst_status);
                    let edge_id: SharedString = format!("needs-{dep}-{}", job.id).into();
                    state.set_edge_color(&edge_id, Some(color));
                    state.set_edge_animated(&edge_id, animated);
                }
            }
            cx.notify();
        });
        self.flow.update(cx, |_, cx| cx.notify());
    }

    fn load_preset(&mut self, index: usize, cx: &mut Context<Self>) {
        self.simulating = false;
        self.sim_task = None;
        self.gate_wait_steps = 0;
        let next_rt = SharedWorkflowRuntime::from_preset(index);
        let (nodes, edges) = Self::build_graph(&PRESETS[index], &next_rt);
        *self.runtime.borrow_mut() = next_rt;
        self.state.update(cx, |state, cx| {
            state.push_undo();
            state.set_nodes(nodes);
            state.set_edges(edges);
            state.set_viewport(Viewport {
                x: 20.0,
                y: 96.0,
                zoom: 0.70,
            });
            cx.notify();
        });
        cx.notify();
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
        self.simulating = true;
        self.auto_approve_in_sim = true;
        self.gate_wait_steps = 0;
        {
            let mut rt = self.runtime.borrow_mut();
            let preset = &PRESETS[rt.preset_index];
            for job in preset.jobs {
                let initial = match job.kind {
                    NodeKind::Trigger => JobStatus::Passed,
                    NodeKind::Job => {
                        let only_trigger_dep = !job.needs.is_empty()
                            && job.needs.iter().all(|dep| {
                                preset
                                    .jobs
                                    .iter()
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
                rt.statuses.insert(job.id.to_string(), initial);
            }
        }
        self.sync_edges_from_runtime(cx);
        self.spawn_sim_loop(cx);
        cx.notify();
    }

    fn approve_waiting_gates(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        {
            let mut rt = self.runtime.borrow_mut();
            let preset = &PRESETS[rt.preset_index];
            for job in preset.jobs {
                if rt.status(job.id) == JobStatus::WaitingApproval {
                    rt.statuses.insert(job.id.to_string(), JobStatus::Passed);
                    changed = true;
                }
            }
        }
        if changed {
            self.simulating = true;
            self.sync_edges_from_runtime(cx);
            self.spawn_sim_loop(cx);
            cx.notify();
        }
    }

    fn step_simulation(&mut self, cx: &mut Context<Self>) -> bool {
        let mut any_active = false;
        let mut changed = false;

        {
            let mut rt = self.runtime.borrow_mut();
            let preset = &PRESETS[rt.preset_index];
            let snapshot = rt.statuses.clone();

            for job in preset.jobs {
                let current = snapshot.get(job.id).copied().unwrap_or(JobStatus::Queued);
                match current {
                    JobStatus::Passed | JobStatus::Failed => {}
                    JobStatus::Running { progress } => {
                        any_active = true;
                        let next_pct = progress.saturating_add(28);
                        if next_pct >= 100 {
                            rt.statuses.insert(job.id.to_string(), JobStatus::Passed);
                        } else {
                            rt.statuses.insert(
                                job.id.to_string(),
                                JobStatus::Running { progress: next_pct },
                            );
                        }
                        changed = true;
                    }
                    JobStatus::WaitingApproval => {
                        any_active = true;
                        if self.auto_approve_in_sim {
                            self.gate_wait_steps = self.gate_wait_steps.saturating_add(1);
                            if self.gate_wait_steps >= 2 {
                                rt.statuses.insert(job.id.to_string(), JobStatus::Passed);
                                self.gate_wait_steps = 0;
                                changed = true;
                            }
                        }
                    }
                    JobStatus::Queued => {
                        let deps_passed = job.needs.iter().all(|dep| {
                            snapshot.get(*dep).copied() == Some(JobStatus::Passed)
                        });
                        if deps_passed {
                            let next_status = match job.kind {
                                NodeKind::Trigger => JobStatus::Passed,
                                NodeKind::Job => JobStatus::Running { progress: 22 },
                                NodeKind::ApprovalGate => JobStatus::WaitingApproval,
                            };
                            rt.statuses.insert(job.id.to_string(), next_status);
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

    fn render_steps_inspector(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let selected_id = self
            .state
            .read(cx)
            .selected_node_id()
            .map(|id| id.to_string());
        let rt = self.runtime.borrow();
        let preset = &PRESETS[rt.preset_index];
        let job_id = selected_id.unwrap_or_else(|| preset.default_selected.to_string());
        let Some(job) = rt.find_job(&job_id).or_else(|| preset.jobs.first()) else {
            return div().into_any_element();
        };
        let status = rt.status(job.id);
        let accent = status.accent();
        let is_waiting = status == JobStatus::WaitingApproval;

        let needs_text = if job.needs.is_empty() {
            "none (workflow trigger)".to_string()
        } else {
            format!("[{}]", job.needs.join(", "))
        };

        let mut steps_col = v_flex().gap_1p5();
        let step_count = job.steps.len().max(1);
        for (idx, step) in job.steps.iter().enumerate() {
            let step_status = match status {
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
            };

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
                                    .child(step.name),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(tokens.muted)
                            .child(step.duration),
                    ),
            );
        }

        let yaml_snippet = format!(
            "jobs:\n  {}:\n    runs-on: {}\n    needs: {}",
            job.id, job.runner, needs_text
        );

        let mut panel = v_flex()
            .w(px(292.0))
            .h_full()
            .p_3()
            .gap_3()
            .bg(tokens.pane)
            .border_l_1()
            .border_color(tokens.line)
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
                                    .child("JOB INSPECTOR"),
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
                            .child(job.title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(tokens.muted)
                            .child(format!("{} · {}", preset.file, job.runner)),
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
                div()
                    .id("wf-approve-gate-btn")
                    .px_3()
                    .py_1p5()
                    .rounded_md()
                    .bg(rgb(ACCENT_EMERALD))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(0xffffff))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.approve_waiting_gates(cx);
                    }))
                    .child("Approve & Deploy to Production"),
            );
        } else if job.kind == NodeKind::Job {
            let selected_job_id = job.id;
            let (btn_label, btn_color, next_status) = match status {
                JobStatus::Failed => ("Re-run Failed Job", ACCENT_BLUE, JobStatus::Running { progress: 15 }),
                JobStatus::Queued | JobStatus::Running { .. } | JobStatus::WaitingApproval | JobStatus::Passed => {
                    ("Simulate Job Failure", ACCENT_ROSE, JobStatus::Failed)
                }
            };
            panel = panel.child(
                div()
                    .id("wf-job-action-btn")
                    .px_3()
                    .py_1p5()
                    .rounded_md()
                    .bg(rgb(btn_color))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(0xffffff))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.runtime
                            .borrow_mut()
                            .statuses
                            .insert(selected_job_id.to_string(), next_status);
                        match next_status {
                            JobStatus::Running { .. } => {
                                this.simulating = true;
                                this.spawn_sim_loop(cx);
                            }
                            JobStatus::Queued
                            | JobStatus::WaitingApproval
                            | JobStatus::Passed
                            | JobStatus::Failed => {}
                        }
                        this.sync_edges_from_runtime(cx);
                        cx.notify();
                    }))
                    .child(btn_label),
            );
        }

        panel.into_any_element()
    }
}

fn edge_visual_for_statuses(src: JobStatus, dst: JobStatus) -> (u32, bool) {
    match dst {
        JobStatus::Running { .. } => (ACCENT_BLUE, true),
        JobStatus::WaitingApproval => (ACCENT_AMBER, true),
        JobStatus::Failed => (ACCENT_ROSE, false),
        JobStatus::Passed => (ACCENT_EMERALD, false),
        JobStatus::Queued => match src {
            JobStatus::Passed => (ACCENT_BLUE, false),
            JobStatus::Running { .. } => (ACCENT_BLUE, true),
            JobStatus::Failed => (ACCENT_ROSE, false),
            JobStatus::Queued | JobStatus::WaitingApproval => (0x64748b, false),
        },
    }
}

fn render_workflow_node(
    node: &FlowNode,
    runtime: &SharedWorkflowRuntime,
    cx: &App,
) -> AnyElement {
    let tokens = Tokens::current(cx);
    let status = runtime.status(node.id.as_ref());
    let job = runtime.find_job(node.id.as_ref());
    let accent = status.accent();
    let kind = job.map(|j| j.kind).unwrap_or(NodeKind::Job);
    let runner = job.map(|j| j.runner).unwrap_or("ubuntu-latest");
    let duration = job.map(|j| j.duration).unwrap_or("—");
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

    let mut card = v_flex()
        .size_full()
        .px_2p5()
        .py_2()
        .gap_1()
        .rounded_lg()
        .bg(tokens.pane)
        .border_1()
        .border_l_4()
        .border_color(if node.selected {
            rgb(ACCENT_BLUE).into()
        } else {
            border_color
        })
        .shadow_sm()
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
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(accent))
                                .child(status.glyph()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(accent))
                                .child(header_tag),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(tokens.muted)
                        .child(duration),
                ),
        )
        .child(
            div()
                .text_xs()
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
                        .px_1p5()
                        .py_0p5()
                        .rounded_sm()
                        .bg(tokens.bg)
                        .text_xs()
                        .text_color(tokens.muted)
                        .child(runner),
                )
                .child(
                    div()
                        .text_xs()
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
                        .w(px(pct * 1.9))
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
        self.focus.clone()
    }
}

impl Render for WorkflowsSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = sync_flow_theme(&self.flow, &self.controls, &self.minimap, cx);
        let (title, subtitle) = {
            let rt = self.runtime.borrow();
            let preset = &PRESETS[rt.preset_index];
            (
                format!("GitHub Actions · {}", preset.title),
                format!("{} — click any job to inspect steps, or click Simulate Run.", preset.trigger_summary),
            )
        };
        let banner = info_banner(&title, &subtitle, &tokens);

        let canvas = canvas_shell(
            self.flow.clone(),
            self.controls.clone(),
            self.minimap.clone(),
            Some(banner),
            &tokens,
        );

        let mut root = h_flex().size_full().child(div().flex_1().h_full().child(canvas));
        if self.show_inspector {
            root = root.child(self.render_steps_inspector(&tokens, cx));
        }

        root.key_context(dashboard_key_context(cx.platform_info().os, Self::ID))
            .track_focus(&self.focus)
    }
}

impl Dashboard for WorkflowsSpace {
    const ID: &'static str = ID;
    const TITLE: &'static str = "GitHub Workflows";
    const DESCRIPTION: &'static str =
        "Visualize GitHub Actions .github/workflows/*.yml DAGs with live wave execution & steps inspector";

    fn settings() -> BoardSettings {
        BoardSettings {
            description: "Visualizes GitHub Actions workflows as interactive DAGs: triggers, parallel matrix jobs, needs: dependencies, approval gates, live execution animation, and a per-job Steps Inspector.",
            ..Default::default()
        }
    }

    fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let initial_rt = SharedWorkflowRuntime::from_preset(0);
        let (nodes, edges) = Self::build_graph(&PRESETS[0], &initial_rt);
        let runtime = Rc::new(RefCell::new(initial_rt));

        let state = cx.new(|_| {
            let mut flow_state = FlowState::new(nodes, edges);
            flow_state.min_zoom = 0.25;
            flow_state.set_viewport(Viewport {
                x: 20.0,
                y: 96.0,
                zoom: 0.70,
            });
            flow_state
        });

        let rt_trigger = runtime.clone();
        let rt_job = runtime.clone();
        let rt_gate = runtime.clone();

        let flow = cx.new(|cx| {
            FlowGraph::new(state.clone(), cx)
                .bg_pattern(BackgroundPattern::Dots)
                .node_renderer("gh_trigger", move |node, _w, cx| {
                    render_workflow_node(node, &rt_trigger.borrow(), cx)
                })
                .node_renderer("gh_job", move |node, _w, cx| {
                    render_workflow_node(node, &rt_job.borrow(), cx)
                })
                .node_renderer("gh_gate", move |node, _w, cx| {
                    render_workflow_node(node, &rt_gate.borrow(), cx)
                })
        });
        let controls = cx.new(|_| {
            Controls::new(state.clone()).container_size(DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT)
        });
        let minimap = cx.new(|_| {
            Minimap::new(state.clone()).container_bounds(DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT)
        });

        Self {
            focus: cx.focus_handle(),
            state,
            flow,
            controls,
            minimap,
            runtime,
            simulating: false,
            auto_approve_in_sim: true,
            gate_wait_steps: 0,
            sim_task: None,
            show_inspector: true,
        }
    }

    fn render_toolbar(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let next_preset_idx = (self.runtime.borrow().preset_index + 1) % PRESETS.len();
        let next_preset_label = PRESETS[next_preset_idx].title;
        let sim_label = if self.simulating { "Running…" } else { "Simulate Run" };
        let inspector_label = if self.show_inspector { "Hide Steps" } else { "Show Steps" };

        let sim_btn = action::toolbar_button(
            "wf-simulate",
            IconName::Play,
            "Simulate a live wave-by-wave GitHub Actions workflow run",
            (Intent::Neutral, false),
            cx,
        )
        .label(sim_label)
        .latched(self.simulating)
        .on_click(cx.listener(|this, _, _, cx| {
            this.start_simulation(cx);
        }));

        let approve_btn = action::toolbar_button(
            "wf-approve",
            IconName::Check,
            "Approve any waiting production deployment gate",
            (Intent::Neutral, false),
            cx,
        )
        .label("Approve Gate")
        .on_click(cx.listener(|this, _, _, cx| {
            this.approve_waiting_gates(cx);
        }));

        let switch_btn = action::toolbar_button(
            "wf-switch",
            IconName::GitBranch,
            "Switch to the next GitHub Actions workflow preset",
            (Intent::Neutral, false),
            cx,
        )
        .label(format!("Switch: {next_preset_label}"))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.load_preset(next_preset_idx, cx);
        }));

        let inspector_btn = action::toolbar_button(
            "wf-inspector",
            IconName::PanelRight,
            "Toggle the per-job Steps & YAML Inspector",
            (Intent::Neutral, false),
            cx,
        )
        .label(inspector_label)
        .latched(self.show_inspector)
        .on_click(cx.listener(|this, _, _, cx| {
            this.show_inspector = !this.show_inspector;
            cx.notify();
        }));

        let fit_btn = action::toolbar_button(
            "wf-fit",
            IconName::Maximize2,
            "Fit workflow DAG in view",
            (Intent::Neutral, false),
            cx,
        )
        .label("Fit View")
        .on_click(cx.listener(|this, _, _, cx| {
            this.state.update(cx, |s, cx| {
                s.fit_view(
                    DEFAULT_FIT_PADDING,
                    DEFAULT_FIT_WIDTH,
                    DEFAULT_FIT_HEIGHT,
                );
                cx.notify();
            });
            cx.notify();
        }));

        Some(
            h_flex()
                .items_center()
                .gap_1()
                .child(sim_btn)
                .child(approve_btn)
                .child(switch_btn)
                .child(inspector_btn)
                .child(fit_btn)
                .into_any_element(),
        )
    }

    fn status(&self, cx: &App) -> Option<SharedString> {
        let rt = self.runtime.borrow();
        let passed = rt
            .statuses
            .values()
            .filter(|s| **s == JobStatus::Passed)
            .count();
        let total = rt.statuses.len();
        let base = flow_status(&self.state, cx);
        Some(format!("{base} · {passed}/{total} jobs passed").into())
    }

    fn keys(&self) -> &'static [KeyHelp] {
        STANDARD_KEYS
    }

    fn reload(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let idx = self.runtime.borrow().preset_index;
        self.load_preset(idx, cx);
    }
}
