use super::*;
use gpui_flow::{Accent, CardStyle, CornerCurve};

fn edit(state: &mut FlowState, update: impl Fn(&mut CardStyle)) -> bool {
    if !state.interactive {
        return false;
    }
    let mut changed = false;
    for i in 0..state.nodes.len() {
        let node = &state.nodes[i];
        if !node.selected || node.hidden {
            continue;
        }
        let mut style = node.card_style;
        update(&mut style);
        if style == node.card_style {
            continue;
        }
        if !changed {
            state.push_undo();
            changed = true;
        }
        state.nodes[i].card_style = style;
    }
    changed
}

fn choices<V: 'static, T: Copy + PartialEq + 'static>(
    state: &Entity<FlowState>,
    tokens: &Tokens,
    cx: &mut Context<V>,
    title: &'static str,
    current: T,
    options: &[(&str, T)],
    set: fn(&mut CardStyle, T),
) -> AnyElement {
    let buttons = options.iter().enumerate().map(|(i, &(label, value))| {
        let active = value == current;
        let state = state.clone();
        div()
            .id((title, i))
            .role(gpui_kit::Role::Button)
            .aria_label(format!("{title}: {label}"))
            .focusable()
            .tab_stop(true)
            .cursor_pointer()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .h(px(26.))
            .text_xs()
            .text_color(tokens.fg)
            .rounded(px(5.))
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
            .hover(|s| s.bg(tokens.button_hover))
            .focus_visible(|s| s.border_color(tokens.fg))
            .on_click(cx.listener(move |_, _, _, cx| {
                state.update(cx, |s, cx| {
                    if edit(s, |style| set(style, value)) {
                        cx.notify();
                    }
                });
                cx.notify();
            }))
            .child(label.to_owned())
    });
    section(
        title,
        h_flex().gap_1().children(buttons).into_any_element(),
        tokens,
    )
}

pub(super) fn controls<V: 'static>(
    state: &Entity<FlowState>,
    style: CardStyle,
    tokens: &Tokens,
    cx: &mut Context<V>,
) -> AnyElement {
    if !state.read(cx).interactive {
        return div()
            .text_xs()
            .text_color(tokens.muted)
            .child("Unlock the canvas to edit styles.")
            .into_any_element();
    }
    let mut panel = v_flex().gap_2().mt_1().child(choices(
        state,
        tokens,
        cx,
        "Accent",
        style.accent,
        &[
            ("Inset", Accent::Inset),
            ("Flush", Accent::Flush),
            ("Outline", Accent::Outline),
            ("Off", Accent::None),
        ],
        |s, v| s.accent = v,
    ));
    if style.accent != Accent::None {
        panel = panel.child(choices(
            state,
            tokens,
            cx,
            "Width · px",
            style.width,
            &[("1", 1), ("2", 2), ("3", 3), ("4", 4), ("6", 6), ("8", 8)],
            |s, v| s.width = v,
        ));
    }
    let spacing = [
        ("0", 0),
        ("4", 4),
        ("6", 6),
        ("8", 8),
        ("12", 12),
        ("16", 16),
    ];
    let gap = if style.accent == Accent::Inset {
        "Side gaps · px"
    } else {
        "Text padding · px"
    };
    panel = panel.child(choices(
        state,
        tokens,
        cx,
        gap,
        style.gap,
        &spacing,
        |s, v| s.gap = v,
    ));
    if style.accent == Accent::Inset {
        panel = panel
            .child(choices(
                state,
                tokens,
                cx,
                "Top and bottom · px",
                style.inset,
                &spacing,
                |s, v| s.inset = v,
            ))
            .child(choices(
                state,
                tokens,
                cx,
                "Rail radius · px",
                style.rail_radius,
                &[("0", 0), ("1", 1), ("2", 2), ("3", 3), ("4", 4)],
                |s, v| s.rail_radius = v,
            ));
    }
    let state_reset = state.clone();
    panel
        .child(choices(
            state,
            tokens,
            cx,
            "Card radius · px",
            style.radius,
            &[
                ("0", 0),
                ("4", 4),
                ("8", 8),
                ("12", 12),
                ("16", 16),
                ("24", 24),
            ],
            |s, v| s.radius = v,
        ))
        .child(choices(
            state,
            tokens,
            cx,
            "Corner curve",
            style.curve,
            &[
                ("Circular", CornerCurve::Circular),
                ("Continuous", CornerCurve::Continuous),
            ],
            |s, v| s.curve = v,
        ))
        .child(
            div()
                .id("card-reset")
                .role(gpui_kit::Role::Button)
                .tab_stop(true)
                .focusable()
                .cursor_pointer()
                .mt_1()
                .py_1()
                .text_xs()
                .text_color(tokens.fg)
                .hover(|s| s.bg(tokens.button_hover))
                .on_click(cx.listener(move |_, _, _, cx| {
                    state_reset.update(cx, |s, cx| {
                        if edit(s, |style| *style = CardStyle::default()) {
                            cx.notify();
                        }
                    });
                    cx.notify();
                }))
                .child("Reset card style"),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn styling_selection_is_one_edit_and_preserves_other_properties() {
        let mut s = FlowState::new(
            vec![
                gpui_flow::FlowNode::new("a", 0., 0.),
                gpui_flow::FlowNode::new("b", 210., 0.),
                gpui_flow::FlowNode::new("c", 420., 0.),
            ],
            vec![],
        );
        s.nodes[0].selected = true;
        s.nodes[1].selected = true;
        s.nodes[1].card_style.radius = 16;
        let outline = |style: &mut CardStyle| style.accent = Accent::Outline;
        s.interactive = false;
        assert!(!edit(&mut s, outline));
        s.interactive = true;
        assert!(edit(&mut s, outline));
        assert!(!edit(&mut s, outline));
        assert_eq!(s.nodes[1].card_style.radius, 16);
        assert_eq!(s.nodes[2].card_style, CardStyle::default());
        assert_eq!(s.undo_depth(), 1);
        s.undo();
        assert_eq!(s.nodes[0].card_style, CardStyle::default());
        assert_eq!(s.nodes[1].card_style.accent, Accent::Inset);
    }
}
