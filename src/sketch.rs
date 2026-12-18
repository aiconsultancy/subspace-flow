use gpui_flow::{FlowNode, FlowState};
use gpui_kit::{Image, ImageFormat, Img, ObjectFit, StyledImage as _, img};
use roughr::{
    core::{OpSetType, OpType, Options},
    generator::Generator,
};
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

/// Seed by object, not position, so the pen marks travel with the shape.
pub fn contour(path: &str, fill: &str, stroke: u32, id: &str) -> String {
    weighted_contour(path, fill, stroke, id, 1.65)
}

pub fn weighted_contour(path: &str, fill: &str, stroke: u32, id: &str, weight: f32) -> String {
    let seed = id
        .bytes()
        .fold(17u64, |s, b| s.wrapping_mul(31).wrapping_add(u64::from(b)));
    let mut options = Options {
        seed: Some(seed),
        roughness: Some(1.15),
        bowing: Some(1.1),
        hachure_gap: Some(6.5),
        disable_multi_stroke_fill: Some(true),
        ..Options::default()
    };
    if fill != "none" {
        options.fill = options.stroke;
    }
    let drawing = Generator::default().path::<f64>(path.to_owned(), &Some(options));
    let mut svg = format!(r#"<path d="{path}" fill="{fill}"/>"#);
    for set in drawing.sets {
        let (width, opacity) = match set.op_set_type {
            OpSetType::Path => (weight, 1.0),
            OpSetType::FillSketch => (1.2, 0.28),
            OpSetType::FillPath => continue,
        };
        // roughr 0.14's ops_to_path writes L for Move, joining independent pen passes.
        let mut d = String::new();
        for op in set.ops {
            d.push(match op.op {
                OpType::Move => 'M',
                OpType::LineTo => 'L',
                OpType::BCurveTo => 'C',
            });
            for value in op.data {
                write!(d, "{value:.2} ").unwrap();
            }
        }
        write!(svg,r##"<path fill="none" stroke="#{stroke:06x}" stroke-opacity="{opacity}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round" d="{d}"/>"##).unwrap();
    }
    svg
}

pub fn marker_contour(path: &str, fill: &str, stroke: &str, id: &str, weight: f32) -> String {
    let seed = id
        .bytes()
        .fold(17u64, |s, b| s.wrapping_mul(31).wrapping_add(u64::from(b)));
    let options = Options {
        seed: Some(seed),
        roughness: Some(0.72),
        bowing: Some(0.72),
        disable_multi_stroke: Some(true),
        disable_multi_stroke_fill: Some(true),
        ..Options::default()
    };
    let drawing = Generator::default().path::<f64>(path.to_owned(), &Some(options));
    let width = weight.max(2.6);
    let mut svg = format!(r##"<path d="{path}" fill="{fill}"/>"##);
    if fill != "none" {
        svg.push_str(&format!(
            r##"<path d="{path}" fill="#ffffff" opacity="0.18"/>"##
        ));
    }
    for set in drawing.sets {
        if set.op_set_type != OpSetType::Path {
            continue;
        }
        let mut d = String::new();
        for op in set.ops {
            d.push(match op.op {
                OpType::Move => 'M',
                OpType::LineTo => 'L',
                OpType::BCurveTo => 'C',
            });
            for value in op.data {
                write!(d, "{value:.2} ").unwrap();
            }
        }
        write!(
            svg,
            r##"<path fill="none" stroke="{stroke}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round" d="{d}"/>"##
        )
        .unwrap();
    }
    svg
}

pub fn notebook_contour(path: &str, fill: &str, stroke: &str, id: &str, weight: f32) -> String {
    let seed = id
        .bytes()
        .fold(17u64, |s, b| s.wrapping_mul(31).wrapping_add(u64::from(b)));
    let mut options = Options {
        seed: Some(seed),
        roughness: Some(0.62),
        bowing: Some(0.6),
        hachure_gap: Some(9.0),
        disable_multi_stroke: Some(true),
        disable_multi_stroke_fill: Some(true),
        ..Options::default()
    };
    if fill != "none" {
        options.fill = options.stroke;
    }
    let drawing = Generator::default().path::<f64>(path.to_owned(), &Some(options));
    let mut svg = format!(r#"<path d="{path}" fill="{fill}"/>"#);
    for set in drawing.sets {
        let (width, opacity) = match set.op_set_type {
            OpSetType::Path => (weight.clamp(1.2, 4.0), 1.0),
            OpSetType::FillSketch => (0.9, 0.16),
            OpSetType::FillPath => continue,
        };
        let mut d = String::new();
        for op in set.ops {
            d.push(match op.op {
                OpType::Move => 'M',
                OpType::LineTo => 'L',
                OpType::BCurveTo => 'C',
            });
            for value in op.data {
                write!(d, "{value:.2} ").unwrap();
            }
        }
        write!(
            svg,
            r##"<path fill="none" stroke="{stroke}" stroke-opacity="{opacity}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round" d="{d}"/>"##
        )
        .unwrap();
    }
    svg
}

fn source(w: f32, h: f32, content: String) -> Arc<Image> {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {w} {h}" preserveAspectRatio="none">{content}</svg>"#,
        (w * 2.).clamp(1., 2048.),
        (h * 2.).clamp(1., 2048.)
    );
    Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()))
}

pub fn image(w: f32, h: f32, content: String) -> Img {
    img(source(w, h, content)).object_fit(ObjectFit::Fill)
}

#[derive(gpui_kit::IntoElement)]
struct ShapeInk(Arc<Image>);

impl gpui_kit::RenderOnce for ShapeInk {
    fn render(
        self,
        window: &mut gpui_kit::Window,
        cx: &mut gpui_kit::App,
    ) -> impl gpui_kit::IntoElement {
        use gpui_kit::Styled as _;
        // Keep the current raster with its element. Async image loading otherwise
        // leaves a blank frame each time the pointer changes the shape's size.
        let raster = window.use_keyed_state(self.0.id(), cx, |_, cx| {
            self.0.to_image_data(cx.svg_renderer()).ok()
        });
        match raster.read(cx).clone() {
            Some(data) => img(data),
            None => img(self.0),
        }
        .object_fit(ObjectFit::Fill)
        .size_full()
    }
}

pub fn shape_ink(w: f32, h: f32, content: String) -> impl gpui_kit::IntoElement {
    ShapeInk(source(w, h, content))
}

pub fn frame(w: f32, h: f32, fill: &str, stroke: u32, id: &str) -> String {
    let (x, y) = ((w - 3.).max(4.), (h - 3.).max(4.));
    contour(&format!("M3 3H{x}V{y}H3Z"), fill, stroke, id)
}

pub fn marker_frame(w: f32, h: f32, stroke: &str, id: &str) -> String {
    let (x, y) = ((w - 3.).max(4.), (h - 3.).max(4.));
    marker_contour(&format!("M3 3H{x}V{y}H3Z"), "none", stroke, id, 2.75)
}

pub fn notebook_frame(w: f32, h: f32, stroke: &str, id: &str) -> String {
    let (x, y) = ((w - 3.).max(4.), (h - 3.).max(4.));
    notebook_contour(&format!("M3 3H{x}V{y}H3Z"), "none", stroke, id, 1.6)
}

pub fn panel_svg(n: &FlowNode, fill: u32, stroke: u32) -> String {
    let (w, h) = n.dimensions();
    if n.sketch {
        return frame(w, h, &format!("#{fill:06x}"), stroke, &n.id);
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ink_is_visible_repeatable_and_distinct_per_shape() {
        let draw = |id| frame(176., 88., "#ffffff", 0x152733, id);
        let ink = draw("one");
        assert_eq!(ink, draw("one"));
        assert_ne!(ink, draw("two"));
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="176" height="88">{ink}</svg>"#
        );
        let tree = resvg::usvg::Tree::from_str(&svg, &Default::default()).unwrap();
        let mut image = resvg::tiny_skia::Pixmap::new(176, 88).unwrap();
        resvg::render(&tree, Default::default(), &mut image.as_mut());
        assert!(
            image
                .pixels()
                .iter()
                .any(|p| p.alpha() > 200 && p.red() < 80)
        );
        let rows = image.pixels().as_chunks::<176>().0;
        let hatch = rows[20..68]
            .iter()
            .flat_map(|row| &row[30..146])
            .filter(|p| p.red() < 245);
        assert!(hatch.count() > 300);
    }
}
