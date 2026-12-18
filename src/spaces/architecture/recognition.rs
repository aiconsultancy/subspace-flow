use super::{Architecture, Context, FlowNode, FlowPoint, Task, card};
use std::time::Duration;

pub(crate) const HOLD_MS: u64 = 420;
pub(crate) const SLOP: f32 = 4.;
pub(crate) const CLOSE: f32 = 48.;
pub(crate) const MIN_SAMPLES: usize = 8;

#[derive(Default)]
pub(super) struct Pause {
    pending: Option<(FlowPoint, Task<()>)>,
    pub shape: Option<FlowNode>,
}

impl Architecture {
    pub(super) fn pencil_moved(&mut self, point: FlowPoint, cx: &mut Context<Self>) {
        let defaults = self.effective_tool_defaults(cx);
        if !defaults.pencil.recognize {
            return;
        }
        let state = self.core.state.read(cx);
        let zoom = state.viewport.zoom;
        if defaults.pencil.gestures
            && gpui_flow::gestures::recognize_gesture(state, &self.pen, zoom).is_some()
        {
            self.pause = Pause::default();
            return;
        }
        if let Some((anchor, _)) = &self.pause.pending
            && (point.x - anchor.x).hypot(point.y - anchor.y) * zoom < SLOP
        {
            return;
        }
        self.pause = Pause::default();
        if self.pen.len() < MIN_SAMPLES {
            return;
        }
        let start = self.pen[0];
        if (point.x - start.x).hypot(point.y - start.y) * zoom > CLOSE {
            return;
        }
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(HOLD_MS))
                .await;
            _ = this.update(cx, |s, cx| {
                if s.tool != "pencil" || s.drag.is_none() {
                    return;
                }
                if let Some((kind, origin, width, height)) = recognize(&s.pen, zoom) {
                    let id = s.core.state.read(cx).unique_id("shape");
                    let mut shape = card(&id, "", kind)
                        .size(width, height)
                        .sketch(s.sketch_on(cx));
                    shape.position = origin;
                    let defaults = s.effective_tool_defaults(cx);
                    super::task_tray::apply_to_shape(&defaults, kind, &mut shape);
                    s.pause.shape = Some(shape);
                    cx.notify();
                }
            });
        });
        self.pause.pending = Some((point, task));
    }
}

// Normalise the loop into a unit box. Each outline has a different radius
// function; weighting errors by arc length keeps slow corners from dominating.
pub(crate) fn recognize(
    points: &[FlowPoint],
    zoom: f32,
) -> Option<(&'static str, FlowPoint, f32, f32)> {
    if points.len() < MIN_SAMPLES {
        return None;
    }
    let first = *points.first()?;
    let last = *points.last()?;
    if (first.x - last.x).hypot(first.y - last.y) * zoom > CLOSE {
        return None;
    }
    let (mut l, mut t, mut r, mut b) = (first.x, first.y, first.x, first.y);
    for p in points {
        l = l.min(p.x);
        t = t.min(p.y);
        r = r.max(p.x);
        b = b.max(p.y);
    }
    let (w, h) = (r - l, b - t);
    if w < 64.
        || h < 44.
        || w.min(h) * zoom < 28.
        || (first.x - last.x).hypot(first.y - last.y) > w.min(h) * 0.22
    {
        return None;
    }
    let unit = |p: FlowPoint| ((p.x - l) * 2. / w - 1., (p.y - t) * 2. / h - 1.);
    let mut length = 0.;
    let mut area = 0.;
    let mut errors = [0.; 3];
    for (&a, &b) in points.iter().zip(points.iter().cycle().skip(1)) {
        let ((x, y), (u, v)) = (unit(a), unit(b));
        let distance = (u - x).hypot(v - y);
        area += x * v - y * u;
        length += distance;
        let samples = (distance * 10.).ceil() as usize;
        for i in 0..samples {
            let f = (i as f32 + 0.5) / samples as f32;
            let (x, y) = ((x + f * (u - x)).abs(), (y + f * (v - y)).abs());
            for (error, radius) in errors.iter_mut().zip([x.max(y), x + y, x.hypot(y)]) {
                *error += (radius - 1.).powi(2) * distance / samples as f32;
            }
        }
    }
    let mut candidates = [
        ("rectangle", 8., 4., errors[0]),
        ("diamond", 4. * 2_f32.sqrt(), 2., errors[1]),
        (
            "ellipse",
            std::f32::consts::TAU,
            std::f32::consts::PI,
            errors[2],
        ),
    ];
    candidates.sort_by(|a, b| a.3.total_cmp(&b.3));
    let (kind, perimeter, target_area, error) = candidates[0];
    // Reject repeated laps and crossed loops. Require a clear winner:
    // its RMS error must be at most 60% of the runner-up's.
    if length > perimeter * 1.25
        || (area.abs() / 2. - target_area).abs() > target_area * 0.19
        || error > 0.009 * length
        || error > candidates[1].3 * 0.6_f32.powi(2)
    {
        return None;
    }
    Some((kind, FlowPoint::new(l, t), w, h))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn loop_points(radius: impl Fn(f32, f32) -> f32) -> Vec<FlowPoint> {
        (0..=64)
            .map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 64.;
                let (y, x) = a.sin_cos();
                let r = radius(x.abs(), y.abs());
                FlowPoint::new(
                    -130. + 117. * x / r + 3. * (a * 5.).sin(),
                    87. + 54. * y / r + 2. * (a * 7.).cos(),
                )
            })
            .collect()
    }
    #[test]
    fn recognizes_wobbly_loops_in_both_directions() {
        for (kind, mut points) in [
            ("rectangle", loop_points(f32::max)),
            ("diamond", loop_points(|x, y| x + y)),
            ("ellipse", loop_points(|_, _| 1.)),
        ] {
            assert_eq!(recognize(&points, 0.5).unwrap().0, kind);
            points.reverse();
            assert_eq!(recognize(&points, 2.).unwrap().0, kind);
        }
    }
    #[test]
    fn leaves_open_small_repeated_and_crossed_strokes_as_ink() {
        let ambiguous = loop_points(|x, y| (x.max(y) + 1.) / 2.);
        assert!(recognize(&ambiguous, 1.).is_none());
        let mut points = loop_points(|_, _| 1.);
        assert!(recognize(&points[..52], 1.).is_none());
        assert!(recognize(&points, 0.1).is_none());
        points.extend_from_within(..);
        assert!(recognize(&points, 1.).is_none());
        let bow = [(0., 0.), (160., 100.), (160., 0.), (0., 100.), (0., 0.)]
            .map(|(x, y)| FlowPoint::new(x, y));
        assert!(recognize(&bow, 1.).is_none());
    }
}
