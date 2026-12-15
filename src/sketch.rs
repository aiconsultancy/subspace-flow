use gpui_flow::{FlowNode, FlowState, edges::sketch_strokes};
use gpui_kit::{Image, ImageFormat, Img, ObjectFit, StyledImage as _, img};
use kurbo::{BezPath, PathEl, flatten};
use std::{fmt::Write, sync::Arc};

pub fn active(state: &FlowState) -> bool {
    state.nodes.first().is_some_and(|n| n.sketch)
}

pub fn toggle(state: &mut FlowState) {
    if !state.interactive || state.nodes.is_empty() {
        return;
    }
    let sketch = !active(state);
    state.push_undo();
    for n in &mut state.nodes {
        n.sketch = sketch;
    }
    for e in &mut state.edges {
        e.sketch = sketch;
    }
}

/// Flatten one continuous SVG contour, retaining the original geometry for the wash.
pub fn contour(path: &str, fill: &str, stroke: u32) -> String {
    let path_data = BezPath::from_svg(path).expect("built-in contour");
    let mut points = Vec::new();
    flatten(path_data, 0.45, |el| match el {
        PathEl::MoveTo(p) | PathEl::LineTo(p) => points.push((p.x as f32, p.y as f32)),
        PathEl::ClosePath => points.push(points[0]),
        PathEl::QuadTo(..) | PathEl::CurveTo(..) => unreachable!("flattened path"),
    });
    let mut svg = format!(r#"<path d="{path}" fill="{fill}"/>"#);
    for (line, width) in sketch_strokes(&points).into_iter().zip([1.65, 0.9]) {
        write!(svg,r##"<path fill="none" stroke="#{stroke:06x}" stroke-width="{width}" stroke-linejoin="round" d="M"##).unwrap();
        for (x, y) in line {
            write!(svg, "{x:.2},{y:.2} ").unwrap();
        }
        svg.push_str("\"/>");
    }
    svg
}

pub fn image(w: f32, h: f32, content: String) -> Img {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {w} {h}" preserveAspectRatio="none">{content}</svg>"#,
        (w * 2.).clamp(1., 2048.),
        (h * 2.).clamp(1., 2048.)
    );
    img(Arc::new(Image::from_bytes(
        ImageFormat::Svg,
        svg.into_bytes(),
    )))
    .object_fit(ObjectFit::Fill)
}

pub fn frame(w: f32, h: f32, fill: &str, stroke: u32) -> String {
    let (x, y) = ((w - 3.).max(4.), (h - 3.).max(4.));
    contour(&format!("M3 3H{x}V{y}H3Z"), fill, stroke)
}

pub fn panel_svg(n: &FlowNode, fill: u32, stroke: u32) -> String {
    let (w, h) = n.dimensions();
    if n.sketch {
        return frame(w, h, &format!("#{fill:06x}"), stroke);
    }
    format!(
        r##"<rect x="1" y="1" width="{}" height="{}" rx="10" fill="#{fill:06x}" stroke="#{stroke:06x}"/>"##,
        w - 2.,
        h - 2.
    )
}

pub fn panel(n: &FlowNode, fill: u32, stroke: u32) -> Img {
    let (w, h) = n.dimensions();
    image(w, h, panel_svg(n, fill, stroke))
}
