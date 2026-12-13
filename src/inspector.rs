//! Reusable Subspace-styled Properties Inspector for selected edges and nodes.
//! Allows live editing of edge curve type, animation (marching ants), dashed
//! stroke, stroke width, color swatch, and deletion, plus node inspection.

use gpui_flow::{EdgeType, FlowState, MarkerType};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, div, px, rgb,
};
use subspace_framework::dashboard::Tokens;

use crate::flow_space::{
    ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET,
};

const EDGE_SWATCHES: &[(&str, u32)] = &[
    ("Blue", ACCENT_BLUE),
    ("Emerald", ACCENT_EMERALD),
    ("Violet", ACCENT_VIOLET),
    ("Amber", ACCENT_AMBER),
    ("Rose", ACCENT_ROSE),
    ("Cyan", ACCENT_CYAN),
];

const STROKE_WIDTHS: &[f32] = &[1.5, 2.0, 3.0, 4.5];

/// Renders the right-hand Subspace Properties Inspector panel for the active
/// `FlowState` (editing the first selected edge, or inspecting a selected node).
pub fn render_inspector<V: 'static>(
    state: &Entity<FlowState>,
    tokens: &Tokens,
    cx: &mut Context<V>,
) -> AnyElement {
    let snapshot = state.read(cx);
    let selected_edge = snapshot.edges.iter().find(|edge| edge.selected).cloned();
    let selected_node = snapshot.nodes.iter().find(|node| node.selected).cloned();

    let body: AnyElement = if let Some(edge) = selected_edge {
        let edge_id = edge.id.clone();
        let is_bezier = matches!(edge.edge_type, EdgeType::Bezier { .. });
        let is_simple = matches!(edge.edge_type, EdgeType::SimpleBezier);
        let is_smooth = matches!(edge.edge_type, EdgeType::SmoothStep { .. });
        let is_step = matches!(edge.edge_type, EdgeType::Step { .. });
        let is_straight = matches!(edge.edge_type, EdgeType::Straight);
        let current_width = edge.stroke_width.unwrap_or(2.0);
        let current_color = edge.color.unwrap_or(ACCENT_BLUE);

        let curve_row = v_flex()
            .gap_1()
            .child(
                h_flex()
                    .gap_1()
                    .child(segment_button(
                        "insp-bezier",
                        "Bezier",
                        is_bezier,
                        tokens,
                        state.clone(),
                        edge_id.clone(),
                        cx,
                        |e| e.edge_type = EdgeType::Bezier { curvature: 0.3 },
                    ))
                    .child(segment_button(
                        "insp-simple",
                        "Simple",
                        is_simple,
                        tokens,
                        state.clone(),
                        edge_id.clone(),
                        cx,
                        |e| e.edge_type = EdgeType::SimpleBezier,
                    ))
                    .child(segment_button(
                        "insp-straight",
                        "Straight",
                        is_straight,
                        tokens,
                        state.clone(),
                        edge_id.clone(),
                        cx,
                        |e| e.edge_type = EdgeType::Straight,
                    )),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(segment_button(
                        "insp-smooth",
                        "Smooth",
                        is_smooth,
                        tokens,
                        state.clone(),
                        edge_id.clone(),
                        cx,
                        |e| {
                            e.edge_type = EdgeType::SmoothStep {
                                border_radius: 12.0,
                                offset: 22.0,
                            };
                        },
                    ))
                    .child(segment_button(
                        "insp-step",
                        "Step 90°",
                        is_step,
                        tokens,
                        state.clone(),
                        edge_id.clone(),
                        cx,
                        |e| e.edge_type = EdgeType::Step { offset: 22.0 },
                    )),
            );

        let style_row = v_flex()
            .gap_1()
            .child(
                h_flex()
                    .gap_1()
                    .child(segment_button(
                        "insp-animated",
                        if edge.animated { "Anim: On" } else { "Anim: Off" },
                        edge.animated,
                        tokens,
                        state.clone(),
                        edge_id.clone(),
                        cx,
                        |e| e.animated = !e.animated,
                    ))
                    .child(segment_button(
                        "insp-particle",
                        if edge.particle { "Pulse: On" } else { "Pulse: Off" },
                        edge.particle,
                        tokens,
                        state.clone(),
                        edge_id.clone(),
                        cx,
                        |e| e.particle = !e.particle,
                    )),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(segment_button(
                        "insp-dashed",
                        if edge.dashed { "Dash: On" } else { "Dash: Off" },
                        edge.dashed,
                        tokens,
                        state.clone(),
                        edge_id.clone(),
                        cx,
                        |e| e.dashed = !e.dashed,
                    ))
                    .child(segment_button(
                        "insp-floating",
                        if edge.floating { "Float: On" } else { "Float: Off" },
                        edge.floating,
                        tokens,
                        state.clone(),
                        edge_id.clone(),
                        cx,
                        |e| e.floating = !e.floating,
                    )),
            );

        let current_label = edge.label.as_deref();
        let label_row = h_flex()
            .gap_1()
            .child(segment_button(
                "insp-lbl-sync",
                "sync",
                current_label == Some("sync"),
                tokens,
                state.clone(),
                edge_id.clone(),
                cx,
                |e| e.label = Some("sync".into()),
            ))
            .child(segment_button(
                "insp-lbl-async",
                "async",
                current_label == Some("async"),
                tokens,
                state.clone(),
                edge_id.clone(),
                cx,
                |e| e.label = Some("async".into()),
            ))
            .child(segment_button(
                "insp-lbl-retry",
                "retry",
                current_label == Some("retry"),
                tokens,
                state.clone(),
                edge_id.clone(),
                cx,
                |e| e.label = Some("retry".into()),
            ))
            .child(segment_button(
                "insp-lbl-clear",
                "Clear",
                current_label.is_none(),
                tokens,
                state.clone(),
                edge_id.clone(),
                cx,
                |e| e.label = None,
            ));

        let marker_start_row = h_flex()
            .gap_1()
            .child(segment_button(
                "insp-ms-none",
                "None",
                edge.marker_start == MarkerType::None,
                tokens,
                state.clone(),
                edge_id.clone(),
                cx,
                |e| e.marker_start = MarkerType::None,
            ))
            .child(segment_button(
                "insp-ms-diamond",
                "Diamond",
                edge.marker_start == MarkerType::Diamond,
                tokens,
                state.clone(),
                edge_id.clone(),
                cx,
                |e| e.marker_start = MarkerType::Diamond,
            ))
            .child(segment_button(
                "insp-ms-arrow",
                "Arrow",
                edge.marker_start == MarkerType::ArrowClosed,
                tokens,
                state.clone(),
                edge_id.clone(),
                cx,
                |e| e.marker_start = MarkerType::ArrowClosed,
            ));

        let marker_end_row = h_flex()
            .gap_1()
            .child(segment_button(
                "insp-me-closed",
                "Closed",
                edge.marker_end == MarkerType::ArrowClosed,
                tokens,
                state.clone(),
                edge_id.clone(),
                cx,
                |e| e.marker_end = MarkerType::ArrowClosed,
            ))
            .child(segment_button(
                "insp-me-open",
                "Open",
                edge.marker_end == MarkerType::ArrowOpen,
                tokens,
                state.clone(),
                edge_id.clone(),
                cx,
                |e| e.marker_end = MarkerType::ArrowOpen,
            ))
            .child(segment_button(
                "insp-me-diamond",
                "Diamond",
                edge.marker_end == MarkerType::Diamond,
                tokens,
                state.clone(),
                edge_id.clone(),
                cx,
                |e| e.marker_end = MarkerType::Diamond,
            ))
            .child(segment_button(
                "insp-me-none",
                "Off",
                edge.marker_end == MarkerType::None,
                tokens,
                state.clone(),
                edge_id.clone(),
                cx,
                |e| e.marker_end = MarkerType::None,
            ));

        let width_row = h_flex().gap_1().children(STROKE_WIDTHS.iter().enumerate().map(
            |(idx, &w)| {
                let active = (current_width - w).abs() < 0.2;
                let id_str = match idx {
                    0 => "insp-w-0",
                    1 => "insp-w-1",
                    2 => "insp-w-2",
                    _ => "insp-w-3",
                };
                segment_button(
                    id_str,
                    &format!("{w}px"),
                    active,
                    tokens,
                    state.clone(),
                    edge_id.clone(),
                    cx,
                    move |e| e.stroke_width = Some(w),
                )
            },
        ));

        let swatch_row = h_flex().gap_1p5().children(EDGE_SWATCHES.iter().enumerate().map(
            |(idx, &(_name, color))| {
                let active = current_color == color;
                let state_ref = state.clone();
                let id_ref = edge_id.clone();
                let mut dot = div()
                    .id(("insp-swatch", idx))
                    .cursor_pointer()
                    .size(px(20.0))
                    .rounded(px(5.0))
                    .bg(rgb(color))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        state_ref.update(cx, |s, cx| {
                            if let Some(target) = s.edges.iter_mut().find(|e| e.id == id_ref) {
                                target.color = Some(color);
                            }
                            cx.notify();
                        });
                        cx.notify();
                    }));
                if active {
                    dot = dot.border_2().border_color(tokens.fg_strong);
                }
                dot
            },
        ));

        let state_del = state.clone();
        let id_del = edge_id.clone();
        let delete_btn = div()
            .id("insp-delete-edge")
            .cursor_pointer()
            .mt_1()
            .px(px(10.0))
            .py(px(5.0))
            .rounded(px(6.0))
            .bg(tokens.pane)
            .border_1()
            .border_color(rgb(ACCENT_ROSE))
            .hover(|style| style.bg(tokens.button_hover))
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(ACCENT_ROSE))
            .child("Delete Edge")
            .on_click(cx.listener(move |_, _, _, cx| {
                state_del.update(cx, |s, cx| {
                    s.push_undo();
                    s.edges.retain(|e| e.id != id_del);
                    cx.notify();
                });
                cx.notify();
            }));

        v_flex()
            .gap_2()
            .child(
                v_flex()
                    .gap_0p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(ACCENT_BLUE))
                            .child("SELECTED EDGE"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tokens.fg_strong)
                            .child(format!("{} -> {}", edge.source, edge.target)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(tokens.muted)
                            .child(format!("id: {}", edge.id)),
                    ),
            )
            .child(section("CURVE TYPE", curve_row.into_any_element(), tokens))
            .child(section("START MARKER", marker_start_row.into_any_element(), tokens))
            .child(section("END MARKER", marker_end_row.into_any_element(), tokens))
            .child(section("ANIMATION & STROKE", style_row.into_any_element(), tokens))
            .child(section("EDGE LABEL", label_row.into_any_element(), tokens))
            .child(section("STROKE WIDTH", width_row.into_any_element(), tokens))
            .child(section("COLOR", swatch_row.into_any_element(), tokens))
            .child(
                div()
                    .p(px(6.0))
                    .rounded(px(6.0))
                    .bg(tokens.pane)
                    .border_1()
                    .border_color(tokens.line)
                    .text_xs()
                    .text_color(tokens.muted)
                    .child("Tip: drag a blue endpoint ring to reconnect, or drop it on empty canvas to delete."),
            )
            .child(delete_btn)
            .into_any_element()
    } else if let Some(node) = selected_node {
        let edge_count = snapshot.get_connected_edges(&node.id).len();
        v_flex()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(ACCENT_EMERALD))
                    .child("SELECTED NODE"),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.fg_strong)
                    .child(node.label.to_string()),
            )
            .child(kv_row("ID", node.id.as_ref(), tokens))
            .child(kv_row(
                "Type",
                node.node_type.as_deref().unwrap_or("default"),
                tokens,
            ))
            .child(kv_row(
                "Position",
                &format!("({:.0}, {:.0})", node.position.x, node.position.y),
                tokens,
            ))
            .child(kv_row("Edges", &edge_count.to_string(), tokens))
            .into_any_element()
    } else {
        v_flex()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.fg_strong)
                    .child("PROPERTIES"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(tokens.muted)
                    .child("Click any edge or node to inspect and edit its curve type, animation, stroke, and color."),
            )
            .into_any_element()
    };

    v_flex()
        .w(px(252.0))
        .h_full()
        .bg(tokens.sidebar)
        .border_l_1()
        .border_color(tokens.sidebar_line)
        .p(px(12.0))
        .gap_2()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tokens.muted)
                .child("INSPECTOR"),
        )
        .child(body)
        .into_any_element()
}

fn section(title: &str, content: AnyElement, tokens: &Tokens) -> AnyElement {
    v_flex()
        .gap_1()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(tokens.muted)
                .child(title.to_owned()),
        )
        .child(content)
        .into_any_element()
}

fn kv_row(key: &str, value: &str, tokens: &Tokens) -> AnyElement {
    h_flex()
        .justify_between()
        .py(px(2.0))
        .child(div().text_xs().text_color(tokens.muted).child(key.to_owned()))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(tokens.fg_strong)
                .child(value.to_owned()),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn segment_button<V: 'static>(
    id: &'static str,
    label: &str,
    active: bool,
    tokens: &Tokens,
    state: Entity<FlowState>,
    edge_id: gpui_flow::EdgeId,
    cx: &mut Context<V>,
    mutate: impl Fn(&mut gpui_flow::FlowEdge) + 'static,
) -> AnyElement {
    let mut btn = div()
        .id(id)
        .cursor_pointer()
        .px(px(7.0))
        .py(px(3.5))
        .rounded(px(5.0))
        .border_1()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .child(label.to_owned())
        .on_click(cx.listener(move |_, _, _, cx| {
            state.update(cx, |s, cx| {
                if let Some(target) = s.edges.iter_mut().find(|e| e.id == edge_id) {
                    mutate(target);
                }
                cx.notify();
            });
            cx.notify();
        }));

    if active {
        btn = btn
            .bg(tokens.button_on)
            .border_color(rgb(ACCENT_BLUE))
            .text_color(tokens.fg_strong);
    } else {
        btn = btn
            .bg(tokens.pane)
            .border_color(tokens.line)
            .text_color(tokens.muted)
            .hover(|style| style.bg(tokens.button_hover));
    }

    btn.into_any_element()
}
