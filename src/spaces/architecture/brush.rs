use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Appearance {
    fill: Option<u32>,
    stroke: Option<u32>,
    style: gpui_flow::ShapeStyle,
    sketch: bool,
    #[serde(default, skip_serializing_if = "gpui_flow::TextStyle::is_default")]
    pub(crate) text: gpui_flow::TextStyle,
}

impl Appearance {
    pub(crate) fn read(n: &FlowNode) -> Option<Self> {
        (!n.hidden
            && !n.locked
            && n.selectable
            && n.draggable
            && n.stroke_points.is_empty()
            && formats::simple(kind(n))
            && kind(n) != "text")
            .then_some(Self {
                fill: n.fill_color,
                stroke: n.stroke_color,
                style: n.shape_style,
                sketch: n.sketch,
                text: n.text_style,
            })
    }

    pub(crate) fn resolved(mut self, n: &FlowNode) -> Self {
        let fill = *self.fill.get_or_insert_with(|| paint::color(kind(n)));
        self.stroke
            .get_or_insert_with(|| paint::default_stroke(fill));
        self
    }

    pub(crate) fn valid(self) -> bool {
        self.fill
            .into_iter()
            .chain(self.stroke)
            .all(|c| c <= 0xffffff)
            && self.style.opacity <= 100
            && self.style.stroke_width.is_none_or(|w| (1..=6).contains(&w))
    }

    pub(crate) fn apply(self, n: &mut FlowNode) {
        n.fill_color = self.fill;
        n.stroke_color = self.stroke;
        n.shape_style = self.style;
        n.sketch = self.sketch;
        n.text_style = self.text;
    }

    pub(super) fn paint(self, state: &mut FlowState, target: Option<&SharedString>) {
        if !state.interactive
            || state.drag_state.is_some()
            || state.resize_state.is_some()
            || state.selection_box.is_some()
            || state.connecting.is_some()
            || state.context_menu.is_some()
            || state.waypoint_drag.is_some()
            || state.pan_drag.is_some()
        {
            return;
        }
        let changed = |n: &FlowNode| {
            target.map_or(n.selected, |id| id == &n.id)
                && Self::read(n).is_some_and(|old| old.resolved(n) != self)
        };
        if !state.nodes.iter().any(changed) {
            return;
        }
        state.push_undo();
        for n in &mut state.nodes {
            if changed(n) {
                self.apply(n)
            }
        }
    }
}

pub(super) fn editable(n: &FlowNode) -> bool {
    Appearance::read(n).is_some()
}

impl Architecture {
    pub(super) fn copy_style(&mut self, sticky: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(n) = direct::selected_shape(self.core.state.read(cx)) else {
            return;
        };
        let Some(style) = Appearance::read(n) else {
            return;
        };
        self.copied_style = Some(style.resolved(n));
        if sticky {
            self.select_tool("brush", w, cx);
        } else {
            self.toast = "Style copied · ⌥⌘V to apply".into();
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Appearance, FlowState, card};
    use crate::diagram::{Board, Diagram, Layout};
    use crate::spaces::architecture::{formats::Drawing, paint, stencils::Library};
    use serde_json::json;

    #[test]
    fn browser_style_edits_round_trip_through_draw_and_svg() {
        let mut source = card("a", "Source", "rectangle");
        source.fill_color = Some(0x123456);
        source.stroke_color = Some(0x654321);
        let style = Appearance::read(&source).unwrap();
        let state = FlowState::new(vec![source, card("b", "Target", "diamond")], vec![]);
        let json = Drawing::snapshot(&state, &Library::new()).encode().unwrap();
        let mut diagram = Diagram::decode(Board::Architecture, json.as_bytes()).unwrap();
        let mut edit = json!({"revision":diagram.revision,"positions":{"a":{"x":100,"y":20}},"styles":{"b":style}});
        edit["styles"]["b"]["style"]["opacity"] = 101.into();
        let before = diagram.state.nodes.clone();
        assert!(
            diagram
                .apply_layout(serde_json::from_value::<Layout>(edit.clone()).unwrap())
                .is_err()
        );
        assert_eq!(diagram.state.nodes, before);
        edit["styles"]["b"]["style"]["opacity"] = 100.into();
        diagram
            .apply_layout(serde_json::from_value(edit).unwrap())
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Draw.json");
        diagram.save(&path).unwrap();
        let reopened = Diagram::load(Board::Architecture, &path).unwrap();
        assert_eq!(reopened.state.nodes[0].position.x, 100.);
        assert_eq!(Appearance::read(&reopened.state.nodes[1]), Some(style));
        let svg = paint::svg(&reopened.state, &reopened.assets).unwrap();
        assert!(svg.contains("Target") && svg.matches("#123456").count() >= 2);
    }

    #[test]
    fn paste_is_one_edit_and_skips_locked_notes_and_equivalent_shapes() {
        let mut source = card("a", "Source", "rectangle");
        source.shape_style.opacity = 55;
        source.shape_style.stroke_width = Some(4);
        let style = Appearance::read(&source).unwrap().resolved(&source);
        let mut state = FlowState::new(
            vec![
                source,
                card("b", "B", "ellipse"),
                card("c", "C", "diamond"),
                card("d", "D", "text"),
                card("e", "E", "rectangle"),
            ],
            vec![],
        );
        for n in &mut state.nodes {
            n.selected = true;
        }
        state.nodes[4].draggable = false;
        let before = state.nodes.clone();
        style.paint(&mut state, None);
        let mut expected = before.clone();
        for n in &mut expected[1..3] {
            style.apply(n);
        }
        assert_eq!(state.nodes, expected);
        style.paint(&mut state, None);
        assert!(state.undo());
        assert_eq!(state.nodes, before);
        assert!(!state.undo());
        assert!(state.redo());
        assert_eq!(state.nodes, expected);
    }
}
