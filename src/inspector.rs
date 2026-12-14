//! Reusable Subspace-styled Properties Inspector for selected edges and nodes.
//! Allows live editing of edge curve type, animation (marching ants), dashed
//! stroke, stroke width, color swatch, and deletion, plus node inspection.

use gpui_flow::{EdgeId, EdgeType, FlowEdge, FlowState, MarkerType};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, div, px, rgb,
};
use subspace_framework::dashboard::Tokens;
mod card;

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

pub(crate) fn edit_edge(
    state: &mut FlowState,
    id: &EdgeId,
    edit: impl FnOnce(&mut FlowEdge),
) -> bool {
    let Some(index) = state
        .edges
        .iter()
        .position(|edge| &edge.id == id && edge.selected && !edge.hidden)
    else {
        return false;
    };
    if !state.interactive {
        return false;
    }
    let mut next = state.edges[index].clone();
    edit(&mut next);
    if state.edges[index] == next {
        return false;
    }
    state.push_undo();
    state.edges[index] = next;
    true
}

/// Renders the right-hand Subspace Properties Inspector panel for the active
/// `FlowState` (editing the first selected edge, or inspecting a selected node).
pub fn render_inspector<V: 'static>(
    state: &Entity<FlowState>,
    tokens: &Tokens,
    cx: &mut Context<V>,
) -> AnyElement {
    panel(state, tokens, cx, false)
}

pub(crate) fn panel<V: 'static>(
    state: &Entity<FlowState>,
    tokens: &Tokens,
    cx: &mut Context<V>,
    left: bool,
) -> AnyElement {
    let snapshot = state.read(cx);
    let selected_edge = snapshot
        .edges
        .iter()
        .find(|edge| edge.selected && !edge.hidden)
        .cloned();
    let selected_node = snapshot
        .nodes
        .iter()
        .find(|node| node.selected && !node.hidden)
        .cloned();

    let body: AnyElement = if let Some(edge) = selected_edge {
        let can_delete = snapshot.interactive && edge.deletable;
        let delete_on_drop = can_delete && snapshot.delete_edge_on_drop;
        let edge_id = edge.id.clone();
        let current_width = edge.stroke_width.unwrap_or(2.0);
        let current_color = edge.color.unwrap_or(ACCENT_BLUE);
        let current_label = edge.label.as_deref();

        type SegItem = (&'static str, &'static str, bool, fn(&mut FlowEdge));
        let mut seg_row = |items: &[SegItem]| {
            h_flex()
                .gap_1()
                .children(items.iter().map(|&(id, lbl, active, edit)| {
                    segment_button(
                        id,
                        lbl,
                        active,
                        tokens,
                        state.clone(),
                        edge_id.clone(),
                        cx,
                        edit,
                    )
                }))
        };

        let curve_row = v_flex()
            .gap_1()
            .child(seg_row(&[
                (
                    "insp-bezier",
                    "Bezier",
                    matches!(edge.edge_type, EdgeType::Bezier { .. }),
                    |e| e.edge_type = EdgeType::Bezier { curvature: 0.3 },
                ),
                (
                    "insp-simple",
                    "Simple",
                    matches!(edge.edge_type, EdgeType::SimpleBezier),
                    |e| e.edge_type = EdgeType::SimpleBezier,
                ),
                (
                    "insp-straight",
                    "Straight",
                    matches!(edge.edge_type, EdgeType::Straight),
                    |e| e.edge_type = EdgeType::Straight,
                ),
            ]))
            .child(seg_row(&[
                (
                    "insp-smooth",
                    "Smooth",
                    matches!(edge.edge_type, EdgeType::SmoothStep { .. }),
                    |e| {
                        e.edge_type = EdgeType::SmoothStep {
                            border_radius: 12.0,
                            offset: 22.0,
                        }
                    },
                ),
                (
                    "insp-step",
                    "Step 90°",
                    matches!(edge.edge_type, EdgeType::Step { .. }),
                    |e| e.edge_type = EdgeType::Step { offset: 22.0 },
                ),
            ]));

        let style_row = v_flex()
            .gap_1()
            .child(seg_row(&[
                (
                    "insp-animated",
                    if edge.animated {
                        "Anim: On"
                    } else {
                        "Anim: Off"
                    },
                    edge.animated,
                    |e| e.animated = !e.animated,
                ),
                (
                    "insp-particle",
                    if edge.particle {
                        "Pulse: On"
                    } else {
                        "Pulse: Off"
                    },
                    edge.particle,
                    |e| e.particle = !e.particle,
                ),
            ]))
            .child(seg_row(&[
                (
                    "insp-dashed",
                    if edge.dashed { "Dash: On" } else { "Dash: Off" },
                    edge.dashed,
                    |e| e.dashed = !e.dashed,
                ),
                (
                    "insp-floating",
                    if edge.floating {
                        "Float: On"
                    } else {
                        "Float: Off"
                    },
                    edge.floating,
                    |e| e.floating = !e.floating,
                ),
            ]));

        let label_row = seg_row(&[
            (
                "insp-lbl-sync",
                "sync",
                current_label == Some("sync"),
                |e| e.label = Some("sync".into()),
            ),
            (
                "insp-lbl-async",
                "async",
                current_label == Some("async"),
                |e| e.label = Some("async".into()),
            ),
            (
                "insp-lbl-retry",
                "retry",
                current_label == Some("retry"),
                |e| e.label = Some("retry".into()),
            ),
            ("insp-lbl-clear", "Clear", current_label.is_none(), |e| {
                e.label = None
            }),
        ]);

        let marker_start_row = seg_row(&[
            (
                "insp-ms-none",
                "None",
                edge.marker_start == MarkerType::None,
                |e| e.marker_start = MarkerType::None,
            ),
            (
                "insp-ms-diamond",
                "Diamond",
                edge.marker_start == MarkerType::Diamond,
                |e| e.marker_start = MarkerType::Diamond,
            ),
            (
                "insp-ms-arrow",
                "Arrow",
                edge.marker_start == MarkerType::ArrowClosed,
                |e| e.marker_start = MarkerType::ArrowClosed,
            ),
        ]);

        let marker_end_row = seg_row(&[
            (
                "insp-me-closed",
                "Closed",
                edge.marker_end == MarkerType::ArrowClosed,
                |e| e.marker_end = MarkerType::ArrowClosed,
            ),
            (
                "insp-me-open",
                "Open",
                edge.marker_end == MarkerType::ArrowOpen,
                |e| e.marker_end = MarkerType::ArrowOpen,
            ),
            (
                "insp-me-diamond",
                "Diamond",
                edge.marker_end == MarkerType::Diamond,
                |e| e.marker_end = MarkerType::Diamond,
            ),
            (
                "insp-me-none",
                "Off",
                edge.marker_end == MarkerType::None,
                |e| e.marker_end = MarkerType::None,
            ),
        ]);

        let width_ids = ["insp-w-0", "insp-w-1", "insp-w-2", "insp-w-3"];
        let width_row = h_flex()
            .gap_1()
            .children(STROKE_WIDTHS.iter().enumerate().map(|(i, &w)| {
                segment_button(
                    width_ids[i],
                    &format!("{w}px"),
                    (current_width - w).abs() < 0.2,
                    tokens,
                    state.clone(),
                    edge_id.clone(),
                    cx,
                    move |e| e.stroke_width = Some(w),
                )
            }));

        let swatch_row = h_flex()
            .gap_1p5()
            .children(
                EDGE_SWATCHES
                    .iter()
                    .enumerate()
                    .map(|(idx, &(name, color))| {
                        let active = current_color == color;
                        let state_ref = state.clone();
                        let id_ref = edge_id.clone();
                        let mut dot = div()
                            .id(("insp-swatch", idx))
                            .role(gpui_kit::Role::Button)
                            .aria_label(name)
                            .focusable()
                            .tab_stop(true)
                            .cursor_pointer()
                            .size(px(20.0))
                            .rounded(px(5.0))
                            .bg(rgb(color))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                state_ref.update(cx, |s, cx| {
                                    if edit_edge(s, &id_ref, |e| e.color = Some(color)) {
                                        cx.notify();
                                    }
                                });
                                cx.notify();
                            }));
                        if active {
                            dot = dot.border_2().border_color(tokens.fg);
                        }
                        dot
                    }),
            );

        let state_del = state.clone();
        let id_del = edge_id.clone();
        let delete_btn = div()
            .id("insp-delete-edge")
            .role(gpui_kit::Role::Button)
            .focusable()
            .tab_stop(true)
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
            .text_color(tokens.fg)
            .child("Delete Edge")
            .on_click(cx.listener(move |_, _, _, cx| {
                state_del.update(cx, |s, cx| {
                    if !s.interactive
                        || !s
                            .edges
                            .iter()
                            .any(|e| e.id == id_del && e.selected && e.deletable && !e.hidden)
                    {
                        return;
                    }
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
                            .text_color(tokens.muted)
                            .child("Connection"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tokens.fg)
                            .child(format!("{} → {}", edge.source, edge.target)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(tokens.muted)
                            .child(format!("id: {}", edge.id)),
                    ),
            )
            .child(section("CURVE TYPE", curve_row.into_any_element(), tokens))
            .child(section(
                "START MARKER",
                marker_start_row.into_any_element(),
                tokens,
            ))
            .child(section(
                "END MARKER",
                marker_end_row.into_any_element(),
                tokens,
            ))
            .child(section(
                "ANIMATION & STROKE",
                style_row.into_any_element(),
                tokens,
            ))
            .child(section("EDGE LABEL", label_row.into_any_element(), tokens))
            .child(section(
                "STROKE WIDTH",
                width_row.into_any_element(),
                tokens,
            ))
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
                    .child(if delete_on_drop {
                        "Drag an endpoint to reconnect. Drop on empty canvas to delete."
                    } else {
                        "Drag an endpoint to reconnect. Press Esc to cancel."
                    }),
            )
            .children(can_delete.then_some(delete_btn))
            .into_any_element()
    } else if let Some(node) = selected_node {
        let edge_count = snapshot.get_connected_edges(&node.id).len();
        v_flex()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.muted)
                    .child("Node"),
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
            .child(card::controls(state, node.card_style, tokens, cx))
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
                    .child("Select a node to style its accent and corners, or a wire to edit its path and stroke."),
            )
            .into_any_element()
    };

    v_flex()
        .id("flow-inspector")
        .overflow_y_scroll()
        .w(px(if left { 220. } else { 252. }))
        .flex_shrink_0()
        .h_full()
        .bg(tokens.sidebar)
        .when(left, |el| el.border_r_1())
        .when(!left, |el| el.border_l_1())
        .border_color(tokens.sidebar_line)
        .p(px(12.0))
        .gap_2()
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
        .child(
            div()
                .text_xs()
                .text_color(tokens.muted)
                .child(key.to_owned()),
        )
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(tokens.fg_strong)
                .child(value.to_owned()),
        )
        .into_any_element()
}

pub(super) fn pill_button(
    id: impl Into<gpui_kit::ElementId>,
    active: bool,
    tokens: &Tokens,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .role(gpui_kit::Role::Button)
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .rounded(px(5.0))
        .border_1()
        .border_color(if active {
            rgb(ACCENT_BLUE).into()
        } else {
            tokens.line
        })
        .bg(if active {
            tokens.button_on
        } else {
            tokens.pane
        })
        .text_xs()
        .hover(|style| style.bg(tokens.button_hover))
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
    pill_button(id, active, tokens)
        .px(px(7.0))
        .py(px(3.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if active { tokens.fg } else { tokens.muted })
        .child(label.to_owned())
        .on_click(cx.listener(move |_, _, _, cx| {
            state.update(cx, |s, cx| {
                if edit_edge(s, &edge_id, &mutate) {
                    cx.notify();
                }
            });
            cx.notify();
        }))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspector_edits_respect_locks_and_record_only_real_changes() {
        let mut edge = FlowEdge::new("ab", "a", "b");
        edge.selected = true;
        let id = edge.id.clone();
        let mut state = FlowState::new(vec![], vec![edge]);
        let recolor = |edge: &mut FlowEdge| edge.color = Some(ACCENT_CYAN);
        state.interactive = false;
        assert!(!edit_edge(&mut state, &id, recolor));
        state.interactive = true;
        assert!(edit_edge(&mut state, &id, recolor));
        assert!(!edit_edge(&mut state, &id, recolor));
        assert!(state.undo());
        assert_eq!(state.edges[0].color, None);
        assert!(!state.can_undo());
    }
}
