use super::*;
use gpui_kit::component::tooltip::Tooltip;

pub(super) const FILLS: [(&str, u32); 5] = [
    ("Sky", 0xdceaff),
    ("Mint", 0xcaf1df),
    ("Honey", 0xffedb5),
    ("Coral", 0xfbd9d0),
    ("Lilac", 0xd8c2ff),
];
pub(super) const STROKES: [(&str, u32); 5] = [
    ("Ink", 0x263752),
    ("Teal", 0x147565),
    ("Amber", 0xa55b13),
    ("Rose", 0xa13b55),
    ("Indigo", 0x5546a8),
];

const WIDTHS: [Option<u8>; 4] = [None, Some(3), Some(5), Some(1)];
const OPACITIES: [u8; 3] = [100, 75, 50];
const RADII: [Option<u8>; 3] = [None, Some(12), Some(32)];

fn advance<T: Copy + PartialEq>(values: &[T], current: T) -> T {
    let index = values.iter().position(|&v| v == current);
    index
        .and_then(|i| values.get(i + 1))
        .copied()
        .unwrap_or(values[0])
}

pub(crate) fn browser_palette(state: &FlowState) -> serde_json::Value {
    let defaults: std::collections::HashMap<_, _> = formats::BASIC
        .iter()
        .chain(formats::VISIO)
        .map(|&(kind, _)| (kind, paint::color(kind)))
        .collect();
    // A copied custom fill can become the input to Reset stroke on another shape.
    let outlines: std::collections::HashMap<_, _> = defaults
        .values()
        .copied()
        .chain(FILLS.map(|(_, color)| color))
        .chain(state.nodes.iter().filter_map(|n| n.fill_color))
        .map(|fill| (fill, paint::default_stroke(fill)))
        .collect();
    serde_json::json!({
        "fill": FILLS, "stroke": STROKES, "defaults": defaults, "outlines": outlines,
        "presets": {"stroke_width": WIDTHS, "opacity": OPACITIES, "radius": RADII}
    })
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Channel {
    Fill,
    Stroke,
}

impl Channel {
    fn label(self) -> &'static str {
        match self {
            Self::Fill => "Fill",
            Self::Stroke => "Stroke",
        }
    }

    fn color(self, n: &FlowNode) -> u32 {
        let fill = n.fill_color.unwrap_or_else(|| paint::color(kind(n)));
        match self {
            Self::Fill => fill,
            Self::Stroke => n
                .stroke_color
                .unwrap_or_else(|| paint::default_stroke(fill)),
        }
    }

    fn apply(self, state: &mut FlowState, id: &SharedString, color: Option<u32>) {
        let Some(n) = state.get_node(id) else { return };
        let current = match self {
            Self::Fill => n.fill_color,
            Self::Stroke => n.stroke_color,
        };
        if !n.selected || current == color || color == Some(self.color(n)) {
            return;
        }
        state.push_undo();
        let Some(n) = state.get_node_mut(id) else {
            return;
        };
        match self {
            Self::Fill => n.fill_color = color,
            Self::Stroke => n.stroke_color = color,
        }
    }
}

impl Architecture {
    pub(super) fn style_palette(&self, id: SharedString, cx: &mut Context<Self>) -> AnyElement {
        let Some(n) = self.core.state.read(cx).get_node(&id) else {
            return div().into_any_element();
        };
        let style = n.shape_style;
        let rectangle = kind(n) == "rectangle";
        let mut row = h_flex().gap_1();
        let mut add = |key, width, label: String, next| {
            let id = id.clone();
            div().w(px(width)).text_center().child(Self::button(
                key,
                label,
                false,
                cx,
                move |s, w, cx| {
                    s.edit(cx, |state| {
                        if !state
                            .get_node(&id)
                            .is_some_and(|n| n.selected && n.shape_style != next)
                        {
                            return;
                        }
                        state.push_undo();
                        if let Some(n) = state.get_node_mut(&id) {
                            n.shape_style = next;
                        }
                    });
                    w.focus(&s.core.flow.focus_handle(cx), cx);
                },
            ))
        };
        let mut next = style;
        next.stroke_width = advance(&WIDTHS, style.stroke_width);
        row = row.child(add(
            "outline-width",
            80.,
            style
                .stroke_width
                .map_or_else(|| "Width Auto".into(), |v| format!("Width {v} px")),
            next,
        ));
        next = style;
        next.opacity = advance(&OPACITIES, style.opacity);
        row = row.child(add(
            "shape-opacity",
            96.,
            format!("Opacity {}%", style.opacity),
            next,
        ));
        if rectangle {
            next = style;
            next.radius = advance(&RADII, style.radius.filter(|&r| r != 0));
            row = row.child(add(
                "corner-radius",
                76.,
                format!("Radius {}", style.radius.unwrap_or_default()),
                next,
            ));
        }
        row.into_any_element()
    }

    pub(super) fn shape_palette(&self, id: SharedString, cx: &mut Context<Self>) -> AnyElement {
        let t = flow_tokens(cx);
        let Some(n) = self.core.state.read(cx).get_node(&id) else {
            return div().into_any_element();
        };
        let active = self.paint_channel;
        let current = active.color(n);
        let mut row = h_flex().gap_1();
        for channel in [Channel::Fill, Channel::Stroke] {
            let color = channel.color(n);
            let label = channel.label();
            let preview = div()
                .size(px(14.))
                .rounded_full()
                .border_1()
                .border_color(t.line)
                .bg(rgb(color))
                .when(channel == Channel::Stroke, |el| {
                    el.flex().items_center().justify_center().child(
                        div()
                            .size(px(8.))
                            .rounded_full()
                            .bg(rgb(Channel::Fill.color(n))),
                    )
                });
            row = row.child(
                h_flex()
                    .id(label)
                    .role(Role::Button)
                    .aria_label(format!("{label} #{color:06X}"))
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .h(px(26.))
                    .px_1()
                    .gap_1()
                    .rounded_md()
                    .border_1()
                    .border_color(t.line)
                    .text_xs()
                    .text_color(t.fg)
                    .when(channel == active, |el| {
                        el.bg(t.button_on)
                            .border_color(t.accent)
                            .text_color(t.fg_strong)
                    })
                    .hover(|el| el.bg(t.button_hover))
                    .focus_visible(|el| el.border_color(t.fg_strong))
                    .tooltip(move |w, cx| {
                        Tooltip::new(format!("{label} · #{color:06X}")).build(w, cx)
                    })
                    .child(preview)
                    .child(label)
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.paint_channel = channel;
                        w.focus(&s.core.flow.focus_handle(cx), cx);
                        cx.notify();
                    })),
            );
        }
        let colors = match active {
            Channel::Fill => FILLS,
            Channel::Stroke => STROKES,
        };
        for (name, color) in colors {
            let id = id.clone();
            let label = active.label();
            row = row.child(
                div()
                    .id(name)
                    .role(Role::Button)
                    .aria_label(format!("{label}: {name}"))
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .size(px(20.))
                    .rounded_full()
                    .bg(rgb(color))
                    .border_1()
                    .border_color(t.muted)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .text_color(rgb(gpui_flow::readable_ink(color)))
                    .when(current == color, |el| el.child("✓"))
                    .hover(|el| el.border_color(t.fg_strong))
                    .focus_visible(|el| el.border_color(t.accent))
                    .tooltip(move |w, cx| {
                        Tooltip::new(format!("{label}: {name} · #{color:06X}")).build(w, cx)
                    })
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.edit(cx, |st| active.apply(st, &id, Some(color)));
                        w.focus(&s.core.flow.focus_handle(cx), cx);
                    })),
            );
        }
        row.child(tb(
            "reset-color",
            IconName::RotateCcw,
            "",
            match active {
                Channel::Fill => "Reset fill",
                Channel::Stroke => "Reset stroke",
            },
            false,
            move |s, cx| s.edit(cx, |st| active.apply(st, &id, None)),
            cx,
        ))
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{Channel, FlowState, Library, card, paint};

    #[test]
    fn browser_reset_uses_native_outlines_for_custom_and_default_fills() {
        let mut shape = card("review", "Review", "diamond");
        shape.fill_color = Some(0x101010);
        let palette = super::browser_palette(&FlowState::new(vec![shape], vec![]));
        assert_eq!(palette["outlines"][0x101010_u32.to_string()], 0xb4d6ef);
        assert_eq!(palette["defaults"]["diamond"], 0xffedb5);
        assert_eq!(palette["outlines"][0xffedb5_u32.to_string()], 0x263752);
    }

    #[test]
    fn independent_colors_survive_export_and_reset_in_one_undo_step() {
        for sketch in [false, true] {
            let mut shape = card("review", "Review", "diamond").sketch(sketch);
            shape.selected = true;
            let id = shape.id.clone();
            let mut state = FlowState::new(vec![shape], vec![]);
            Channel::Fill.apply(&mut state, &id, Some(0xffedb5));
            assert_eq!(state.undo_depth(), 0);
            Channel::Fill.apply(&mut state, &id, Some(0xcaf1df));
            Channel::Stroke.apply(&mut state, &id, Some(0xa13b55));
            Channel::Stroke.apply(&mut state, &id, Some(0xa13b55));
            assert_eq!(state.undo_depth(), 2);
            let svg = paint::svg(&state, &Library::new()).unwrap();
            assert!(svg.contains("fill=\"#caf1df\""));
            assert!(svg.contains("stroke=\"#a13b55\""));
            Channel::Stroke.apply(&mut state, &id, None);
            assert_eq!(state.nodes[0].stroke_color, None);
            assert_eq!(state.nodes[0].fill_color, Some(0xcaf1df));
            assert!(state.undo());
            assert_eq!(state.nodes[0].stroke_color, Some(0xa13b55));
            assert!(state.undo());
            assert_eq!(state.nodes[0].stroke_color, None);
            assert_eq!(state.nodes[0].fill_color, Some(0xcaf1df));
            assert!(state.undo());
            assert_eq!(state.nodes[0].fill_color, None);
        }
    }
}
