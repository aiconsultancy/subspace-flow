//! Shared helpers for Spaces backed by `gpui-flow`: theme synchronization,
//! node cards, status summaries, canvas overlays, and standard keyboard help.

use gpui_flow::{
    BackgroundPattern, ContextMenuState, Controls, FlowEdge, FlowGraph, FlowNode, FlowPoint,
    FlowState, HandleDef, HandlePosition, HandleType, Minimap,
};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement as _, KeyContext, MouseButton, OperatingSystem,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px, rgb,
};
use subspace_framework::dashboard::action::{self, Intent};
use subspace_framework::dashboard::{DASHBOARD_CONTEXT, KeyHelp, Tokens};
use subspace_framework::lucide::IconName;

pub const DEFAULT_FIT_WIDTH: f32 = 1100.0;
pub const DEFAULT_FIT_HEIGHT: f32 = 700.0;
pub const DEFAULT_FIT_PADDING: f32 = 56.0;

pub const ACCENT_BLUE: u32 = 0x3b82f6;
pub const ACCENT_EMERALD: u32 = 0x10b981;
pub const ACCENT_VIOLET: u32 = 0x8b5cf6;
pub const ACCENT_AMBER: u32 = 0xf59e0b;
pub const ACCENT_ROSE: u32 = 0xf43f5e;
pub const ACCENT_CYAN: u32 = 0x06b6d4;

pub const STANDARD_KEYS: &[KeyHelp] = &[
    KeyHelp::new("Click", "Select a node"),
    KeyHelp::new("Cmd+Click", "Toggle multi-selection"),
    KeyHelp::new("Shift+Drag", "Box-select nodes"),
    KeyHelp::new("Cmd+A", "Select all nodes"),
    KeyHelp::new(
        "Tab / Shift+Tab",
        "Cycle visible keyboard focus across nodes & edges",
    ),
    KeyHelp::new("Enter / Space", "Toggle selection on focused element"),
    KeyHelp::new("Arrows / Shift+Arrows", "Nudge selected nodes (8px / 24px)"),
    KeyHelp::new(
        "Cmd+C / Cmd+V / Cmd+D",
        "Copy / Paste / Duplicate selection",
    ),
    KeyHelp::new("Delete / Backspace", "Remove selected nodes and edges"),
    KeyHelp::new("Cmd+Z / Cmd+Shift+Z", "Undo / Redo"),
    KeyHelp::new("Shift+H", "Reveal the last offscreen undo or redo"),
    KeyHelp::new(
        "Hold T",
        "Trace dependencies · ← / → follows a link, Shift takes the last branch",
    ),
    KeyHelp::new("Shift+M", "Toggle reduced motion"),
    KeyHelp::new("Scroll / Drag", "Pan the canvas"),
    KeyHelp::new("Cmd+Scroll / Pinch", "Zoom toward cursor"),
    KeyHelp::new("Cmd+R", "Reset example graph"),
];

pub fn hsla_to_u32(color: Hsla) -> u32 {
    let rgba = color.to_rgb();
    let r = (rgba.r.clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (rgba.g.clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (rgba.b.clamp(0.0, 1.0) * 255.0).round() as u32;
    (r << 16) | (g << 8) | b
}

// Some themes use their accent as the strong foreground, even when it is
// too pale for small text on cards. Keep the accent for rails and swatches.
pub fn flow_tokens(cx: &App) -> Tokens {
    let mut tokens = Tokens::current(cx);
    let pane = hsla_to_u32(tokens.pane);
    let readable = |ink| gpui_flow::contrast_ratio(hsla_to_u32(ink), pane) >= 4.5;
    if !readable(tokens.fg) {
        tokens.fg = rgb(gpui_flow::readable_ink(pane)).into();
    }
    if !readable(tokens.fg_strong) {
        tokens.fg_strong = tokens.fg;
    }
    if !readable(tokens.muted) {
        tokens.muted = tokens.fg;
    }
    tokens
}

pub fn sync_flow_theme(
    flow: &Entity<FlowGraph>,
    controls: &Entity<Controls>,
    minimap: &Entity<Minimap>,
    cx: &mut App,
) -> Tokens {
    let tokens = flow_tokens(cx);
    let bg = hsla_to_u32(tokens.bg);
    let grid = hsla_to_u32(tokens.line);
    let node_bg = hsla_to_u32(tokens.pane);
    let node_border = hsla_to_u32(tokens.line);
    flow.update(cx, |graph, _| {
        graph.set_theme_colors(bg, grid, node_bg, node_border);
    });
    let surface = hsla_to_u32(tokens.surface);
    let fg = hsla_to_u32(tokens.fg);
    let hover = hsla_to_u32(tokens.button_hover);
    let accent = hsla_to_u32(tokens.accent);
    controls.update(cx, |ctrl, _| {
        ctrl.set_theme_colors(surface, node_border, fg, hover, accent);
    });
    minimap.update(cx, |mm, _| {
        mm.set_theme_colors(surface, node_border);
    });
    tokens
}

pub fn dashboard_key_context(os: OperatingSystem, id: &'static str) -> KeyContext {
    let mut context = KeyContext::new_with_defaults(os);
    context.add(DASHBOARD_CONTEXT);
    context.add(id);
    context
}

/// Shared GPUI entity bundle for a flow-backed Space: focus handle, state,
/// graph view, zoom controls, and minimap.
pub struct FlowSpaceCore {
    pub focus: FocusHandle,
    pub state: Entity<FlowState>,
    pub flow: Entity<FlowGraph>,
    pub controls: Entity<Controls>,
    pub minimap: Entity<Minimap>,
}

impl FlowSpaceCore {
    pub fn new<V: 'static>(
        nodes: Vec<FlowNode>,
        edges: Vec<FlowEdge>,
        init_state: impl FnOnce(&mut FlowState),
        build_graph: impl FnOnce(FlowGraph, &Entity<FlowState>) -> FlowGraph,
        cx: &mut Context<V>,
    ) -> Self {
        let state = cx.new(|_| {
            let mut flow_state = FlowState::new(nodes, edges);
            flow_state.min_zoom = 0.25;
            init_state(&mut flow_state);
            flow_state
        });
        let flow = cx.new(|cx| build_graph(FlowGraph::new(state.clone(), cx), &state));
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
        }
    }

    pub fn new_fit<V: 'static>(
        nodes: Vec<FlowNode>,
        edges: Vec<FlowEdge>,
        build_graph: impl FnOnce(FlowGraph, &Entity<FlowState>) -> FlowGraph,
        cx: &mut Context<V>,
    ) -> Self {
        Self::new(
            nodes,
            edges,
            |s| s.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT),
            build_graph,
            cx,
        )
    }

    pub fn fit_default<V: 'static>(&self, cx: &mut Context<V>) {
        self.state.update(cx, |s, cx| {
            s.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT);
            cx.notify();
        });
        cx.notify();
    }

    pub fn sync_theme(&self, cx: &mut App) -> Tokens {
        sync_flow_theme(&self.flow, &self.controls, &self.minimap, cx)
    }

    pub fn render_canvas<V: 'static>(
        &self,
        id: &'static str,
        title: &str,
        detail: &str,
        right_panel: impl FnOnce(&Tokens, &mut Context<V>) -> Option<AnyElement>,
        cx: &mut Context<V>,
    ) -> Div {
        let tokens = self.sync_theme(cx);
        let banner = info_banner(title, detail, &tokens);
        let mut layout = h_flex()
            .key_context(dashboard_key_context(cx.platform_info().os, id))
            .track_focus(&self.focus)
            .size_full()
            .min_h_0()
            .bg(tokens.bg)
            .child(canvas_shell(
                self.flow.clone(),
                self.controls.clone(),
                self.minimap.clone(),
                Some(banner),
                &tokens,
            ));
        if let Some(panel) = right_panel(&tokens, cx) {
            layout = layout.child(panel);
        }
        layout
    }

    pub fn render_with_inspector<V: 'static>(
        &self,
        id: &'static str,
        title: &str,
        detail: &str,
        show_inspector: bool,
        cx: &mut Context<V>,
    ) -> Div {
        self.render_canvas(
            id,
            title,
            detail,
            |tokens, cx| {
                show_inspector.then(|| crate::inspector::render_inspector(&self.state, tokens, cx))
            },
            cx,
        )
    }

    pub fn reset_graph(&self, nodes: Vec<FlowNode>, edges: Vec<FlowEdge>, fit: bool, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.push_undo();
            state.set_nodes(nodes);
            state.set_edges(edges);
            if fit {
                state.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT);
            }
            cx.notify();
        });
    }

    pub fn status(&self, cx: &App) -> Option<SharedString> {
        Some(flow_status(&self.state, cx))
    }
}

/// Register a table of standard accent-card node renderers on a `FlowGraph`.
pub fn register_accent_renderers(
    mut graph: FlowGraph,
    specs: &[(&'static str, u32, &'static str, Option<&'static str>)],
) -> FlowGraph {
    for &(kind, accent, badge, subtitle) in specs {
        graph = graph.node_renderer(kind, move |node, _w, cx| {
            render_accent_node(node, accent, badge, subtitle, cx)
        });
    }
    graph
}

/// Declarative neutral toolbar button bound to a view listener.
pub fn tb<V: 'static>(
    id: &'static str,
    icon: IconName,
    label: impl Into<SharedString>,
    tip: impl Into<SharedString>,
    latched: bool,
    on_click: impl Fn(&mut V, &mut Context<V>) + 'static,
    cx: &mut Context<V>,
) -> AnyElement {
    let label = label.into();
    let mut btn = action::toolbar_button(id, icon, tip, (Intent::Neutral, false), cx)
        .latched(latched)
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)));
    if !label.is_empty() {
        btn = btn.label(label);
    }
    btn.into_any_element()
}

/// Declarative handle specification: `(type, position, optional id, optional max_connections)`.
pub type HandleSpec = (
    HandleType,
    HandlePosition,
    Option<&'static str>,
    Option<usize>,
);

pub const SRC_R: HandleSpec = (HandleType::Source, HandlePosition::Right, None, None);
pub const SRC_B: HandleSpec = (HandleType::Source, HandlePosition::Bottom, None, None);
pub const TGT_T: HandleSpec = (HandleType::Target, HandlePosition::Top, None, None);
pub const TGT_L: HandleSpec = (HandleType::Target, HandlePosition::Left, None, None);

/// Construct a sized, typed flow node from a `[x, y, w, h]` rectangle and declarative handles.
pub fn node_card(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    kind: &str,
    [x, y, w, h]: [f32; 4],
    handles: &[HandleSpec],
) -> FlowNode {
    let defs = handles
        .iter()
        .map(|&(ht, pos, hid, max)| {
            let mut h = match ht {
                HandleType::Source => HandleDef::source(pos),
                HandleType::Target => HandleDef::target(pos),
            };
            if let Some(hid) = hid {
                h = h.id(hid);
            }
            if let Some(max) = max {
                h = h.max_connections(max);
            }
            h
        })
        .collect();
    FlowNode::new(id, x, y)
        .label(label)
        .node_type(kind)
        .size(w, h)
        .handles(defs)
}

pub fn flow_status(state: &Entity<FlowState>, cx: &App) -> SharedString {
    let flow = state.read(cx);
    let nodes = flow.nodes.len();
    let edges = flow.edges.len();
    let selected = flow.nodes.iter().filter(|node| node.selected).count();
    let zoom = (flow.viewport.zoom * 100.0).round() as i32;
    if selected > 0 {
        format!("{nodes} nodes · {edges} edges · {selected} selected · {zoom}%").into()
    } else {
        format!("{nodes} nodes · {edges} edges · {zoom}%").into()
    }
}

pub fn next_pattern(pattern: BackgroundPattern) -> BackgroundPattern {
    match pattern {
        BackgroundPattern::Dots => BackgroundPattern::Lines,
        BackgroundPattern::Lines => BackgroundPattern::Cross,
        BackgroundPattern::Cross | BackgroundPattern::Ruled | BackgroundPattern::Plain => {
            BackgroundPattern::Dots
        }
    }
}

pub fn pattern_label(pattern: BackgroundPattern) -> &'static str {
    match pattern {
        BackgroundPattern::Dots => "Pattern: Dots",
        BackgroundPattern::Lines => "Pattern: Lines",
        BackgroundPattern::Cross => "Pattern: Cross",
        BackgroundPattern::Ruled => "Pattern: Ruled",
        BackgroundPattern::Plain => "Pattern: Plain",
    }
}

pub fn node_display_label(node: &FlowNode) -> String {
    if node.label.is_empty() {
        node.id.to_string()
    } else {
        node.label.to_string()
    }
}

/// Renders a crisp themed node card with a left accent stripe, category badge,
/// primary label, and optional muted subtitle.
pub fn render_accent_node(
    node: &FlowNode,
    accent: u32,
    category: &str,
    subtitle: Option<&str>,
    cx: &App,
) -> AnyElement {
    let tokens = flow_tokens(cx);
    let mut body = div()
        .flex()
        .flex_col()
        .min_w_0()
        .child(
            div()
                .text_size(px(9.0))
                .line_height(px(11.0))
                .text_color(tokens.muted)
                .font_weight(FontWeight::SEMIBOLD)
                .child(category.to_owned()),
        )
        .child(
            div()
                .text_size(px(12.0))
                .line_height(px(15.0))
                .truncate()
                .text_color(tokens.fg_strong)
                .font_weight(FontWeight::MEDIUM)
                .child(node_display_label(node)),
        );

    if let Some(sub) = subtitle {
        body = body.child(
            div()
                .text_size(px(10.0))
                .line_height(px(12.0))
                .truncate()
                .text_color(tokens.muted)
                .child(sub.to_owned()),
        );
    }

    node.card_style
        .render(tokens.pane, tokens.line, rgb(accent).into(), body)
        .into_any_element()
}

/// Renders the standard flow canvas shell with bottom-left zoom controls,
/// bottom-right minimap, and an optional measured header outside the canvas.
pub fn canvas_shell(
    flow: Entity<FlowGraph>,
    controls: Entity<Controls>,
    minimap: Entity<Minimap>,
    banner: Option<AnyElement>,
    tokens: &Tokens,
) -> Div {
    canvas_shell_with_chrome(flow, controls, minimap, banner, tokens, true)
}

/// Renders the standard flow canvas shell, mounting the corner chrome
/// (zoom controls and minimap) only when `show_chrome` is true.
pub fn canvas_shell_with_chrome(
    flow: Entity<FlowGraph>,
    controls: Entity<Controls>,
    minimap: Entity<Minimap>,
    banner: Option<AnyElement>,
    tokens: &Tokens,
    show_chrome: bool,
) -> Div {
    let mut root = div()
        .flex()
        .flex_col()
        .flex_1()
        .size_full()
        .min_w_0()
        .min_h_0()
        .overflow_hidden()
        .bg(tokens.bg);

    if let Some(overlay) = banner {
        root = root.child(
            div()
                .flex_shrink_0()
                .px(px(12.0))
                .py(px(8.0))
                .child(overlay),
        );
    }

    let mut canvas = div()
        .relative()
        .flex_1()
        .min_h_0()
        .overflow_hidden()
        .child(flow);
    if show_chrome {
        canvas = canvas
            .child(
                div()
                    .absolute()
                    .bottom(px(16.0))
                    .left(px(16.0))
                    .child(controls),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(16.0))
                    .right(px(16.0))
                    .child(minimap),
            );
    }
    root.child(canvas)
}

/// Compact supporting context above the unobstructed canvas.
pub fn info_banner(title: &str, detail: &str, tokens: &Tokens) -> AnyElement {
    div()
        .flex()
        .flex_wrap()
        .items_baseline()
        .gap_x(px(10.0))
        .gap_y(px(2.0))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tokens.fg_strong)
                .child(title.to_owned()),
        )
        .child(
            div()
                .text_xs()
                .text_color(tokens.muted)
                .child(detail.to_owned()),
        )
        .into_any_element()
}

/// Standard left or right sidebar container shared across Space palettes and inspectors.
pub fn sidebar_panel(width: f32, left: bool, tokens: &Tokens) -> Div {
    v_flex()
        .w(px(width))
        .h_full()
        .bg(tokens.sidebar)
        .when(left, |el| el.border_r_1())
        .when(!left, |el| el.border_l_1())
        .border_color(tokens.sidebar_line)
        .p(px(12.0))
        .gap_2()
}

/// Semibold uppercase/section heading used in Space sidebars and inspector panels.
pub fn sidebar_heading(title: impl Into<SharedString>, strong: bool, tokens: &Tokens) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(if strong {
            tokens.fg_strong
        } else {
            tokens.muted
        })
        .child(title.into())
}

/// Bottom-pinned status/toast footer inside a sidebar panel.
pub fn sidebar_footer_toast(message: SharedString, tokens: &Tokens) -> Div {
    div()
        .mt_auto()
        .pt_2()
        .border_t_1()
        .border_color(tokens.line)
        .text_xs()
        .text_color(tokens.muted)
        .child(message)
}

/// Advance a deterministic 64-bit LCG and return a uniform float in `[0.0, 1.0)`.
pub fn lcg_next_f32(seed: &mut u64, inc: u64) -> f32 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(inc);
    ((*seed >> 33) as f32) / (u32::MAX as f32)
}

fn floating_toolbar(py: f32, tokens: &Tokens) -> Div {
    h_flex()
        .items_center()
        .gap_1()
        .px(px(6.0))
        .py(px(py))
        .rounded(px(6.0))
        .bg(tokens.surface)
        .border_1()
        .border_color(tokens.line)
        .shadow_md()
}

fn toolbar_divider(height: f32, tokens: &Tokens) -> Div {
    div().w(px(1.0)).h(px(height)).bg(tokens.line)
}

/// Renders a React Flow-style floating `<NodeToolbar />` pill anchored above a
/// single selected node with Duplicate and Delete actions.
pub fn render_node_toolbar(node: &FlowNode, state: &Entity<FlowState>, cx: &mut App) -> AnyElement {
    if !state.read(cx).interactive {
        return div().into_any_element();
    }
    let tokens = flow_tokens(cx);
    let node_id = node.id.clone();
    let state_dup = state.clone();
    let state_del = state.clone();
    let dup_id = node_id.clone();
    let del_id = node_id.clone();
    let edges = &state.read(cx).edges;
    let can_bypass = node.deletable
        && edges.iter().any(|e| e.target == node.id)
        && edges.iter().any(|e| e.source == node.id);

    floating_toolbar(4.0, &tokens)
        .child(ReleaseActionButton {
            id: "node-tb-duplicate",
            label: "Duplicate".into(),
            ink: tokens.fg_strong,
            on_activate: Box::new(move |_, cx| {
                state_dup.update(cx, |s, cx| {
                    let Some(orig) = s.get_node(&dup_id).filter(|_| s.interactive).cloned() else {
                        return;
                    };
                    s.push_undo();
                    let new_id = s.unique_id(&format!("{}-copy", orig.id));
                    let mut cloned = orig;
                    cloned.id = new_id;
                    cloned.dragging = false;
                    cloned.position =
                        FlowPoint::new(cloned.position.x + 28.0, cloned.position.y + 28.0);
                    for n in &mut s.nodes {
                        n.selected = false;
                    }
                    for e in &mut s.edges {
                        e.selected = false;
                    }
                    s.focused_element = Some(gpui_flow::FocusedElement::Node(cloned.id.clone()));
                    cloned.selected = true;
                    s.nodes.push(cloned);
                    s.rebuild_lookup();
                    cx.notify();
                });
            }),
        })
        .children(can_bypass.then(|| toolbar_divider(14.0, &tokens)))
        .children(can_bypass.then(|| {
            let state_bypass = state.clone();
            let bypass_id = node.id.clone();
            ReleaseActionButton {
                id: "node-tb-bypass",
                label: "Bypass".into(),
                ink: tokens.fg_strong,
                on_activate: Box::new(move |_, cx| {
                    state_bypass.update(cx, |s, cx| {
                        if s.delete_node_reconnect(&bypass_id) {
                            cx.notify();
                        }
                    });
                }),
            }
        }))
        .children(node.deletable.then(|| toolbar_divider(14.0, &tokens)))
        .children(node.deletable.then(|| ReleaseActionButton {
            id: "node-tb-delete",
            label: "Delete".into(),
            ink: tokens.fg_strong,
            on_activate: Box::new(move |_, cx| {
                state_del.update(cx, |s, cx| {
                    if s.delete_node(&del_id) {
                        cx.notify();
                    }
                });
            }),
        }))
        .into_any_element()
}

struct ToolbarPress {
    armed: bool,
    focus: gpui_kit::FocusHandle,
}

#[derive(gpui_kit::IntoElement)]
struct ReleaseActionButton {
    id: &'static str,
    label: SharedString,
    ink: Hsla,
    on_activate: Box<dyn Fn(&mut gpui_kit::Window, &mut App)>,
}

impl gpui_kit::RenderOnce for ReleaseActionButton {
    fn render(self, window: &mut gpui_kit::Window, cx: &mut App) -> impl gpui_kit::IntoElement {
        let tokens = Tokens::current(cx);
        let press = window.use_keyed_state(self.id, cx, |_, cx| ToolbarPress {
            armed: false,
            focus: cx.focus_handle(),
        });
        let focus = press.read(cx).focus.clone();
        let press_down = press.clone();
        let press_escape = press.clone();
        div()
            .id(self.id)
            .role(gpui_kit::Role::Button)
            .aria_label(self.label.clone())
            .track_focus(&focus)
            .tab_stop(true)
            .cursor_pointer()
            .px(px(7.0))
            .py(px(2.0))
            .rounded(px(4.0))
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(self.ink)
            .hover(|s| s.bg(tokens.button_hover))
            .focus_visible(|s| s.bg(tokens.button_hover))
            .active(|s| s.bg(tokens.line))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.focus(&focus, cx);
                press_down.update(cx, |press, _| press.armed = true);
                cx.stop_propagation();
            })
            .on_key_down(move |event, _, cx| {
                if event.keystroke.key == "escape" {
                    press_escape.update(cx, |press, _| press.armed = false);
                    cx.stop_propagation();
                }
            })
            .on_click(move |event, window, cx| {
                let armed = press.update(cx, |press, _| std::mem::take(&mut press.armed));
                let native_activation = match event {
                    gpui_kit::ClickEvent::Keyboard(_) | gpui_kit::ClickEvent::Touch(_) => true,
                    gpui_kit::ClickEvent::Mouse(_) => false,
                };
                if armed || native_activation {
                    (self.on_activate)(window, cx);
                }
                cx.stop_propagation();
            })
            .child(self.label)
    }
}

/// Renders a floating Subspace-styled EdgeToolbar above a single selected edge
/// midpoint. All actions commit on release and undo as a single edit.
pub fn render_edge_toolbar(
    edge: &gpui_flow::FlowEdge,
    state: &Entity<FlowState>,
    cx: &mut App,
) -> AnyElement {
    edge_actions(edge, state, None, None, cx)
}

pub(crate) const ELBOW: gpui_flow::EdgeType = gpui_flow::EdgeType::Step { offset: 18. };
pub(crate) const BEND_OFFSET_PX: f32 = 24.;
pub(crate) const ARROW_HEAD: gpui_flow::MarkerType = gpui_flow::MarkerType::ArrowClosed;

pub(crate) const MARKER_CYCLE: [gpui_flow::MarkerType; 4] = [
    gpui_flow::MarkerType::None,
    gpui_flow::MarkerType::ArrowClosed,
    gpui_flow::MarkerType::ArrowOpen,
    gpui_flow::MarkerType::Diamond,
];

pub(crate) fn next_marker(current: gpui_flow::MarkerType) -> gpui_flow::MarkerType {
    let index = MARKER_CYCLE.iter().position(|&m| m == current).unwrap_or(0);
    MARKER_CYCLE[(index + 1) % MARKER_CYCLE.len()]
}

pub(crate) fn start_marker_label(marker: gpui_flow::MarkerType) -> &'static str {
    match marker {
        gpui_flow::MarkerType::None => "Start: None",
        gpui_flow::MarkerType::ArrowClosed => "Start: Arrow",
        gpui_flow::MarkerType::ArrowOpen => "Start: Open",
        gpui_flow::MarkerType::Diamond => "Start: Diamond",
    }
}

pub(crate) fn end_marker_label(marker: gpui_flow::MarkerType) -> &'static str {
    match marker {
        gpui_flow::MarkerType::None => "End: None",
        gpui_flow::MarkerType::ArrowClosed => "End: Arrow",
        gpui_flow::MarkerType::ArrowOpen => "End: Open",
        gpui_flow::MarkerType::Diamond => "End: Diamond",
    }
}

pub(crate) fn source_cardinality_label(value: Option<&str>) -> String {
    match value {
        None => "Src: —".to_owned(),
        Some(value) => format!("Src: {value}"),
    }
}

pub(crate) fn target_cardinality_label(value: Option<&str>) -> String {
    match value {
        None => "Tgt: —".to_owned(),
        Some(value) => format!("Tgt: {value}"),
    }
}

pub(crate) fn edge_actions(
    edge: &gpui_flow::FlowEdge,
    state: &Entity<FlowState>,
    on_label: Option<Box<dyn Fn(&mut gpui_kit::Window, &mut App)>>,
    on_add_label: Option<Box<dyn Fn(&mut gpui_kit::Window, &mut App)>>,
    cx: &mut App,
) -> AnyElement {
    use gpui_flow::{EdgeType, MarkerType};
    let tokens = flow_tokens(cx);
    if !state.read(cx).interactive {
        return div().into_any_element();
    }
    let edge_id_del = edge.id.clone();
    let state_del = state.clone();
    let trunk = gpui_flow::edges::trunk_for_edge(state.read(cx), &edge.id);
    let toggle = |id, label: SharedString, active, edit: fn(&mut gpui_flow::FlowEdge)| {
        let state = state.clone();
        let edge_id = edge.id.clone();
        div()
            .rounded(px(4.0))
            .bg(if active {
                tokens.button_on
            } else {
                tokens.surface
            })
            .child(ReleaseActionButton {
                id,
                label,
                ink: tokens.fg,
                on_activate: Box::new(move |_, cx| {
                    state.update(cx, |s, cx| {
                        if crate::inspector::edit_edge(s, &edge_id, edit) {
                            cx.notify();
                        }
                    });
                }),
            })
    };

    let bar = floating_toolbar(3.0, &tokens);
    let bar = if let Some(on_activate) = on_label {
        let direct = edge.waypoints.is_empty();
        let bar = bar.child(ReleaseActionButton {
            id: "edge-label",
            label: "Label".into(),
            ink: tokens.fg,
            on_activate,
        });
        let bar = if edge.extra_labels.len() < gpui_flow::MAX_EDGE_EXTRA_LABELS {
            if let Some(on_add) = on_add_label {
                bar.child(ReleaseActionButton {
                    id: "edge-add-label",
                    label: "+ Label".into(),
                    ink: tokens.fg,
                    on_activate: on_add,
                })
            } else {
                bar
            }
        } else {
            bar
        };
        bar.child(toolbar_divider(12., &tokens))
            .child(toggle(
                "route-straight",
                "Straight".into(),
                direct && edge.edge_type == EdgeType::Straight,
                |e| {
                    e.edge_type = EdgeType::Straight;
                    e.waypoints.clear();
                },
            ))
            .child(toggle(
                "route-elbow",
                "Elbow".into(),
                direct
                    && matches!(
                        edge.edge_type,
                        EdgeType::Step { .. } | EdgeType::SmoothStep { .. }
                    ),
                |e| {
                    e.edge_type = ELBOW;
                    e.waypoints.clear();
                },
            ))
            .child(toggle(
                "route-curve",
                "Curve".into(),
                direct
                    && matches!(
                        edge.edge_type,
                        EdgeType::Bezier { .. } | EdgeType::SimpleBezier
                    ),
                |e| {
                    e.edge_type = EdgeType::SimpleBezier;
                    e.waypoints.clear();
                },
            ))
            .child(toolbar_divider(12., &tokens))
            .child(toggle("route-dashed", "Dashed".into(), edge.dashed, |e| {
                e.dashed = !e.dashed;
            }))
            .child(toolbar_divider(12., &tokens))
            .child(toggle(
                "route-marker-start",
                start_marker_label(edge.marker_start).into(),
                edge.marker_start != MarkerType::None,
                |e| {
                    e.marker_start = next_marker(e.marker_start);
                },
            ))
            .child(toolbar_divider(12., &tokens))
            .child(toggle(
                "route-marker-end",
                end_marker_label(edge.marker_end).into(),
                edge.marker_end != MarkerType::None,
                |e| {
                    e.marker_end = next_marker(e.marker_end);
                },
            ))
            .child(toolbar_divider(12., &tokens))
            .child(toggle(
                "edge-src-card",
                source_cardinality_label(edge.source_cardinality.as_deref()).into(),
                edge.source_cardinality.is_some(),
                |e| {
                    e.source_cardinality =
                        gpui_flow::next_cardinality(e.source_cardinality.as_deref())
                            .map(SharedString::from);
                },
            ))
            .child(toggle(
                "edge-tgt-card",
                target_cardinality_label(edge.target_cardinality.as_deref()).into(),
                edge.target_cardinality.is_some(),
                |e| {
                    e.target_cardinality =
                        gpui_flow::next_cardinality(e.target_cardinality.as_deref())
                            .map(SharedString::from);
                },
            ))
    } else {
        bar.child(toggle(
            "edge-tb-anim",
            "Animate".into(),
            edge.animated,
            |e| e.animated = !e.animated,
        ))
        .child(toggle(
            "edge-tb-pulse",
            "Pulse".into(),
            edge.particle,
            |e| e.particle = !e.particle,
        ))
    };
    bar.child(toolbar_divider(12.0, &tokens))
        .child({
            let edge_id_wp = edge.id.clone();
            let state_wp = state.clone();
            let has_wp = !edge.waypoints.is_empty();
            ReleaseActionButton {
                id: "edge-tb-waypoint",
                label: if has_wp { "Clear Bend" } else { "+ Bend" }.into(),
                ink: tokens.fg,
                on_activate: Box::new(move |_, cx| {
                    state_wp.update(cx, |s, cx| {
                        if !s.interactive {
                            return;
                        }
                        if has_wp {
                            s.clear_edge_waypoints(&edge_id_wp);
                        } else if let Some(e) = s.edges.iter().find(|e| e.id == edge_id_wp)
                            && let Some((x, y)) =
                                gpui_flow::edges::compute_edge_label_position(s, e)
                        {
                            let mid = s.viewport.screen_to_flow(x, y - BEND_OFFSET_PX);
                            s.add_edge_waypoint(&edge_id_wp, mid);
                        }
                        cx.notify();
                    });
                }),
            }
        })
        .children(trunk.map(|trunk| {
            let state_trunk = state.clone();
            let trunk_id = trunk.id.clone();
            let label: SharedString = if trunk.expanded {
                "Collapse trunk".into()
            } else {
                format!("Expand ({})", trunk.edge_ids.len()).into()
            };
            ReleaseActionButton {
                id: "edge-trunk-toggle",
                label,
                ink: tokens.fg,
                on_activate: Box::new(move |_, cx| {
                    state_trunk.update(cx, |s, cx| {
                        s.toggle_trunk(trunk_id.clone());
                        cx.notify();
                    });
                }),
            }
        }))
        .children(edge.deletable.then(|| ReleaseActionButton {
            id: "edge-tb-delete",
            label: "Delete".into(),
            ink: tokens.fg,
            on_activate: Box::new(move |_, cx| {
                state_del.update(cx, |s, cx| {
                    if !s.interactive
                        || !s
                            .edges
                            .iter()
                            .any(|edge| edge.id == edge_id_del && edge.deletable)
                    {
                        return;
                    }
                    s.push_undo();
                    s.edges.retain(|e| e.id != edge_id_del);
                    cx.notify();
                });
            }),
        }))
        .into_any_element()
}

/// Renders a Subspace-styled right-click context menu for either a targeted
/// node (`Duplicate`, `Copy`, `Delete`, `Fit View`) or the canvas background
/// (`Paste`, `Select All`, `Fit View`).
pub fn render_context_menu(
    menu: &ContextMenuState,
    state: &Entity<FlowState>,
    cx: &mut App,
) -> AnyElement {
    let tokens = flow_tokens(cx);
    let item = |id, label, shortcut, color, action: Box<dyn Fn(&mut FlowState)>| {
        let st = state.clone();
        menu_row(id, label, shortcut, color, &tokens, move |cx| {
            st.update(cx, |s, cx| {
                action(s);
                s.context_menu = None;
                cx.notify();
            });
        })
    };
    let header = |text: String| {
        div()
            .px(px(8.0))
            .py(px(4.0))
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(tokens.muted)
            .child(text)
    };
    let mut panel = div()
        .flex()
        .flex_col()
        .w(px(184.0))
        .p(px(4.0))
        .gap(px(2.0))
        .rounded(px(8.0))
        .bg(tokens.surface)
        .border_1()
        .border_color(tokens.line)
        .shadow_lg();

    if let Some(ref target_id) = menu.node_id {
        let label = state
            .read(cx)
            .get_node(target_id)
            .map(node_display_label)
            .unwrap_or_else(|| target_id.to_string());
        let del_id = target_id.clone();
        panel = panel
            .child(header(format!("NODE · {label}")))
            .child(item(
                "ctx-dup",
                "Duplicate Node",
                "⌘D",
                tokens.fg_strong,
                Box::new(|s| {
                    if s.copy_selected() > 0 {
                        s.paste_clipboard();
                    }
                }),
            ))
            .child(item(
                "ctx-copy",
                "Copy Node",
                "⌘C",
                tokens.fg_strong,
                Box::new(|s| {
                    s.copy_selected();
                }),
            ))
            .child(item(
                "ctx-del",
                "Delete Node",
                "⌫",
                rgb(ACCENT_ROSE).into(),
                Box::new(move |s| {
                    s.delete_node(&del_id);
                }),
            ));
    } else {
        panel = panel
            .child(header("CANVAS".into()))
            .child(item(
                "ctx-paste",
                "Paste",
                "⌘V",
                tokens.fg_strong,
                Box::new(|s| {
                    s.paste_clipboard();
                }),
            ))
            .child(item(
                "ctx-all",
                "Select All",
                "⌘A",
                tokens.fg_strong,
                Box::new(|s| s.select_all()),
            ));
    }

    panel
        .child(div().h(px(1.0)).w_full().my(px(2.0)).bg(tokens.line))
        .child(item(
            "ctx-fit",
            "Fit View",
            "",
            tokens.fg_strong,
            Box::new(|s| s.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT)),
        ))
        .into_any_element()
}

pub(crate) fn menu_row(
    id: &'static str,
    label: &'static str,
    shortcut: &'static str,
    text_color: Hsla,
    tokens: &Tokens,
    on_press: impl Fn(&mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .px(px(8.0))
        .py(px(5.0))
        .rounded(px(5.0))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(text_color)
        .hover(|s| s.bg(tokens.button_hover))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            on_press(cx);
            cx.stop_propagation();
        })
        .child(label)
        .child(div().text_xs().text_color(tokens.muted).child(shortcut))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use gpui_flow::{FlowEdge, FlowNode, FlowState};

    fn sample_state() -> FlowState {
        let mut a = FlowNode::new("a", 0.0, 0.0)
            .label("Alpha")
            .size(140.0, 50.0);
        a.selected = true;
        let b = FlowNode::new("b", 220.0, 40.0)
            .label("Beta")
            .size(140.0, 50.0);
        let c = FlowNode::new("c", 500.0, 80.0)
            .label("Gamma")
            .size(140.0, 50.0);
        let e1 = FlowEdge::new("e1", "a", "b");
        let e2 = FlowEdge::new("e2", "b", "c");
        FlowState::new(vec![a, b, c], vec![e1, e2])
    }

    #[test]
    fn nudge_and_undo_redo_depth() {
        let mut s = sample_state();
        assert!(!s.can_undo());
        assert!(s.nudge_selected_nodes(16.0, 8.0));
        assert_eq!(s.undo_depth(), 1);
        assert_eq!(s.get_node(&"a".into()).unwrap().position.x, 16.0);
        assert!(s.undo());
        assert_eq!(s.undo_depth(), 0);
        assert_eq!(s.redo_depth(), 1);
        assert!(s.redo());
        assert_eq!(s.get_node(&"a".into()).unwrap().position.x, 16.0);
    }

    #[test]
    fn copy_and_paste_remaps_internal_edges() {
        let mut s = sample_state();
        s.select_all();
        assert_eq!(s.copy_selected(), 3);
        assert_eq!(s.paste_clipboard(), 3);
        assert_eq!(s.nodes.len(), 6);
        assert_eq!(s.edges.len(), 4);
    }

    #[test]
    fn subtree_collapse_hides_descendants_and_edges() {
        let mut s = sample_state();
        assert_eq!(s.descendant_count(&"a".into()), 2);
        assert!(s.toggle_subtree_collapse(&"a".into()));
        assert!(s.get_node(&"b".into()).unwrap().hidden);
        assert!(s.get_node(&"c".into()).unwrap().hidden);
        assert!(s.edges.iter().all(|e| e.hidden));
        s.expand_all_subtrees();
        assert!(s.nodes.iter().all(|n| !n.hidden));
    }

    #[test]
    fn align_distribute_and_svg_export() {
        let mut s = sample_state();
        s.select_all();
        assert_eq!(s.align_selected_top(), 3);
        assert!(s.nodes.iter().all(|n| n.position.y == 0.0));
        assert_eq!(s.distribute_selected_horizontally(), 3);
        assert_eq!(s.get_node(&"b".into()).unwrap().position.x, 250.0);

        let svg = s.export_svg(true);
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("Alpha"));
        assert!(svg.contains("<path "));
        assert!(svg.trim_end().ends_with("</svg>"));
    }

    #[test]
    fn proximity_candidate_and_helper_snap() {
        let mut s = sample_state();
        s.edges.clear();
        let cand = s.find_proximity_candidate(&"a".into(), 120.0);
        assert_eq!(cand, Some(("a".into(), "b".into())));

        let (sx, sy, guides) = s.compute_helper_snap(&["b".into()], &"b".into(), 3.0, 2.0, 8.0);
        assert_eq!(sx, 0.0);
        assert_eq!(sy, 0.0);
        assert_eq!(guides.vertical, Some(0.0));
        assert_eq!(guides.horizontal, Some(0.0));
    }

    #[test]
    fn fit_selection_frames_only_selected_nodes() {
        let mut s = sample_state();
        for n in &mut s.nodes {
            n.selected = false;
        }
        assert!(!s.fit_selection(40.0, 800.0, 600.0));

        s.get_node_mut(&"c".into()).unwrap().selected = true;
        assert!(s.fit_selection(40.0, 800.0, 600.0));
        // Node "c" is at (500, 80) with size (140, 50) -> center (570, 105)
        let center_screen = s
            .viewport
            .flow_to_screen(gpui_flow::FlowPoint::new(570.0, 105.0));
        assert!((center_screen.0 - 400.0).abs() < 0.5);
        assert!((center_screen.1 - 300.0).abs() < 0.5);
    }

    #[test]
    fn loose_mode_and_handle_connection_limit() {
        use gpui_flow::{Connection, ConnectionMode, HandleDef, HandlePosition};

        let a = FlowNode::new("a", 0.0, 0.0)
            .size(120.0, 50.0)
            .handles(vec![HandleDef::source(HandlePosition::Right).id("out")]);
        let b = FlowNode::new("b", 240.0, 0.0)
            .size(120.0, 50.0)
            .handles(vec![
                HandleDef::target(HandlePosition::Left)
                    .id("in")
                    .max_connections(1),
            ]);
        let c = FlowNode::new("c", 0.0, 120.0)
            .size(120.0, 50.0)
            .handles(vec![HandleDef::source(HandlePosition::Right).id("out")]);

        let mut s = FlowState::new(vec![a, b, c], vec![]);
        let conn1 = Connection {
            source: "a".into(),
            target: "b".into(),
            source_handle: Some("out".into()),
            target_handle: Some("in".into()),
        };
        assert!(s.is_valid_connection(&conn1));
        s.add_edge_from_connection(&conn1, "e-ab");
        assert_eq!(
            s.handle_connection_count(&"b".into(), &Some("in".into())),
            1
        );

        // Second connection into b's max_connections(1) handle must be rejected
        let conn2 = Connection {
            source: "c".into(),
            target: "b".into(),
            source_handle: Some("out".into()),
            target_handle: Some("in".into()),
        };
        assert!(!s.is_valid_connection(&conn2));

        // Loose mode toggles cleanly
        assert_eq!(s.connection_mode, ConnectionMode::Strict);
        s.connection_mode = ConnectionMode::Loose;
        assert_eq!(s.connection_mode, ConnectionMode::Loose);
    }

    #[test]
    fn interaction_props_and_extent_clamping() {
        let mut s = sample_state();
        assert!(s.nodes_draggable && s.nodes_connectable && s.elements_selectable);
        assert!(s.pan_on_scroll && s.zoom_on_scroll && !s.selection_on_drag);
        assert_eq!(s.delete_key_codes.len(), 2);

        s.node_extent = Some(((0.0, 0.0), (300.0, 200.0)));
        let clamped = s.clamp_node_position(-50.0, 420.0);
        assert_eq!(clamped.x, 0.0);
        assert_eq!(clamped.y, 200.0);

        s.translate_extent = Some(((-100.0, -50.0), (100.0, 50.0)));
        s.set_viewport(gpui_flow::Viewport {
            x: 500.0,
            y: -400.0,
            zoom: 1.0,
        });
        assert_eq!(s.viewport.x, 100.0);
        assert_eq!(s.viewport.y, -50.0);
    }

    #[test]
    fn delete_middle_node_bridges_predecessors_to_successors() {
        let mut s = sample_state();
        // sample_state has a -> b -> c
        assert!(s.delete_node_reconnect(&"b".into()));
        assert!(s.get_node(&"b".into()).is_none());
        assert_eq!(s.nodes.len(), 2);
        assert!(
            s.edges
                .iter()
                .any(|e| e.source.as_ref() == "a" && e.target.as_ref() == "c")
        );
        // Undo restores b and original 2 edges
        assert!(s.undo());
        assert_eq!(s.nodes.len(), 3);
        assert_eq!(s.edges.len(), 2);
    }

    #[test]
    fn keyboard_focus_cycles_nodes_and_edges_with_wrap() {
        use gpui_flow::FocusedElement;

        let mut s = sample_state();
        // 3 nodes (a, b, c) + 2 edges (e1, e2) = 5 focusable items
        assert_eq!(
            s.focus_next_element(false),
            Some(FocusedElement::Node("a".into()))
        );
        assert_eq!(
            s.focus_next_element(false),
            Some(FocusedElement::Node("b".into()))
        );
        assert_eq!(
            s.focus_next_element(false),
            Some(FocusedElement::Node("c".into()))
        );
        assert_eq!(
            s.focus_next_element(false),
            Some(FocusedElement::Edge("e1".into()))
        );
        assert_eq!(
            s.focus_next_element(false),
            Some(FocusedElement::Edge("e2".into()))
        );
        // Wraps back to first node
        assert_eq!(
            s.focus_next_element(false),
            Some(FocusedElement::Node("a".into()))
        );
        // Reverse wraps back to last edge
        assert_eq!(
            s.focus_next_element(true),
            Some(FocusedElement::Edge("e2".into()))
        );
        // Enter/Space toggles selection on focused edge
        assert!(s.toggle_focused_selection());
        assert!(!s.edges[1].selected);
        // Escape clears focus
        assert!(s.clear_focus());
        assert!(s.focused_element.is_none());
    }

    #[test]
    fn viewport_transition_interpolates_and_completes() {
        let mut s = sample_state();
        s.viewport = gpui_flow::Viewport {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
        };
        s.animate_viewport_to(
            gpui_flow::Viewport {
                x: 200.0,
                y: 100.0,
                zoom: 1.5,
            },
            200,
        );
        let started = s.viewport_transition.unwrap().started_at;
        // Midpoint at 100ms (t = 0.5, ease = 1 - 0.5^3 = 0.875)
        let still_going =
            s.step_viewport_transition(started + std::time::Duration::from_millis(100));
        assert!(still_going);
        assert!((s.viewport.x - 175.0).abs() < 1.0);
        assert!((s.viewport.zoom - 1.4375).abs() < 0.01);

        // Completion at 250ms
        let still_going =
            s.step_viewport_transition(started + std::time::Duration::from_millis(250));
        assert!(!still_going);
        assert!(s.viewport_transition.is_none());
        assert_eq!(s.viewport.x, 200.0);
        assert_eq!(s.viewport.zoom, 1.5);
    }

    #[test]
    fn drag_handle_restricts_drag_start_to_header_strip() {
        let normal = FlowNode::new("n", 0.0, 0.0);
        assert!(normal.can_start_drag_at(10.0));
        assert!(normal.can_start_drag_at(80.0));

        let restricted = FlowNode::new("r", 0.0, 0.0).drag_handle_height(28.0);
        assert!(restricted.can_start_drag_at(12.0));
        assert!(restricted.can_start_drag_at(28.0));
        assert!(!restricted.can_start_drag_at(40.0));
    }

    #[test]
    fn edge_waypoints_add_clear_and_undo() {
        let mut s = sample_state();
        let eid = "e1".into();
        assert!(s.add_edge_waypoint(&eid, gpui_flow::FlowPoint::new(120.0, 45.0)));
        assert_eq!(s.edges[0].waypoints.len(), 1);
        assert!(s.clear_edge_waypoints(&eid));
        assert!(s.edges[0].waypoints.is_empty());
        // Undo restores the waypoint
        assert!(s.undo());
        assert_eq!(s.edges[0].waypoints.len(), 1);
    }

    #[test]
    fn easy_connect_intersections_and_temporary_edges() {
        let mut s = sample_state();
        // Move node "b" to overlap node "a" (0..140, 0..50)
        s.get_node_mut(&"b".into()).unwrap().position = gpui_flow::FlowPoint::new(50.0, 10.0);
        let hits = s.get_intersecting_nodes(&"a".into());
        assert_eq!(hits, vec![gpui_flow::NodeId::from("b")]);

        // Temporary edges can be added and cleared cleanly
        s.edges
            .push(FlowEdge::new("tmp-1", "a", "c").temporary(true));
        assert_eq!(s.clear_temporary_edges(), 1);
        assert!(s.edges.iter().all(|e| !e.temporary));

        // Easy connect flag toggles cleanly
        assert!(!s.easy_connect);
        s.easy_connect = true;
        assert!(s.easy_connect);
    }

    #[test]
    fn export_png_produces_valid_png_binary() {
        let s = sample_state();
        let png = s.export_png(true);
        assert!(png.len() > 64);
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
        assert_eq!(&png[12..16], b"IHDR");
        assert!(png.windows(4).any(|w| w == b"IDAT"));
        assert!(png.windows(4).any(|w| w == b"IEND"));
    }

    #[test]
    fn marker_cycle_visits_all_variants_and_wraps() {
        use gpui_flow::MarkerType;
        assert_eq!(
            super::MARKER_CYCLE,
            [
                MarkerType::None,
                MarkerType::ArrowClosed,
                MarkerType::ArrowOpen,
                MarkerType::Diamond,
            ]
        );
        let mut current = MarkerType::None;
        let mut seen = Vec::new();
        for _ in 0..super::MARKER_CYCLE.len() {
            seen.push(current);
            current = super::next_marker(current);
        }
        assert_eq!(seen, super::MARKER_CYCLE);
        assert_eq!(current, MarkerType::None);
        assert_eq!(super::next_marker(MarkerType::Diamond), MarkerType::None);
    }

    #[test]
    fn cardinality_toolbar_labels_show_unset_and_current_values() {
        assert_eq!(super::source_cardinality_label(None), "Src: —");
        assert_eq!(super::source_cardinality_label(Some("1")), "Src: 1");
        assert_eq!(super::source_cardinality_label(Some("0..*")), "Src: 0..*");
        assert_eq!(super::target_cardinality_label(None), "Tgt: —");
        assert_eq!(super::target_cardinality_label(Some("*")), "Tgt: *");
        assert_eq!(super::target_cardinality_label(Some("0..1")), "Tgt: 0..1");
    }
}
