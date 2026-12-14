//! Shared helpers for Spaces backed by `gpui-flow`: theme synchronization,
//! node cards, status summaries, canvas overlays, and standard keyboard help.

use gpui_flow::{
    BackgroundPattern, ContextMenuState, Controls, FlowGraph, FlowNode, FlowPoint, FlowState,
    Minimap,
};
use gpui_kit::{
    AnyElement, App, Div, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement as _,
    KeyContext, MouseButton, OperatingSystem, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px, rgb,
};
use subspace_framework::dashboard::{DASHBOARD_CONTEXT, KeyHelp, Tokens};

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
        BackgroundPattern::Cross => BackgroundPattern::Dots,
    }
}

pub fn pattern_label(pattern: BackgroundPattern) -> &'static str {
    match pattern {
        BackgroundPattern::Dots => "Pattern: Dots",
        BackgroundPattern::Lines => "Pattern: Lines",
        BackgroundPattern::Cross => "Pattern: Cross",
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

    div()
        .flex()
        .flex_row()
        .size_full()
        .items_center()
        .gap(px(8.0))
        .overflow_hidden()
        .child(
            div()
                .w(px(3.0))
                .self_stretch()
                .rounded(px(2.0))
                .bg(rgb(accent))
                .flex_shrink_0(),
        )
        .child(body)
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

    root.child(
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .child(flow)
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
            ),
    )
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

    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .px(px(6.0))
        .py(px(4.0))
        .rounded(px(6.0))
        .bg(tokens.surface)
        .border_1()
        .border_color(tokens.line)
        .shadow_md()
        .child(ReleaseActionButton {
            id: "node-tb-duplicate",
            label: "Duplicate",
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
        .children(can_bypass.then(|| div().w(px(1.0)).h(px(14.0)).bg(tokens.line)))
        .children(can_bypass.then(|| {
            let state_bypass = state.clone();
            let bypass_id = node.id.clone();
            ReleaseActionButton {
                id: "node-tb-bypass",
                label: "Bypass",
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
        .children(
            node.deletable
                .then(|| div().w(px(1.0)).h(px(14.0)).bg(tokens.line)),
        )
        .children(node.deletable.then(|| ReleaseActionButton {
            id: "node-tb-delete",
            label: "Delete",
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
    label: &'static str,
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
            .aria_label(self.label)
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
    let tokens = flow_tokens(cx);
    if !state.read(cx).interactive {
        return div().into_any_element();
    }
    let edge_id_del = edge.id.clone();
    let state_del = state.clone();
    let toggle = |id, label, active, edit: fn(&mut gpui_flow::FlowEdge)| {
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

    div()
        .flex()
        .items_center()
        .gap_1()
        .px(px(6.0))
        .py(px(3.0))
        .rounded(px(6.0))
        .bg(tokens.surface)
        .border_1()
        .border_color(tokens.line)
        .shadow_md()
        .child(toggle("edge-tb-anim", "Animate", edge.animated, |e| {
            e.animated = !e.animated
        }))
        .child(toggle("edge-tb-pulse", "Pulse", edge.particle, |e| {
            e.particle = !e.particle
        }))
        .child(div().w(px(1.0)).h(px(12.0)).bg(tokens.line))
        .child({
            let edge_id_wp = edge.id.clone();
            let state_wp = state.clone();
            let has_wp = !edge.waypoints.is_empty();
            ReleaseActionButton {
                id: "edge-tb-waypoint",
                label: if has_wp { "Clear Bend" } else { "+ Bend" },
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
                            let mid = s.viewport.screen_to_flow(x, y - 24.);
                            s.add_edge_waypoint(&edge_id_wp, mid);
                        }
                        cx.notify();
                    });
                }),
            }
        })
        .children(edge.deletable.then(|| ReleaseActionButton {
            id: "edge-tb-delete",
            label: "Delete",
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
        panel = panel.child(
            div()
                .px(px(8.0))
                .py(px(4.0))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tokens.muted)
                .child(format!("NODE · {label}")),
        );

        let st_dup = state.clone();
        panel = panel.child(menu_row(
            "ctx-dup",
            "Duplicate Node",
            "⌘D",
            tokens.fg_strong,
            &tokens,
            move |cx| {
                st_dup.update(cx, |s, cx| {
                    if s.copy_selected() > 0 {
                        s.paste_clipboard();
                    }
                    s.context_menu = None;
                    cx.notify();
                });
            },
        ));

        let st_copy = state.clone();
        panel = panel.child(menu_row(
            "ctx-copy",
            "Copy Node",
            "⌘C",
            tokens.fg_strong,
            &tokens,
            move |cx| {
                st_copy.update(cx, |s, cx| {
                    s.copy_selected();
                    s.context_menu = None;
                    cx.notify();
                });
            },
        ));

        let st_del = state.clone();
        let del_id = target_id.clone();
        panel = panel.child(menu_row(
            "ctx-del",
            "Delete Node",
            "⌫",
            rgb(ACCENT_ROSE).into(),
            &tokens,
            move |cx| {
                st_del.update(cx, |s, cx| {
                    s.delete_node(&del_id);
                    s.context_menu = None;
                    cx.notify();
                });
            },
        ));
    } else {
        panel = panel.child(
            div()
                .px(px(8.0))
                .py(px(4.0))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tokens.muted)
                .child("CANVAS"),
        );

        let st_paste = state.clone();
        panel = panel.child(menu_row(
            "ctx-paste",
            "Paste",
            "⌘V",
            tokens.fg_strong,
            &tokens,
            move |cx| {
                st_paste.update(cx, |s, cx| {
                    s.paste_clipboard();
                    s.context_menu = None;
                    cx.notify();
                });
            },
        ));

        let st_all = state.clone();
        panel = panel.child(menu_row(
            "ctx-all",
            "Select All",
            "⌘A",
            tokens.fg_strong,
            &tokens,
            move |cx| {
                st_all.update(cx, |s, cx| {
                    s.select_all();
                    s.context_menu = None;
                    cx.notify();
                });
            },
        ));
    }

    let st_fit = state.clone();
    panel = panel
        .child(div().h(px(1.0)).w_full().my(px(2.0)).bg(tokens.line))
        .child(menu_row(
            "ctx-fit",
            "Fit View",
            "",
            tokens.fg_strong,
            &tokens,
            move |cx| {
                st_fit.update(cx, |s, cx| {
                    s.fit_view(DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT);
                    s.context_menu = None;
                    cx.notify();
                });
            },
        ));

    panel.into_any_element()
}

fn menu_row(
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
}
