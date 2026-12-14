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
    BackgroundPattern, Controls, EdgeType, FlowEdge, FlowNode, FlowState, HandleDef,
    HandlePosition, MarkerType,
};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, EventEmitter, FocusHandle, Focusable,
    FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, rgb, rgba,
};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp, Tokens};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    DEFAULT_FIT_HEIGHT, DEFAULT_FIT_WIDTH, FlowSpaceCore, STANDARD_KEYS, canvas_shell,
    dashboard_key_context, flow_status, info_banner, render_context_menu, render_node_toolbar, tb,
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

    fn meta(self) -> (&'static str, &'static str, &'static str, u32) {
        match self {
            Self::Object => ("obj", "object", "Control box (hot + cold)", MAX_COLD_INLET),
            Self::Message => ("msg", "message", "Clickable message pill", MAX_COLD_INLET),
            Self::Bang => (
                "bang",
                "bang (button)",
                "Pulse trigger widget",
                MAX_HOT_INLET,
            ),
            Self::Toggle => ("toggle", "toggle", "On/Off latch box", MAX_HOT_INLET),
            Self::Number => ("num", "flonum", "Live numeric readout", MAX_COLD_INLET),
            Self::CycleTilde => (
                "cycle",
                "cycle~ 440",
                "MSP sine oscillator (~)",
                MAX_AUDIO_SIGNAL,
            ),
            Self::DacTilde => ("dac", "ezdac~", "Stereo audio output (~)", MAX_AUDIO_SIGNAL),
        }
    }
}

fn max_node(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    kind: &str,
    pos: (f32, f32),
    size: (f32, f32),
    ins: &[(&str, u32)],
    outs: &[(&str, u32)],
) -> FlowNode {
    let mut handles = Vec::with_capacity(ins.len() + outs.len());
    for &(hid, color) in ins {
        handles.push(HandleDef::target(HandlePosition::Top).id(hid).color(color));
    }
    for &(hid, color) in outs {
        handles.push(
            HandleDef::source(HandlePosition::Bottom)
                .id(hid)
                .color(color),
        );
    }
    FlowNode::new(id, pos.0, pos.1)
        .label(label)
        .node_type(kind)
        .size(size.0, size.1)
        .handles(handles)
}

#[derive(Clone, Copy)]
enum CordStyle {
    Bezier(f32),
    Straight,
    StraightAnim,
    HotStep,
    Audio,
    AudioMeter,
}

fn max_cord(id: &str, src: &str, dst: &str, dst_h: &str, style: CordStyle) -> FlowEdge {
    let base = FlowEdge::new(id, src, dst)
        .source_handle("out-0")
        .target_handle(dst_h)
        .marker_end(MarkerType::None);
    let bezier = EdgeType::Bezier { curvature: 0.25 };
    match style {
        CordStyle::Bezier(w) => base
            .edge_type(bezier)
            .color(MAX_CONTROL_CORD)
            .stroke_width(w),
        CordStyle::Straight | CordStyle::StraightAnim => {
            let animated = match style {
                CordStyle::StraightAnim => true,
                CordStyle::Straight
                | CordStyle::Bezier(_)
                | CordStyle::HotStep
                | CordStyle::Audio
                | CordStyle::AudioMeter => false,
            };
            base.edge_type(EdgeType::Straight)
                .color(MAX_CONTROL_CORD)
                .stroke_width(2.0)
                .animated(animated)
        }
        CordStyle::HotStep => base
            .edge_type(EdgeType::SmoothStep {
                border_radius: 10.0,
                offset: 24.0,
            })
            .color(MAX_HOT_INLET)
            .stroke_width(2.0)
            .animated(true),
        CordStyle::Audio | CordStyle::AudioMeter => {
            let (width, particle) = match style {
                CordStyle::Audio => (2.8, true),
                CordStyle::AudioMeter
                | CordStyle::Bezier(_)
                | CordStyle::Straight
                | CordStyle::StraightAnim
                | CordStyle::HotStep => (2.6, false),
            };
            base.edge_type(bezier)
                .color(MAX_AUDIO_SIGNAL)
                .stroke_width(width)
                .dashed(true)
                .animated(true)
                .particle(particle)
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
    core: FlowSpaceCore,
    running: Rc<Cell<bool>>,
    bang_lit: Rc<Cell<bool>>,
    step_count: Rc<Cell<usize>>,
    freq_hz: Rc<Cell<f32>>,
    next_id: usize,
    toast_message: SharedString,
}

impl MaxPatcherSpace {
    fn initial_graph() -> (Vec<FlowNode>, Vec<FlowEdge>) {
        use CordStyle::*;
        const H: u32 = MAX_HOT_INLET;
        const C: u32 = MAX_COLD_INLET;
        const A: u32 = MAX_AUDIO_SIGNAL;
        type Ports = &'static [(&'static str, u32)];
        const NO: Ports = &[];
        const OH: Ports = &[("out-0", H)];
        const OC: Ports = &[("out-0", C)];
        const OA: Ports = &[("out-0", A)];
        const IH: Ports = &[("in-0", H)];
        const IHC: Ports = &[("in-0", H), ("in-1", C)];
        const IHCC: Ports = &[("in-0", H), ("in-1", C), ("in-2", C)];
        const IAC: Ports = &[("in-0", A), ("in-1", C)];
        const ILR: Ports = &[("in-l", A), ("in-r", A)];
        const IA: Ports = &[("in-0", A)];

        let node_specs: &[(&str, &str, &str, [f32; 4], Ports, Ports)] = &[
            ("toggle", "toggle", "toggle", [110., 42., 46., 46.], NO, OH),
            ("tempo-msg", "450", "message", [210., 48., 68., 32.], NO, OC),
            (
                "metro",
                "metro 450",
                "object",
                [100., 108., 142., 38.],
                IHC,
                OH,
            ),
            ("bang", "bang", "bang", [110., 184., 46., 46.], IH, OH),
            (
                "counter",
                "counter 0 7",
                "object",
                [94., 268., 156., 38.],
                IHCC,
                OH,
            ),
            ("int", "0", "number", [112., 344., 76., 32.], IH, OH),
            (
                "scale",
                "scale 0 7 220 659",
                "object",
                [92., 414., 196., 38.],
                IHCC,
                OH,
            ),
            // Right column: preset messages → flonum → cycle~ → *~ → ezdac~ + meter~
            ("msg-220", "220.", "message", [390., 46., 64., 32.], NO, OH),
            ("msg-440", "440.", "message", [472., 46., 64., 32.], NO, OH),
            ("msg-660", "660.", "message", [554., 46., 64., 32.], NO, OH),
            ("flonum", "440.0", "flonum", [426., 128., 118., 34.], IH, OH),
            (
                "cycle",
                "cycle~ 440.",
                "msp",
                [418., 206., 148., 40.],
                IHC,
                OA,
            ),
            (
                "gain-num",
                "0.35",
                "message",
                [596., 210., 64., 32.],
                NO,
                OC,
            ),
            ("mul", "*~ 0.35", "msp", [432., 294., 134., 40.], IAC, OA),
            ("dac", "ezdac~", "dac", [412., 392., 72., 62.], ILR, NO),
            ("meter", "meter~", "meter", [516., 396., 152., 52.], IA, NO),
        ];
        let nodes = node_specs
            .iter()
            .map(|&(id, lbl, kind, [x, y, w, h], ins, outs)| {
                max_node(
                    format!("max-{id}"),
                    lbl,
                    &format!("max-{kind}"),
                    (x, y),
                    (w, h),
                    ins,
                    outs,
                )
            })
            .collect();

        let cord_specs: &[(&str, &str, &str, &str, CordStyle)] = &[
            ("toggle-metro", "toggle", "metro", "in-0", Bezier(2.0)),
            ("tempo-metro", "tempo-msg", "metro", "in-1", Bezier(2.0)),
            ("metro-bang", "metro", "bang", "in-0", StraightAnim),
            ("bang-counter", "bang", "counter", "in-0", Straight),
            ("counter-int", "counter", "int", "in-0", Straight),
            ("int-scale", "int", "scale", "in-0", Straight),
            ("scale-flonum", "scale", "flonum", "in-0", HotStep),
            ("220-flonum", "msg-220", "flonum", "in-0", Bezier(1.8)),
            ("440-flonum", "msg-440", "flonum", "in-0", Bezier(1.8)),
            ("660-flonum", "msg-660", "flonum", "in-0", Bezier(1.8)),
            ("flonum-cycle", "flonum", "cycle", "in-0", Straight),
            ("gain-mul", "gain-num", "mul", "in-1", Bezier(1.8)),
            ("cycle-mul", "cycle", "mul", "in-0", Audio),
            ("mul-dac-l", "mul", "dac", "in-l", Audio),
            ("mul-dac-r", "mul", "dac", "in-r", Audio),
            ("mul-meter", "mul", "meter", "in-0", AudioMeter),
        ];
        let edges = cord_specs
            .iter()
            .map(|&(id, src, dst, h, style)| {
                max_cord(
                    &format!("cord-{id}"),
                    &format!("max-{src}"),
                    &format!("max-{dst}"),
                    h,
                    style,
                )
            })
            .collect();

        (nodes, edges)
    }

    fn dispatch_message(&mut self, source: &str, msg: PatchMessage, cx: &mut Context<Self>) {
        self.core.state.update(cx, |s, cx| {
            send_counted_message(s, source, msg, &self.step_count);
            if let Some(freq) = s
                .get_node(&"max-cycle".into())
                .and_then(|node| node.label.split_whitespace().nth(1)?.parse::<f32>().ok())
            {
                self.freq_hz.set(freq);
            }
            cx.notify();
        });
        self.core.flow.update(cx, |_, cx| cx.notify());
    }

    fn pulse_step(&mut self, cx: &mut Context<Self>) {
        self.pulse_from("max-bang", cx);
    }

    fn pulse_from(&mut self, source: &str, cx: &mut Context<Self>) {
        self.bang_lit.set(true);
        self.dispatch_message(source, PatchMessage::Bang, cx);
        cx.notify();
    }

    fn inject_freq(&mut self, freq: f32, cx: &mut Context<Self>) {
        let source = format!("max-msg-{freq:.0}");
        let Some(freq) = self
            .core
            .state
            .read(cx)
            .get_node(&source.clone().into())
            .and_then(|node| node.label.parse::<f32>().ok())
        else {
            self.toast_message = "Preset message is missing or is not numeric".into();
            cx.notify();
            return;
        };
        self.dispatch_message(&source, PatchMessage::Number(freq), cx);
        self.toast_message = format!("Sent {freq:.1} through preset's current patch cords").into();
        cx.notify();
    }

    fn spawn_object(&mut self, tpl: MaxTemplate, cx: &mut Context<Self>) {
        let id_num = self.next_id;
        self.next_id += 1;
        let pos = (
            280.0 + ((id_num % 3) as f32) * 145.0,
            310.0 + (((id_num / 3) % 2) as f32) * 70.0,
        );
        let id = format!("max-new-{id_num}");
        let in_h: &[(&str, u32)] = &[("in-0", MAX_HOT_INLET)];
        let in_hc: &[(&str, u32)] = &[("in-0", MAX_HOT_INLET), ("in-1", MAX_COLD_INLET)];
        let out_h: &[(&str, u32)] = &[("out-0", MAX_HOT_INLET)];

        let node = match tpl {
            MaxTemplate::Object => max_node(
                id,
                format!("+ {id_num}"),
                "max-object",
                pos,
                (110.0, 38.0),
                in_hc,
                out_h,
            ),
            MaxTemplate::Message => {
                max_node(id, "bang", "max-message", pos, (72.0, 32.0), in_h, out_h)
            }
            MaxTemplate::Bang => max_node(id, "bang", "max-bang", pos, (46.0, 46.0), in_h, out_h),
            MaxTemplate::Toggle => {
                max_node(id, "toggle", "max-toggle", pos, (46.0, 46.0), in_h, out_h)
            }
            MaxTemplate::Number => {
                max_node(id, "0.00", "max-flonum", pos, (92.0, 34.0), in_h, out_h)
            }
            MaxTemplate::CycleTilde => max_node(
                id,
                "cycle~ 440.",
                "max-msp",
                pos,
                (144.0, 40.0),
                in_hc,
                &[("out-0", MAX_AUDIO_SIGNAL)],
            ),
            MaxTemplate::DacTilde => max_node(
                id,
                "ezdac~",
                "max-dac",
                pos,
                (72.0, 62.0),
                &[("in-l", MAX_AUDIO_SIGNAL), ("in-r", MAX_AUDIO_SIGNAL)],
                &[],
            ),
        };

        self.core.state.update(cx, |s, cx| {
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
        let (_, title, _, _) = tpl.meta();
        self.toast_message = format!("Added [{title}] to patcher").into();
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        let (nodes, edges) = Self::initial_graph();
        self.step_count.set(0);
        self.freq_hz.set(440.0);
        self.running.set(true);
        self.next_id = 1;
        self.core.state.update(cx, |s, cx| {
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
            let (slug, title, subtitle, badge_color) = tpl.meta();
            div()
                .id(SharedString::from(format!("max-tpl-{slug}")))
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
                                .bg(rgb(badge_color)),
                        )
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(tokens.fg_strong)
                                        .child(title),
                                )
                                .child(div().text_xs().text_color(tokens.muted).child(subtitle)),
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

fn max_box(node: &FlowNode, radius: f32, bg: u32, border: u32) -> Div {
    div()
        .size_full()
        .overflow_hidden()
        .rounded(px(radius))
        .bg(rgb(bg))
        .border_1()
        .border_color(if node.selected {
            rgb(0x3b82f6)
        } else {
            rgb(border)
        })
}

fn render_max_object_box(node: &FlowNode, is_msp: bool) -> AnyElement {
    let border = if is_msp { MAX_AUDIO_SIGNAL } else { MAX_BORDER };
    max_box(node, 2.0, MAX_BOX_BG, border)
        .flex()
        .flex_col()
        .shadow_sm()
        .justify_between()
        .child(div().w_full().h(px(4.0)).bg(rgb(MAX_RAIL_BG)))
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
        .child(div().w_full().h(px(4.0)).bg(rgb(MAX_RAIL_BG)))
        .into_any_element()
}

fn render_max_message(node: &FlowNode) -> AnyElement {
    max_box(node, 10.0, MAX_MSG_BG, 0x64748b)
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
    let (ring_bg, ring_border) = if lit {
        (MAX_HOT_INLET, 0xfdba74)
    } else {
        (MAX_RAIL_BG, 0x94a3b8)
    };
    max_box(node, 4.0, MAX_BOX_BG, MAX_BORDER)
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .size(px(28.0))
                .rounded_full()
                .bg(rgb(ring_bg))
                .border_2()
                .border_color(rgb(ring_border)),
        )
        .into_any_element()
}

fn render_max_toggle(node: &FlowNode, on: bool) -> AnyElement {
    let border = if on { MAX_HOT_INLET } else { MAX_BORDER };
    let text = if on { MAX_HOT_INLET } else { 0x475569 };
    max_box(node, 4.0, MAX_BOX_BG, border)
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .text_lg()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(text))
                .child("×"),
        )
        .into_any_element()
}

fn render_max_number(node: &FlowNode, is_float: bool) -> AnyElement {
    let (border, arrow) = if is_float {
        (MAX_HOT_INLET, MAX_HOT_INLET)
    } else {
        (MAX_BORDER, MAX_COLD_INLET)
    };
    max_box(node, 3.0, MAX_RAIL_BG, border)
        .flex()
        .px(px(8.0))
        .gap_1p5()
        .items_center()
        .child(div().text_xs().text_color(rgb(arrow)).child("▸"))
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
    let (border, fg, label) = if active {
        (MAX_AUDIO_SIGNAL, MAX_AUDIO_SIGNAL, "DAC ON")
    } else {
        (MAX_BORDER, 0x64748b, "DAC OFF")
    };
    max_box(node, 6.0, MAX_BOX_BG, border)
        .border_2()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_0p5()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(fg))
                .child(label),
        )
        .child(div().text_xs().text_color(rgb(0x94a3b8)).child("ezdac~"))
        .into_any_element()
}

fn render_max_meter(node: &FlowNode, level: u8, active: bool) -> AnyElement {
    let active_segs = if active { level } else { 0 };
    let leds = (0..8u8).map(|i| {
        let color = if i >= active_segs {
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

    max_box(node, 4.0, MAX_RAIL_BG, MAX_BORDER)
        .flex()
        .flex_col()
        .p(px(8.0))
        .gap_1()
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

impl EventEmitter<DashboardEvent> for MaxPatcherSpace {}

impl Focusable for MaxPatcherSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.core.focus.clone()
    }
}

impl Render for MaxPatcherSpace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = self.core.sync_theme(cx);
        let banner = info_banner(
            "Cycling '74 Max / MSP Patcher",
            "Simulation · no audio · 450 ms clock. Hot control and audio/gain cords are live; other cold inlets are not simulated.",
            &tokens,
        );

        h_flex()
            .key_context(dashboard_key_context(cx.platform_info().os, Self::ID))
            .track_focus(&self.core.focus)
            .size_full()
            .min_h_0()
            .bg(tokens.bg)
            .child(self.render_palette(&tokens, cx))
            .child(canvas_shell(
                self.core.flow.clone(),
                self.core.controls.clone(),
                self.core.minimap.clone(),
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
        let running = Rc::new(Cell::new(true));
        let bang_lit = Rc::new(Cell::new(true));
        let step_count = Rc::new(Cell::new(5usize));
        let freq_hz = Rc::new(Cell::new(440.0f32));

        let (run_toggle, bang_flag, run_dac, run_meter) = (
            running.clone(),
            bang_lit.clone(),
            running.clone(),
            running.clone(),
        );

        let mut core = FlowSpaceCore::new(
            nodes,
            edges,
            |s| s.fit_view(48.0, DEFAULT_FIT_WIDTH - 220.0, DEFAULT_FIT_HEIGHT),
            move |graph, state| {
                let (state_dac, state_meter) = (state.clone(), state.clone());
                graph
                    .bg_pattern(BackgroundPattern::Dots)
                    .no_node_chrome()
                    .node_renderer("max-object", |n, _, _| render_max_object_box(n, false))
                    .node_renderer("max-msp", |n, _, _| render_max_object_box(n, true))
                    .node_renderer("max-message", |n, _, _| render_max_message(n))
                    .node_renderer("max-bang", move |n, _, _| {
                        render_max_bang(n, bang_flag.get())
                    })
                    .node_renderer("max-toggle", move |n, _, _| {
                        render_max_toggle(n, run_toggle.get())
                    })
                    .node_renderer("max-number", |n, _, _| render_max_number(n, false))
                    .node_renderer("max-flonum", |n, _, _| render_max_number(n, true))
                    .node_renderer("max-dac", move |n, _, cx| {
                        render_max_dac(
                            n,
                            run_dac.get() && patch_signal(state_dac.read(cx), &n.id) > 0.0,
                        )
                    })
                    .node_renderer("max-meter", move |n, _, cx| {
                        let signal = patch_signal(state_meter.read(cx), &n.id);
                        render_max_meter(
                            n,
                            (signal.abs() * 8.0).ceil().clamp(0.0, 8.0) as u8,
                            run_meter.get() && signal != 0.0,
                        )
                    })
                    .default_renderer(|n, _, _| render_max_object_box(n, false))
                    .node_toolbar(|n, s, _, cx| render_node_toolbar(n, s, cx))
                    .context_menu(|m, s, _, cx| render_context_menu(m, s, cx))
            },
            cx,
        );
        core.controls = cx.new(|_| {
            Controls::new(core.state.clone())
                .container_size(DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT)
                .fit_on_mount(48.0)
        });

        // Live 450ms metro clock driving the patcher
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(450))
                    .await;
                let keep_going = weak.update(cx, |this, cx| {
                    if !this.running.get() {
                        return;
                    }
                    let state = this.core.state.read(cx);
                    let connected = state.edges.iter().any(|edge| {
                        edge.source.as_ref() == "max-toggle"
                            && edge.target.as_ref() == "max-metro"
                            && edge.source_handle.as_deref().unwrap_or("out-0") == "out-0"
                            && edge.target_handle.as_deref().unwrap_or("in-0") == "in-0"
                            && state.get_node(&edge.source).is_some()
                            && state.get_node(&edge.target).is_some()
                    });
                    if connected {
                        this.pulse_from("max-metro", cx);
                    }
                });
                if keep_going.is_err() {
                    break;
                }
            }
        })
        .detach();

        Self {
            core,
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
        let run_btn = tb(
            "max-run",
            if is_running {
                IconName::Pause
            } else {
                IconName::Play
            },
            if is_running { "DSP: ON" } else { "DSP: OFF" },
            "Start or pause the live metro 450 & DSP audio clock",
            is_running,
            |this: &mut Self, cx| {
                let next = !this.running.get();
                this.running.set(next);
                this.bang_lit.set(next);
                this.core.state.update(cx, |s, cx| {
                    for edge in &mut s.edges {
                        if edge.color == Some(MAX_AUDIO_SIGNAL) || edge.color == Some(MAX_HOT_INLET)
                        {
                            edge.animated = next;
                            edge.particle = next && edge.color == Some(MAX_AUDIO_SIGNAL);
                        }
                    }
                    cx.notify();
                });
                this.core.flow.update(cx, |_, cx| cx.notify());
                this.toast_message = if next {
                    "DSP ON · metro 450 running".into()
                } else {
                    "DSP OFF · patcher paused".into()
                };
                cx.notify();
            },
            cx,
        );

        let bang_btn = tb(
            "max-manual-bang",
            IconName::Crosshair,
            "Bang!",
            "Send a manual bang pulse through counter → scale → cycle~",
            false,
            |this: &mut Self, cx| {
                this.pulse_step(cx);
                let hz = this.freq_hz.get();
                this.toast_message = format!("Manual bang! → {hz:.1} Hz").into();
                cx.notify();
            },
            cx,
        );
        let reset_btn = tb(
            "max-reset",
            IconName::RotateCcw,
            "Reset",
            "Reset Max/MSP starter patcher",
            false,
            |this: &mut Self, cx| this.reset(cx),
            cx,
        );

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
        Some(flow_status(&self.core.state, cx))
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
