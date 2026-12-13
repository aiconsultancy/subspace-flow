//! Max Patcher Space: Cycling '74 Max / MSP-style visual programming patcher
//! built on `gpui-flow` with authentic object boxes, hot/cold/audio inlets,
//! message pills, bang buttons, toggles, live number/flonum boxes, MSP audio
//! `~` patchcords, and a live ticking `metro` → `counter` → `scale` → `cycle~`
//! → `*~` → `ezdac~` + `meter~` simulation.

use std::cell::Cell;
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

const MAX_SCALE_NOTES: &[f32] = &[220.0, 261.6, 293.7, 329.6, 392.0, 440.0, 523.3, 659.3];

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

/// Pure step computation for the live Max patcher (`counter 0 7` → musical frequency & meter level).
pub fn max_step_values(step: usize) -> (usize, f32, u8) {
    let idx = step % MAX_SCALE_NOTES.len();
    let freq = MAX_SCALE_NOTES[idx];
    // Normalized meter level 1..=8
    let level = (3 + ((idx * 3 + 2) % 6)) as u8;
    (idx, freq, level)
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
    meter_level: Rc<Cell<u8>>,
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
                .label("440.0 Hz")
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
        let next = self.step_count.get() + 1;
        let (idx, freq, level) = max_step_values(next);
        self.step_count.set(next);
        self.freq_hz.set(freq);
        self.meter_level.set(level);
        self.bang_lit.set(true);

        self.state.update(cx, |s, cx| {
            s.set_node_label(&"max-int".into(), format!("{idx}"));
            s.set_node_label(&"max-flonum".into(), format!("{freq:.1} Hz"));
            s.set_node_label(&"max-cycle".into(), format!("cycle~ {freq:.1}"));
            cx.notify();
        });
        self.flow.update(cx, |_, cx| cx.notify());
        cx.notify();
    }

    fn inject_freq(&mut self, freq: f32, cx: &mut Context<Self>) {
        self.freq_hz.set(freq);
        self.meter_level.set(6);
        self.bang_lit.set(true);
        self.state.update(cx, |s, cx| {
            s.set_node_label(&"max-flonum".into(), format!("{freq:.1} Hz"));
            s.set_node_label(&"max-cycle".into(), format!("cycle~ {freq:.1}"));
            cx.notify();
        });
        self.flow.update(cx, |_, cx| cx.notify());
        self.toast_message = format!("Sent message {freq:.1} → cycle~").into();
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
        self.meter_level.set(5);
        self.running.set(true);
        self.next_id = 1;
        self.state.update(cx, |s, cx| {
            s.push_undo();
            s.set_nodes(nodes);
            s.set_edges(edges);
            s.fit_view(48.0, DEFAULT_FIT_WIDTH - 220.0, DEFAULT_FIT_HEIGHT);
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
                                .child(div().text_xs().text_color(tokens.muted).child(tpl.subtitle())),
                        ),
                )
        });

        let freq_presets = h_flex().gap_1().children([220.0f32, 440.0, 660.0].into_iter().map(|hz| {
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
    let w = node
        .width
        .or_else(|| node.measured_width.map(|p| p.as_f32()))
        .unwrap_or(140.0);
    let h = node
        .height
        .or_else(|| node.measured_height.map(|p| p.as_f32()))
        .unwrap_or(38.0);
    let border = if node.selected {
        rgb(0x3b82f6)
    } else if is_msp {
        rgb(MAX_AUDIO_SIGNAL)
    } else {
        rgb(MAX_BORDER)
    };

    v_flex()
        .w(px(w))
        .h(px(h))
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
    let w = node
        .width
        .or_else(|| node.measured_width.map(|p| p.as_f32()))
        .unwrap_or(68.0);
    let h = node
        .height
        .or_else(|| node.measured_height.map(|p| p.as_f32()))
        .unwrap_or(32.0);
    div()
        .w(px(w))
        .h(px(h))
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
    let ring_border = if lit {
        rgb(0xfdba74)
    } else {
        rgb(0x94a3b8)
    };
    div()
        .w(px(46.0))
        .h(px(46.0))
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
        .w(px(46.0))
        .h(px(46.0))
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
    let w = node
        .width
        .or_else(|| node.measured_width.map(|p| p.as_f32()))
        .unwrap_or(84.0);
    let h = node
        .height
        .or_else(|| node.measured_height.map(|p| p.as_f32()))
        .unwrap_or(32.0);
    h_flex()
        .w(px(w))
        .h(px(h))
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
        .w(px(72.0))
        .h(px(62.0))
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
        .child(
            div()
                .text_xs()
                .text_color(rgb(0x94a3b8))
                .child("ezdac~"),
        )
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
        div()
            .flex_1()
            .h(px(14.0))
            .rounded(px(2.0))
            .bg(rgb(color))
    });

    v_flex()
        .w(px(152.0))
        .h(px(52.0))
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
            "Top-to-bottom patcher with hot (orange) & cold (blue) inlets, yellow MSP audio (~) cords, clickable message boxes, and a live metro clock.",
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
    const DESCRIPTION: &'static str =
        "Cycling '74 Max / MSP-style visual patcher with hot/cold inlets, bang/toggle widgets, and audio (~) cords";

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
        let meter_level = Rc::new(Cell::new(6u8));

        let run_toggle = running.clone();
        let bang_flag = bang_lit.clone();
        let run_dac = running.clone();
        let run_meter = running.clone();
        let level_meter = meter_level.clone();

        let flow = cx.new(|cx| {
            FlowGraph::new(state.clone(), cx)
                .bg_pattern(BackgroundPattern::Dots)
                .no_node_chrome()
                .node_renderer("max-object", |node, _w, _cx| render_max_object_box(node, false))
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
                .node_renderer("max-dac", move |node, _w, _cx| {
                    render_max_dac(node, run_dac.get())
                })
                .node_renderer("max-meter", move |node, _w, _cx| {
                    render_max_meter(node, level_meter.get(), run_meter.get())
                })
                .default_renderer(|node, _w, _cx| render_max_object_box(node, false))
                .node_toolbar(|node, state, _w, cx| render_node_toolbar(node, state, cx))
                .context_menu(|menu, state, _w, cx| render_context_menu(menu, state, cx))
        });

        let controls = cx.new(|_| {
            Controls::new(state.clone()).container_size(DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT)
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
                        this.pulse_step(cx);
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
            meter_level,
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
    fn max_step_values_cycles_musical_scale_and_meter() {
        let (idx0, freq0, lvl0) = max_step_values(0);
        let (idx5, freq5, lvl5) = max_step_values(5);
        let (idx8, freq8, _) = max_step_values(8);
        assert_eq!(idx0, 0);
        assert_eq!(freq0, 220.0);
        assert_eq!(idx5, 5);
        assert_eq!(freq5, 440.0);
        assert_eq!(idx8, 0);
        assert_eq!(freq8, 220.0);
        assert!((1..=8).contains(&lvl0));
        assert!((1..=8).contains(&lvl5));
    }

    #[test]
    fn multi_inlet_max_object_distributes_handles_across_top_edge() {
        let (nodes, edges) = MaxPatcherSpace::initial_graph();
        let state = FlowState::new(nodes, edges);
        let p0 = state
            .find_handle_center(&"max-scale".into(), &Some("in-0".into()), HandlePosition::Top)
            .unwrap();
        let p1 = state
            .find_handle_center(&"max-scale".into(), &Some("in-1".into()), HandlePosition::Top)
            .unwrap();
        let p2 = state
            .find_handle_center(&"max-scale".into(), &Some("in-2".into()), HandlePosition::Top)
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
