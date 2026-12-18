use super::{FlowNode, FlowPoint, FlowState, ink, kind};
use std::collections::HashSet;

pub(crate) const RADIUS: f32 = 10.;

fn between(a: FlowPoint, b: FlowPoint, t: f32) -> FlowPoint {
    FlowPoint::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

fn weighted(n: &FlowNode) -> bool {
    kind(n) == "pencil"
        && !n.stroke_pressures.is_empty()
        && n.stroke_pressures.len() == n.stroke_points.len()
}

fn sample_at(a: FlowPoint, b: FlowPoint, t: f32, pa: f32, pb: f32) -> (FlowPoint, f32) {
    (between(a, b, t), pa + (pb - pa) * t)
}

// Intersect the segment with each brush disk. Input samples alone can be
// many pixels apart on both a fast pencil stroke and a fast eraser sweep.
fn cut(n: &FlowNode, brush: &[FlowPoint], radius: f32) -> Option<Vec<Vec<(FlowPoint, f32)>>> {
    let (w, h) = n.dimensions();
    let p = n.position;
    let nearby: Vec<_> = brush
        .iter()
        .filter(|q| {
            q.x >= p.x - radius
                && q.x <= p.x + w + radius
                && q.y >= p.y - radius
                && q.y <= p.y + h + radius
        })
        .collect();
    if nearby.is_empty() {
        return None;
    }
    let world = |q: FlowPoint| FlowPoint::new(p.x + q.x * w, p.y + q.y * h);
    let has_pressures = weighted(n);
    let mut parts = Vec::new();
    let mut run = Vec::new();
    let mut hit = false;
    let mut cuts = Vec::new();
    for (index, pair) in n.stroke_points.windows(2).enumerate() {
        let (a, b) = (world(pair[0]), world(pair[1]));
        let (pa, pb) = if has_pressures {
            (n.stroke_pressures[index], n.stroke_pressures[index + 1])
        } else {
            (0., 0.)
        };
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len = dx.hypot(dy);
        if len <= f32::EPSILON {
            continue;
        }
        cuts.clear();
        for q in &nearby {
            let (x, y) = (q.x - a.x, q.y - a.y);
            let along = (x * dx + y * dy) / len;
            let side = (x * dy - y * dx) / len;
            if side.abs() >= radius {
                continue;
            }
            let half = (radius * radius - side * side).sqrt();
            let lo = ((along - half) / len).max(0.);
            let hi = ((along + half) / len).min(1.);
            if lo < hi {
                cuts.push((lo, hi));
            }
        }
        cuts.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut start = 0_f32;
        for &(lo, hi) in &cuts {
            hit = true;
            if lo > start {
                if run.is_empty() {
                    run.push(sample_at(a, b, start, pa, pb));
                }
                run.push(sample_at(a, b, lo, pa, pb));
            }
            if !run.is_empty() {
                parts.push(std::mem::take(&mut run));
            }
            start = start.max(hi);
        }
        if start < 1. {
            if run.is_empty() {
                run.push(sample_at(a, b, start, pa, pb));
            }
            run.push(sample_at(a, b, 1., pa, pb));
        }
    }
    if !run.is_empty() {
        parts.push(run);
    }
    hit.then_some(parts)
}

pub(crate) fn sweep(path: &[FlowPoint], radius: f32, limit: usize) -> Option<Vec<FlowPoint>> {
    let first = path.first()?;
    let mut brush = vec![*first];
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let steps = ((b.x - a.x).hypot(b.y - a.y) / (radius * 0.5)).ceil() as usize;
        if steps > limit - brush.len() {
            return None;
        }
        for i in 1..=steps {
            brush.push(between(a, b, i as f32 / steps as f32));
        }
    }
    Some(brush)
}

pub(crate) fn pieces(
    s: &FlowState,
    n: &FlowNode,
    brush: &[FlowPoint],
    radius: f32,
    whole: bool,
) -> Option<Vec<FlowNode>> {
    let has_pressures = weighted(n);
    let parts = cut(n, brush, radius)?;
    let mut pieces = vec![];
    if !whole && kind(n) == "pencil" {
        for part in parts {
            let id = if pieces.is_empty() {
                n.id.clone()
            } else {
                s.unique_id("stroke")
            };
            let mut piece = if has_pressures {
                let points: Vec<FlowPoint> = part.iter().map(|(point, _)| *point).collect();
                let pressures: Vec<f32> = part.iter().map(|(_, pressure)| *pressure).collect();
                ink::stroke_with_pressures(&id, "pencil", &points, pressures)
            } else {
                let points: Vec<FlowPoint> = part.into_iter().map(|(point, _)| point).collect();
                ink::stroke(&id, "pencil", &points)
            };
            piece.stroke_color = n.stroke_color;
            piece.shape_style = n.shape_style;
            piece.sketch = n.sketch;
            piece.parent_id = n.parent_id.clone();
            piece.z_index = n.z_index;
            pieces.push(piece);
        }
    }
    Some(pieces)
}

pub(crate) fn removable(edge: &gpui_flow::FlowEdge) -> bool {
    edge.deletable && !edge.hidden && !edge.temporary
}

pub(crate) fn hit_links(
    s: &FlowState,
    brush: &[FlowPoint],
    radius: f32,
) -> HashSet<gpui_flow::EdgeId> {
    let mut links = HashSet::new();
    if !s.edges.is_empty() {
        let threshold = radius * s.viewport.zoom;
        for &p in brush {
            let (x, y) = s.viewport.flow_to_screen(p);
            if let Some(id) = gpui_flow::edges::hit_test_edges(s, x, y, threshold)
                && s.edges.iter().any(|e| e.id == id && removable(e))
            {
                links.insert(id);
            }
        }
    }
    links
}

pub(super) fn erase(s: &mut FlowState, path: &[FlowPoint], whole: bool) {
    let radius = RADIUS / s.viewport.zoom;
    let Some(brush) = sweep(path, radius, usize::MAX) else {
        return;
    };
    let mut links = hit_links(s, &brush, radius);
    let mut changes = vec![];
    for (index, n) in s.nodes.iter().enumerate() {
        if n.hidden || !n.deletable || n.stroke_points.is_empty() {
            continue;
        }
        if let Some(parts) = pieces(s, n, &brush, radius, whole) {
            changes.push((index, parts));
        }
    }
    if changes.is_empty() && links.is_empty() {
        return;
    }
    s.push_undo();
    for (i, pieces) in changes.into_iter().rev() {
        if pieces.is_empty() {
            let id = &s.nodes[i].id;
            links.extend(
                s.edges
                    .iter()
                    .filter(|e| e.source == *id || e.target == *id)
                    .map(|e| e.id.clone()),
            );
        }
        s.nodes.splice(i..=i, pieces);
    }
    s.rebuild_lookup();
    s.edges.retain(|e| !links.contains(&e.id));
    s.clear_selection();
    s.clear_focus();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spaces::architecture::card;
    #[test]
    fn fast_sweep_splits_resized_ink_and_undo_recovers_original() {
        let point = FlowPoint::new;
        let mut stroke = ink::stroke("pen", "pencil", &[point(0., 50.), point(100., 50.)])
            .stroke_color(0x778899);
        stroke.width = Some(216.);
        let mut state = FlowState::new(vec![stroke, card("box", "", "rectangle")], vec![]);
        state.viewport.zoom = 2.;
        let path = [point(104., 0.), point(104., 100.)];
        erase(&mut state, &path, false);
        assert_eq!(state.nodes.len(), 3);
        assert_eq!(state.nodes[1].stroke_color, Some(0x778899));
        assert_ne!(state.nodes[0].id, state.nodes[1].id);
        assert!((state.nodes[1].position.x - 105.).abs() < 0.01);
        assert!(state.undo());
        assert_eq!(state.nodes.len(), 2);
        assert_eq!(state.nodes[0].width, Some(216.));
        erase(&mut state, &path, true);
        assert_eq!(state.nodes.len(), 1);
        assert_eq!(state.nodes[0].id, "box");
    }

    #[test]
    fn partial_erase_preserves_variable_pressures_and_style_on_every_piece() {
        let point = FlowPoint::new;
        let points: Vec<_> = (0..=10)
            .map(|index| point(index as f32 * 10., 50.))
            .collect();
        let pressures: Vec<_> = (0..=10).map(|index| 0.2 + 0.05 * index as f32).collect();
        let mut stroke = ink::stroke_with_pressures("pen", "pencil", &points, pressures.clone())
            .stroke_color(0x778899);
        stroke.shape_style.stroke_width = Some(5);
        stroke.sketch = true;
        let mut state = FlowState::new(vec![stroke], vec![]);
        let path = [point(55., 0.), point(55., 100.)];
        erase(&mut state, &path, false);
        assert_eq!(state.nodes.len(), 2);
        for piece in &state.nodes {
            assert!(!piece.stroke_pressures.is_empty());
            assert_eq!(piece.stroke_pressures.len(), piece.stroke_points.len());
            assert!(
                piece
                    .stroke_pressures
                    .iter()
                    .all(|p| p.is_finite() && (0.0..=1.0).contains(p))
            );
            assert_eq!(piece.stroke_color, Some(0x778899));
            assert_eq!(piece.shape_style.stroke_width, Some(5));
            assert!(piece.sketch);
            assert!(piece.stroke_points.len() >= 2);
        }
        let left_end = *state.nodes[0].stroke_pressures.last().unwrap();
        let right_start = *state.nodes[1].stroke_pressures.first().unwrap();
        assert!(
            left_end < right_start,
            "split pressures should preserve gradient: {left_end} < {right_start}"
        );
        assert!(state.undo());
        assert_eq!(state.nodes.len(), 1);
        assert_eq!(state.nodes[0].stroke_pressures, pressures);
        assert_eq!(state.nodes[0].shape_style.stroke_width, Some(5));
    }
}
