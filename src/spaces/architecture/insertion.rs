use super::*;
use gpui_flow::{Connection, MarkerType};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Probe {
    node: String,
    zoom: f32,
}

impl Probe {
    pub(crate) fn preview(self, s: &mut FlowState) -> Option<serde_json::Value> {
        if !(0.02..=5.).contains(&self.zoom) || s.edges.len() >= 5000 {
            return None;
        }
        let node = s.get_node(&self.node.into())?;
        if node.parent_id.is_some() || !CYCLE.contains(&kind(node)) {
            return None;
        }
        let plan = plan_at_zoom(s, node, self.zoom)?;
        let edge = &s.edges[plan.edge];
        if !crate::diagram::reconnectable(edge) {
            return None;
        }
        let id = edge.id.clone();
        let positions = plan.endpoints;
        plan.apply(s);
        Some(serde_json::json!({"incoming":id,"outgoing":s.edges.last()?,"positions":positions}))
    }
}

pub(super) struct Plan {
    edge: usize,
    node: SharedString,
    position: FlowPoint,
    width: f32,
    endpoints: [FlowPoint; 2],
}

pub(super) fn drag_plan(s: &FlowState, bypass: bool) -> Option<Plan> {
    let [(id, origin)] = s.drag_state.as_ref()?.node_origins.as_slice() else {
        return None;
    };
    let n = s.get_node(id)?;
    if !n.dragging
        || n.position == *origin
        || n.parent_id.is_some()
        || s.proximity_preview.is_some()
    {
        return None;
    }
    plan(s, n, bypass)
}

fn overlaps(p: FlowPoint, (w, h): (f32, f32), other: &FlowNode) -> bool {
    let (ow, oh) = other.dimensions();
    p.x < other.position.x + ow + 8.
        && p.x + w + 8. > other.position.x
        && p.y < other.position.y + oh + 8.
        && p.y + h + 8. > other.position.y
}

pub(super) fn plan(s: &FlowState, n: &FlowNode, bypass: bool) -> Option<Plan> {
    if bypass {
        return None;
    }
    plan_at_zoom(s, n, s.viewport.zoom)
}

fn plan_at_zoom(s: &FlowState, n: &FlowNode, zoom: f32) -> Option<Plan> {
    if !s.interactive
        || !s.nodes_connectable
        || !n.connectable
        || n.hidden
        || !n.stroke_points.is_empty()
        || matches!(kind(n), "Boundary" | "text")
    {
        return None;
    }
    let (w, h) = n.dimensions();
    let p = n.position;
    let mid = FlowPoint::new(p.x + w / 2., p.y + h / 2.);
    let (x, y) = s.viewport.flow_to_screen(mid);
    let id = gpui_flow::edges::hit_test_edges_ignoring(
        s,
        x,
        y,
        10. * s.viewport.zoom / zoom,
        Some(&n.id),
    )?;
    let edge = s.edges.iter().position(|e| e.id == id)?;
    let e = &s.edges[edge];
    if !e.deletable
        || e.temporary
        || !e.waypoints.is_empty()
        || e.source == n.id
        || e.target == n.id
        || e.source == e.target
    {
        return None;
    }
    if s.get_node(&n.id).is_some() {
        let incoming = Connection {
            source: e.source.clone(),
            source_handle: e.source_handle.clone(),
            target: n.id.clone(),
            target_handle: None,
        };
        let outgoing = Connection {
            source: n.id.clone(),
            source_handle: None,
            target: e.target.clone(),
            target_handle: e.target_handle.clone(),
        };
        if ![incoming, outgoing]
            .iter()
            .all(|c| s.is_valid_reconnection(c, Some(&id)))
        {
            return None;
        }
    }
    let a = s.get_node(&e.source)?;
    let b = s.get_node(&e.target)?;
    let endpoints = destinations(s, n, a, b, mid, e.label.as_deref())?;
    Some(Plan {
        edge,
        node: n.id.clone(),
        position: p,
        width: w,
        endpoints,
    })
}

fn destinations(
    s: &FlowState,
    n: &FlowNode,
    a: &FlowNode,
    b: &FlowNode,
    mid: FlowPoint,
    label: Option<&str>,
) -> Option<[FlowPoint; 2]> {
    let p = n.position;
    let (w, h) = n.dimensions();
    let mut endpoints = [a.position, b.position];
    let others = || {
        s.nodes.iter().filter(|o| {
            !o.hidden
                && o.id != n.id
                && o.id != a.id
                && o.id != b.id
                && kind(o) != "Boundary"
                && o.stroke_points.is_empty()
        })
    };
    if others().any(|o| overlaps(p, (w, h), o)) {
        return None;
    }

    // Only open a straight row or column. Never move a group, a pinned step,
    // or an endpoint whose new position would collide with another shape.
    let tight = overlaps(p, (w, h), a) || overlaps(p, (w, h), b);
    let (aw, ah) = a.dimensions();
    let (bw, bh) = b.dimensions();
    let horizontal = (a.position.y + ah / 2. - b.position.y - bh / 2.).abs() < 1.;
    let vertical = (a.position.x + aw / 2. - b.position.x - bw / 2.).abs() < 1.;
    if horizontal == vertical {
        return (!tight).then_some(endpoints);
    }
    if tight || label.is_some() {
        let mut sides = [false; 2];
        for (i, o) in [a, b].into_iter().enumerate() {
            let (ow, oh) = o.dimensions();
            let dest = &mut endpoints[i];
            let (pos, len, center, start, end) = if horizontal {
                (&mut dest.x, ow, mid.x, p.x, p.x + w)
            } else {
                (&mut dest.y, oh, mid.y, p.y, p.y + h)
            };
            sides[i] = *pos + len <= center;
            // The incoming label needs room for the pill and both marker tips.
            // Bound the extra space so a long caption cannot shift a row arbitrarily.
            let gap = match (i, label, horizontal) {
                (0, Some(text), true) => 64. + 8. * text.chars().take(16).count() as f32,
                (0, Some(_), false) => 56.,
                _ if tight => 32.,
                _ => 0.,
            };
            if sides[i] {
                *pos = pos.min(start - gap - len);
            } else if *pos >= center {
                *pos = pos.max(end + gap);
            } else {
                return None;
            }
            if *dest != o.position
                && (!o.draggable
                    || !s.nodes_draggable
                    || o.parent_id.is_some()
                    || s.node_extent.is_some_and(|((x, y), (right, bottom))| {
                        dest.x < x || dest.y < y || dest.x + ow > right || dest.y + oh > bottom
                    })
                    || kind(o) == "Boundary"
                    || s.nodes
                        .iter()
                        .any(|child| child.parent_id.as_ref() == Some(&o.id))
                    || s.edges.iter().any(|link| {
                        !link.waypoints.is_empty() && (link.source == o.id || link.target == o.id)
                    })
                    || others().any(|other| overlaps(*dest, (ow, oh), other)))
            {
                return (!tight).then_some([a.position, b.position]);
            }
        }
        if sides[0] == sides[1] {
            return None;
        }
    }
    Some(endpoints)
}

impl Plan {
    pub(super) fn apply(self, s: &mut FlowState) {
        let mut outgoing = s.edges[self.edge].clone();
        for (id, p) in [&outgoing.source, &outgoing.target]
            .into_iter()
            .zip(self.endpoints)
        {
            if let Some(node) = s.get_node_mut(id) {
                node.position = p;
            }
        }
        outgoing.id = s.unique_id("link");
        outgoing.source = self.node.clone();
        outgoing.source_handle = None;
        outgoing.marker_start = MarkerType::None;
        outgoing.label = None;
        s.edges[self.edge].target = self.node;
        s.edges[self.edge].target_handle = None;
        s.edges.push(outgoing);
    }

    pub(super) fn preview(&self, s: &FlowState, cx: &App) -> AnyElement {
        let t = flow_tokens(cx);
        let e = &s.edges[self.edge];
        let mut layer = div().absolute().inset_0();
        let mut moves = false;
        for (id, p) in [&e.source, &e.target].into_iter().zip(self.endpoints) {
            let Some(n) = s.get_node(id) else { continue };
            moves |= p != n.position;
            let (x, y) = s.viewport.flow_to_screen(p);
            let (w, h) = n.dimensions();
            layer = layer.child(
                div()
                    .absolute()
                    .left(px(x - 4.))
                    .top(px(y - 4.))
                    .w(px(w * s.viewport.zoom + 8.))
                    .h(px(h * s.viewport.zoom + 8.))
                    .rounded_md()
                    .border_2()
                    .border_color(t.accent),
            );
        }
        let (x, y) = s.viewport.flow_to_screen(self.position);
        let width = s.canvas_size().map_or(260., |size| size.0);
        let left = (x + self.width * s.viewport.zoom / 2. - 130.).clamp(6., (width - 266.).max(6.));
        layer
            .child(
                div()
                    .absolute()
                    .left(px(left))
                    .top(px((y - 44.).max(8.)))
                    .w(px(260.))
                    .text_center()
                    .text_xs()
                    .text_color(t.fg_strong)
                    .bg(t.surface)
                    .border_1()
                    .border_color(t.accent)
                    .rounded_md()
                    .py_1()
                    .shadow_sm()
                    .child(if moves {
                        "Make room and insert · Option to bypass"
                    } else {
                        "Release to insert · Option to bypass"
                    }),
            )
            .into_any_element()
    }
}
