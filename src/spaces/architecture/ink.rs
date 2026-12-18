use super::*;
use std::fmt::Write as _;

pub(crate) const PADDING: f32 = 4.;
pub(crate) const ARROW_PADDING: f32 = 10.;
pub(crate) const MAX_POINTS: usize = 4096;

pub(crate) fn is_stroke(kind: &str) -> bool {
    matches!(kind, "pencil" | "arrow" | "line")
}

pub(crate) fn editable(n: &FlowNode) -> bool {
    is_stroke(kind(n)) && !n.stroke_points.is_empty() && n.selectable && n.draggable && !n.hidden
}

pub fn stroke(id: &str, tool: &str, samples: &[FlowPoint]) -> FlowNode {
    let first = samples[0];
    let (mut x, mut y, mut right, mut bottom) = (first.x, first.y, first.x, first.y);
    for p in samples {
        x = x.min(p.x);
        y = y.min(p.y);
        right = right.max(p.x);
        bottom = bottom.max(p.y);
    }
    let pad = if tool == "arrow" {
        ARROW_PADDING
    } else {
        PADDING
    };
    let (width, height) = (right - x + pad * 2., bottom - y + pad * 2.);
    let points = samples
        .iter()
        .map(|p| FlowPoint::new((p.x - x + pad) / width, (p.y - y + pad) / height))
        .collect();
    normalized(
        id,
        tool,
        FlowPoint::new(x - pad, y - pad),
        [width, height],
        points,
    )
}

pub fn stroke_with_pressures(
    id: &str,
    tool: &str,
    samples: &[FlowPoint],
    pressures: Vec<f32>,
) -> FlowNode {
    if tool != "pencil" || pressures.len() != samples.len() || pressures.is_empty() {
        return stroke(id, tool, samples);
    }
    let first = samples[0];
    let (mut x, mut y, mut right, mut bottom) = (first.x, first.y, first.x, first.y);
    for p in samples {
        x = x.min(p.x);
        y = y.min(p.y);
        right = right.max(p.x);
        bottom = bottom.max(p.y);
    }
    let pad = PADDING + 4.0;
    let (width, height) = (right - x + pad * 2., bottom - y + pad * 2.);
    let points = samples
        .iter()
        .map(|p| FlowPoint::new((p.x - x + pad) / width, (p.y - y + pad) / height))
        .collect();
    let mut node = normalized(
        id,
        tool,
        FlowPoint::new(x - pad, y - pad),
        [width, height],
        points,
    );
    node.stroke_pressures = pressures
        .into_iter()
        .map(gpui_flow::clamp_stroke_pressure)
        .collect();
    node
}

pub(crate) fn normalized(
    id: &str,
    tool: &str,
    position: FlowPoint,
    [width, height]: [f32; 2],
    points: Vec<FlowPoint>,
) -> FlowNode {
    let mut n = FlowNode::new(id, position.x, position.y)
        .size(width, height)
        .node_type(tool)
        .resizable(true)
        .min_size(8., 8.);
    n.connectable = false;
    n.stroke_points = points;
    n
}

#[allow(dead_code)]
pub fn render(n: &FlowNode, default: u32) -> String {
    render_styled(n, default, gpui_flow::VisualStyle::Clean, false)
}

pub fn render_styled(
    n: &FlowNode,
    default: u32,
    doc_style: gpui_flow::VisualStyle,
    dark: bool,
) -> String {
    use gpui_flow::VisualStyle;
    let eff = doc_style.effective(n.sketch);
    let (w, h) = n.dimensions();
    let color = n.stroke_color.unwrap_or(match eff {
        VisualStyle::Blueprint => 0xe6f4ff,
        VisualStyle::Notebook => {
            if dark {
                0x9ec5ff
            } else {
                0x24488a
            }
        }
        VisualStyle::Comic => 0x111827,
        VisualStyle::Architectural => {
            if dark {
                0xd7dee6
            } else {
                0x24292f
            }
        }
        _ => default,
    });
    let mut pts = n.stroke_points.iter().map(|p| (p.x * w, p.y * h));
    let Some((x, y)) = pts.next() else {
        return String::new();
    };
    let mut d = format!("M{x:.2} {y:.2}");
    let mut last = (x, y);
    for (u, v) in pts {
        let (a, b) = last;
        write!(d, "Q{a:.2} {b:.2} {:.2} {:.2}", (a + u) / 2., (b + v) / 2.).unwrap();
        last = (u, v);
    }
    let (u, v) = last;
    write!(d, "L{u:.2} {v:.2}").unwrap();
    if kind(n) == "arrow" {
        let angle = (v - y).atan2(u - x);
        let len = ((v - y).hypot(u - x) * 0.4).min(14.);
        for delta in [0.48, -0.48] {
            write!(
                d,
                "M{u:.2} {v:.2}l{:.2} {:.2}",
                -len * (angle + delta).cos(),
                -len * (angle + delta).sin()
            )
            .unwrap();
        }
    }
    let hex = format!("#{color:06x}");
    let default_width = match eff {
        VisualStyle::Marker => 3.4,
        VisualStyle::Notebook => 2.0,
        VisualStyle::Blueprint => 2.0,
        VisualStyle::Architectural => 1.5,
        VisualStyle::Comic => 3.0,
        _ => 2.5,
    };
    let width = n.shape_style.width(default_width);
    if kind(n) == "pencil"
        && !n.stroke_pressures.is_empty()
        && n.stroke_pressures.len() == n.stroke_points.len()
    {
        let pts: Vec<FlowPoint> = n
            .stroke_points
            .iter()
            .map(|p| FlowPoint::new(p.x * w, p.y * h))
            .collect();
        if let Some(outline) =
            gpui_flow::ink::variable_width_outline_svg_path(&pts, &n.stroke_pressures, width)
        {
            return format!(r##"<path d="{outline}" fill="{hex}" data-variable-ink="1"/>"##);
        }
    }
    match eff {
        VisualStyle::Pencil if kind(n) != "pencil" => sketch::contour(&d, "none", color, &n.id),
        VisualStyle::Marker if kind(n) != "pencil" => {
            sketch::marker_contour(&d, "none", &hex, &n.id, 3.4)
        }
        VisualStyle::Notebook if kind(n) != "pencil" => {
            sketch::notebook_contour(&d, "none", &hex, &n.id, 2.0)
        }
        _ => format!(
            r##"<path d="{d}" fill="none" stroke="{hex}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"/>"##
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::stroke;
    use crate::spaces::architecture::{formats::Drawing, stencils::Library};
    use gpui_flow::{FlowPoint, FlowState};

    #[test]
    fn reverse_stroke_survives_move_resize_and_reopen() {
        let mut n = stroke(
            "p",
            "pencil",
            &[
                FlowPoint::new(90., 90.),
                FlowPoint::new(2., 8.),
                FlowPoint::new(60., 38.),
            ],
        );
        let before = super::render(&n, 0);
        n.position.x += 80.;
        assert_eq!(before, super::render(&n, 0));
        n.width = Some(220.);
        let resized = super::render(&n, 0);
        assert_ne!(before, resized);
        let bytes = Drawing::snapshot(&FlowState::new(vec![n], vec![]), &Library::new())
            .encode()
            .unwrap();
        let (doc, _) = Drawing::decode(bytes.as_bytes()).unwrap();
        assert_eq!(resized, super::render(&doc.nodes[0], 0));
    }

    #[test]
    fn custom_stroke_color_and_width_render_and_round_trip() {
        let mut n = stroke(
            "p",
            "pencil",
            &[
                FlowPoint::new(10., 10.),
                FlowPoint::new(50., 20.),
                FlowPoint::new(90., 10.),
            ],
        );
        n.stroke_color = Some(0x147565);
        n.shape_style.stroke_width = Some(5);
        let svg = super::render_styled(&n, 0, gpui_flow::VisualStyle::Clean, false);
        assert!(svg.contains("stroke=\"#147565\""));
        assert!(svg.contains("stroke-width=\"5\""));
        let bytes = Drawing::snapshot(&FlowState::new(vec![n], vec![]), &Library::new())
            .encode()
            .unwrap();
        let (doc, _) = Drawing::decode(bytes.as_bytes()).unwrap();
        assert_eq!(doc.nodes[0].stroke_color, Some(0x147565));
        assert_eq!(doc.nodes[0].shape_style.stroke_width, Some(5));
        assert_eq!(
            super::render_styled(&doc.nodes[0], 0, gpui_flow::VisualStyle::Clean, false),
            svg
        );
    }

    #[test]
    fn pressure_stroke_renders_variable_outline_and_round_trips() {
        use super::{render_styled, stroke_with_pressures};

        let samples = [
            FlowPoint::new(10., 20.),
            FlowPoint::new(50., 30.),
            FlowPoint::new(90., 20.),
        ];
        let pressures = vec![0.15, 0.9, 0.35];
        let mut n = stroke_with_pressures("pen", "pencil", &samples, pressures.clone());
        assert_eq!(n.stroke_pressures, pressures);
        n.stroke_color = Some(0x147565);
        n.shape_style.stroke_width = Some(5);
        let svg = render_styled(&n, 0, gpui_flow::VisualStyle::Clean, false);
        assert!(svg.contains("data-variable-ink=\"1\""), "{svg}");
        assert!(svg.contains("fill=\"#147565\""), "{svg}");
        assert!(!svg.contains("stroke-width="), "{svg}");

        let bytes = Drawing::snapshot(&FlowState::new(vec![n.clone()], vec![]), &Library::new())
            .encode()
            .unwrap();
        let (doc, _) = Drawing::decode(bytes.as_bytes()).unwrap();
        assert_eq!(doc.nodes[0].stroke_pressures, pressures);
        assert_eq!(
            render_styled(&doc.nodes[0], 0, gpui_flow::VisualStyle::Clean, false),
            svg
        );

        let uniform = stroke(
            "uniform",
            "pencil",
            &[FlowPoint::new(10., 10.), FlowPoint::new(40., 30.)],
        );
        let uniform_svg = render_styled(&uniform, 0, gpui_flow::VisualStyle::Clean, false);
        assert!(!uniform_svg.contains("data-variable-ink"));
        assert!(uniform_svg.contains("fill=\"none\""));
        assert!(uniform_svg.contains("stroke=\"#000000\""), "{uniform_svg}");

        let fallback = stroke_with_pressures("uniform", "pencil", &samples, vec![0.5]);
        assert!(fallback.stroke_pressures.is_empty());
        assert_eq!(
            fallback.stroke_points,
            stroke("uniform", "pencil", &samples).stroke_points
        );
    }
}
