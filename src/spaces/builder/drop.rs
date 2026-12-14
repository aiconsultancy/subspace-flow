use super::{ACCENT_EMERALD, PALETTE_NODE_SIZE, PaletteTemplate};
use gpui_flow::{
    Connection, ConnectionDrop, EdgeId, FlowEdge, FlowNode, FlowPoint, FlowState, FocusedElement,
    HandleType, MarkerType,
};

#[derive(Clone)]
pub(super) enum Target {
    Canvas,
    Port(ConnectionDrop),
    Wire(EdgeId),
}

pub(super) struct Plan {
    pub node: FlowNode,
    pub edges: Vec<FlowEdge>,
    replace: Option<EdgeId>,
}

pub(super) fn center(state: &FlowState) -> FlowPoint {
    let (w, h) = state.canvas_size().unwrap_or((900., 600.));
    state.viewport.screen_to_flow(w / 2., h / 2.)
}

// Prefer the requested position, then nearby open rows within the current view.
fn placement(state: &FlowState, point: FlowPoint, snap: bool) -> FlowPoint {
    let (w, h) = PALETTE_NODE_SIZE;
    let mut origin = FlowPoint::new(point.x - w / 2., point.y - h / 2.);
    if !snap {
        return state.clamp_node_position(origin.x, origin.y);
    }
    if state.snap_to_grid {
        origin.x = (origin.x / state.snap_grid.0).round() * state.snap_grid.0;
        origin.y = (origin.y / state.snap_grid.1).round() * state.snap_grid.1;
    }
    let (cw, ch) = state.canvas_size().unwrap_or((900., 600.));
    let mut best = state.clamp_node_position(origin.x, origin.y);
    let mut distance = f32::INFINITY;
    let rows = (ch / state.viewport.zoom / 100.).ceil().min(40.) as i32;
    let cols = (cw / state.viewport.zoom / 220.).ceil().min(40.) as i32;
    for row in -rows..=rows {
        for col in -cols..=cols {
            let p = state
                .clamp_node_position(origin.x + col as f32 * 220., origin.y + row as f32 * 100.);
            let (x, y) = state.viewport.flow_to_screen(p);
            let d = (p.x - origin.x).hypot(p.y - origin.y);
            if d >= distance
                || x < 0.
                || y < 0.
                || x + w * state.viewport.zoom > cw
                || y + h * state.viewport.zoom > ch
            {
                continue;
            }
            if state.nodes.iter().any(|n| {
                let (nw, nh) = n.dimensions();
                !n.hidden
                    && n.z_index >= 0
                    && p.x < n.position.x + nw + 16.
                    && p.x + w + 16. > n.position.x
                    && p.y < n.position.y + nh + 16.
                    && p.y + h + 16. > n.position.y
            }) {
                continue;
            }
            best = p;
            distance = d;
        }
    }
    best
}

pub(super) fn plan(
    state: &FlowState,
    template: PaletteTemplate,
    point: FlowPoint,
    target: &Target,
    seq: usize,
    magnets: bool,
) -> Option<Plan> {
    if !state.interactive {
        return None;
    }
    let pos = placement(state, point, magnets);
    // Opening and filtering a chooser must not advance the live ID allocator.
    let mut preview = FlowState::new(state.nodes.clone(), state.edges.clone());
    let id = preview.unique_id(template.id_prefix());
    let wire_id = preview.unique_id("wire");
    let mut node = FlowNode::new(id.clone(), pos.x, pos.y)
        .node_type(template.id_prefix())
        .label(format!("{} #{seq}", template.title()))
        .size(PALETTE_NODE_SIZE.0, PALETTE_NODE_SIZE.1)
        .handles(template.handles());
    node.selected = true;
    let mut plan = Plan {
        node,
        edges: vec![],
        replace: None,
    };
    if matches!(target, Target::Canvas) && (!magnets || state.proximity_connect_radius.is_none()) {
        return Some(plan);
    }
    // Check the candidate topology before touching selection, history or the live wire.
    preview.nodes.push(plan.node.clone());
    preview.rebuild_lookup();
    preview.connection_mode = state.connection_mode;
    let connect = |c: Connection| {
        let mut edge = FlowEdge::new(wire_id, c.source, c.target)
            .color(ACCENT_EMERALD)
            .stroke_width(2.2)
            .animated(true);
        edge.source_handle = c.source_handle;
        edge.target_handle = c.target_handle;
        plan.edges.push(edge);
    };
    match target {
        Target::Canvas => {
            if state.nodes_connectable
                && let Some(radius) = state.proximity_connect_radius
                && let Some((src, dst)) = preview.find_proximity_candidate(&id, radius)
                && let Some(c) = preview.connection_between(&src, &dst)
            {
                connect(c);
            }
        }
        Target::Port(drop) => {
            if !state.can_start_connection(&drop.from_node, &drop.from_handle, drop.from_type) {
                return None;
            }
            let mut c = match drop.from_type {
                HandleType::Source => preview.connection_between(&drop.from_node, &id)?,
                HandleType::Target => preview.connection_between(&id, &drop.from_node)?,
            };
            match drop.from_type {
                HandleType::Source => c.source_handle = drop.from_handle.clone(),
                HandleType::Target => c.target_handle = drop.from_handle.clone(),
            }
            if !preview.is_valid_connection(&c) {
                return None;
            }
            connect(c);
        }
        Target::Wire(edge_id) => {
            let old = state.edges.iter().find(|e| e.id == *edge_id)?;
            if !state.nodes_connectable || !old.deletable || old.hidden || old.temporary {
                return None;
            }
            preview.edges.retain(|e| e.id != *edge_id);
            let mut left = preview.connection_between(&old.source, &id)?;
            let mut right = preview.connection_between(&id, &old.target)?;
            left.source_handle = old.source_handle.clone();
            right.target_handle = old.target_handle.clone();
            if !preview.is_valid_connection(&left) || !preview.is_valid_connection(&right) {
                return None;
            }
            let mut a = old.clone();
            let mut b = old.clone();
            a.target = id.clone();
            a.target_handle = left.target_handle;
            a.marker_end = MarkerType::None;
            b.id = preview.unique_id("split");
            b.source = id;
            b.source_handle = right.source_handle;
            b.marker_start = MarkerType::None;
            b.label = None;
            let split = a
                .waypoints
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    let dist = |p: &FlowPoint| (p.x - point.x).hypot(p.y - point.y);
                    dist(a).total_cmp(&dist(b))
                })
                .map_or(0, |(i, _)| i + 1);
            b.waypoints = a.waypoints.split_off(split);
            plan.edges = vec![a, b];
            plan.replace = Some(edge_id.clone());
        }
    }
    Some(plan)
}

impl Plan {
    pub fn commit(self, state: &mut FlowState) {
        state.push_undo();
        for n in &mut state.nodes {
            n.selected = false;
        }
        if let Some(id) = self.replace {
            state.edges.retain(|e| e.id != id);
        }
        state.edges.extend(self.edges);
        for edge in &mut state.edges {
            edge.selected = false;
        }
        state.focused_element = Some(FocusedElement::Node(self.node.id.clone()));
        state.nodes.push(self.node);
        state.rebuild_lookup();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_flow::{HandleDef, HandlePosition};

    #[test]
    fn wire_insertion_preserves_both_outer_ports_and_undo_restores_selection() {
        let mut old = FlowEdge::new("path", "branch", "sink")
            .source_handle("false")
            .target_handle("in");
        old.selected = true;
        let mut state = FlowState::new(
            vec![
                FlowNode::new("branch", 0., 100.).handles(PaletteTemplate::Condition.handles()),
                FlowNode::new("sink", 600., 100.)
                    .handles(vec![HandleDef::target(HandlePosition::Left).id("in")]),
            ],
            vec![old.clone()],
        );
        let target = Target::Wire(old.id.clone());
        let point = FlowPoint::new(400., 125.);
        for t in [PaletteTemplate::Trigger, PaletteTemplate::Output] {
            assert!(plan(&state, t, point, &target, 4, true).is_none());
        }
        let candidate = plan(&state, PaletteTemplate::Filter, point, &target, 4, true).unwrap();
        assert_eq!(state.undo_depth(), 0);
        candidate.commit(&mut state);
        assert_eq!(state.edges.len(), 2);
        assert_eq!(state.edges[0].source_handle.as_deref(), Some("false"));
        assert_eq!(state.edges[1].target_handle.as_deref(), Some("in"));
        assert!(state.edges.iter().all(|e| !e.selected));
        assert_eq!(
            state.selected_node_id(),
            Some(state.edges[0].target.clone())
        );
        assert_eq!(state.edges[0].target, state.edges[1].source);
        assert_eq!(state.undo_depth(), 1);
        state.undo();
        assert_eq!(state.edges, vec![old]);
        assert_eq!(state.nodes.len(), 2);
    }

    #[test]
    fn chooser_respects_direction_and_preserves_the_grabbed_port() {
        for direction in [HandleType::Source, HandleType::Target] {
            let handle = match direction {
                HandleType::Source => HandleDef::source(HandlePosition::Bottom),
                HandleType::Target => HandleDef::target(HandlePosition::Top),
            }
            .id("branch");
            let mut state = FlowState::new(
                vec![
                    FlowNode::new("original", 0., 0.).handles(vec![handle]),
                    FlowNode::new("transform-1", 200., 0.),
                ],
                vec![],
            );
            let point = FlowPoint::new(500., 300.);
            let target = Target::Port(ConnectionDrop {
                from_node: "original".into(),
                from_handle: Some("branch".into()),
                from_type: direction,
                flow_position: point,
            });
            let incompatible = if direction == HandleType::Source {
                PaletteTemplate::Trigger
            } else {
                PaletteTemplate::Output
            };
            assert!(plan(&state, incompatible, point, &target, 4, true).is_none());
            plan(&state, PaletteTemplate::Transform, point, &target, 4, true)
                .unwrap()
                .commit(&mut state);
            let edge = &state.edges[0];
            assert_ne!(state.nodes[2].id, state.nodes[1].id);
            match direction {
                HandleType::Source => assert_eq!(edge.source_handle.as_deref(), Some("branch")),
                HandleType::Target => assert_eq!(edge.target_handle.as_deref(), Some("branch")),
            }
            state.undo();
            assert_eq!(state.nodes.len(), 2);
            assert!(state.edges.is_empty());
        }
    }

    #[test]
    fn click_uses_panned_view_and_delete_targets_only_the_new_node() {
        let mut original = FlowNode::new("keep", 0., 0.);
        original.selected = true;
        let mut s = FlowState::new(vec![original], vec![]);
        s.viewport.x = -2000.;
        let point = center(&s);
        plan(
            &s,
            PaletteTemplate::Condition,
            point,
            &Target::Canvas,
            4,
            true,
        )
        .unwrap()
        .commit(&mut s);
        assert!(s.nodes[1].position.x > 2000.);
        assert!(!s.nodes[0].selected);
        s.delete_selected();
        assert_eq!(s.nodes.len(), 1);
        assert_eq!(s.nodes[0].id.as_ref(), "keep");
    }
}
