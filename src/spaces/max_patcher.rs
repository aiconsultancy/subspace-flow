//! Max Patcher Space: Cycling '74 Max / MSP-style visual programming patcher
//! built on `gpui-flow` with authentic object boxes, hot/cold/audio inlets,
//! message pills, bang buttons, toggles, live number/flonum boxes, MSP audio
//! `~` patchcords, and a live ticking `metro` → `counter` → `scale` → `cycle~`
//! → `*~` → `ezdac~` + `meter~` simulation.

use std::cell::Cell;
use std::collections::{HashSet, VecDeque};
use std::rc::Rc;
use std::time::Duration;

use gpui_flow::{
    BackgroundPattern, Controls, EdgeType, FlowEdge, FlowGraph, FlowNode, FlowState, HandleDef,
    HandlePosition, MarkerType, Minimap,
};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, rgb, rgba,
};
use subspace_framework::dashboard::action::{self, Intent};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp, Tokens};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    DEFAULT_FIT_HEIGHT, DEFAULT_FIT_WIDTH, STANDARD_KEYS, canvas_shell, dashboard_key_context,
    flow_status, info_banner, render_context_menu, render_node_toolbar, sync_flow_theme,
};

pub const ID: &str = "max-patcher";

// Cycling '74 Max / MSP authentic color accents
const MAX_HOT_INLET: u32 = 0xf97316; // Hot left inlet (triggers output)
const MAX_COLD_INLET: u32 = 0x38bdf8; // Cold right inlet (stores value)
const MAX_AUDIO_SIGNAL: u32 = 0xeab308; // MSP audio-rate (~) inlet / outlet / cord
const MAX_CONTROL_CORD: u32 = 0x94a3b8; // Control-rate message patchcord
const MAX_BOX_BG: u32 = 0x262930;
const MAX_RAIL_BG: u32 = 0x1a1c21;
const MAX_MSG_BG: u32 = 0x343842;
const MAX_BORDER: u32 = 0x525866;
const MAX_LED_GREEN: u32 = 0x22c55e;
const MAX_LED_RED: u32 = 0xef4444;

#[derive(Clone, Copy)]
enum MaxTemplate {
    Object,
    Message,
    Bang,
    Toggle,
    Number,
    CycleTilde,
    DacTilde,
}

impl MaxTemplate {
    const ALL: &[Self] = &[
        Self::Object,
        Self::Message,
        Self::Bang,
        Self::Toggle,
        Self::Number,
        Self::CycleTilde,
        Self::DacTilde,
    ];

    fn slug(self) -> &'static str {
        match self {
            Self::Object => "obj",
            Self::Message => "msg",
            Self::Bang => "bang",
            Self::Toggle => "toggle",
            Self::Number => "num",
            Self::CycleTilde => "cycle",
            Self::DacTilde => "dac",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Object => "object",
            Self::Message => "message",
            Self::Bang => "bang (button)",
            Self::Toggle => "toggle",
            Self::Number => "flonum",
            Self::CycleTilde => "cycle~ 440",
            Self::DacTilde => "ezdac~",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Self::Object => "Control box (hot + cold)",
            Self::Message => "Clickable message pill",
            Self::Bang => "Pulse trigger widget",
            Self::Toggle => "On/Off latch box",
            Self::Number => "Live numeric readout",
            Self::CycleTilde => "MSP sine oscillator (~)",
            Self::DacTilde => "Stereo audio output (~)",
        }
    }

    fn badge_color(self) -> u32 {
        match self {
            Self::Object | Self::Message | Self::Number => MAX_COLD_INLET,
            Self::Bang | Self::Toggle => MAX_HOT_INLET,
            Self::CycleTilde | Self::DacTilde => MAX_AUDIO_SIGNAL,
        }
    }
}

#[derive(Clone, Copy)]
enum PatchMessage {
    Bang,
    Number(f32),
}

fn send_patch_message(
    state: &mut FlowState,
    source: &str,
    message: PatchMessage,
    counter: &mut usize,
) {
    if !state.nodes.iter().any(|node| node.id.as_ref() == source) {
        return;
    }
    let mut queue = VecDeque::from([(
        source.to_string(),
        message,
        HashSet::from([source.to_string()]),
    )]);
    while let Some((source, message, path)) = queue.pop_front() {
        let targets: Vec<_> = state
            .edges
            .iter()
            .filter(|edge| {
                edge.source.as_ref() == source
                    && edge.source_handle.as_deref().unwrap_or("out-0") == "out-0"
            })
            .filter(|edge| edge.target_handle.as_deref().unwrap_or("in-0") == "in-0")
            .map(|edge| edge.target.clone())
            .collect();
        for target in targets {
            if path.contains(target.as_ref()) {
                continue;
            }
            let Some(node) = state.get_node_mut(&target) else {
                continue;
            };
            let label = node.label.to_string();
            let output = match node.node_type.as_deref() {
                Some("max-bang") => Some(PatchMessage::Bang),
                Some("max-number" | "max-flonum") => match message {
                    PatchMessage::Number(value) => {
                        node.label = format!("{value:.1}").into();
                        Some(message)
                    }
                    PatchMessage::Bang => label.parse().ok().map(PatchMessage::Number),
                },
                Some("max-object") => {
                    let parts: Vec<_> = label.split_whitespace().collect();
                    match parts.as_slice() {
                        ["counter", low, high] => {
                            let low = low.parse::<usize>().unwrap_or(0);
                            let high = high.parse::<usize>().unwrap_or(7).max(low);
                            *counter = if *counter >= high { low } else { *counter + 1 };
                            Some(PatchMessage::Number(*counter as f32))
                        }
                        ["scale", a, b, c, d] => match message {
                            PatchMessage::Number(value) => {
                                match (
                                    a.parse::<f32>(),
                                    b.parse::<f32>(),
                                    c.parse::<f32>(),
                                    d.parse::<f32>(),
                                ) {
                                    (Ok(a), Ok(b), Ok(c), Ok(d)) if b != a => Some(
                                        PatchMessage::Number(c + (value - a) * (d - c) / (b - a)),
                                    ),
                                    // Invalid scale syntax has no simulated output.
                                    _ => None,
                                }
                            }
                            PatchMessage::Bang => None,
                        },
                        ["+", amount] => match (message, amount.parse::<f32>()) {
                            (PatchMessage::Number(value), Ok(amount)) => {
                                Some(PatchMessage::Number(value + amount))
                            }
                            // Bangs and invalid arithmetic arguments are unsupported.
                            _ => None,
                        },
                        // Other Max objects are visual-only in this simulation.
                        _ => None,
                    }
                }
                Some("max-msp") if label.starts_with("cycle~") => {
                    if let PatchMessage::Number(value) = message {
                        node.label = format!("cycle~ {value:.1}").into();
                    }
                    None
                }
                // Audio sinks, messages and unimplemented objects do not forward control input.
                Some(_) | None => None,
            };
            if let Some(output) = output {
                let mut path = path.clone();
                path.insert(target.to_string());
                queue.push_back((target.to_string(), output, path));
            }
        }
    }
}

fn patch_signal(state: &FlowState, id: &str) -> f32 {
    fn visit(state: &FlowState, id: &str, visiting: &mut HashSet<String>) -> f32 {
        if !visiting.insert(id.to_string()) {
            return 0.0;
        }
        let Some(node) = state.nodes.iter().find(|node| node.id.as_ref() == id) else {
            return 0.0;
        };
        let signal =
            if node.node_type.as_deref() == Some("max-msp") && node.label.starts_with("cycle~") {
                1.0
            } else if node.label.starts_with("*~")
                || node.node_type.as_deref() == Some("max-meter")
                || node.node_type.as_deref() == Some("max-dac")
            {
                let mut signal = 0.0;
                for edge in state.edges.iter().filter(|edge| edge.target == node.id) {
                    let inlet = edge.target_handle.as_deref().unwrap_or("in-0");
                    if inlet == "in-0" || inlet == "in-l" || inlet == "in-r" {
                        signal += visit(state, &edge.source, visiting);
                    }
                }
                if node.label.starts_with("*~") {
                    let gain = state
                        .edges
                        .iter()
                        .filter(|edge| {
                            edge.target == node.id && edge.target_handle.as_deref() == Some("in-1")
                        })
                        .find_map(|edge| state.get_node(&edge.source)?.label.parse::<f32>().ok())
                        .or_else(|| node.label.split_whitespace().nth(1)?.parse::<f32>().ok())
                        .unwrap_or(0.0);
                    signal *= gain;
                }
                signal
            } else {
                0.0
            };
        visiting.remove(id);
        signal
    }
    visit(state, id, &mut HashSet::new())
}

fn send_counted_message(
    state: &mut FlowState,
    source: &str,
    message: PatchMessage,
    counter: &Cell<usize>,
) {
    let mut value = counter.get();
    send_patch_message(state, source, message, &mut value);
    counter.set(value);
}

pub struct MaxPatcherSpace {
    focus: FocusHandle,
    state: Entity<FlowState>,
    flow: Entity<FlowGraph>,
    controls: Entity<Controls>,
    minimap: Entity<Minimap>,
    running: Rc<Cell<bool>>,
    bang_lit: Rc<Cell<bool>>,
    step_count: Rc<Cell<usize>>,
    freq_hz: Rc<Cell<f32>>,
    next_id: usize,
    toast_message: SharedString,
}

impl MaxPatcherSpace {
    fn initial_graph() -> (Vec<FlowNode>, Vec<FlowEdge>) {
        let nodes = vec![
            FlowNode::new("max-toggle", 110.0, 42.0)
                .label("toggle")
                .node_type("max-toggle")
                .size(46.0, 46.0)
                .handles(vec![
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_HOT_INLET),
                ]),
            FlowNode::new("max-tempo-msg", 210.0, 48.0)
                .label("450")
                .node_type("max-message")
                .size(68.0, 32.0)
                .handles(vec![
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_COLD_INLET),
                ]),
            FlowNode::new("max-metro", 100.0, 108.0)
                .label("metro 450")
                .node_type("max-object")
                .size(142.0, 38.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Top)
                        .id("in-0")
                        .color(MAX_HOT_INLET),
                    HandleDef::target(HandlePosition::Top)
                        .id("in-1")
                        .color(MAX_COLD_INLET),
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_HOT_INLET),
                ]),
            FlowNode::new("max-bang", 110.0, 184.0)
                .label("bang")
                .node_type("max-bang")
                .size(46.0, 46.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Top)
                        .id("in-0")
                        .color(MAX_HOT_INLET),
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_HOT_INLET),
                ]),
            FlowNode::new("max-counter", 94.0, 268.0)
                .label("counter 0 7")
                .node_type("max-object")
                .size(156.0, 38.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Top)
                        .id("in-0")
                        .color(MAX_HOT_INLET),
                    HandleDef::target(HandlePosition::Top)
                        .id("in-1")
                        .color(MAX_COLD_INLET),
                    HandleDef::target(HandlePosition::Top)
                        .id("in-2")
                        .color(MAX_COLD_INLET),
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_HOT_INLET),
                ]),
            FlowNode::new("max-int", 112.0, 344.0)
                .label("0")
                .node_type("max-number")
                .size(76.0, 32.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Top)
                        .id("in-0")
                        .color(MAX_HOT_INLET),
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_HOT_INLET),
                ]),
            FlowNode::new("max-scale", 92.0, 414.0)
                .label("scale 0 7 220 659")
                .node_type("max-object")
                .size(196.0, 38.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Top)
                        .id("in-0")
                        .color(MAX_HOT_INLET),
                    HandleDef::target(HandlePosition::Top)
                        .id("in-1")
                        .color(MAX_COLD_INLET),
                    HandleDef::target(HandlePosition::Top)
                        .id("in-2")
                        .color(MAX_COLD_INLET),
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_HOT_INLET),
                ]),
            // Right column: preset messages → flonum → cycle~ → *~ → ezdac~ + meter~
            FlowNode::new("max-msg-220", 390.0, 46.0)
                .label("220.")
                .node_type("max-message")
                .size(64.0, 32.0)
                .handles(vec![
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_HOT_INLET),
                ]),
            FlowNode::new("max-msg-440", 472.0, 46.0)
                .label("440.")
                .node_type("max-message")
                .size(64.0, 32.0)
                .handles(vec![
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_HOT_INLET),
                ]),
            FlowNode::new("max-msg-660", 554.0, 46.0)
                .label("660.")
                .node_type("max-message")
                .size(64.0, 32.0)
                .handles(vec![
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_HOT_INLET),
                ]),
            FlowNode::new("max-flonum", 426.0, 128.0)
                .label("440.0")
                .node_type("max-flonum")
                .size(118.0, 34.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Top)
                        .id("in-0")
                        .color(MAX_HOT_INLET),
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_HOT_INLET),
                ]),
            FlowNode::new("max-cycle", 418.0, 206.0)
                .label("cycle~ 440.")
                .node_type("max-msp")
                .size(148.0, 40.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Top)
                        .id("in-0")
                        .color(MAX_HOT_INLET),
                    HandleDef::target(HandlePosition::Top)
                        .id("in-1")
                        .color(MAX_COLD_INLET),
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_AUDIO_SIGNAL),
                ]),
            FlowNode::new("max-gain-num", 596.0, 210.0)
                .label("0.35")
                .node_type("max-message")
                .size(64.0, 32.0)
                .handles(vec![
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_COLD_INLET),
                ]),
            FlowNode::new("max-mul", 432.0, 294.0)
                .label("*~ 0.35")
                .node_type("max-msp")
                .size(134.0, 40.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Top)
                        .id("in-0")
                        .color(MAX_AUDIO_SIGNAL),
                    HandleDef::target(HandlePosition::Top)
                        .id("in-1")
                        .color(MAX_COLD_INLET),
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_AUDIO_SIGNAL),
                ]),
            FlowNode::new("max-dac", 412.0, 392.0)
                .label("ezdac~")
                .node_type("max-dac")
                .size(72.0, 62.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Top)
                        .id("in-l")
                        .color(MAX_AUDIO_SIGNAL),
                    HandleDef::target(HandlePosition::Top)
                        .id("in-r")
                        .color(MAX_AUDIO_SIGNAL),
                ]),
            FlowNode::new("max-meter", 516.0, 396.0)
                .label("meter~")
                .node_type("max-meter")
                .size(152.0, 52.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Top)
                        .id("in-0")
                        .color(MAX_AUDIO_SIGNAL),
                ]),
        ];

        let edges = vec![
            // Control patchcords (silver-grey)
            FlowEdge::new("cord-toggle-metro", "max-toggle", "max-metro")
                .source_handle("out-0")
                .target_handle("in-0")
                .edge_type(EdgeType::Bezier { curvature: 0.25 })
                .color(MAX_CONTROL_CORD)
                .stroke_width(2.0)
                .marker_end(MarkerType::None),
            FlowEdge::new("cord-tempo-metro", "max-tempo-msg", "max-metro")
                .source_handle("out-0")
                .target_handle("in-1")
                .edge_type(EdgeType::Bezier { curvature: 0.25 })
                .color(MAX_CONTROL_CORD)
                .stroke_width(2.0)
                .marker_end(MarkerType::None),
            FlowEdge::new("cord-metro-bang", "max-metro", "max-bang")
                .source_handle("out-0")
                .target_handle("in-0")
                .edge_type(EdgeType::Straight)
                .color(MAX_CONTROL_CORD)
                .stroke_width(2.0)
                .animated(true)
                .marker_end(MarkerType::None),
            FlowEdge::new("cord-bang-counter", "max-bang", "max-counter")
                .source_handle("out-0")
                .target_handle("in-0")
                .edge_type(EdgeType::Straight)
                .color(MAX_CONTROL_CORD)
                .stroke_width(2.0)
                .marker_end(MarkerType::None),
            FlowEdge::new("cord-counter-int", "max-counter", "max-int")
                .source_handle("out-0")
                .target_handle("in-0")
                .edge_type(EdgeType::Straight)
                .color(MAX_CONTROL_CORD)
                .stroke_width(2.0)
                .marker_end(MarkerType::None),
            FlowEdge::new("cord-int-scale", "max-int", "max-scale")
                .source_handle("out-0")
                .target_handle("in-0")
                .edge_type(EdgeType::Straight)
                .color(MAX_CONTROL_CORD)
                .stroke_width(2.0)
                .marker_end(MarkerType::None),
            FlowEdge::new("cord-scale-flonum", "max-scale", "max-flonum")
                .source_handle("out-0")
                .target_handle("in-0")
                .edge_type(EdgeType::SmoothStep {
                    border_radius: 10.0,
                    offset: 24.0,
                })
                .color(MAX_HOT_INLET)
                .stroke_width(2.0)
                .animated(true)
                .marker_end(MarkerType::None),
            FlowEdge::new("cord-220-flonum", "max-msg-220", "max-flonum")
                .source_handle("out-0")
                .target_handle("in-0")
                .edge_type(EdgeType::Bezier { curvature: 0.25 })
                .color(MAX_CONTROL_CORD)
                .stroke_width(1.8)
                .marker_end(MarkerType::None),
            FlowEdge::new("cord-440-flonum", "max-msg-440", "max-flonum")
                .source_handle("out-0")
                .target_handle("in-0")
                .edge_type(EdgeType::Bezier { curvature: 0.25 })
                .color(MAX_CONTROL_CORD)
                .stroke_width(1.8)
                .marker_end(MarkerType::None),
            FlowEdge::new("cord-660-flonum", "max-msg-660", "max-flonum")
                .source_handle("out-0")
                .target_handle("in-0")
                .edge_type(EdgeType::Bezier { curvature: 0.25 })
                .color(MAX_CONTROL_CORD)
                .stroke_width(1.8)
                .marker_end(MarkerType::None),
            FlowEdge::new("cord-flonum-cycle", "max-flonum", "max-cycle")
                .source_handle("out-0")
                .target_handle("in-0")
                .edge_type(EdgeType::Straight)
                .color(MAX_CONTROL_CORD)
                .stroke_width(2.0)
                .marker_end(MarkerType::None),
            FlowEdge::new("cord-gain-mul", "max-gain-num", "max-mul")
                .source_handle("out-0")
                .target_handle("in-1")
                .edge_type(EdgeType::Bezier { curvature: 0.25 })
                .color(MAX_CONTROL_CORD)
                .stroke_width(1.8)
                .marker_end(MarkerType::None),
            // MSP Audio-rate (~) patchcords (iconic Max yellow striped + glowing pulse!)
            FlowEdge::new("cord-cycle-mul", "max-cycle", "max-mul")
                .source_handle("out-0")
                .target_handle("in-0")
                .edge_type(EdgeType::Bezier { curvature: 0.25 })
                .color(MAX_AUDIO_SIGNAL)
                .stroke_width(2.8)
                .dashed(true)
                .animated(true)
                .particle(true)
                .marker_end(MarkerType::None),
            FlowEdge::new("cord-mul-dac-l", "max-mul", "max-dac")
                .source_handle("out-0")
                .target_handle("in-l")
                .edge_type(EdgeType::Bezier { curvature: 0.25 })
                .color(MAX_AUDIO_SIGNAL)
                .stroke_width(2.8)
                .dashed(true)
                .animated(true)
                .particle(true)
                .marker_end(MarkerType::None),
            FlowEdge::new("cord-mul-dac-r", "max-mul", "max-dac")
                .source_handle("out-0")
                .target_handle("in-r")
                .edge_type(EdgeType::Bezier { curvature: 0.25 })
                .color(MAX_AUDIO_SIGNAL)
                .stroke_width(2.8)
                .dashed(true)
                .animated(true)
                .marker_end(MarkerType::None),
            FlowEdge::new("cord-mul-meter", "max-mul", "max-meter")
                .source_handle("out-0")
                .target_handle("in-0")
                .edge_type(EdgeType::Bezier { curvature: 0.25 })
                .color(MAX_AUDIO_SIGNAL)
                .stroke_width(2.6)
                .dashed(true)
                .animated(true)
                .marker_end(MarkerType::None),
        ];

        (nodes, edges)
    }

    fn pulse_step(&mut self, cx: &mut Context<Self>) {
        self.pulse_from("max-bang", cx);
    }

    fn pulse_from(&mut self, source: &str, cx: &mut Context<Self>) {
        self.bang_lit.set(true);
        self.state.update(cx, |s, cx| {
            send_counted_message(s, source, PatchMessage::Bang, &self.step_count);
            if let Some(freq) = s
                .get_node(&"max-cycle".into())
                .and_then(|node| node.label.split_whitespace().nth(1)?.parse::<f32>().ok())
            {
                self.freq_hz.set(freq);
            }
            cx.notify();
        });
        self.flow.update(cx, |_, cx| cx.notify());
        cx.notify();
    }

    fn inject_freq(&mut self, freq: f32, cx: &mut Context<Self>) {
        let source = format!("max-msg-{freq:.0}");
        let Some(freq) = self
            .state
            .read(cx)
            .get_node(&source.clone().into())
            .and_then(|node| node.label.parse::<f32>().ok())
        else {
            self.toast_message = "Preset message is missing or is not numeric".into();
            cx.notify();
            return;
        };
        self.state.update(cx, |s, cx| {
            send_counted_message(s, &source, PatchMessage::Number(freq), &self.step_count);
            if let Some(freq) = s
                .get_node(&"max-cycle".into())
                .and_then(|node| node.label.split_whitespace().nth(1)?.parse::<f32>().ok())
            {
                self.freq_hz.set(freq);
            }
            cx.notify();
        });
        self.flow.update(cx, |_, cx| cx.notify());
        self.toast_message = format!("Sent {freq:.1} through preset's current patch cords").into();
        cx.notify();
    }

    fn spawn_object(&mut self, tpl: MaxTemplate, cx: &mut Context<Self>) {
        let id_num = self.next_id;
        self.next_id += 1;
        let x = 280.0 + ((id_num % 3) as f32) * 145.0;
        let y = 310.0 + (((id_num / 3) % 2) as f32) * 70.0;
        let id = format!("max-new-{id_num}");

        let node = match tpl {
            MaxTemplate::Object => FlowNode::new(id, x, y)
                .label(format!("+ {id_num}"))
                .node_type("max-object")
                .size(110.0, 38.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Top)
                        .id("in-0")
                        .color(MAX_HOT_INLET),
                    HandleDef::target(HandlePosition::Top)
                        .id("in-1")
                        .color(MAX_COLD_INLET),
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_HOT_INLET),
                ]),
            MaxTemplate::Message => FlowNode::new(id, x, y)
                .label("bang")
                .node_type("max-message")
                .size(72.0, 32.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Top)
                        .id("in-0")
                        .color(MAX_HOT_INLET),
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_HOT_INLET),
                ]),
            MaxTemplate::Bang => FlowNode::new(id, x, y)
                .label("bang")
                .node_type("max-bang")
                .size(46.0, 46.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Top)
                        .id("in-0")
                        .color(MAX_HOT_INLET),
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_HOT_INLET),
                ]),
            MaxTemplate::Toggle => FlowNode::new(id, x, y)
                .label("toggle")
                .node_type("max-toggle")
                .size(46.0, 46.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Top)
                        .id("in-0")
                        .color(MAX_HOT_INLET),
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_HOT_INLET),
                ]),
            MaxTemplate::Number => FlowNode::new(id, x, y)
                .label("0.00")
                .node_type("max-flonum")
                .size(92.0, 34.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Top)
                        .id("in-0")
                        .color(MAX_HOT_INLET),
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_HOT_INLET),
                ]),
            MaxTemplate::CycleTilde => FlowNode::new(id, x, y)
                .label("cycle~ 440.")
                .node_type("max-msp")
                .size(144.0, 40.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Top)
                        .id("in-0")
                        .color(MAX_HOT_INLET),
                    HandleDef::target(HandlePosition::Top)
                        .id("in-1")
                        .color(MAX_COLD_INLET),
                    HandleDef::source(HandlePosition::Bottom)
                        .id("out-0")
                        .color(MAX_AUDIO_SIGNAL),
                ]),
            MaxTemplate::DacTilde => FlowNode::new(id, x, y)
                .label("ezdac~")
                .node_type("max-dac")
                .size(72.0, 62.0)
                .handles(vec![
                    HandleDef::target(HandlePosition::Top)
                        .id("in-l")
                        .color(MAX_AUDIO_SIGNAL),
                    HandleDef::target(HandlePosition::Top)
                        .id("in-r")
                        .color(MAX_AUDIO_SIGNAL),
                ]),
        };

        self.state.update(cx, |s, cx| {
            s.push_undo();
            for existing in &mut s.nodes {
                existing.selected = false;
            }
            let mut n = node;
            n.selected = true;
            s.nodes.push(n);
            s.rebuild_lookup();
            cx.notify();
        });
        self.toast_message = format!("Added [{}] to patcher", tpl.title()).into();
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        let (nodes, edges) = Self::initial_graph();
        self.step_count.set(0);
        self.freq_hz.set(440.0);
        self.running.set(true);
        self.next_id = 1;
        self.state.update(cx, |s, cx| {
            s.push_undo();
            s.set_nodes(nodes);
            s.set_edges(edges);
            let (width, height) = s
                .canvas_size()
                .unwrap_or((DEFAULT_FIT_WIDTH - 220.0, DEFAULT_FIT_HEIGHT));
            s.fit_view(48.0, width, height);
            cx.notify();
        });
        self.toast_message = "Reset Max/MSP patcher".into();
        cx.notify();
    }

    fn render_palette(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let items = MaxTemplate::ALL.iter().map(|&tpl| {
            div()
                .id(SharedString::from(format!("max-tpl-{}", tpl.slug())))
                .cursor_pointer()
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(6.0))
                .bg(tokens.pane)
                .border_1()
                .border_color(tokens.line)
                .hover(|s| s.bg(tokens.button_hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.spawn_object(tpl, cx);
                }))
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .w(px(6.0))
                                .h(px(22.0))
                                .rounded(px(3.0))
                                .bg(rgb(tpl.badge_color())),
                        )
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(tokens.fg_strong)
                                        .child(tpl.title()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(tokens.muted)
                                        .child(tpl.subtitle()),
                                ),
                        ),
                )
        });

        let freq_presets = h_flex()
            .gap_1()
            .children([220.0f32, 440.0, 660.0].into_iter().map(|hz| {
                div()
                    .id(SharedString::from(format!("max-preset-{hz:.0}")))
                    .cursor_pointer()
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded(px(9.0))
                    .bg(rgb(MAX_MSG_BG))
                    .border_1()
                    .border_color(rgb(MAX_BORDER))
                    .hover(|s| s.border_color(rgb(MAX_HOT_INLET)))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(0xf8fafc))
                    .child(format!("{hz:.0}"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.inject_freq(hz, cx);
                    }))
            }));

        v_flex()
            .w(px(214.0))
            .h_full()
            .bg(tokens.sidebar)
            .border_r_1()
            .border_color(tokens.sidebar_line)
            .p(px(12.0))
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.muted)
                    .child("MAX / MSP OBJECTS"),
            )
            .children(items)
            .child(
                div()
                    .pt_1()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.muted)
                    .child("SEND MESSAGE (Hz)"),
            )
            .child(freq_presets)
            .child(
                div()
                    .pt_1()
                    .p(px(8.0))
                    .rounded(px(6.0))
                    .bg(tokens.pane)
                    .border_1()
                    .border_color(tokens.line)
                    .child(
                        v_flex()
                            .gap_1()
                            .child(legend_row(MAX_HOT_INLET, "Hot inlet (triggers)", tokens))
                            .child(legend_row(MAX_COLD_INLET, "Cold inlet (stores)", tokens))
                            .child(legend_row(MAX_AUDIO_SIGNAL, "MSP audio (~) signal", tokens)),
                    ),
            )
            .child(
                div()
                    .mt_auto()
                    .pt_2()
                    .border_t_1()
                    .border_color(tokens.line)
                    .text_xs()
                    .text_color(tokens.muted)
                    .child(self.toast_message.clone()),
            )
            .into_any_element()
    }
}

fn legend_row(color: u32, text: &'static str, tokens: &Tokens) -> AnyElement {
    h_flex()
        .gap_1p5()
        .items_center()
        .child(div().size(px(8.0)).rounded_full().bg(rgb(color)))
        .child(div().text_xs().text_color(tokens.muted).child(text))
        .into_any_element()
}

fn render_max_object_box(node: &FlowNode, is_msp: bool) -> AnyElement {
    let border = if node.selected {
        rgb(0x3b82f6)
    } else if is_msp {
        rgb(MAX_AUDIO_SIGNAL)
    } else {
        rgb(MAX_BORDER)
    };

    v_flex()
        .size_full()
        .overflow_hidden()
        .bg(rgb(MAX_BOX_BG))
        .border_1()
        .border_color(border)
        .rounded(px(2.0))
        .shadow_sm()
        .justify_between()
        // Top Max inlet rail
        .child(div().w_full().h(px(4.0)).bg(rgb(MAX_RAIL_BG)))
        // Center monospace object syntax
        .child(
            h_flex()
                .flex_1()
                .px(px(10.0))
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xf1f5f9))
                        .child(node.label.clone()),
                )
                .when(is_msp, |el| {
                    el.child(
                        div()
                            .px(px(4.0))
                            .rounded(px(3.0))
                            .bg(rgba((MAX_AUDIO_SIGNAL << 8) | 0x2a))
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(MAX_AUDIO_SIGNAL))
                            .child("~"),
                    )
                }),
        )
        // Bottom Max outlet rail
        .child(div().w_full().h(px(4.0)).bg(rgb(MAX_RAIL_BG)))
        .into_any_element()
}

fn render_max_message(node: &FlowNode) -> AnyElement {
    div()
        .size_full()
        .overflow_hidden()
        .rounded(px(10.0))
        .bg(rgb(MAX_MSG_BG))
        .border_1()
        .border_color(if node.selected {
            rgb(0x3b82f6)
        } else {
            rgb(0x64748b)
        })
        .shadow_sm()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(0xf8fafc))
                .child(node.label.clone()),
        )
        .into_any_element()
}

fn render_max_bang(node: &FlowNode, lit: bool) -> AnyElement {
    let ring_bg = if lit {
        rgb(MAX_HOT_INLET)
    } else {
        rgb(MAX_RAIL_BG)
    };
    let ring_border = if lit { rgb(0xfdba74) } else { rgb(0x94a3b8) };
    div()
        .size_full()
        .overflow_hidden()
        .rounded(px(4.0))
        .bg(rgb(MAX_BOX_BG))
        .border_1()
        .border_color(if node.selected {
            rgb(0x3b82f6)
        } else {
            rgb(MAX_BORDER)
        })
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .size(px(28.0))
                .rounded_full()
                .bg(ring_bg)
                .border_2()
                .border_color(ring_border),
        )
        .into_any_element()
}

fn render_max_toggle(node: &FlowNode, on: bool) -> AnyElement {
    div()
        .size_full()
        .overflow_hidden()
        .rounded(px(4.0))
        .bg(rgb(MAX_BOX_BG))
        .border_1()
        .border_color(if node.selected {
            rgb(0x3b82f6)
        } else if on {
            rgb(MAX_HOT_INLET)
        } else {
            rgb(MAX_BORDER)
        })
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .text_lg()
                .font_weight(FontWeight::BOLD)
                .text_color(if on {
                    rgb(MAX_HOT_INLET)
                } else {
                    rgb(0x475569)
                })
                .child("×"),
        )
        .into_any_element()
}

fn render_max_number(node: &FlowNode, is_float: bool) -> AnyElement {
    h_flex()
        .size_full()
        .overflow_hidden()
        .px(px(8.0))
        .gap_1p5()
        .items_center()
        .rounded(px(3.0))
        .bg(rgb(MAX_RAIL_BG))
        .border_1()
        .border_color(if node.selected {
            rgb(0x3b82f6)
        } else if is_float {
            rgb(MAX_HOT_INLET)
        } else {
            rgb(MAX_BORDER)
        })
        .child(
            div()
                .text_xs()
                .text_color(if is_float {
                    rgb(MAX_HOT_INLET)
                } else {
                    rgb(MAX_COLD_INLET)
                })
                .child("▸"),
        )
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(0xf8fafc))
                .child(node.label.clone()),
        )
        .into_any_element()
}

fn render_max_dac(node: &FlowNode, active: bool) -> AnyElement {
    v_flex()
        .size_full()
        .overflow_hidden()
        .rounded(px(6.0))
        .bg(rgb(MAX_BOX_BG))
        .border_2()
        .border_color(if node.selected {
            rgb(0x3b82f6)
        } else if active {
            rgb(MAX_AUDIO_SIGNAL)
        } else {
            rgb(MAX_BORDER)
        })
        .items_center()
        .justify_center()
        .gap_0p5()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .text_color(if active {
                    rgb(MAX_AUDIO_SIGNAL)
                } else {
                    rgb(0x64748b)
                })
                .child(if active { "DAC ON" } else { "DAC OFF" }),
        )
        .child(div().text_xs().text_color(rgb(0x94a3b8)).child("ezdac~"))
        .into_any_element()
}

fn render_max_meter(node: &FlowNode, level: u8, active: bool) -> AnyElement {
    let active_segs = if active { level } else { 0 };
    let leds = (0..8u8).map(|i| {
        let lit = i < active_segs;
        let color = if !lit {
            0x1e222a
        } else if i < 5 {
            MAX_LED_GREEN
        } else if i < 7 {
            MAX_AUDIO_SIGNAL
        } else {
            MAX_LED_RED
        };
        div().flex_1().h(px(14.0)).rounded(px(2.0)).bg(rgb(color))
    });

    v_flex()
        .size_full()
        .overflow_hidden()
        .p(px(8.0))
        .gap_1()
        .rounded(px(4.0))
        .bg(rgb(MAX_RAIL_BG))
        .border_1()
        .border_color(if node.selected {
            rgb(0x3b82f6)
        } else {
            rgb(MAX_BORDER)
        })
        .child(
            h_flex()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0x94a3b8))
                        .child("meter~"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(MAX_AUDIO_SIGNAL))
                        .child(if active { "-6 dB" } else { "-∞ dB" }),
                ),
        )
        .child(h_flex().gap_1().w_full().children(leds))
        .into_any_element()
}

trait WhenExt: Sized {
    fn when(self, cond: bool, f: impl FnOnce(Self) -> Self) -> Self {
        if cond { f(self) } else { self }
    }
}

impl<T> WhenExt for T {}

impl EventEmitter<DashboardEvent> for MaxPatcherSpace {}

impl Focusable for MaxPatcherSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for MaxPatcherSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = sync_flow_theme(&self.flow, &self.controls, &self.minimap, cx);
        let banner = info_banner(
            "Cycling '74 Max / MSP Patcher",
            "Simulation · no audio · 450 ms clock. Hot control and audio/gain cords are live; other cold inlets are not simulated.",
            &tokens,
        );

        h_flex()
            .key_context(dashboard_key_context(cx.platform_info().os, Self::ID))
            .track_focus(&self.focus)
            .size_full()
            .min_h_0()
            .bg(tokens.bg)
            .child(self.render_palette(&tokens, cx))
            .child(canvas_shell(
                self.flow.clone(),
                self.controls.clone(),
                self.minimap.clone(),
                Some(banner),
                &tokens,
            ))
    }
}

impl Dashboard for MaxPatcherSpace {
    const ID: &'static str = ID;
    const TITLE: &'static str = "Max Patcher";
    const DESCRIPTION: &'static str = "Cycling '74 Max / MSP-style visual patcher with hot/cold inlets, bang/toggle widgets, and audio (~) cords";

    fn settings() -> BoardSettings {
        BoardSettings {
            description: "Cycling '74 Max/MSP-style patcher nodes with multi-port top inlets, bottom outlets, and live metro/cycle~ signal simulation.",
            ..Default::default()
        }
    }

    fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (nodes, edges) = Self::initial_graph();
        let state = cx.new(|_| {
            let mut flow_state = FlowState::new(nodes, edges);
            flow_state.min_zoom = 0.25;
            flow_state.fit_view(48.0, DEFAULT_FIT_WIDTH - 220.0, DEFAULT_FIT_HEIGHT);
            flow_state
        });

        let running = Rc::new(Cell::new(true));
        let bang_lit = Rc::new(Cell::new(true));
        let step_count = Rc::new(Cell::new(5usize));
        let freq_hz = Rc::new(Cell::new(440.0f32));

        let run_toggle = running.clone();
        let bang_flag = bang_lit.clone();
        let run_dac = running.clone();
        let run_meter = running.clone();
        let state_dac = state.clone();
        let state_meter = state.clone();

        let flow = cx.new(|cx| {
            FlowGraph::new(state.clone(), cx)
                .bg_pattern(BackgroundPattern::Dots)
                .no_node_chrome()
                .node_renderer("max-object", |node, _w, _cx| {
                    render_max_object_box(node, false)
                })
                .node_renderer("max-msp", |node, _w, _cx| render_max_object_box(node, true))
                .node_renderer("max-message", |node, _w, _cx| render_max_message(node))
                .node_renderer("max-bang", move |node, _w, _cx| {
                    render_max_bang(node, bang_flag.get())
                })
                .node_renderer("max-toggle", move |node, _w, _cx| {
                    render_max_toggle(node, run_toggle.get())
                })
                .node_renderer("max-number", |node, _w, _cx| render_max_number(node, false))
                .node_renderer("max-flonum", |node, _w, _cx| render_max_number(node, true))
                .node_renderer("max-dac", move |node, _w, cx| {
                    render_max_dac(
                        node,
                        run_dac.get() && patch_signal(state_dac.read(cx), &node.id) > 0.0,
                    )
                })
                .node_renderer("max-meter", move |node, _w, cx| {
                    let signal = patch_signal(state_meter.read(cx), &node.id);
                    render_max_meter(
                        node,
                        (signal.abs() * 8.0).ceil().clamp(0.0, 8.0) as u8,
                        run_meter.get() && signal != 0.0,
                    )
                })
                .default_renderer(|node, _w, _cx| render_max_object_box(node, false))
                .node_toolbar(|node, state, _w, cx| render_node_toolbar(node, state, cx))
                .context_menu(|menu, state, _w, cx| render_context_menu(menu, state, cx))
        });

        let controls = cx.new(|_| {
            Controls::new(state.clone())
                .container_size(DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT)
                .fit_on_mount(48.0)
        });
        let minimap = cx.new(|_| {
            Minimap::new(state.clone()).container_bounds(DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT)
        });

        // Live 450ms metro clock driving the patcher
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(450))
                    .await;
                let keep_going = weak.update(cx, |this, cx| {
                    if this.running.get() {
                        let state = this.state.read(cx);
                        let connected = |source: &str, target: &str| {
                            state.edges.iter().any(|edge| {
                                edge.source.as_ref() == source
                                    && edge.target.as_ref() == target
                                    && edge.source_handle.as_deref().unwrap_or("out-0") == "out-0"
                                    && edge.target_handle.as_deref().unwrap_or("in-0") == "in-0"
                                    && state.get_node(&edge.source).is_some()
                                    && state.get_node(&edge.target).is_some()
                            })
                        };
                        if connected("max-toggle", "max-metro") {
                            this.pulse_from("max-metro", cx);
                        }
                    }
                });
                if keep_going.is_err() {
                    break;
                }
            }
        })
        .detach();

        Self {
            focus: cx.focus_handle(),
            state,
            flow,
            controls,
            minimap,
            running,
            bang_lit,
            step_count,
            freq_hz,
            next_id: 1,
            toast_message: "DSP ON · metro 450 running".into(),
        }
    }

    fn render_toolbar(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let is_running = self.running.get();
        let run_btn = action::toolbar_button(
            "max-run",
            if is_running {
                IconName::Pause
            } else {
                IconName::Play
            },
            "Start or pause the live metro 450 & DSP audio clock",
            (Intent::Neutral, false),
            cx,
        )
        .label(if is_running { "DSP: ON" } else { "DSP: OFF" })
        .latched(is_running)
        .on_click(cx.listener(|this, _, _, cx| {
            let next = !this.running.get();
            this.running.set(next);
            this.bang_lit.set(next);
            this.state.update(cx, |s, cx| {
                for edge in &mut s.edges {
                    if edge.color == Some(MAX_AUDIO_SIGNAL) || edge.color == Some(MAX_HOT_INLET) {
                        edge.animated = next;
                        edge.particle = next && edge.color == Some(MAX_AUDIO_SIGNAL);
                    }
                }
                cx.notify();
            });
            this.flow.update(cx, |_, cx| cx.notify());
            this.toast_message = if next {
                "DSP ON · metro 450 running".into()
            } else {
                "DSP OFF · patcher paused".into()
            };
            cx.notify();
        }));

        let bang_btn = action::toolbar_button(
            "max-manual-bang",
            IconName::Crosshair,
            "Send a manual bang pulse through counter → scale → cycle~",
            (Intent::Neutral, false),
            cx,
        )
        .label("Bang!")
        .on_click(cx.listener(|this, _, _, cx| {
            this.pulse_step(cx);
            let hz = this.freq_hz.get();
            this.toast_message = format!("Manual bang! → {hz:.1} Hz").into();
            cx.notify();
        }));

        let reset_btn = action::toolbar_button(
            "max-reset",
            IconName::RotateCcw,
            "Reset Max/MSP starter patcher",
            (Intent::Neutral, false),
            cx,
        )
        .label("Reset")
        .on_click(cx.listener(|this, _, _, cx| {
            this.reset(cx);
        }));

        Some(
            h_flex()
                .gap_1()
                .child(run_btn)
                .child(bang_btn)
                .child(reset_btn)
                .into_any_element(),
        )
    }

    fn status(&self, cx: &App) -> Option<SharedString> {
        Some(flow_status(&self.state, cx))
    }

    fn keys(&self) -> &'static [KeyHelp] {
        STANDARD_KEYS
    }

    fn reload(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.reset(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_number_arrival_survives_an_earlier_ignored_bang() {
        let nodes = vec![
            FlowNode::new("source", 0.0, 0.0),
            FlowNode::new("bang", 0.0, 0.0).node_type("max-bang"),
            FlowNode::new("number", 0.0, 0.0)
                .node_type("max-number")
                .label("17"),
            FlowNode::new("scale", 0.0, 0.0)
                .node_type("max-object")
                .label("scale 0 20 0 200"),
            FlowNode::new("cycle", 0.0, 0.0)
                .node_type("max-msp")
                .label("cycle~ 440"),
        ];
        let edges = vec![
            FlowEdge::new("first", "source", "bang"),
            FlowEdge::new("second", "source", "number"),
            FlowEdge::new("ignored", "bang", "scale"),
            FlowEdge::new("valid", "number", "scale"),
            FlowEdge::new("output", "scale", "cycle"),
        ];
        let mut state = FlowState::new(nodes, edges);
        send_patch_message(&mut state, "source", PatchMessage::Bang, &mut 0);
        assert_eq!(
            state.get_node(&"cycle".into()).unwrap().label.as_ref(),
            "cycle~ 170.0"
        );
    }

    #[test]
    fn preset_rewired_to_counter_persists_count_for_the_next_bang() {
        let (nodes, mut edges) = MaxPatcherSpace::initial_graph();
        edges.push(FlowEdge::new(
            "preset-counter",
            "max-msg-220",
            "max-counter",
        ));
        let mut state = FlowState::new(nodes, edges);
        let counter = Cell::new(0);
        send_counted_message(
            &mut state,
            "max-msg-220",
            PatchMessage::Number(220.0),
            &counter,
        );
        assert_eq!(counter.get(), 1);
        send_counted_message(&mut state, "max-bang", PatchMessage::Bang, &counter);
        assert_eq!(counter.get(), 2);
        assert_eq!(
            state.get_node(&"max-int".into()).unwrap().label.as_ref(),
            "2.0"
        );
    }

    #[test]
    fn patch_messages_follow_rewired_hot_inlets_and_stop_at_breaks() {
        let (nodes, edges) = MaxPatcherSpace::initial_graph();
        let mut state = FlowState::new(nodes, edges);
        let mut counter = 0;
        send_patch_message(&mut state, "max-bang", PatchMessage::Bang, &mut counter);
        assert_eq!(counter, 1);
        assert_eq!(
            state.get_node(&"max-cycle".into()).unwrap().label.as_ref(),
            "cycle~ 282.7"
        );
        state
            .edges
            .retain(|edge| edge.source.as_ref() != "max-bang");
        send_patch_message(&mut state, "max-bang", PatchMessage::Bang, &mut counter);
        assert_eq!(counter, 1);
        state
            .edges
            .push(FlowEdge::new("bypass", "max-bang", "max-counter").target_handle("in-1"));
        send_patch_message(&mut state, "max-bang", PatchMessage::Bang, &mut counter);
        assert_eq!(counter, 1, "cold inlets must not trigger counter");
        state.edges.last_mut().unwrap().target_handle = Some("in-0".into());
        send_patch_message(&mut state, "max-bang", PatchMessage::Bang, &mut counter);
        assert_eq!(counter, 2);
        state
            .edges
            .retain(|edge| edge.source.as_ref() != "max-msg-660");
        let before = state.get_node(&"max-cycle".into()).unwrap().label.clone();
        send_patch_message(
            &mut state,
            "max-msg-660",
            PatchMessage::Number(660.0),
            &mut counter,
        );
        assert_eq!(state.get_node(&"max-cycle".into()).unwrap().label, before);
        state
            .edges
            .push(FlowEdge::new("preset-bypass", "max-msg-660", "max-cycle"));
        send_patch_message(
            &mut state,
            "max-msg-660",
            PatchMessage::Number(660.0),
            &mut counter,
        );
        assert_eq!(
            state.get_node(&"max-cycle".into()).unwrap().label.as_ref(),
            "cycle~ 660.0"
        );
        state
            .edges
            .push(FlowEdge::new("control-feedback", "max-counter", "max-bang"));
        send_patch_message(&mut state, "max-metro", PatchMessage::Bang, &mut counter);
        assert_eq!(counter, 3, "feedback must process each node only once");
    }

    #[test]
    fn audio_meter_follows_actual_signal_path_including_bypass_and_cycles() {
        let (nodes, edges) = MaxPatcherSpace::initial_graph();
        let mut state = FlowState::new(nodes, edges);
        assert!((patch_signal(&state, "max-meter") - 0.35).abs() < 0.001);
        state
            .edges
            .retain(|edge| edge.source.as_ref() != "max-cycle");
        assert_eq!(patch_signal(&state, "max-meter"), 0.0);
        state
            .edges
            .push(FlowEdge::new("bypass", "max-cycle", "max-meter"));
        assert_eq!(patch_signal(&state, "max-meter"), 1.0);
        state
            .edges
            .push(FlowEdge::new("feedback", "max-mul", "max-mul"));
        assert_eq!(patch_signal(&state, "max-meter"), 1.0);
    }

    #[test]
    fn multi_inlet_max_object_distributes_handles_across_top_edge() {
        let (nodes, edges) = MaxPatcherSpace::initial_graph();
        let state = FlowState::new(nodes, edges);
        let p0 = state
            .find_handle_center(
                &"max-scale".into(),
                &Some("in-0".into()),
                HandlePosition::Top,
            )
            .unwrap();
        let p1 = state
            .find_handle_center(
                &"max-scale".into(),
                &Some("in-1".into()),
                HandlePosition::Top,
            )
            .unwrap();
        let p2 = state
            .find_handle_center(
                &"max-scale".into(),
                &Some("in-2".into()),
                HandlePosition::Top,
            )
            .unwrap();
        // 3 top inlets must sit at distinct increasing x positions along the top edge
        assert!(p0.0 < p1.0 && p1.0 < p2.0);
        assert_eq!(p0.1, p1.1);
        assert_eq!(p1.1, p2.1);

        let toggle_cord = state
            .edges
            .iter()
            .find(|e| e.id.as_ref() == "cord-toggle-metro")
            .expect("cord-toggle-metro");
        let tempo_cord = state
            .edges
            .iter()
            .find(|e| e.id.as_ref() == "cord-tempo-metro")
            .expect("cord-tempo-metro");
        let (_, _, (hot_x, _), _) =
            gpui_flow::edges::edge_endpoints(&state, toggle_cord).expect("hot endpoint");
        let (_, _, (cold_x, _), _) =
            gpui_flow::edges::edge_endpoints(&state, tempo_cord).expect("cold endpoint");
        assert!(
            hot_x < cold_x,
            "hot inlet cord ({hot_x}) should anchor left of cold inlet cord ({cold_x})"
        );
    }
}
