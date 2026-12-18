use super::{formats::*, notes, stencils::Library};
use crate::flow_space::flow_tokens;
use crate::sketch;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use gpui_flow::{
    DesignSystem, DetailLevel, FlowNode, FlowState, FrameBackground, FrameReflow, FrameTitleStyle,
    RichSpan, RoleToken, SemanticRole, ShapeStyle, TextAlign, VisualStyle,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    component::{Colorize as _, Icon, h_flex, tooltip::Tooltip, v_flex},
    *,
};
use std::collections::HashMap;
use std::rc::Rc;
use subspace_framework::dashboard::Tokens;
use subspace_framework::lucide::IconName;

pub struct LinkContext {
    pub page_names: HashMap<String, String>,
    pub on_drill: Rc<dyn Fn(SharedString, &mut Window, &mut App)>,
}

pub fn color(k: &str) -> u32 {
    match k {
        "rectangle" => 0xdceaff,
        "diamond" => 0xffedb5,
        "ellipse" => 0xcaf1df,
        "triangle" => 0xfbd9d0,
        k if k.ends_with("_Ext") => 0x596574,
        "Person" => 0x11395f,
        k if k.starts_with("Component") => 0x15605f,
        k if k.starts_with("Container") => 0x176898,
        _ => 0x184e88,
    }
}
fn visual(k: &str) -> &str {
    if k.contains("Db") {
        "cylinder"
    } else if k.contains("Queue") {
        "queue"
    } else if k.starts_with("Person") {
        "person"
    } else {
        k
    }
}

pub(super) fn default_stroke(fill: u32) -> u32 {
    if gpui_flow::readable_ink(fill) == 0xffffff {
        0xb4d6ef
    } else {
        0x263752
    }
}

fn is_c4_kind(k: &str) -> bool {
    C4.iter().any(|(key, _)| *key == k)
}

fn effective_stroke(
    n: &FlowNode,
    eff: VisualStyle,
    resolved: Option<(SemanticRole, RoleToken)>,
) -> Option<u32> {
    if n.stroke_color.is_some() {
        n.stroke_color
    } else if matches!(
        eff,
        VisualStyle::Clean | VisualStyle::Pencil | VisualStyle::Marker
    ) {
        resolved.map(|(_, token)| token.stroke)
    } else {
        None
    }
}

fn effective_shape_style(
    base: ShapeStyle,
    resolved: Option<(SemanticRole, RoleToken)>,
) -> ShapeStyle {
    let mut style = base;
    if let Some((_, token)) = resolved {
        if style.radius.is_none() {
            style.radius = token.radius;
        }
        if style.stroke_width.is_none() {
            style.stroke_width = token.stroke_width;
        }
    }
    style
}

fn effective_fill(n: &FlowNode, k: &str, resolved: Option<(SemanticRole, RoleToken)>) -> u32 {
    n.fill_color.unwrap_or_else(|| {
        resolved
            .map(|(_, token)| token.fill)
            .unwrap_or_else(|| color(k))
    })
}

fn role_tag_badge(role: SemanticRole, ink: Hsla, z: f32) -> AnyElement {
    h_flex()
        .absolute()
        .top(px(5. * z))
        .left(px(7. * z))
        .items_center()
        .justify_center()
        .px(px(5.))
        .py(px(1.))
        .rounded_sm()
        .bg(ink.opacity(0.12))
        .border_1()
        .border_color(ink.opacity(0.22))
        .text_size(px(8.))
        .line_height(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ink.opacity(0.88))
        .flex_shrink_0()
        .child(role.tag())
        .into_any_element()
}

fn role_tag_inline(role: SemanticRole, ink: Hsla) -> AnyElement {
    h_flex()
        .items_center()
        .justify_center()
        .px(px(4.))
        .py(px(1.))
        .rounded_sm()
        .bg(ink.opacity(0.12))
        .border_1()
        .border_color(ink.opacity(0.22))
        .text_size(px(8.))
        .line_height(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ink.opacity(0.88))
        .flex_shrink_0()
        .child(role.tag())
        .into_any_element()
}

fn svg_role_tag(role: SemanticRole, x: f32, y: f32, ink: u32) -> String {
    let label = role.tag();
    let width = label.chars().count() as f32 * 5.6 + 10.0;
    let coord = |value: f32| {
        if (value - value.round()).abs() < 0.05 {
            format!("{}", value.round() as i32)
        } else {
            format!("{value:.1}")
        }
    };
    format!(
        r##"<g data-role-tag="{}" data-detail="detail" transform="translate({} {})"><rect width="{width:.1}" height="12" rx="3" fill="#{ink:06x}" fill-opacity="0.12" stroke="#{ink:06x}" stroke-opacity="0.28" stroke-width="0.6"/><text x="5" y="9" text-anchor="start" font-size="8" font-weight="600" letter-spacing="0.5" fill="#{ink:06x}" fill-opacity="0.88">{label}</text></g>"##,
        role.id(),
        coord(x),
        coord(y),
    )
}

fn is_special_visual(v: &str) -> bool {
    matches!(
        v,
        "diamond"
            | "ellipse"
            | "triangle"
            | "oval"
            | "cylinder"
            | "queue"
            | "parallelogram"
            | "document"
            | "cloud"
            | "hexagon"
            | "person"
    )
}

fn styled_fill(base: u32, k: &str, eff: VisualStyle, dark: bool) -> u32 {
    match eff {
        VisualStyle::Blueprint if is_c4_kind(k) => blend_hex(base, 0x124678, 0.62),
        VisualStyle::Blueprint => blend_hex(base, 0x114170, 0.72),
        VisualStyle::Architectural if is_c4_kind(k) => {
            blend_hex(base, if dark { 0x24282e } else { 0xf4f2ec }, 0.68)
        }
        VisualStyle::Architectural => blend_hex(base, if dark { 0x24282e } else { 0xf4f2ec }, 0.42),
        VisualStyle::Notebook if is_c4_kind(k) => {
            blend_hex(base, if dark { 0x191d28 } else { 0xfbf7ea }, 0.10)
        }
        VisualStyle::Notebook => blend_hex(base, if dark { 0x191d28 } else { 0xfbf7ea }, 0.22),
        _ => base,
    }
}

fn styled_stroke(custom: Option<u32>, fill: u32, eff: VisualStyle, dark: bool) -> u32 {
    custom.unwrap_or_else(|| match eff {
        VisualStyle::Blueprint => 0xd9efff,
        VisualStyle::Architectural => {
            if dark {
                0xd7dee6
            } else {
                0x24292f
            }
        }
        VisualStyle::Notebook => {
            if dark {
                0x9ec5ff
            } else {
                0x24488a
            }
        }
        VisualStyle::Comic => 0x111827,
        _ => default_stroke(fill),
    })
}

fn styled_ink(fill: u32, eff: VisualStyle) -> u32 {
    match eff {
        VisualStyle::Blueprint => 0xf0f8ff,
        _ => gpui_flow::readable_ink(fill),
    }
}

fn boundary_stroke(custom: Option<u32>, eff: VisualStyle, dark: bool, theme_line: u32) -> u32 {
    custom.unwrap_or(match eff {
        VisualStyle::Blueprint => 0xb8e0ff,
        VisualStyle::Architectural => {
            if dark {
                0xd7dee6
            } else {
                0x24292f
            }
        }
        VisualStyle::Comic => {
            if dark {
                0xe2e8f0
            } else {
                0x111827
            }
        }
        VisualStyle::Notebook => {
            if dark {
                0x9ec5ff
            } else {
                0x24488a
            }
        }
        VisualStyle::Marker => {
            if dark {
                0xf8fafc
            } else {
                0x111827
            }
        }
        VisualStyle::Pencil | VisualStyle::Clean => theme_line,
    })
}

fn rect_path_from(x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> String {
    let r = r
        .max(0.)
        .min((x1 - x0).max(0.) / 2.)
        .min((y1 - y0).max(0.) / 2.);
    if r > 0. {
        let (a, b, c) = (x0 + r, x1 - r, y1 - r);
        format!(
            "M{a} {y0}H{b}Q{x1} {y0} {x1} {a}V{c}Q{x1} {y1} {b} {y1}H{a}Q{x0} {y1} {x0} {c}V{a}Q{x0} {y0} {a} {y0}Z"
        )
    } else {
        format!("M{x0} {y0}H{x1}V{y1}H{x0}Z")
    }
}

fn shape_path_in_box(v: &str, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> String {
    let cx = (x0 + x1) / 2.;
    let cy = (y0 + y1) / 2.;
    match v {
        "diamond" => format!("M{cx} {y0} {x1} {cy} {cx} {y1} {x0} {cy}Z"),
        "ellipse" => {
            let ry = (cy - y0).max(0.) * 4. / 3.;
            let (top, low) = (cy - ry, cy + ry);
            format!("M{x0} {cy}C{x0} {top} {x1} {top} {x1} {cy}C{x1} {low} {x0} {low} {x0} {cy}Z")
        }
        "triangle" => format!("M{cx} {y0} {x1} {y1} {x0} {y1}Z"),
        _ => rect_path_from(x0, y0, x1, y1, r),
    }
}

fn special_shape(k: &str) -> Option<(&'static str, &'static str)> {
    Some(match visual(k) {
        "oval" => ("M44 1H132A43 43 0 0 1 132 87H44A43 43 0 0 1 44 1Z", ""),
        "cylinder" => (
            "M2 12C2 -2 174 -2 174 12V76C174 90 2 90 2 76Z",
            "M2 12C2 26 174 26 174 12",
        ),
        "queue" => (
            "M14 2H162C180 2 180 86 162 86H14C-3 86 -3 2 14 2Z",
            "M14 2C32 2 32 86 14 86",
        ),
        "parallelogram" => ("M24 2H174L152 86H2Z", ""),
        "document" => ("M2 2H174V76C116 50 60 105 2 76Z", ""),
        "cloud" => (
            "M34 76C-6 76 -8 28 26 28C30 8 50 4 66 12C92 -9 128 1 134 23C184 16 191 76 147 76Z",
            "",
        ),
        "hexagon" => ("M24 2H152L175 44 152 86H24L1 44Z", ""),
        "person" => (
            "M63 26A25 25 0 1 1 113 26H155Q175 26 175 44V86H1V44Q1 26 21 26Z",
            "",
        ),
        _ => return None,
    })
}

fn styled_box(eff: VisualStyle, w: f32, h: f32, v: &str) -> (f32, f32, f32, f32) {
    let rect_like = v == "rectangle" || !is_special_visual(v);
    let (m, mr, mb) = match eff {
        VisualStyle::Architectural if rect_like => (5., 5., 5.),
        VisualStyle::Architectural => (4., 4., 4.),
        VisualStyle::Comic => (1.5, 5.5, 5.5),
        _ => (3., 3., 3.),
    };
    (m, m, (w - mr).max(m), (h - mb).max(m))
}

fn styled_local_path(
    k: &str,
    w: f32,
    h: f32,
    style: gpui_flow::ShapeStyle,
    eff: VisualStyle,
) -> Option<(String, String)> {
    let v = visual(k);
    if v == "text" {
        return None;
    }
    let rect_like = v == "rectangle" || !is_special_visual(v);
    if !rect_like && !matches!(v, "diamond" | "ellipse" | "triangle") {
        return None;
    }
    let (x0, y0, x1, y1) = styled_box(eff, w, h, v);
    let explicit = style.radius.map(f32::from);
    let radius = if v == "rectangle" {
        explicit.unwrap_or(0.)
    } else if rect_like {
        explicit.unwrap_or(match eff {
            VisualStyle::Architectural | VisualStyle::Blueprint => 0.,
            VisualStyle::Comic => 4.,
            _ => 9.,
        })
    } else {
        0.
    };
    Some((shape_path_in_box(v, x0, y0, x1, y1, radius), v.to_owned()))
}

fn arch_ticks_svg(w: f32, h: f32, stroke: u32, inset: f32) -> String {
    let x = inset;
    let y = inset;
    let r = (w - inset).max(x);
    let b = (h - inset).max(y);
    format!(
        r##"<g data-arch-ticks="1" fill="none" stroke="#{stroke:06x}" stroke-width="0.85" stroke-opacity="0.55"><line x1="0" y1="{y}" x2="{x}" y2="{y}"/><line x1="{x}" y1="0" x2="{x}" y2="{y}"/><line x1="{r}" y1="{y}" x2="{w}" y2="{y}"/><line x1="{r}" y1="0" x2="{r}" y2="{y}"/><line x1="0" y1="{b}" x2="{x}" y2="{b}"/><line x1="{x}" y1="{b}" x2="{x}" y2="{h}"/><line x1="{r}" y1="{b}" x2="{w}" y2="{b}"/><line x1="{r}" y1="{b}" x2="{r}" y2="{h}"/></g>"##
    )
}

fn arch_cardinal_ticks_svg(w: f32, h: f32, stroke: u32, inset: f32) -> String {
    let (cx, cy) = (w / 2., h / 2.);
    format!(
        r##"<g data-arch-ticks="1" fill="none" stroke="#{stroke:06x}" stroke-width="0.85" stroke-opacity="0.55"><line x1="{cx}" y1="0" x2="{cx}" y2="{inset}"/><line x1="{cx}" y1="{}" x2="{cx}" y2="{h}"/><line x1="0" y1="{cy}" x2="{inset}" y2="{cy}"/><line x1="{}" y1="{cy}" x2="{w}" y2="{cy}"/></g>"##,
        (h - inset).max(0.),
        (w - inset).max(0.)
    )
}

fn blueprint_hairline_svg(w: f32, h: f32) -> String {
    let iw = (w - 14.).max(0.);
    let ih = (h - 14.).max(0.);
    format!(
        r##"<rect x="7" y="7" width="{iw}" height="{ih}" rx="2" fill="none" stroke="#7cc0f5" stroke-width="0.75" stroke-opacity="0.65"/>"##
    )
}

fn blueprint_detail_svg(w: f32, h: f32, v: &str) -> String {
    let (cx, cy) = (w / 2., h / 2.);
    if matches!(v, "diamond" | "ellipse" | "triangle") {
        let x0 = 7.;
        let y0 = 7.;
        let x1 = (w - 7.).max(x0);
        let y1 = (h - 7.).max(y0);
        let path = shape_path_in_box(v, x0, y0, x1, y1, 0.);
        format!(
            r##"<path d="{path}" fill="none" stroke="#7cc0f5" stroke-width="0.75" stroke-opacity="0.65"/><circle cx="{cx}" cy="{cy}" r="1.6" fill="#7cc0f5" fill-opacity="0.65"/><path d="M{cx} {y0}V{y1}M{x0} {cy}H{x1}" fill="none" stroke="#7cc0f5" stroke-width="0.5" stroke-opacity="0.45"/>"##
        )
    } else {
        blueprint_hairline_svg(w, h)
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn silhouette_styled(
    k: &str,
    fill: u32,
    sketch: bool,
    id: &str,
    stroke: Option<u32>,
    size: (f32, f32),
    style: gpui_flow::ShapeStyle,
    doc_style: VisualStyle,
    dark: bool,
) -> String {
    let eff = doc_style.effective(sketch);
    if eff == VisualStyle::Clean {
        return silhouette(k, fill, false, id, stroke, size, style);
    }
    if eff == VisualStyle::Pencil {
        return silhouette(k, fill, true, id, stroke, size, style);
    }
    if visual(k) == "text" {
        return String::new();
    }
    let (w, h) = size;
    let fill = styled_fill(fill, k, eff, dark);
    let stroke_color = styled_stroke(stroke, fill, eff, dark);
    let fill_hex = format!("#{fill:06x}");
    let stroke_hex = format!("#{stroke_color:06x}");
    let mut art = String::new();
    if let Some((path, v)) = styled_local_path(k, w, h, style, eff) {
        match eff {
            VisualStyle::Marker => {
                let width = style.width(2.75).max(2.6);
                art.push_str(&sketch::marker_contour(
                    &path,
                    &fill_hex,
                    &stroke_hex,
                    id,
                    width,
                ));
            }
            VisualStyle::Notebook => {
                let width = style.width(1.5);
                art.push_str(&sketch::notebook_contour(
                    &path,
                    &fill_hex,
                    &stroke_hex,
                    id,
                    width,
                ));
            }
            VisualStyle::Blueprint => {
                let width = style.width(1.5);
                let mut detail = String::new();
                if let Some((_, detail_path)) = special_shape(k)
                    && !detail_path.is_empty()
                {
                    detail = format!(
                        r##"<path d="{detail_path}" fill="none" stroke="{stroke_hex}" stroke-width="{width}"/>"##
                    );
                }
                art.push_str(&format!(
                    r##"<path d="{path}" fill="{fill_hex}" stroke="{stroke_hex}" stroke-width="{width}"/>{detail}{}"##,
                    blueprint_detail_svg(w, h, &v)
                ));
            }
            VisualStyle::Architectural => {
                let width = style.width(1.25);
                let mut detail = String::new();
                if let Some((_, detail_path)) = special_shape(k)
                    && !detail_path.is_empty()
                {
                    detail = format!(
                        r##"<path d="{detail_path}" fill="none" stroke="{stroke_hex}" stroke-width="{width}"/>"##
                    );
                }
                let ticks = if matches!(v.as_str(), "diamond" | "ellipse" | "triangle") {
                    arch_cardinal_ticks_svg(w, h, stroke_color, 4.)
                } else {
                    arch_ticks_svg(w, h, stroke_color, 5.)
                };
                art.push_str(&format!(
                    r##"<path d="{path}" fill="{fill_hex}" stroke="{stroke_hex}" stroke-width="{width}" stroke-linejoin="miter"/>{detail}{ticks}"##
                ));
            }
            VisualStyle::Comic => {
                let width = style.width(2.6).max(2.4);
                let shadow = if dark { 0x090d16 } else { 0x111827 };
                let mut detail = String::new();
                if let Some((_, detail_path)) = special_shape(k)
                    && !detail_path.is_empty()
                {
                    detail = format!(
                        r##"<path d="{detail_path}" fill="none" stroke="{stroke_hex}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"/>"##
                    );
                }
                art.push_str(&format!(
                    r##"<g transform="translate(4 4)" fill="#{shadow:06x}"><path d="{path}"/></g><path d="{path}" fill="{fill_hex}" stroke="{stroke_hex}" stroke-width="{width}" stroke-linejoin="round" stroke-linecap="round"/>{detail}"##
                ));
            }
            VisualStyle::Clean | VisualStyle::Pencil => {}
        }
    } else if let Some((path, detail)) = special_shape(k) {
        let v = visual(k);
        let (inset, shift) = match eff {
            VisualStyle::Comic => (1.5, 5.5),
            VisualStyle::Architectural => (5., 5.),
            _ => (0., 0.),
        };
        let sx = (w - inset - shift).max(1.) / 176.;
        let sy = (h - inset - shift).max(1.) / 88.;
        let avg = ((sx + sy) / 2.).max(0.05);
        let inner_width = match eff {
            VisualStyle::Marker => style.width(2.75).max(2.6) / avg,
            VisualStyle::Notebook => style.width(1.5) / avg,
            VisualStyle::Blueprint => style.width(1.5) / avg,
            VisualStyle::Architectural => style.width(1.25) / avg,
            VisualStyle::Comic => style.width(2.6).max(2.4) / avg,
            VisualStyle::Clean | VisualStyle::Pencil => 0.,
        };
        let mut shape_art = match eff {
            VisualStyle::Marker => {
                sketch::marker_contour(path, &fill_hex, &stroke_hex, id, inner_width)
            }
            VisualStyle::Notebook => {
                sketch::notebook_contour(path, &fill_hex, &stroke_hex, id, inner_width)
            }
            VisualStyle::Blueprint | VisualStyle::Architectural => format!(
                r##"<path d="{path}" fill="{fill_hex}" stroke="{stroke_hex}" stroke-width="{inner_width}"/>"##
            ),
            VisualStyle::Comic => format!(
                r##"<path d="{path}" fill="{fill_hex}" stroke="{stroke_hex}" stroke-width="{inner_width}" stroke-linejoin="round" stroke-linecap="round"/>"##
            ),
            VisualStyle::Clean | VisualStyle::Pencil => String::new(),
        };
        if eff == VisualStyle::Blueprint {
            shape_art.push_str(&format!(
                r##"<path d="{path}" fill="none" stroke="#7cc0f5" stroke-width="0.75" stroke-opacity="0.65"/><circle cx="88" cy="44" r="1.6" fill="#7cc0f5" fill-opacity="0.65"/>"##
            ));
        }
        if !detail.is_empty() {
            let detail_art = match eff {
                VisualStyle::Marker => {
                    sketch::marker_contour(detail, "none", &stroke_hex, id, inner_width)
                }
                VisualStyle::Notebook => {
                    sketch::notebook_contour(detail, "none", &stroke_hex, id, inner_width)
                }
                _ => format!(
                    r##"<path d="{detail}" fill="none" stroke="{stroke_hex}" stroke-width="{inner_width}"/>"##
                ),
            };
            shape_art.push_str(&detail_art);
        }
        let main = if eff == VisualStyle::Comic {
            let shadow = if dark { 0x090d16 } else { 0x111827 };
            format!(
                r##"<g transform="translate({} {}) scale({sx} {sy})" fill="#{shadow:06x}"><path d="{path}"/></g><g transform="translate({inset} {inset}) scale({sx} {sy})">{shape_art}</g>"##,
                inset + 4.,
                inset + 4.
            )
        } else {
            format!(
                r##"<g transform="translate({inset} {inset}) scale({sx} {sy})">{shape_art}</g>"##
            )
        };
        art.push_str(&main);
        match eff {
            VisualStyle::Architectural => {
                art.push_str(&arch_ticks_svg(w, h, stroke_color, 5.));
            }
            VisualStyle::Blueprint => {
                art.push_str(&blueprint_hairline_svg(w, h));
            }
            _ => {
                let _ = v;
            }
        }
    }
    if style.opacity >= 100 {
        art
    } else {
        format!(r#"<g opacity="{}">{art}</g>"#, style.alpha())
    }
}

fn silhouette(
    k: &str,
    fill: u32,
    sketch: bool,
    id: &str,
    stroke: Option<u32>,
    size: (f32, f32),
    style: gpui_flow::ShapeStyle,
) -> String {
    let stroke = stroke.unwrap_or_else(|| default_stroke(fill));
    let (w, h) = size;
    let (right, bottom, cx, cy) = (w - 3., h - 3., w / 2., h / 2.);
    let shape;
    let path = match visual(k) {
        "text" => return String::new(),
        "rectangle" => {
            let r = f32::from(style.radius.unwrap_or_default()).min(cx.min(cy) - 3.);
            let (a, b, c) = (3. + r, right - r, bottom - r);
            shape = if r > 0. {
                format!(
                    "M{a} 3H{b}Q{right} 3 {right} {a}V{c}Q{right} {bottom} {b} {bottom}H{a}Q3 {bottom} 3 {c}V{a}Q3 3 {a} 3Z"
                )
            } else {
                format!("M3 3H{right}V{bottom}H3Z")
            };
            &shape
        }
        "diamond" => {
            shape = format!("M{cx} 3 {right} {cy} {cx} {bottom} 3 {cy}Z");
            &shape
        }
        "ellipse" => {
            let top = cy - (cy - 3.) * 4. / 3.;
            let low = h - top;
            shape =
                format!("M3 {cy}C3 {top} {right} {top} {right} {cy}C{right} {low} 3 {low} 3 {cy}Z");
            &shape
        }
        "triangle" => {
            shape = format!("M{cx} 3 {right} {bottom} 3 {bottom}Z");
            &shape
        }
        "oval" => "M44 1H132A43 43 0 0 1 132 87H44A43 43 0 0 1 44 1Z",
        "cylinder" => "M2 12C2 -2 174 -2 174 12V76C174 90 2 90 2 76Z",
        "queue" => "M14 2H162C180 2 180 86 162 86H14C-3 86 -3 2 14 2Z",
        "parallelogram" => "M24 2H174L152 86H2Z",
        "document" => "M2 2H174V76C116 50 60 105 2 76Z",
        "cloud" => {
            "M34 76C-6 76 -8 28 26 28C30 8 50 4 66 12C92 -9 128 1 134 23C184 16 191 76 147 76Z"
        }
        "hexagon" => "M24 2H152L175 44 152 86H24L1 44Z",
        "person" => "M63 26A25 25 0 1 1 113 26H155Q175 26 175 44V86H1V44Q1 26 21 26Z",
        _ => "M9 2H167Q174 2 174 9V79Q174 86 167 86H9Q2 86 2 79V9Q2 2 9 2Z",
    };
    let detail = match visual(k) {
        "queue" => "M14 2C32 2 32 86 14 86",
        "cylinder" => "M2 12C2 26 174 26 174 12",
        _ => "",
    };
    let width = style.width(if sketch { 1.65 } else { 1.4 });
    let art = if sketch {
        let mut svg = sketch::weighted_contour(path, &format!("#{fill:06x}"), stroke, id, width);
        if !detail.is_empty() {
            svg.push_str(&sketch::weighted_contour(detail, "none", stroke, id, width));
        }
        svg
    } else {
        format!(
            r##"<path d="{path}" fill="#{fill:06x}" stroke="#{stroke:06x}" stroke-width="{width}"/><path d="{detail}" fill="none" stroke="#{stroke:06x}" stroke-width="{width}"/>"##
        )
    };
    if style.opacity >= 100 {
        art
    } else {
        format!(r#"<g opacity="{}">{art}</g>"#, style.alpha())
    }
}
#[allow(dead_code)]
pub fn glyph(k: &str, fill: u32, sketch: bool) -> Img {
    sketch::image(
        176.,
        88.,
        silhouette(k, fill, sketch, k, None, (176., 88.), Default::default()),
    )
}

pub fn glyph_styled(k: &str, fill: u32, sketch: bool, doc_style: VisualStyle, dark: bool) -> Img {
    sketch::image(
        176.,
        88.,
        silhouette_styled(
            k,
            fill,
            sketch,
            k,
            None,
            (176., 88.),
            Default::default(),
            doc_style,
            dark,
        ),
    )
}
fn outline_size(n: &FlowNode) -> (f32, f32) {
    if BASIC.iter().any(|(k, _)| *k == kind(n)) {
        let (w, h) = n.dimensions();
        (w.clamp(8., 4096.), h.clamp(8., 4096.))
    } else {
        (176., 88.)
    }
}
fn caption(n: &FlowNode) -> String {
    let k = kind(n);
    let detail = n.label.lines().nth(1).unwrap_or("");
    if detail.is_empty() {
        title(k).to_owned()
    } else {
        format!("{} · {detail}", title(k))
    }
}
fn lock_pill(t: Tokens, z: f32) -> AnyElement {
    let side = (16. * z.max(0.85)).max(13.);
    h_flex()
        .items_center()
        .justify_center()
        .size(px(side))
        .flex_shrink_0()
        .rounded_full()
        .bg(t.surface)
        .border_1()
        .border_color(t.line)
        .shadow_sm()
        .child(Icon::new(IconName::Lock).size(px(10.)).text_color(t.muted))
        .into_any_element()
}
fn pin_pill(t: Tokens, z: f32) -> AnyElement {
    let side = (16. * z.max(0.85)).max(13.);
    h_flex()
        .items_center()
        .justify_center()
        .size(px(side))
        .flex_shrink_0()
        .rounded_full()
        .bg(t.surface)
        .border_1()
        .border_color(t.accent)
        .shadow_sm()
        .child(Icon::new(IconName::Pin).size(px(10.)).text_color(t.accent))
        .into_any_element()
}
fn component_pill(overrides: usize, t: Tokens, z: f32) -> AnyElement {
    let scale = z.max(0.85);
    let side = (16. * scale).max(13.);
    let dark = t.bg.l < 0.5;
    let (fill, border, glyph) = if dark {
        (rgb(0x2e1065), rgb(0xa78bfa), rgb(0xddd6fe))
    } else {
        (rgb(0xf5f3ff), rgb(0x8b5cf6), rgb(0x7c3aed))
    };
    let mut pill = h_flex()
        .relative()
        .items_center()
        .justify_center()
        .size(px(side))
        .flex_shrink_0()
        .rounded_full()
        .bg(fill)
        .border_1()
        .border_color(border)
        .shadow_sm()
        .child(
            Icon::new(IconName::Diamond)
                .size(px(9. * scale))
                .text_color(glyph),
        );
    if overrides > 0 {
        pill = pill.child(
            div()
                .absolute()
                .top(px(-1.))
                .right(px(-1.))
                .size(px(5.))
                .rounded_full()
                .bg(rgb(0xf59e0b)),
        );
    }
    pill.into_any_element()
}
fn corner_badges(n: &FlowNode, t: Tokens, z: f32) -> Option<AnyElement> {
    if n.component_id.is_none() && !n.pinned && !n.locked {
        return None;
    }
    Some(
        h_flex()
            .absolute()
            .top(px(4.))
            .right(px(4.))
            .gap(px(4.))
            .when(n.component_id.is_some(), |row| {
                row.child(component_pill(n.component_overrides.count(), t, z))
            })
            .when(n.pinned, |row| row.child(pin_pill(t, z)))
            .when(n.locked, |row| row.child(lock_pill(t, z)))
            .into_any_element(),
    )
}
fn link_chip(
    n: &FlowNode,
    links: Option<&LinkContext>,
    detail: DetailLevel,
    t: Tokens,
    z: f32,
) -> Option<AnyElement> {
    let target = n.link_page.as_ref()?;
    let links = links?;
    let label = links
        .page_names
        .get(target.as_ref())
        .cloned()
        .unwrap_or_else(|| target.to_string());
    let overview = detail == DetailLevel::System;
    let scale = z;
    let target_id: SharedString = target.clone();
    let handler = links.on_drill.clone();
    let tip = format!("Open page: {label} · ⌘↓");
    let ink = t.accent.mix_oklab(t.fg_strong, 0.45);
    let bg = t.surface.mix_oklab(t.accent, 0.88);
    let hover_bg = t.surface.mix_oklab(t.accent, 0.78);
    let border = t.accent.opacity(0.6);
    let accent = t.accent;
    Some(
        h_flex()
            .id(format!("link-badge-{}", n.id))
            .role(Role::Button)
            .aria_label(tip.clone())
            .items_center()
            .gap(px(2. * scale))
            .rounded_full()
            .border_1()
            .border_color(border)
            .bg(bg)
            .shadow_xs()
            .px(px(6. * scale))
            .py(px(1.5 * scale))
            .flex_shrink_0()
            .cursor_pointer()
            .hover(move |el| el.bg(hover_bg).border_color(accent))
            .child(
                Icon::new(IconName::ArrowUpRight)
                    .size(px(10. * scale))
                    .text_color(ink),
            )
            .when(!overview, |el| {
                el.child(
                    div()
                        .max_w(px(96. * scale))
                        .min_w_0()
                        .truncate()
                        .text_size(px(10. * scale))
                        .line_height(px(14. * scale))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ink)
                        .child(label),
                )
            })
            .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, w, cx| handler(target_id.clone(), w, cx))
            .into_any_element(),
    )
}
fn corner_link_badge(
    n: &FlowNode,
    links: Option<&LinkContext>,
    detail: DetailLevel,
    t: Tokens,
    z: f32,
) -> Option<AnyElement> {
    let chip = link_chip(n, links, detail, t, z)?;
    Some(
        div()
            .absolute()
            .bottom(px(4. * z))
            .right(px(6. * z))
            .child(chip)
            .into_any_element(),
    )
}
pub(crate) fn boundary_child_count(nodes: &[FlowNode], boundary_id: &str) -> usize {
    nodes
        .iter()
        .filter(|n| !n.hidden && kind(n) != "Boundary")
        .filter(|n| {
            let mut parent = n.parent_id.as_deref();
            for _ in 0..32 {
                let Some(id) = parent else {
                    return false;
                };
                if id == boundary_id {
                    return true;
                }
                parent = nodes
                    .iter()
                    .find(|p| p.id.as_str() == id)
                    .and_then(|p| p.parent_id.as_deref());
            }
            false
        })
        .count()
}
#[allow(clippy::too_many_arguments)]
fn render_rich_line(
    spans: &[RichSpan],
    base_font: &'static str,
    font_size: f32,
    line_height: f32,
    base_weight: FontWeight,
    base_bold: bool,
    base_italic: bool,
    ink: Hsla,
    dark_bg: bool,
    align: TextAlign,
    eff: VisualStyle,
    z: f32,
) -> AnyElement {
    let code_bg = if eff == VisualStyle::Blueprint {
        rgba(0x7cc0f538u32)
    } else if dark_bg {
        rgba(0xffffff26u32)
    } else {
        rgba(0x0f172a18u32)
    };
    let code_ink: Hsla = if eff == VisualStyle::Blueprint {
        rgb(0xf0f8ff).into()
    } else {
        ink
    };
    let row = h_flex()
        .w_full()
        .h(px(line_height))
        .items_center()
        .min_w_0()
        .overflow_hidden()
        .when(matches!(align, TextAlign::Left), |el| el.justify_start())
        .when(matches!(align, TextAlign::Center), |el| el.justify_center())
        .when(matches!(align, TextAlign::Right), |el| el.justify_end());
    if spans.is_empty() {
        return row.into_any_element();
    }
    if spans.len() == 1 && !spans[0].style.code {
        let span = &spans[0];
        return row
            .child(
                div()
                    .min_w_0()
                    .max_w_full()
                    .when(matches!(align, TextAlign::Left), |el| el.flex_1())
                    .truncate()
                    .font_family(base_font)
                    .text_size(px(font_size))
                    .line_height(px(line_height))
                    .font_weight(if span.style.bold || base_bold {
                        FontWeight::BOLD
                    } else {
                        base_weight
                    })
                    .when(span.style.italic || base_italic, |el| el.italic())
                    .text_color(ink)
                    .child(span.text.clone()),
            )
            .into_any_element();
    }
    row.children(spans.iter().map(|span| {
        if span.style.code {
            div()
                .px(px(3.5 * z))
                .py(px(0.5 * z))
                .mx(px(1. * z))
                .rounded(px(3.5 * z))
                .bg(code_bg)
                .font_family("JetBrains Mono")
                .text_size(px(font_size * 0.88))
                .line_height(px((line_height - 2. * z).max(font_size)))
                .font_weight(if span.style.bold || base_bold {
                    FontWeight::BOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(code_ink)
                .whitespace_nowrap()
                .child(span.text.clone())
                .into_any_element()
        } else {
            div()
                .font_family(base_font)
                .text_size(px(font_size))
                .line_height(px(line_height))
                .font_weight(if span.style.bold || base_bold {
                    FontWeight::BOLD
                } else {
                    base_weight
                })
                .when(span.style.italic || base_italic, |el| el.italic())
                .text_color(ink)
                .whitespace_nowrap()
                .child(span.text.clone())
                .into_any_element()
        }
    }))
    .into_any_element()
}
#[allow(clippy::too_many_arguments)]
pub fn node(
    n: &FlowNode,
    lib: &Library,
    zoom: f32,
    detail: DetailLevel,
    child_count: usize,
    proxy_count: usize,
    state: Option<Entity<FlowState>>,
    links: Option<&LinkContext>,
    doc_style: VisualStyle,
    design_system: &DesignSystem,
    cx: &App,
) -> AnyElement {
    let t = flow_tokens(cx);
    let k = kind(n);
    let eff = doc_style.effective(n.sketch);
    let resolved_tok = design_system.resolve_node_token(n.semantic_role, k);
    let dark = t.bg.l < 0.5;
    let label = n.label.lines().next().unwrap_or("").to_owned();
    if !n.stroke_points.is_empty() {
        let (w, h) = n.dimensions();
        return sketch::shape_ink(
            w,
            h,
            super::ink::render_styled(
                n,
                crate::flow_space::hsla_to_u32(t.fg_strong),
                doc_style,
                dark,
            ),
        )
        .into_any_element();
    }
    if k == "text" {
        let overview = detail == DetailLevel::System;
        let z = if overview { zoom.max(0.55) } else { zoom };
        let font = notes::font_family_with_design(n, doc_style, design_system);
        let font_size = notes::size_for(n, doc_style) * z;
        let line_height = notes::leading_for(n, doc_style) * z;
        let height = px(line_height);
        let rich = notes::rich_lines_for(n, doc_style);
        let shown = if overview {
            let mut first = rich.first().cloned().unwrap_or_default();
            if rich.len() > 1 {
                if let Some(last) = first.last_mut() {
                    if !last.text.ends_with('…') {
                        last.text.push('…');
                    }
                } else {
                    first.push(RichSpan {
                        text: "…".into(),
                        style: Default::default(),
                    });
                }
            }
            vec![first]
        } else {
            rich
        };
        let ink: Hsla = if eff == VisualStyle::Blueprint {
            rgb(0xf0f8ff).into()
        } else {
            n.fill_color.map_or(t.fg_strong, |c| rgb(c).into())
        };
        let base_weight = if font == "Kalam" {
            if matches!(eff, VisualStyle::Comic | VisualStyle::Marker) {
                FontWeight::BOLD
            } else {
                FontWeight::NORMAL
            }
        } else {
            FontWeight::SEMIBOLD
        };
        let dark_bg = eff == VisualStyle::Blueprint || t.bg.l < 0.5;
        let align = n.text_style.align;
        return v_flex()
            .size_full()
            .relative()
            .px(px(8. * z))
            .justify_center()
            .when(matches!(align, TextAlign::Left), |el| el.items_start())
            .when(matches!(align, TextAlign::Center), |el| el.items_center())
            .when(matches!(align, TextAlign::Right), |el| el.items_end())
            .text_size(px(font_size))
            .line_height(height)
            .font_family(font)
            .text_color(ink)
            .children(shown.iter().map(|spans| {
                div()
                    .h(height)
                    .w_full()
                    .flex_shrink_0()
                    .child(render_rich_line(
                        spans,
                        font,
                        font_size,
                        line_height,
                        base_weight,
                        n.text_style.bold,
                        n.text_style.italic,
                        ink,
                        dark_bg,
                        align,
                        eff,
                        z,
                    ))
            }))
            .when_some(corner_badges(n, t, 1.), |el, badges| el.child(badges))
            .when_some(corner_link_badge(n, links, detail, t, 1.), |el, badge| {
                el.child(badge)
            })
            .into_any_element();
    }
    let z = zoom.clamp(0.5, 1.4);
    let system = detail == DetailLevel::System;
    let stencil = lib.contains_key(k);
    let display = if system && stencil {
        label.split(" · ").next().unwrap_or(&label).to_owned()
    } else {
        label
    };
    let boosted = system && !stencil;
    let display_spans = gpui_flow::parse_rich_line(&display);
    let text = div()
        .text_size(px(if boosted {
            if n.sketch { 19. * z } else { 15. * z }
        } else if effective_stroke(n, eff, resolved_tok).is_some() {
            (13. * z).max(10.5)
        } else {
            13. * z
        }))
        .line_height(px(if boosted {
            if n.sketch { 24. * z } else { 19. * z }
        } else {
            17. * z
        }))
        .font_weight(FontWeight::SEMIBOLD)
        .when(n.sketch && !stencil, |el| {
            el.font_family("Kalam")
                .font_weight(FontWeight::NORMAL)
                .when(!boosted, |el| {
                    el.text_size(px(17. * z)).line_height(px(22. * z))
                })
        })
        .truncate()
        .child(display);
    let base = v_flex().size_full().relative().overflow_hidden();
    if k == "Boundary" {
        let (w, h) = n.dimensions();
        let fs = n.frame_style;
        let boundary_font = notes::font_family_with_design(n, doc_style, design_system);
        let boundary_spans = gpui_flow::parse_rich_line(n.label.lines().next().unwrap_or(""));
        let boundary_kalam = boundary_font == "Kalam";
        let boundary_weight = if boundary_kalam {
            if matches!(eff, VisualStyle::Comic | VisualStyle::Marker) {
                FontWeight::BOLD
            } else {
                FontWeight::NORMAL
            }
        } else {
            FontWeight::SEMIBOLD
        };
        let boundary_dark = eff == VisualStyle::Blueprint || dark;
        let (boundary_base_size, boundary_base_line) = notes::shape_metrics(boundary_font);
        let boundary_ink: Hsla = match eff {
            VisualStyle::Blueprint => rgb(0xf0f8ff).into(),
            VisualStyle::Architectural => rgb(if dark { 0xd7dee6 } else { 0x24292f }).into(),
            _ => t.fg_strong,
        };
        let boundary_sub_ink: Hsla = if eff == VisualStyle::Blueprint {
            rgb(0x9dd0f7).into()
        } else {
            t.muted
        };
        let boundary_token = resolved_tok.filter(|_| {
            matches!(
                eff,
                VisualStyle::Clean | VisualStyle::Pencil | VisualStyle::Marker
            )
        });
        let boundary_stroke_opt = n
            .stroke_color
            .or_else(|| boundary_token.map(|(_, token)| token.stroke));
        let boundary_fill_opt = n
            .fill_color
            .or_else(|| boundary_token.map(|(_, token)| token.fill));
        let stroke = boundary_stroke(
            boundary_stroke_opt,
            eff,
            dark,
            crate::flow_space::hsla_to_u32(t.line),
        );
        if n.collapsed {
            let active_ink = super::tools::active_ink(&t);
            let accent_bar = match boundary_stroke_opt {
                Some(color) => rgb(color).into(),
                None if eff != VisualStyle::Clean => rgb(stroke).into(),
                None => t.accent.mix_oklab(t.fg_strong, 0.5),
            };
            let border_col: Hsla = rgb(stroke).into();
            let card_bg: Hsla = match eff {
                VisualStyle::Blueprint => rgb(0x0f3a66).into(),
                VisualStyle::Architectural => rgb(if dark { 0x24282e } else { 0xf4f2ec }).into(),
                VisualStyle::Comic => rgb(if dark { 0x1c1a24 } else { 0xfffbec }).into(),
                _ => t.surface,
            };
            let items_label = if child_count == 0 {
                "Empty".to_owned()
            } else {
                format!(
                    "{child_count} {}",
                    if child_count == 1 { "item" } else { "items" }
                )
            };
            let top =
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .w_full()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1p5()
                            .min_w_0()
                            .flex_1()
                            .when_some(boundary_stroke_opt, |row, color| {
                                row.child(div().bg(rgb(color)).size(px(10. * z)).rounded_sm())
                            })
                            .child(div().min_w_0().flex_1().overflow_hidden().child(
                                render_rich_line(
                                    &boundary_spans,
                                    boundary_font,
                                    boundary_base_size * z,
                                    boundary_base_line * z,
                                    boundary_weight,
                                    n.text_style.bold,
                                    n.text_style.italic,
                                    boundary_ink,
                                    boundary_dark,
                                    TextAlign::Left,
                                    eff,
                                    z,
                                ),
                            ))
                            .when_some(
                                n.semantic_role.filter(|_| detail == DetailLevel::Detail),
                                |row, role| row.child(role_tag_inline(role, boundary_ink)),
                            ),
                    )
                    .when(n.component_id.is_some(), |row| {
                        row.child(component_pill(n.component_overrides.count(), t, z))
                    })
                    .when(n.pinned, |row| row.child(pin_pill(t, z)))
                    .when(n.locked, |row| row.child(lock_pill(t, z)))
                    .when_some(state, |row, state| {
                        let node_id = n.id.to_string();
                        row.child(
                            div()
                                .id(format!("boundary-toggle-{}", n.id))
                                .role(Role::Button)
                                .aria_label("Expand boundary")
                                .focusable()
                                .tab_stop(true)
                                .size(px(22.))
                                .flex_shrink_0()
                                .rounded_md()
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(t.button_on)
                                .border_1()
                                .border_color(t.accent)
                                .cursor_pointer()
                                .child(
                                    Icon::new(IconName::ChevronRight)
                                        .size(px(12.))
                                        .text_color(active_ink),
                                )
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, _, cx| {
                                    state.update(cx, |s, cx| {
                                        s.toggle_boundary_collapse(&node_id);
                                        cx.notify();
                                    });
                                    cx.stop_propagation();
                                }),
                        )
                    });
            let summary = h_flex()
                .items_center()
                .gap_1p5()
                .child(
                    div()
                        .px(px(6.))
                        .py(px(1.))
                        .rounded_full()
                        .bg(t.button_hover)
                        .border_1()
                        .border_color(t.line)
                        .text_size(px(10. * z.max(0.85)))
                        .line_height(px(14. * z.max(0.85)))
                        .text_color(boundary_sub_ink)
                        .flex_shrink_0()
                        .child(items_label),
                )
                .when(proxy_count > 0, |row| {
                    row.child(
                        div()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded_full()
                            .bg(t.button_on)
                            .border_1()
                            .border_color(t.accent)
                            .text_size(px(10. * z.max(0.85)))
                            .line_height(px(14. * z.max(0.85)))
                            .text_color(t.accent.mix_oklab(t.fg_strong, 0.5))
                            .flex_shrink_0()
                            .child(format!(
                                "{proxy_count} {}",
                                if proxy_count == 1 { "link" } else { "links" }
                            )),
                    )
                })
                .when_some(link_chip(n, links, detail, t, z), |row, chip| {
                    row.child(chip)
                });
            let overlay = if fs.background != FrameBackground::None {
                match (boundary_fill_opt, boundary_stroke_opt) {
                    (Some(fill), _) => Some(rgba((fill << 8) | 0x1c)),
                    (None, Some(stroke)) => Some(rgba((stroke << 8) | 0x12)),
                    (None, None) => None,
                }
            } else {
                boundary_stroke_opt.map(|stroke| rgba((stroke << 8) | 0x12))
            };
            return v_flex()
                .size_full()
                .relative()
                .overflow_hidden()
                .when(
                    matches!(
                        eff,
                        VisualStyle::Architectural | VisualStyle::Blueprint | VisualStyle::Comic
                    ),
                    |el| el.rounded(px(2.)),
                )
                .when(
                    !matches!(
                        eff,
                        VisualStyle::Architectural | VisualStyle::Blueprint | VisualStyle::Comic
                    ),
                    |el| el.rounded_lg(),
                )
                .bg(card_bg)
                .when(eff == VisualStyle::Comic, |el| el.border_2())
                .when(eff != VisualStyle::Comic, |el| el.border_1())
                .border_color(border_col)
                .shadow_sm()
                .when_some(overlay, |card, color| {
                    card.child(div().absolute().inset_0().bg(color))
                })
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left_0()
                        .w(px(3.))
                        .bg(accent_bar),
                )
                .child(
                    v_flex()
                        .pl(px(12.))
                        .pr(px(8.))
                        .py(px(8.))
                        .gap_1()
                        .justify_between()
                        .size_full()
                        .child(top)
                        .child(summary),
                )
                .into_any_element();
        }
        let border_col: Hsla = rgb(stroke).into();
        let bg_tint: Option<Hsla> = match eff {
            VisualStyle::Blueprint if fs.background != FrameBackground::None => {
                Some(rgba((0x0f3a66u32 << 8) | 0x5c).into())
            }
            VisualStyle::Architectural if fs.background != FrameBackground::None => {
                Some(rgba(((if dark { 0x24282e } else { 0xf4f2ec }) << 8) | 0x48).into())
            }
            VisualStyle::Comic if fs.background != FrameBackground::None => {
                Some(rgba(((if dark { 0x1c1a24 } else { 0xfffbec }) << 8) | 0x66).into())
            }
            _ => match frame_paint_tint(fs.background, boundary_fill_opt, boundary_stroke_opt) {
                FramePaintTint::Fill(fill) => Some(rgba((fill << 8) | 0x24).into()),
                FramePaintTint::Stroke(stroke) => Some(rgba((stroke << 8) | 0x10).into()),
                FramePaintTint::Neutral => Some(t.button_hover.opacity(0.24)),
                FramePaintTint::Solid => Some(t.surface),
                FramePaintTint::None => None,
            },
        };
        let solid_tint = (fs.background == FrameBackground::Solid
            && !matches!(
                eff,
                VisualStyle::Blueprint | VisualStyle::Architectural | VisualStyle::Comic
            ))
        .then_some(boundary_fill_opt)
        .flatten();
        let dashed = n.parent_id.is_some() && fs.background != FrameBackground::Solid;
        let stroke_hex = format!("#{stroke:06x}");
        let outline = match eff {
            VisualStyle::Clean => frame_outline_svg(w, h, stroke, dashed),
            VisualStyle::Pencil => sketch::frame(w, h, "none", stroke, &n.id),
            VisualStyle::Marker => sketch::marker_frame(w, h, &stroke_hex, &n.id),
            VisualStyle::Notebook => sketch::notebook_frame(w, h, &stroke_hex, &n.id),
            VisualStyle::Blueprint => blueprint_frame_svg(w, h),
            VisualStyle::Architectural => architectural_frame_svg(w, h, stroke),
            VisualStyle::Comic => comic_frame_svg(w, h, stroke, dark),
        };
        let reflow_tag = (fs.reflow != FrameReflow::None && !system)
            .then(|| reflow_label(fs.reflow))
            .flatten()
            .map(|label| {
                div()
                    .px(px(5.0))
                    .py(px(1.0))
                    .rounded_full()
                    .bg(t.surface)
                    .border_1()
                    .border_color(t.line)
                    .text_size(px(10.0 * z.max(0.85)))
                    .line_height(px(14.0 * z.max(0.85)))
                    .text_color(boundary_sub_ink)
                    .flex_shrink_0()
                    .child(label)
            });
        let boundary_boost = if system {
            if boundary_kalam { 19. / 17. } else { 15. / 13. }
        } else {
            1.
        };
        let boundary_line_boost = if system {
            if boundary_kalam { 24. / 22. } else { 19. / 17. }
        } else {
            1.
        };
        let boundary_font_px = boundary_base_size * boundary_boost * z;
        let boundary_line_px = boundary_base_line * boundary_line_boost * z;
        let title_core = h_flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .when_some(boundary_stroke_opt, |row, c| {
                row.child(div().bg(rgb(c)).size(px(10. * z)).rounded_sm())
            })
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .overflow_hidden()
                    .child(render_rich_line(
                        &boundary_spans,
                        boundary_font,
                        boundary_font_px,
                        boundary_line_px,
                        boundary_weight,
                        n.text_style.bold,
                        n.text_style.italic,
                        boundary_ink,
                        boundary_dark,
                        TextAlign::Left,
                        eff,
                        z,
                    )),
            )
            .when_some(
                n.semantic_role.filter(|_| detail == DetailLevel::Detail),
                |row, role| row.child(role_tag_inline(role, boundary_ink)),
            )
            .when_some(reflow_tag, |row, tag| row.child(tag))
            .when(system && child_count > 0, |row| {
                row.child(
                    div()
                        .px(px(5.0))
                        .rounded_full()
                        .bg(t.button_hover)
                        .border_1()
                        .border_color(t.line)
                        .text_size(px(10.0 * z.max(0.85)))
                        .line_height(px(14.0 * z.max(0.85)))
                        .text_color(t.muted)
                        .flex_shrink_0()
                        .child(child_count.to_string()),
                )
            });
        let controls = h_flex()
            .items_center()
            .gap_2()
            .flex_shrink_0()
            .when(n.component_id.is_some(), |row| {
                row.child(component_pill(n.component_overrides.count(), t, z))
            })
            .when(n.pinned, |row| row.child(pin_pill(t, z)))
            .when(n.locked, |row| row.child(lock_pill(t, z)))
            .when_some(state, |row, state| {
                let node_id = n.id.to_string();
                row.child(
                    div()
                        .id(format!("boundary-toggle-{}", n.id))
                        .role(Role::Button)
                        .aria_label("Collapse boundary")
                        .focusable()
                        .tab_stop(true)
                        .size(px(22.))
                        .flex_shrink_0()
                        .rounded_md()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(t.surface)
                        .border_1()
                        .border_color(t.line)
                        .hover(|el| el.bg(t.button_hover))
                        .cursor_pointer()
                        .child(
                            Icon::new(IconName::ChevronDown)
                                .size(px(12.))
                                .text_color(t.muted),
                        )
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            state.update(cx, |s, cx| {
                                s.toggle_boundary_collapse(&node_id);
                                cx.notify();
                            });
                            cx.stop_propagation();
                        }),
                )
            });
        let heading = match fs.title {
            FrameTitleStyle::Inline => h_flex()
                .w_full()
                .h(px(32. * z))
                .px(px(12. * z))
                .items_center()
                .justify_between()
                .gap_2()
                .child(title_core.flex_1())
                .when_some(link_chip(n, links, detail, t, z), |row, chip| {
                    row.child(chip)
                })
                .child(controls),
            FrameTitleStyle::Banner => {
                let band: Hsla = match eff {
                    VisualStyle::Blueprint => rgba((0xd9efffu32 << 8) | 0x24).into(),
                    VisualStyle::Comic => {
                        rgba((0x111827u32 << 8) | (if dark { 0x30 } else { 0x18 })).into()
                    }
                    _ => boundary_stroke_opt
                        .or(boundary_fill_opt)
                        .map(|c| rgba((c << 8) | 0x22).into())
                        .unwrap_or_else(|| t.button_hover.opacity(0.45)),
                };
                h_flex()
                    .w_full()
                    .h(px(36. * z))
                    .px(px(12. * z))
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .rounded_t(px(7. * z))
                    .border_b_1()
                    .border_color(border_col)
                    .bg(band)
                    .child(title_core.flex_1())
                    .when_some(link_chip(n, links, detail, t, z), |row, chip| {
                        row.child(chip)
                    })
                    .child(controls)
            }
            FrameTitleStyle::Pill => h_flex()
                .w_full()
                .items_start()
                .justify_between()
                .gap_2()
                .child(
                    h_flex()
                        .ml(px(10. * z))
                        .mt(px(6. * z))
                        .px(px(9. * z))
                        .py(px(2. * z))
                        .rounded_full()
                        .bg(match eff {
                            VisualStyle::Blueprint => rgb(0x0f3a66).into(),
                            VisualStyle::Comic => {
                                rgb(if dark { 0x1c1a24 } else { 0xfffbec }).into()
                            }
                            _ => t.surface,
                        })
                        .border_1()
                        .border_color(border_col)
                        .items_center()
                        .gap_1p5()
                        .min_w_0()
                        .child(title_core)
                        .when_some(link_chip(n, links, detail, t, z), |row, chip| {
                            row.child(chip)
                        }),
                )
                .child(controls.mt(px(6. * z)).mr(px(8. * z))),
            FrameTitleStyle::Hidden => h_flex()
                .w_full()
                .justify_end()
                .gap_2()
                .px(px(6. * z))
                .pt(px(4. * z))
                .when_some(link_chip(n, links, detail, t, z), |row, chip| {
                    row.child(chip)
                })
                .child(controls),
        };
        return base
            .when(
                matches!(
                    eff,
                    VisualStyle::Architectural | VisualStyle::Blueprint | VisualStyle::Comic
                ),
                |el| el.rounded(px(2.)),
            )
            .when(
                !matches!(
                    eff,
                    VisualStyle::Architectural | VisualStyle::Blueprint | VisualStyle::Comic
                ),
                |el| el.rounded_lg(),
            )
            .text_color(boundary_ink)
            .when_some(bg_tint, |b, color| b.bg(color))
            .when_some(solid_tint, |b, fill| {
                b.child(div().absolute().inset_0().bg(rgba((fill << 8) | 0x2c)))
            })
            .child(
                sketch::image(w, h, outline)
                    .absolute()
                    .inset_0()
                    .size_full(),
            )
            .child(heading)
            .into_any_element();
    }
    if let Some(icon) = lib.get(k) {
        return base
            .items_center()
            .justify_center()
            .gap_1()
            .child(
                img(icon.image.clone())
                    .object_fit(ObjectFit::Contain)
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .when(icon.asset.family == "AWS general" && t.bg.l < 0.5, |i| {
                        i.w(px(78. * z)).bg(rgb(0xf7fafc)).rounded_md()
                    }),
            )
            .child(
                text.max_w_full()
                    .text_color(t.fg_strong)
                    .bg(t.pane)
                    .rounded_sm()
                    .px_1(),
            )
            .when_some(corner_badges(n, t, z), |el, badges| el.child(badges))
            .when_some(corner_link_badge(n, links, detail, t, z), |el, badge| {
                el.child(badge)
            })
            .into_any_element();
    }
    let base_fill = effective_fill(n, k, resolved_tok);
    let fill = styled_fill(base_fill, k, eff, dark);
    let ink_hex = styled_ink(fill, eff);
    let ink: Hsla = rgb(ink_hex).into();
    let sub_ink: Hsla = if eff == VisualStyle::Blueprint {
        rgb(0x9dd0f7).into()
    } else {
        ink
    };
    let dark_bg = ink_hex == 0xffffff;
    let resolved_font = notes::font_family_with_design(n, doc_style, design_system);
    let stroke_color = effective_stroke(n, eff, resolved_tok);
    let shape_style = effective_shape_style(n.shape_style, resolved_tok);
    let kalam = resolved_font == "Kalam";
    let style_scale = n.text_style.size.scale();
    let (shape_base, shape_line_base) = notes::shape_metrics(resolved_font);
    let boost = if boosted {
        if kalam { 19. / 17. } else { 15. / 13. }
    } else {
        1.
    };
    let line_boost = if boosted {
        if kalam { 24. / 22. } else { 19. / 17. }
    } else {
        1.
    };
    let font_px = shape_base * style_scale * boost * z;
    let line_px = shape_line_base * style_scale * line_boost * z;
    let font_px = if !boosted && !kalam && stroke_color.is_some() {
        font_px.max(10.5)
    } else {
        font_px
    };
    let weight = if kalam {
        if matches!(eff, VisualStyle::Comic | VisualStyle::Marker) {
            FontWeight::BOLD
        } else {
            FontWeight::NORMAL
        }
    } else {
        FontWeight::SEMIBOLD
    };
    let align = n.text_style.align;
    let title_spans = display_spans;
    let mut body = v_flex()
        .relative()
        .w_full()
        .px(px(14. * z))
        .when(matches!(align, TextAlign::Left), |el| el.items_start())
        .when(matches!(align, TextAlign::Center), |el| el.items_center())
        .when(matches!(align, TextAlign::Right), |el| el.items_end())
        .text_color(ink)
        .child(render_rich_line(
            &title_spans,
            resolved_font,
            font_px,
            line_px,
            weight,
            n.text_style.bold,
            n.text_style.italic,
            ink,
            dark_bg,
            align,
            eff,
            z,
        ));
    if !simple(k) {
        if detail != DetailLevel::System {
            let tech = n.label.lines().nth(1).unwrap_or("");
            let sub_spans = if tech.is_empty() {
                vec![RichSpan {
                    text: title(k).to_owned(),
                    style: Default::default(),
                }]
            } else {
                let mut spans = vec![RichSpan {
                    text: format!("{} · ", title(k)),
                    style: Default::default(),
                }];
                spans.extend(gpui_flow::parse_rich_line(tech));
                spans
            };
            body = body.child(render_rich_line(
                &sub_spans,
                resolved_font,
                10. * z * style_scale,
                14. * z * style_scale,
                FontWeight::NORMAL,
                n.text_style.bold,
                n.text_style.italic,
                sub_ink,
                dark_bg,
                align,
                eff,
                z,
            ));
        }
        if detail == DetailLevel::Detail
            && let Some(description) = n.label.lines().nth(2)
        {
            let desc_spans = gpui_flow::parse_rich_line(description);
            body = body.child(render_rich_line(
                &desc_spans,
                resolved_font,
                10. * z * style_scale,
                13. * z * style_scale,
                FontWeight::NORMAL,
                n.text_style.bold,
                n.text_style.italic,
                sub_ink,
                dark_bg,
                align,
                eff,
                z,
            ));
        }
    }
    if visual(k) == "person" {
        body = body.mt(px(20. * z));
    }
    let size = if eff == VisualStyle::Clean || eff == VisualStyle::Pencil {
        outline_size(n)
    } else {
        let (w, h) = n.dimensions();
        (w.clamp(8., 4096.), h.clamp(8., 4096.))
    };
    let role_badge = n
        .semantic_role
        .filter(|_| detail == DetailLevel::Detail)
        .map(|role| role_tag_badge(role, ink, z));
    base.justify_center()
        .child(div().absolute().inset_0().child(sketch::shape_ink(
            size.0,
            size.1,
            silhouette_styled(
                k,
                base_fill,
                n.sketch,
                &n.id,
                stroke_color,
                size,
                shape_style,
                doc_style,
                dark,
            ),
        )))
        .child(body)
        .when_some(role_badge, |el, badge| el.child(badge))
        .when_some(corner_badges(n, t, z), |el, badges| el.child(badges))
        .when_some(corner_link_badge(n, links, detail, t, z), |el, badge| {
            el.child(badge)
        })
        .into_any_element()
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
#[allow(clippy::too_many_arguments)]
fn rich_svg_line(
    spans: &[RichSpan],
    x: f32,
    y: f32,
    anchor: &str,
    font_family: &str,
    font_size: f32,
    base_weight: u16,
    base_bold: bool,
    base_italic: bool,
    fill_hex: u32,
    dark_bg: bool,
    extra_attrs: &str,
    measure_node: &FlowNode,
    eff: VisualStyle,
) -> String {
    let weight = if base_bold { 700 } else { base_weight };
    let italic = if base_italic {
        r#" font-style="italic""#
    } else {
        ""
    };
    let extra = if extra_attrs.is_empty() {
        String::new()
    } else {
        format!(" {extra_attrs}")
    };
    let open = format!(
        r##"<text x="{x:.1}" y="{y:.1}" text-anchor="{anchor}" font-family="{font_family}" font-size="{font_size:.1}" font-weight="{weight}"{italic} fill="#{fill_hex:06x}"{extra}>"##
    );
    if spans.is_empty() {
        return format!("{open}</text>");
    }
    if spans.len() == 1 && !spans[0].style.bold && !spans[0].style.italic && !spans[0].style.code {
        return format!("{open}{}</text>", escape(&spans[0].text));
    }
    let widths: Vec<f32> = spans
        .iter()
        .map(|span| notes::span_width_for(measure_node, span, font_size, eff))
        .collect();
    let total_width: f32 = widths.iter().sum();
    let start_x = match anchor {
        "middle" => x - total_width / 2.,
        "end" => x - total_width,
        _ => x,
    };
    let code_size = font_size * 0.90;
    let (pill_fill, pill_opacity) = if eff == VisualStyle::Blueprint {
        ("#7cc0f5", "0.22")
    } else if dark_bg {
        ("#ffffff", "0.15")
    } else {
        ("#0f172a", "0.09")
    };
    let mut pills = String::new();
    let mut body = String::new();
    let mut cursor = 0.;
    let mut pending_dx = 0.;
    for (i, span) in spans.iter().enumerate() {
        let width = widths[i];
        let mut dx = pending_dx;
        pending_dx = 0.;
        if span.style.code {
            let pill_x = start_x + cursor;
            let pill_y = y - code_size * 0.95;
            let pill_h = code_size * 1.25;
            pills.push_str(&format!(
                r##"<rect x="{pill_x:.1}" y="{pill_y:.1}" width="{width:.1}" height="{pill_h:.1}" rx="3" fill="{pill_fill}" fill-opacity="{pill_opacity}"/>"##
            ));
            dx += 4.;
            pending_dx = 4.;
        }
        let mut attrs = String::new();
        if dx > 0. {
            attrs.push_str(&format!(r#" dx="{dx:.1}""#));
        }
        if span.style.bold && !base_bold {
            attrs.push_str(r#" font-weight="700""#);
        }
        if span.style.italic && !base_italic {
            attrs.push_str(r#" font-style="italic""#);
        }
        if span.style.code {
            attrs.push_str(r#" font-family="JetBrains Mono, ui-monospace, monospace""#);
            attrs.push_str(&format!(r#" font-size="{code_size:.1}""#));
            if eff == VisualStyle::Blueprint {
                attrs.push_str(r##" fill="#f0f8ff""##);
            }
        }
        body.push_str(&format!(r#"<tspan{attrs}>{}</tspan>"#, escape(&span.text)));
        cursor += width;
    }
    if pending_dx > 0. {
        body.push_str(&format!(r#"<tspan dx="{pending_dx:.1}"></tspan>"#));
    }
    format!("{pills}{open}{body}</text>")
}
fn lock_svg(x: f32, y: f32) -> String {
    format!(
        r##"<g data-lock="1" transform="translate({x:.1} {y:.1})"><rect width="16" height="16" rx="8" fill="#ffffff" stroke="#b8c4d4" stroke-width="1"/><rect x="4.5" y="7" width="7" height="5.5" rx="1.2" fill="none" stroke="#526479" stroke-width="1.3"/><path d="M6 7V5.5a2 2 0 0 1 4 0V7" fill="none" stroke="#526479" stroke-width="1.3"/></g>"##
    )
}
fn pin_svg(x: f32, y: f32) -> String {
    format!(
        r##"<g data-pin="1" transform="translate({x:.1} {y:.1})"><circle cx="8" cy="8" r="7.5" fill="#ffffff" stroke="#00877c" stroke-width="1"/><path d="M5.5 4.5h5l-.7 2.6 1.7 1.7v1H4.5v-1l1.7-1.7z" fill="#00877c" stroke="#006d65" stroke-width="0.8" stroke-linejoin="round"/><path d="M8 10v4" fill="none" stroke="#006d65" stroke-width="1.2" stroke-linecap="round"/></g>"##
    )
}
fn component_badge_svg(x: f32, y: f32, id: &str, overrides_count: usize) -> String {
    let dot = if overrides_count > 0 {
        r##"<circle cx="13.2" cy="2.8" r="2.6" fill="#f59e0b" stroke="#ffffff" stroke-width="0.8"/>"##
    } else {
        ""
    };
    format!(
        r##"<g data-component-id="{}" data-component-overrides="{overrides_count}" transform="translate({x:.1} {y:.1})"><rect width="16" height="16" rx="8" fill="#f5f3ff" stroke="#8b5cf6" stroke-width="1"/><polygon points="8,3.6 12.4,8 8,12.4 3.6,8" fill="#7c3aed"/>{dot}</g>"##,
        escape(id)
    )
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FramePaintTint {
    Neutral,
    Fill(u32),
    Stroke(u32),
    Solid,
    None,
}

fn frame_paint_tint(
    background: FrameBackground,
    fill: Option<u32>,
    stroke: Option<u32>,
) -> FramePaintTint {
    match background {
        FrameBackground::Tinted => match (fill, stroke) {
            (Some(fill), _) => FramePaintTint::Fill(fill),
            (None, None) => FramePaintTint::Neutral,
            (None, Some(stroke)) => FramePaintTint::Stroke(stroke),
        },
        FrameBackground::Solid => FramePaintTint::Solid,
        FrameBackground::None => FramePaintTint::None,
    }
}

fn reflow_label(reflow: FrameReflow) -> Option<&'static str> {
    match reflow {
        FrameReflow::None => None,
        FrameReflow::Row => Some("Row"),
        FrameReflow::Column => Some("Col"),
        FrameReflow::Grid => Some("Grid"),
    }
}
fn reflow_key(reflow: FrameReflow) -> &'static str {
    match reflow {
        FrameReflow::None => "none",
        FrameReflow::Row => "row",
        FrameReflow::Column => "column",
        FrameReflow::Grid => "grid",
    }
}
fn blend_hex(from: u32, to: u32, amount: f32) -> u32 {
    let mix = |shift: u32| {
        let a = ((from >> shift) & 0xff) as f32;
        let b = ((to >> shift) & 0xff) as f32;
        ((a + (b - a) * amount).round().clamp(0.0, 255.0) as u32) << shift
    };
    mix(16) | mix(8) | mix(0)
}
fn frame_outline_svg(w: f32, h: f32, stroke: u32, dashed: bool) -> String {
    let dash = if dashed {
        r#" stroke-dasharray="8 5""#
    } else {
        ""
    };
    format!(
        r##"<rect x="1" y="1" width="{}" height="{}" rx="8" fill="none" stroke="#{stroke:06x}" stroke-width="1.5"{dash}/>"##,
        (w - 2.).max(0.),
        (h - 2.).max(0.)
    )
}
fn blueprint_frame_svg(w: f32, h: f32) -> String {
    let outer_w = (w - 2.).max(0.);
    let outer_h = (h - 2.).max(0.);
    let inner_w = (w - 10.).max(0.);
    let inner_h = (h - 10.).max(0.);
    format!(
        r##"<rect x="1" y="1" width="{outer_w}" height="{outer_h}" rx="2" fill="none" stroke="#b8e0ff" stroke-width="1.5"/><rect x="5" y="5" width="{inner_w}" height="{inner_h}" rx="1" fill="none" stroke="#6eb6eb" stroke-width="0.75" stroke-dasharray="4 3"/>"##
    )
}

fn architectural_frame_svg(w: f32, h: f32, stroke: u32) -> String {
    let inner_w = (w - 10.).max(0.);
    let inner_h = (h - 10.).max(0.);
    let ticks = arch_ticks_svg(w, h, stroke, 5.);
    format!(
        r##"<rect x="5" y="5" width="{inner_w}" height="{inner_h}" fill="none" stroke="#{stroke:06x}" stroke-width="1.25"/>{ticks}"##
    )
}

fn comic_frame_svg(w: f32, h: f32, stroke: u32, dark: bool) -> String {
    let shadow = if dark { 0x090d16 } else { 0x111827 };
    let inner_w = (w - 7.).max(0.);
    let inner_h = (h - 7.).max(0.);
    let right_x = 1.5 + inner_w;
    let bottom_y = 1.5 + inner_h;
    format!(
        r##"<rect x="{right_x}" y="5.5" width="4" height="{inner_h}" fill="#{shadow:06x}"/><rect x="5.5" y="{bottom_y}" width="{inner_w}" height="4" fill="#{shadow:06x}"/><rect x="1.5" y="1.5" width="{inner_w}" height="{inner_h}" rx="2" fill="none" stroke="#{stroke:06x}" stroke-width="2.5" stroke-linejoin="round"/>"##
    )
}

fn svg_title_width_with_design(
    n: &FlowNode,
    text: &str,
    doc_style: VisualStyle,
    design_system: &DesignSystem,
) -> f32 {
    let spans = gpui_flow::parse_rich_line(text);
    let font_size = if notes::font_family_with_design(n, doc_style, design_system) == "Kalam" {
        17.0
    } else {
        13.0
    };
    notes::rich_line_width(n, &spans, font_size)
}

fn svg_title_width(n: &FlowNode, text: &str) -> f32 {
    svg_title_width_with_design(n, text, VisualStyle::Clean, &DesignSystem::default())
}
pub fn svg(state: &FlowState, lib: &Library) -> Result<String, String> {
    svg_with_pages(state, lib, &HashMap::new())
}

pub fn svg_with_pages(
    state: &FlowState,
    lib: &Library,
    page_names: &HashMap<String, String>,
) -> Result<String, String> {
    let data = STANDARD.encode(Drawing::snapshot(state, lib).encode()?);
    let doc_style = state.active_visual_style();
    let mut svg = state.export_svg_with_nodes(false, |n| {
        Some(fragment_with_pages_with_design(
            n,
            lib,
            state.boundary_descendant_count(n.id.as_str()),
            state.boundary_proxy_edge_count(n.id.as_str()),
            Some(page_names),
            doc_style,
            &state.design_system,
        ))
    });
    svg = svg.replace(
        "</svg>",
        &format!(r#"<metadata id="subspace-architecture">{data}</metadata></svg>"#),
    );
    Ok(svg)
}

#[allow(dead_code)]
pub(crate) fn fragment(n: &FlowNode, lib: &Library) -> String {
    fragment_with_counts(n, lib, 0, 0)
}
#[allow(dead_code)]
pub(crate) fn fragment_with_counts(
    n: &FlowNode,
    lib: &Library,
    child_count: usize,
    proxy_count: usize,
) -> String {
    fragment_with_pages(n, lib, child_count, proxy_count, None)
}
#[allow(dead_code)]
pub(crate) fn fragment_with_pages(
    n: &FlowNode,
    lib: &Library,
    child_count: usize,
    proxy_count: usize,
    page_names: Option<&HashMap<String, String>>,
) -> String {
    fragment_with_pages_styled(
        n,
        lib,
        child_count,
        proxy_count,
        page_names,
        VisualStyle::Clean,
    )
}
#[allow(dead_code)]
pub(crate) fn fragment_styled(n: &FlowNode, lib: &Library, doc_style: VisualStyle) -> String {
    fragment_with_pages_styled(n, lib, 0, 0, None, doc_style)
}
pub(crate) fn fragment_with_pages_styled(
    n: &FlowNode,
    lib: &Library,
    child_count: usize,
    proxy_count: usize,
    page_names: Option<&HashMap<String, String>>,
    doc_style: VisualStyle,
) -> String {
    fragment_with_pages_with_design(
        n,
        lib,
        child_count,
        proxy_count,
        page_names,
        doc_style,
        &DesignSystem::default(),
    )
}
pub(crate) fn fragment_with_pages_with_design(
    n: &FlowNode,
    lib: &Library,
    child_count: usize,
    proxy_count: usize,
    page_names: Option<&HashMap<String, String>>,
    doc_style: VisualStyle,
    design_system: &DesignSystem,
) -> String {
    let (w, h) = n.dimensions();
    let (x, y) = (n.position.x, n.position.y);
    let k = kind(n);
    let eff = doc_style.effective(n.sketch);
    let resolved_tok = design_system.resolve_node_token(n.semantic_role, k);
    let boundary_token = resolved_tok.filter(|_| {
        matches!(
            eff,
            VisualStyle::Clean | VisualStyle::Pencil | VisualStyle::Marker
        )
    });
    let boundary_stroke_opt = n
        .stroke_color
        .or_else(|| boundary_token.map(|(_, token)| token.stroke));
    let boundary_fill_opt = n
        .fill_color
        .or_else(|| boundary_token.map(|(_, token)| token.fill));
    let text = escape(n.label.lines().next().unwrap_or(""));
    let cx = w / 2.;
    let content = if !n.stroke_points.is_empty() {
        super::ink::render_styled(n, 0x273449, doc_style, false)
    } else if k == "Boundary" && n.collapsed {
        let stroke = boundary_stroke(boundary_stroke_opt, eff, false, 0x526479);
        let has_stroke = boundary_stroke_opt.is_some() || eff != VisualStyle::Clean;
        let hard_style = matches!(
            eff,
            VisualStyle::Architectural | VisualStyle::Blueprint | VisualStyle::Comic
        );
        let card_fill = match eff {
            VisualStyle::Blueprint => 0x0f3a66,
            VisualStyle::Architectural => 0xf4f2ec,
            VisualStyle::Comic => 0xfffbec,
            _ => 0xffffff,
        };
        let title_ink = match eff {
            VisualStyle::Blueprint => 0xf0f8ff,
            VisualStyle::Architectural => 0x24292f,
            VisualStyle::Comic => 0x111827,
            _ => 0x182230,
        };
        let sub_ink = if eff == VisualStyle::Blueprint {
            0x9dd0f7
        } else {
            0x526479
        };
        let rx = if hard_style { 2 } else { 10 };
        let stroke_width = match eff {
            VisualStyle::Comic => 2.5,
            VisualStyle::Architectural => 1.25,
            _ => 1.5,
        };
        let summary = if child_count == 0 {
            "Empty".to_owned()
        } else {
            let mut line = format!(
                "{child_count} {}",
                if child_count == 1 { "item" } else { "items" }
            );
            if proxy_count > 0 {
                line.push_str(&format!(
                    " · {proxy_count} {}",
                    if proxy_count == 1 { "link" } else { "links" }
                ));
            }
            line
        };
        let dot = if has_stroke {
            format!(r##"<rect x="14" y="20" width="10" height="10" rx="2" fill="#{stroke:06x}"/>"##)
        } else {
            String::new()
        };
        let title_x = if has_stroke { 30 } else { 14 };
        let card_w = (w - 1.).max(0.);
        let card_h = (h - 1.).max(0.);
        let bar_h = (h - 2.).max(0.);
        let fill_wash = if n.frame_style.background != FrameBackground::None {
            boundary_fill_opt
                .map(|fill| {
                    format!(
                        r##"<rect x="0.5" y="0.5" width="{card_w}" height="{card_h}" rx="{rx}" fill="#{fill:06x}" fill-opacity="0.10"/>"##
                    )
                })
                .unwrap_or_default()
        } else {
            String::new()
        };
        let collapsed_font = notes::font_family_with_design(n, doc_style, design_system);
        let collapsed_svg_font = notes::svg_font_family_with_design(n, doc_style, design_system);
        let collapsed_font_differs = collapsed_font != notes::font_family_for(n, doc_style);
        let collapsed_font_size = notes::shape_metrics(collapsed_font).0;
        let collapsed_weight = if collapsed_font == "Kalam" {
            if matches!(eff, VisualStyle::Comic | VisualStyle::Marker) {
                700
            } else {
                400
            }
        } else {
            600
        };
        let collapsed_title = if !gpui_flow::has_rich_markup(&n.label)
            && n.text_style.is_default()
            && eff == VisualStyle::Clean
            && !collapsed_font_differs
        {
            format!(
                r##"<text x="{title_x}" y="30" text-anchor="start" font-size="13" font-weight="600" fill="#182230" data-detail="system">{text}</text>"##
            )
        } else {
            let spans = gpui_flow::parse_rich_line(n.label.lines().next().unwrap_or(""));
            rich_svg_line(
                &spans,
                title_x as f32,
                30.0,
                "start",
                collapsed_svg_font,
                collapsed_font_size,
                collapsed_weight,
                n.text_style.bold,
                n.text_style.italic,
                title_ink,
                eff == VisualStyle::Blueprint,
                r#"data-detail="system""#,
                n,
                eff,
            )
        };
        let shadow = if eff == VisualStyle::Comic {
            format!(
                r##"<rect x="4.5" y="4.5" width="{:.0}" height="{:.0}" fill="#111827"/>"##,
                (w - 7.).max(0.),
                (h - 7.).max(0.)
            )
        } else {
            String::new()
        };
        let collapsed_role_tag = n
            .semantic_role
            .map(|role| {
                let title_w = svg_title_width_with_design(
                    n,
                    n.label.lines().next().unwrap_or(""),
                    doc_style,
                    design_system,
                );
                let tag_x = (title_x as f32 + title_w + 8.0).min((w - 96.0).max(12.0));
                svg_role_tag(role, tag_x, 18.0, title_ink)
            })
            .unwrap_or_default();
        format!(
            r##"{shadow}<rect x="0.5" y="0.5" width="{card_w}" height="{card_h}" rx="{rx}" fill="#{card_fill:06x}" stroke="#{stroke:06x}" stroke-width="{stroke_width}"/><rect x="0.5" y="0.5" width="{card_w}" height="{card_h}" rx="{rx}" fill="#{stroke:06x}" fill-opacity="0.06"/>{fill_wash}<rect x="1" y="1" width="4" height="{bar_h}" rx="2" fill="#{stroke:06x}"/>{dot}{collapsed_title}{collapsed_role_tag}<text x="14" y="58" text-anchor="start" font-size="11" fill="#{sub_ink:06x}" data-detail="service">{summary}</text>"##
        )
    } else if k == "Boundary" {
        let fs = n.frame_style;
        let stroke = boundary_stroke(boundary_stroke_opt, eff, false, 0x72859b);
        let stroke_hex = format!("#{stroke:06x}");
        let dashed = n.parent_id.is_some() && fs.background != FrameBackground::Solid;
        let frame = match eff {
            VisualStyle::Clean => frame_outline_svg(w, h, stroke, dashed),
            VisualStyle::Pencil => sketch::frame(w, h, "none", stroke, &n.id),
            VisualStyle::Marker => sketch::marker_frame(w, h, &stroke_hex, &n.id),
            VisualStyle::Notebook => sketch::notebook_frame(w, h, &stroke_hex, &n.id),
            VisualStyle::Blueprint => blueprint_frame_svg(w, h),
            VisualStyle::Architectural => architectural_frame_svg(w, h, stroke),
            VisualStyle::Comic => comic_frame_svg(w, h, stroke, false),
        };
        let inner_w = (w - 2.).max(0.);
        let inner_h = (h - 2.).max(0.);
        let hard_rx = if matches!(
            eff,
            VisualStyle::Architectural | VisualStyle::Blueprint | VisualStyle::Comic
        ) {
            r#"2"#
        } else {
            r#"8"#
        };
        let bg = match eff {
            VisualStyle::Blueprint if fs.background != FrameBackground::None => format!(
                r##"<rect x="1" y="1" width="{inner_w}" height="{inner_h}" rx="{hard_rx}" fill="#0f3a66" fill-opacity="0.38"/>"##
            ),
            VisualStyle::Blueprint => String::new(),
            VisualStyle::Architectural if fs.background != FrameBackground::None => format!(
                r##"<rect x="1" y="1" width="{inner_w}" height="{inner_h}" rx="{hard_rx}" fill="#f4f2ec" fill-opacity="0.55"/>"##
            ),
            VisualStyle::Architectural => String::new(),
            VisualStyle::Comic if fs.background != FrameBackground::None => {
                let solid =
                    boundary_fill_opt.map_or(0xfffbec, |fill| blend_hex(0xfffbec, fill, 0.22));
                let opacity = if fs.background == FrameBackground::Solid {
                    "0.92"
                } else {
                    "0.22"
                };
                format!(
                    r##"<rect x="1" y="1" width="{inner_w}" height="{inner_h}" rx="{hard_rx}" fill="#{solid:06x}" fill-opacity="{opacity}"/>"##
                )
            }
            VisualStyle::Comic => String::new(),
            _ => match fs.background {
                FrameBackground::Tinted => match (boundary_fill_opt, boundary_stroke_opt) {
                    (Some(fill), _) => format!(
                        r##"<rect x="1" y="1" width="{inner_w}" height="{inner_h}" rx="8" fill="#{fill:06x}" fill-opacity="0.14"/>"##
                    ),
                    (None, Some(stroke)) => format!(
                        r##"<rect x="1" y="1" width="{inner_w}" height="{inner_h}" rx="8" fill="#{stroke:06x}" fill-opacity="0.06"/>"##
                    ),
                    (None, None) => format!(
                        r##"<rect x="1" y="1" width="{inner_w}" height="{inner_h}" rx="8" fill="#f8fafc" fill-opacity="0.55"/>"##
                    ),
                },
                FrameBackground::Solid => {
                    let solid =
                        boundary_fill_opt.map_or(0xffffff, |fill| blend_hex(0xffffff, fill, 0.18));
                    format!(
                        r##"<rect x="1" y="1" width="{inner_w}" height="{inner_h}" rx="8" fill="#{solid:06x}"/>"##
                    )
                }
                FrameBackground::None => String::new(),
            },
        };
        let label_raw = n.label.lines().next().unwrap_or("");
        let title_w = svg_title_width_with_design(n, label_raw, doc_style, design_system);
        let boundary_spans = gpui_flow::parse_rich_line(label_raw);
        let boundary_font = notes::font_family_with_design(n, doc_style, design_system);
        let boundary_svg_font = notes::svg_font_family_with_design(n, doc_style, design_system);
        let boundary_font_differs = boundary_font != notes::font_family_for(n, doc_style);
        let (boundary_font_size, _) = notes::shape_metrics(boundary_font);
        let boundary_weight = if eff == VisualStyle::Clean {
            600
        } else if boundary_font == "Kalam" {
            if matches!(eff, VisualStyle::Comic | VisualStyle::Marker) {
                700
            } else {
                400
            }
        } else {
            600
        };
        let title_ink = match eff {
            VisualStyle::Blueprint => 0xf0f8ff,
            VisualStyle::Architectural => 0x24292f,
            VisualStyle::Comic => 0x111827,
            _ => 0x182230,
        };
        let dot_color = if eff == VisualStyle::Clean {
            boundary_stroke_opt
        } else {
            Some(stroke)
        };
        let plain_boundary = !gpui_flow::has_rich_markup(&n.label)
            && n.text_style.is_default()
            && eff == VisualStyle::Clean
            && !boundary_font_differs;
        let reflow_svg = |x: f32, center_y: f32| -> String {
            if fs.reflow == FrameReflow::None || fs.title == FrameTitleStyle::Hidden {
                return String::new();
            }
            let label = reflow_label(fs.reflow).unwrap_or("");
            let key = reflow_key(fs.reflow);
            let pw = label.chars().count() as f32 * 5.6 + 12.0;
            let ph = 16.0;
            let py = center_y - ph / 2.0;
            let tx = x + pw / 2.0;
            let ty = py + 11.5;
            let (bg, border, fg) = match eff {
                VisualStyle::Blueprint => ("#0f3a66", "#7cc0f5", "#9dd0f7"),
                VisualStyle::Architectural => ("#f4f2ec", "#24292f", "#3f3f46"),
                VisualStyle::Comic => ("#111827", "#111827", "#fffbec"),
                _ => ("#e2e8f0", "#94a3b8", "#475569"),
            };
            format!(
                r##"<g data-detail="service" data-reflow="{key}"><rect x="{x:.1}" y="{py:.1}" width="{pw:.1}" height="{ph}" rx="8" fill="{bg}" fill-opacity="0.65" stroke="{border}" stroke-width="0.8"/><text x="{tx:.1}" y="{ty:.1}" text-anchor="middle" font-size="10" fill="{fg}">{label}</text></g>"##
            )
        };
        let badge_dot = |y: f32| match dot_color {
            Some(color) => {
                format!(r##"<rect x="12" y="{y}" width="10" height="10" fill="#{color:06x}"/>"##)
            }
            None => String::new(),
        };
        let role_label_w = |role: SemanticRole| role.tag().chars().count() as f32 * 4.8 + 10.0;
        let title = match fs.title {
            FrameTitleStyle::Inline => {
                let title_x = if dot_color.is_some() { 29.0 } else { 12.0 };
                let badge = badge_dot(12.0);
                let role_gap = if n.semantic_role.is_some() { 8.0 } else { 0.0 };
                let role_space = n
                    .semantic_role
                    .map(|role| role_gap + role_label_w(role) + 6.0)
                    .unwrap_or(0.0);
                let tag = reflow_svg(title_x + title_w + 8.0 + role_space, 17.0);
                let role_svg = n
                    .semantic_role
                    .map(|role| svg_role_tag(role, title_x + title_w + role_gap, 11.0, title_ink))
                    .unwrap_or_default();
                let title_svg = if plain_boundary {
                    format!(
                        r#"{badge}<text x="{}" y="22" text-anchor="start" data-detail="system">{text}</text>"#,
                        title_x as i32
                    )
                } else {
                    format!(
                        r#"{badge}{}"#,
                        rich_svg_line(
                            &boundary_spans,
                            title_x,
                            22.0,
                            "start",
                            boundary_svg_font,
                            boundary_font_size,
                            boundary_weight,
                            n.text_style.bold,
                            n.text_style.italic,
                            title_ink,
                            eff == VisualStyle::Blueprint,
                            r#"data-detail="system""#,
                            n,
                            eff,
                        )
                    )
                };
                format!("{title_svg}{role_svg}{tag}")
            }
            FrameTitleStyle::Banner => {
                let band_fill = match eff {
                    VisualStyle::Blueprint => format!(
                        r##"<path d="M9 1H{}Q{} 1 {} 9V36H1V9Q1 1 9 1Z" fill="#d9efff" fill-opacity="0.10"/>"##,
                        w - 9.,
                        w - 1.,
                        w - 1.
                    ),
                    VisualStyle::Comic => format!(
                        r##"<path d="M9 1H{}Q{} 1 {} 9V36H1V9Q1 1 9 1Z" fill="#111827" fill-opacity="0.12"/>"##,
                        w - 9.,
                        w - 1.,
                        w - 1.
                    ),
                    _ => match boundary_stroke_opt.or(boundary_fill_opt) {
                        Some(color) => format!(
                            r##"<path d="M9 1H{}Q{} 1 {} 9V36H1V9Q1 1 9 1Z" fill="#{color:06x}" fill-opacity="0.15"/>"##,
                            w - 9.,
                            w - 1.,
                            w - 1.
                        ),
                        None => format!(
                            r##"<path d="M9 1H{}Q{} 1 {} 9V36H1V9Q1 1 9 1Z" fill="#e2e8f0" fill-opacity="0.65"/>"##,
                            w - 9.,
                            w - 1.,
                            w - 1.
                        ),
                    },
                };
                let divider = format!(
                    r##"<line x1="1" y1="36" x2="{}" y2="36" stroke="#{stroke:06x}" stroke-width="1" stroke-opacity="0.45"/>"##,
                    w - 1.
                );
                let title_x = if dot_color.is_some() { 29.0 } else { 12.0 };
                let badge = badge_dot(12.0);
                let role_gap = if n.semantic_role.is_some() { 8.0 } else { 0.0 };
                let role_space = n
                    .semantic_role
                    .map(|role| role_gap + role_label_w(role) + 6.0)
                    .unwrap_or(0.0);
                let tag = reflow_svg(title_x + title_w + 8.0 + role_space, 18.0);
                let role_svg = n
                    .semantic_role
                    .map(|role| svg_role_tag(role, title_x + title_w + role_gap, 12.0, title_ink))
                    .unwrap_or_default();
                let title_svg = if plain_boundary {
                    format!(
                        r#"{badge}<text x="{}" y="23" text-anchor="start" data-detail="system">{text}</text>"#,
                        title_x as i32
                    )
                } else {
                    format!(
                        r#"{badge}{}"#,
                        rich_svg_line(
                            &boundary_spans,
                            title_x,
                            23.0,
                            "start",
                            boundary_svg_font,
                            boundary_font_size,
                            boundary_weight,
                            n.text_style.bold,
                            n.text_style.italic,
                            title_ink,
                            eff == VisualStyle::Blueprint,
                            r#"data-detail="system""#,
                            n,
                            eff,
                        )
                    )
                };
                format!("{band_fill}{divider}{title_svg}{role_svg}{tag}")
            }
            FrameTitleStyle::Pill => {
                let has_dot = dot_color.is_some();
                let text_x = if has_dot { 36.0 } else { 22.0 };
                let tag_w = if fs.reflow != FrameReflow::None {
                    let len = reflow_label(fs.reflow).unwrap_or("").chars().count();
                    len as f32 * 5.6 + 12.0
                } else {
                    0.0
                };
                let tag_gap = if tag_w > 0.0 { 6.0 } else { 0.0 };
                let role_gap = if n.semantic_role.is_some() { 6.0 } else { 0.0 };
                let role_space = n
                    .semantic_role
                    .map(|role| role_gap + role_label_w(role) + 6.0)
                    .unwrap_or(0.0);
                let pill_w = (text_x - 10.0) + title_w + role_space + tag_gap + tag_w + 12.0;
                let dot = if let Some(color) = dot_color {
                    format!(
                        r##"<rect x="22" y="14" width="8" height="8" rx="2" fill="#{color:06x}"/>"##
                    )
                } else {
                    String::new()
                };
                let tag = reflow_svg(text_x + title_w + role_space + tag_gap, 18.0);
                let role_svg = n
                    .semantic_role
                    .map(|role| svg_role_tag(role, text_x + title_w + role_gap, 12.0, title_ink))
                    .unwrap_or_default();
                let title_x = text_x + title_w / 2.0;
                let text_svg = if plain_boundary {
                    format!(
                        r##"<text x="{title_x:.1}" y="22" text-anchor="middle" data-detail="system">{text}</text>"##
                    )
                } else {
                    rich_svg_line(
                        &boundary_spans,
                        title_x,
                        22.0,
                        "middle",
                        boundary_svg_font,
                        boundary_font_size,
                        boundary_weight,
                        n.text_style.bold,
                        n.text_style.italic,
                        title_ink,
                        eff == VisualStyle::Blueprint,
                        r#"data-detail="system""#,
                        n,
                        eff,
                    )
                };
                let pill_fill = match eff {
                    VisualStyle::Blueprint => "#0f3a66",
                    VisualStyle::Architectural => "#f4f2ec",
                    VisualStyle::Comic => "#fffbec",
                    _ => "#ffffff",
                };
                format!(
                    r##"<rect x="10" y="6" width="{pill_w:.1}" height="24" rx="12" fill="{pill_fill}" stroke="#{stroke:06x}" stroke-width="1.2"/>{dot}{text_svg}{role_svg}{tag}"##
                )
            }
            FrameTitleStyle::Hidden => n
                .semantic_role
                .map(|role| svg_role_tag(role, 12.0, 8.0, title_ink))
                .unwrap_or_default(),
        };
        format!("{bg}{frame}{title}")
    } else if k == "text" {
        let ink = if eff == VisualStyle::Blueprint {
            0xf0f8ff
        } else {
            n.fill_color.unwrap_or(0x263752)
        };
        let lead = notes::leading_for(n, doc_style);
        let size = notes::size_for(n, doc_style);
        let design_font = notes::font_family_with_design(n, doc_style, design_system);
        let design_font_differs = design_font != notes::font_family_for(n, doc_style);
        let plain_note = !gpui_flow::has_rich_markup(&n.label)
            && n.text_style.is_default()
            && !design_font_differs;
        if plain_note && eff == VisualStyle::Clean {
            let lines = notes::lines(n);
            let first = (h - (lines.len() - 1) as f32 * lead) / 2. + size * 0.32;
            lines.into_iter().enumerate().map(|(i, line)| {
                let y = first + i as f32 * lead;
                let width = notes::width(n, line);
                let line = escape(line);
                let tier = if i == 0 { "system" } else { "service" };
                format!(r##"<text x="{cx}" y="{y}" font-size="{size}" fill="#{ink:06x}" xml:space="preserve" textLength="{width}" lengthAdjust="spacingAndGlyphs" data-detail="{tier}">{line}</text>"##)
            }).collect::<String>()
        } else {
            let rows = notes::rich_lines_for(n, doc_style);
            let first = (h - rows.len().saturating_sub(1) as f32 * lead) / 2. + size * 0.32;
            let align = n.text_style.align;
            let (anchor, x) = match align {
                TextAlign::Left => ("start", 8.),
                TextAlign::Center => ("middle", cx),
                TextAlign::Right => ("end", w - 8.),
            };
            let svg_font = notes::svg_font_family_with_design(n, doc_style, design_system);
            let base_weight = if design_font == "Kalam" {
                if matches!(eff, VisualStyle::Comic | VisualStyle::Marker) {
                    700
                } else {
                    400
                }
            } else {
                600
            };
            let dark_bg = ink == 0xffffff;
            rows.iter()
                .enumerate()
                .map(|(i, spans)| {
                    let y = first + i as f32 * lead;
                    let tier = if i == 0 { "system" } else { "service" };
                    let extra = format!(r#"xml:space="preserve" data-detail="{tier}""#);
                    rich_svg_line(
                        spans,
                        x,
                        y,
                        anchor,
                        svg_font,
                        size,
                        base_weight,
                        n.text_style.bold,
                        n.text_style.italic,
                        ink,
                        dark_bg,
                        &extra,
                        n,
                        eff,
                    )
                })
                .collect::<String>()
        }
    } else if simple(k) {
        let base_fill = effective_fill(n, k, resolved_tok);
        let fill = styled_fill(base_fill, k, eff, false);
        let ink = styled_ink(fill, eff);
        let size = if eff == VisualStyle::Clean || eff == VisualStyle::Pencil {
            outline_size(n)
        } else {
            (w.clamp(8., 4096.), h.clamp(8., 4096.))
        };
        let stroke_color = effective_stroke(n, eff, resolved_tok);
        let shape_style = effective_shape_style(n.shape_style, resolved_tok);
        let outline = silhouette_styled(
            k,
            base_fill,
            n.sketch,
            &n.id,
            stroke_color,
            size,
            shape_style,
            doc_style,
            false,
        );
        let label_raw = n.label.lines().next().unwrap_or("");
        let spans = gpui_flow::parse_rich_line(label_raw);
        let font = notes::font_family_with_design(n, doc_style, design_system);
        let (shape_size, _) = notes::shape_metrics(font);
        let font_size = shape_size * n.text_style.size.scale();
        let svg_font = notes::svg_font_family_with_design(n, doc_style, design_system);
        let base_weight = if font == "Kalam" {
            if matches!(eff, VisualStyle::Comic | VisualStyle::Marker) {
                700
            } else {
                400
            }
        } else {
            600
        };
        let (anchor, tx) = match n.text_style.align {
            TextAlign::Left => ("start", 12.),
            TextAlign::Center => ("middle", cx),
            TextAlign::Right => ("end", w - 12.),
        };
        let title_svg = rich_svg_line(
            &spans,
            tx,
            h / 2. + 4.,
            anchor,
            svg_font,
            font_size,
            base_weight,
            n.text_style.bold,
            n.text_style.italic,
            ink,
            ink == 0xffffff,
            r#"data-detail="system""#,
            n,
            eff,
        );
        let role_svg = n
            .semantic_role
            .map(|role| svg_role_tag(role, 8.0, 6.0, ink))
            .unwrap_or_default();
        format!(
            r##"<g transform="scale({} {})">{outline}</g>{title_svg}{role_svg}"##,
            w / size.0,
            h / size.1,
        )
    } else if let Some(s) = lib.get(k) {
        format!(
            r#"<image width="{w}" height="{}" href="{}"/><text x="{cx}" y="{}">{text}</text>"#,
            (h - 20.).max(1.),
            s.asset.data_uri(),
            h - 3.
        )
    } else {
        let base_fill = effective_fill(n, k, resolved_tok);
        let fill = styled_fill(base_fill, k, eff, false);
        let stroke_color = effective_stroke(n, eff, resolved_tok);
        let shape_style = effective_shape_style(n.shape_style, resolved_tok);
        let raw_title = n.label.lines().next().unwrap_or("");
        let raw_tech = n.label.lines().nth(1).unwrap_or("");
        let raw_desc = n.label.lines().nth(2).unwrap_or("");
        let sub = escape(&caption(n));
        let description = escape(raw_desc);
        let person = k.starts_with("Person");
        let has_desc = !raw_desc.is_empty();
        let sys_cy = if person { 59 } else { 49 };
        let svc_cy = if person { 52 } else { 41 };
        let svc_sub_y = svc_cy + 14;
        let det_cy = (if person { 55 } else { 44 }) - if has_desc { 7 } else { 0 };
        let det_sub_y = det_cy + 14;
        let det_desc_y = det_cy + 27;
        let ink = styled_ink(fill, eff);
        let sub_ink = if eff == VisualStyle::Blueprint {
            0x9dd0f7
        } else {
            ink
        };
        let plain_c4 = !gpui_flow::has_rich_markup(&n.label) && n.text_style.is_default();
        let font = notes::font_family_with_design(n, doc_style, design_system);
        let font_differs = font != notes::font_family_for(n, doc_style);
        let plain_clean = plain_c4 && eff == VisualStyle::Clean && !font_differs;
        let style_scale = n.text_style.size.scale();
        let (shape_size, _) = notes::shape_metrics(font);
        let title_size = shape_size * style_scale;
        let svg_font = notes::svg_font_family_with_design(n, doc_style, design_system);
        let base_weight = if font == "Kalam" {
            if matches!(eff, VisualStyle::Comic | VisualStyle::Marker) {
                700
            } else {
                400
            }
        } else {
            600
        };
        let dark_bg = ink == 0xffffff;
        let (anchor, tx) = match n.text_style.align {
            TextAlign::Left => ("start", 12.),
            TextAlign::Center => ("middle", 88.),
            TextAlign::Right => ("end", 164.),
        };
        let title_svg = if plain_clean {
            format!(
                r##"<text x="88" y="{det_cy}" data-detail="system" data-y-system="{sys_cy}" data-y-service="{svc_cy}" data-y-detail="{det_cy}">{text}</text>"##
            )
        } else {
            let spans = gpui_flow::parse_rich_line(raw_title);
            let extra = format!(
                r#"data-detail="system" data-y-system="{sys_cy}" data-y-service="{svc_cy}" data-y-detail="{det_cy}""#
            );
            rich_svg_line(
                &spans,
                tx,
                det_cy as f32,
                anchor,
                svg_font,
                title_size,
                base_weight,
                n.text_style.bold,
                n.text_style.italic,
                ink,
                dark_bg,
                &extra,
                n,
                eff,
            )
        };
        let sub_svg = if plain_clean {
            format!(
                r##"<text x="88" y="{det_sub_y}" font-size="10" data-detail="service" data-y-service="{svc_sub_y}" data-y-detail="{det_sub_y}">{sub}</text>"##
            )
        } else {
            let spans = if raw_tech.is_empty() {
                vec![RichSpan {
                    text: if plain_c4 {
                        caption(n)
                    } else {
                        title(k).to_owned()
                    },
                    style: Default::default(),
                }]
            } else {
                let mut spans = vec![RichSpan {
                    text: format!("{} · ", title(k)),
                    style: Default::default(),
                }];
                spans.extend(gpui_flow::parse_rich_line(raw_tech));
                spans
            };
            let extra = format!(
                r#"data-detail="service" data-y-service="{svc_sub_y}" data-y-detail="{det_sub_y}""#
            );
            rich_svg_line(
                &spans,
                tx,
                det_sub_y as f32,
                anchor,
                svg_font,
                10. * style_scale,
                400,
                n.text_style.bold,
                n.text_style.italic,
                sub_ink,
                dark_bg,
                &extra,
                n,
                eff,
            )
        };
        let desc_svg = if has_desc {
            if plain_clean {
                format!(
                    r##"<text x="88" y="{det_desc_y}" font-size="10" data-detail="detail">{description}</text>"##
                )
            } else {
                let spans = gpui_flow::parse_rich_line(raw_desc);
                rich_svg_line(
                    &spans,
                    tx,
                    det_desc_y as f32,
                    anchor,
                    svg_font,
                    10. * style_scale,
                    400,
                    n.text_style.bold,
                    n.text_style.italic,
                    sub_ink,
                    dark_bg,
                    r#"data-detail="detail""#,
                    n,
                    eff,
                )
            }
        } else {
            String::new()
        };
        let role_svg = n
            .semantic_role
            .map(|role| svg_role_tag(role, 8.0, 6.0, ink))
            .unwrap_or_default();
        if eff == VisualStyle::Clean || eff == VisualStyle::Pencil {
            format!(
                r##"<g transform="scale({} {})" fill="#{ink:06x}">{}{title_svg}{sub_svg}{desc_svg}</g>{role_svg}"##,
                w / 176.,
                h / 88.,
                silhouette(
                    k,
                    base_fill,
                    eff == VisualStyle::Pencil,
                    &n.id,
                    stroke_color,
                    (176., 88.),
                    shape_style
                ),
            )
        } else {
            let outline = silhouette_styled(
                k,
                base_fill,
                n.sketch,
                &n.id,
                stroke_color,
                (w.clamp(8., 4096.), h.clamp(8., 4096.)),
                shape_style,
                doc_style,
                false,
            );
            format!(
                r##"{outline}<g transform="scale({} {})" fill="#{ink:06x}">{title_svg}{sub_svg}{desc_svg}</g>{role_svg}"##,
                w / 176.,
                h / 88.,
            )
        }
    };
    let link = link_svg(n, w, h, k, page_names);
    let font = if !lib.contains_key(k) && (n.sketch || eff != VisualStyle::Clean) {
        format!(
            r#" font-family="{}" font-size="17""#,
            notes::svg_font_family_with_design(n, doc_style, design_system)
        )
    } else {
        String::new()
    };
    let (lx, ly) = if k == "Boundary" {
        if n.collapsed {
            ((w - 54.).max(0.), 11.)
        } else {
            ((w - 58.).max(0.), 11.)
        }
    } else {
        ((w - 20.).max(0.), 4.)
    };
    let mut slot = lx;
    let lock = if n.locked {
        let badge = lock_svg(slot.max(0.), ly);
        slot -= 18.0;
        badge
    } else {
        String::new()
    };
    let pin = if n.pinned {
        let badge = pin_svg(slot.max(0.), ly);
        slot -= 18.0;
        badge
    } else {
        String::new()
    };
    let component = if let Some(component_id) = n.component_id.as_deref() {
        component_badge_svg(
            slot.max(0.),
            ly,
            component_id,
            n.component_overrides.count(),
        )
    } else {
        String::new()
    };
    let semantic_role_attr = n
        .semantic_role
        .map(|role| format!(r#" data-semantic-role="{}""#, role.id()))
        .unwrap_or_default();
    format!(
        r#"<g transform="translate({x} {y})"{font}{semantic_role_attr}>{content}{link}{component}{pin}{lock}</g>"#
    )
}

fn link_label(name: &str) -> String {
    const MAX: usize = 18;
    if name.chars().count() > MAX {
        let mut short: String = name.chars().take(MAX - 1).collect();
        short.push('…');
        short
    } else {
        name.to_owned()
    }
}

fn link_svg(
    n: &FlowNode,
    w: f32,
    h: f32,
    k: &str,
    page_names: Option<&HashMap<String, String>>,
) -> String {
    let Some(target) = n.link_page.as_ref() else {
        return String::new();
    };
    let target = target.as_ref();
    let name = page_names
        .and_then(|names| names.get(target))
        .map(String::as_str)
        .unwrap_or(target);
    let label = format!("↗ {}", link_label(name));
    let pill_w = (label.chars().count() as f32 * 5.8 + 14.0).max(32.0);
    let pill_h = 16.0;
    let (px_, py) = if k == "Boundary" {
        let badge_slots =
            usize::from(n.locked) + usize::from(n.pinned) + usize::from(n.component_id.is_some());
        let rightmost = if n.collapsed {
            (w - 54.0).max(0.0)
        } else {
            (w - 58.0).max(0.0)
        };
        let badge_left = if badge_slots == 0 {
            w
        } else {
            (rightmost - 18.0 * (badge_slots - 1) as f32).max(0.0)
        };
        let badge_limit = |pill_w: f32| -> f32 {
            if badge_slots == 0 {
                (w - pill_w - 8.0).max(0.0)
            } else {
                (badge_left - 6.0 - pill_w).max(0.0)
            }
        };
        if n.collapsed {
            ((w - pill_w - 10.0).max(0.0), (h - 8.0 - pill_h).max(0.0))
        } else {
            let fs = n.frame_style;
            let label_raw = n.label.lines().next().unwrap_or("");
            let title_w = svg_title_width(n, label_raw);
            let tag_w = if fs.reflow != FrameReflow::None && fs.title != FrameTitleStyle::Hidden {
                let len = reflow_label(fs.reflow).unwrap_or("").chars().count();
                len as f32 * 5.6 + 12.0 + 6.0
            } else {
                0.0
            };
            match fs.title {
                FrameTitleStyle::Inline => {
                    let title_x = if n.stroke_color.is_some() { 29.0 } else { 12.0 };
                    let x = (title_x + title_w + 8.0 + tag_w + 6.0).min(badge_limit(pill_w));
                    (x, 8.0)
                }
                FrameTitleStyle::Banner => {
                    let title_x = if n.stroke_color.is_some() { 29.0 } else { 12.0 };
                    let x = (title_x + title_w + 8.0 + tag_w + 6.0).min(badge_limit(pill_w));
                    (x, 10.0)
                }
                FrameTitleStyle::Pill => {
                    let has_dot = n.stroke_color.is_some();
                    let text_x = if has_dot { 36.0 } else { 22.0 };
                    let tag_w_only = if fs.reflow != FrameReflow::None {
                        let len = reflow_label(fs.reflow).unwrap_or("").chars().count();
                        len as f32 * 5.6 + 12.0
                    } else {
                        0.0
                    };
                    let tag_gap = if tag_w_only > 0.0 { 6.0 } else { 0.0 };
                    let pill_width = (text_x - 10.0) + title_w + tag_gap + tag_w_only + 12.0;
                    let x = (10.0 + pill_width + 6.0).min(badge_limit(pill_w));
                    (x, 10.0)
                }
                FrameTitleStyle::Hidden => {
                    let x = if badge_slots == 0 {
                        (w - pill_w - 32.0).max(0.0)
                    } else {
                        badge_limit(pill_w)
                    };
                    (x, 4.0)
                }
            }
        }
    } else {
        ((w - pill_w - 6.0).max(0.0), (h - 4.0 - pill_h).max(0.0))
    };
    let tx = px_ + pill_w / 2.0;
    let ty = py + 11.5;
    format!(
        r##"<g data-link-page="{}" data-detail="service"><rect x="{px_:.1}" y="{py:.1}" width="{pill_w:.1}" height="{pill_h}" rx="8" fill="#e8f2fb" fill-opacity="0.95" stroke="#226698" stroke-width="0.8"/><text x="{tx:.1}" y="{ty:.1}" text-anchor="middle" font-size="10" fill="#184e88">{}</text></g>"##,
        escape(target),
        escape(&label)
    )
}

#[cfg(test)]
mod tests {
    use super::{
        FramePaintTint, blend_hex, fragment, fragment_with_counts, fragment_with_pages,
        frame_outline_svg, frame_paint_tint, reflow_label, svg, svg_with_pages,
    };
    use crate::spaces::architecture::{formats::card, stencils::Library};
    use gpui_flow::{
        FlowNode, FlowState, FrameBackground, FrameReflow, FrameStyle, FrameTitleStyle, TextAlign,
        TextFont, TextSize, TextStyle,
    };
    use std::collections::HashMap;

    fn boundary(style: FrameStyle) -> FlowNode {
        card("frame", "Storefront", "Boundary")
            .size(360., 240.)
            .frame_style(style)
    }

    #[test]
    fn frame_paint_tint_matches_gpui_background_modes() {
        assert_eq!(
            frame_paint_tint(FrameBackground::Tinted, None, None),
            FramePaintTint::Neutral
        );
        assert_eq!(
            frame_paint_tint(FrameBackground::Tinted, Some(0x226698), None),
            FramePaintTint::Fill(0x226698)
        );
        assert_eq!(
            frame_paint_tint(FrameBackground::Tinted, None, Some(0x147565)),
            FramePaintTint::Stroke(0x147565)
        );
        assert_eq!(
            frame_paint_tint(FrameBackground::Solid, Some(0x226698), Some(0x147565)),
            FramePaintTint::Solid
        );
        assert_eq!(
            frame_paint_tint(FrameBackground::None, Some(0x226698), Some(0x147565)),
            FramePaintTint::None
        );
        assert_eq!(blend_hex(0xffffff, 0x226698, 0.18), 0xd7e3ec);
        assert_eq!(reflow_label(FrameReflow::Row), Some("Row"));
        assert_eq!(reflow_label(FrameReflow::Column), Some("Col"));
        assert_eq!(reflow_label(FrameReflow::Grid), Some("Grid"));
        assert_eq!(reflow_label(FrameReflow::None), None);
        assert!(frame_outline_svg(200., 100., 0x147565, true).contains("stroke-dasharray"));
        assert!(!frame_outline_svg(200., 100., 0x147565, false).contains("stroke-dasharray"));
        assert!(frame_outline_svg(200., 100., 0x147565, false).contains(r#"rx="8""#));
        assert!(frame_outline_svg(200., 100., 0x147565, false).contains(r#"stroke-width="1.5""#));
    }

    #[test]
    fn svg_frame_backgrounds_titles_and_reflow_badges_cover_all_styles() {
        let lib = Library::new();
        let default = fragment(&boundary(FrameStyle::default()), &lib);
        assert!(default.contains(r##"<rect x="1" y="1" width="358" height="238" rx="8" fill="#f8fafc" fill-opacity="0.55"/>"##));
        assert!(default.contains(
            r#"<text x="12" y="22" text-anchor="start" data-detail="system">Storefront</text>"#
        ));
        assert!(!default.contains("data-reflow"));

        let mut tinted = boundary(FrameStyle::default());
        tinted.fill_color = Some(0x226698);
        tinted.stroke_color = Some(0x147565);
        let tinted_svg = fragment(&tinted, &lib);
        assert!(tinted_svg.contains(r##"fill="#226698" fill-opacity="0.14"/"##));
        assert!(tinted_svg.contains(r##"stroke="#147565" stroke-width="1.5"/"##));
        assert!(
            tinted_svg.contains(r##"<rect x="12" y="12" width="10" height="10" fill="#147565"/>"##)
        );
        assert!(tinted_svg.contains(r#"<text x="29" y="22""#));

        let mut solid = boundary(FrameStyle {
            background: FrameBackground::Solid,
            ..Default::default()
        });
        solid.fill_color = Some(0x226698);
        let solid_svg = fragment(&solid, &lib);
        assert!(solid_svg.contains(r##"fill="#d7e3ec"/"##));
        assert!(!solid_svg.contains(r##"fill="#ffffff"/"##));
        let mut solid_default = boundary(FrameStyle {
            background: FrameBackground::Solid,
            ..Default::default()
        });
        solid_default.fill_color = None;
        assert!(fragment(&solid_default, &lib).contains(r##"fill="#ffffff"/"##));

        let mut none = boundary(FrameStyle {
            background: FrameBackground::None,
            ..Default::default()
        });
        none.fill_color = Some(0x226698);
        none.stroke_color = Some(0x147565);
        let none_svg = fragment(&none, &lib);
        assert!(!none_svg.contains("fill-opacity"));
        assert!(!none_svg.contains(r##"fill="#226698""##));
        assert!(none_svg.contains(r##"fill="none" stroke="#147565""##));

        let mut nested = boundary(FrameStyle::default());
        nested.parent_id = Some("outer".into());
        assert!(fragment(&nested, &lib).contains(r#"stroke-dasharray="8 5""#));
        nested.frame_style.background = FrameBackground::Solid;
        assert!(!fragment(&nested, &lib).contains("stroke-dasharray"));
    }

    #[test]
    fn svg_frame_banner_pill_hidden_and_reflow_badges_render() {
        let lib = Library::new();
        let mut banner = boundary(FrameStyle {
            title: FrameTitleStyle::Banner,
            background: FrameBackground::None,
            ..Default::default()
        });
        banner.stroke_color = Some(0x147565);
        let banner_svg = fragment(&banner, &lib);
        assert!(banner_svg.contains(r##"fill="#147565" fill-opacity="0.15"/"##));
        assert!(banner_svg.contains(r#"<line x1="1" y1="36""#));
        assert!(
            banner_svg
                .contains(r#"y="23" text-anchor="start" data-detail="system">Storefront</text>"#)
        );

        let pill = boundary(FrameStyle {
            title: FrameTitleStyle::Pill,
            background: FrameBackground::None,
            ..Default::default()
        });
        let pill_svg = fragment(&pill, &lib);
        assert!(pill_svg.contains(r#"<rect x="10" y="6""#));
        assert!(pill_svg.contains(r##"height="24" rx="12" fill="#ffffff""##));
        assert!(pill_svg.contains(r#"stroke-width="1.2"/"#));
        assert!(
            pill_svg
                .contains(r#"y="22" text-anchor="middle" data-detail="system">Storefront</text>"#)
        );

        let mut hidden = boundary(FrameStyle {
            title: FrameTitleStyle::Hidden,
            background: FrameBackground::None,
            reflow: FrameReflow::Row,
            ..Default::default()
        });
        hidden.pinned = true;
        hidden.locked = true;
        let hidden_svg = fragment(&hidden, &lib);
        assert!(!hidden_svg.contains("Storefront"));
        assert!(!hidden_svg.contains(r#"data-detail="system""#));
        assert!(!hidden_svg.contains("data-reflow"));
        assert!(hidden_svg.contains(r#"data-lock="1""#));
        assert!(hidden_svg.contains(r#"data-pin="1""#));

        for (reflow, title, key, label) in [
            (FrameReflow::Row, FrameTitleStyle::Inline, "row", "Row"),
            (
                FrameReflow::Column,
                FrameTitleStyle::Banner,
                "column",
                "Col",
            ),
            (FrameReflow::Grid, FrameTitleStyle::Pill, "grid", "Grid"),
        ] {
            let node = boundary(FrameStyle {
                title,
                reflow,
                background: FrameBackground::None,
                ..Default::default()
            });
            let svg = fragment(&node, &lib);
            assert!(svg.contains(r#"<g data-detail="service" data-reflow=""#));
            assert!(svg.contains(&format!(r#"data-reflow="{key}""#)));
            assert!(svg.contains(&format!(r#">{label}</text>"#)));
        }
    }

    #[test]
    fn collapsed_svg_honours_frame_fill_alongside_stroke_and_counts() {
        let lib = Library::new();
        let mut node = card("group", "Storefront", "Boundary")
            .size(
                gpui_flow::COLLAPSED_BOUNDARY_WIDTH,
                gpui_flow::COLLAPSED_BOUNDARY_HEIGHT,
            )
            .stroke_color(0x147565);
        node.fill_color = Some(0x226698);
        node.collapsed = true;
        let svg = fragment_with_counts(&node, &lib, 2, 1);
        assert!(svg.contains(r##"fill="#226698" fill-opacity="0.10"/"##));
        assert!(svg.contains("2 items"));
        assert!(svg.contains("1 link"));
        node.frame_style.background = FrameBackground::None;
        assert!(!fragment_with_counts(&node, &lib, 2, 1).contains(r##"fill="#226698""##));
    }

    #[test]
    fn linked_pages_emit_svg_badges_for_shapes_and_boundaries() {
        let lib = Library::new();
        let mut names = HashMap::new();
        names.insert("page-2".to_owned(), "Details & rules".to_owned());

        let linked = card("card", "Orders", "rectangle").link_page("page-2");
        let badge = fragment_with_pages(&linked, &lib, 0, 0, Some(&names));
        assert!(badge.contains(r#"data-link-page="page-2""#));
        assert!(badge.contains(r#"data-detail="service""#));
        assert!(badge.contains("↗ Details &amp; rules"));
        assert!(badge.contains(r#"rx="8""#));

        let fallback = fragment_with_counts(&linked, &lib, 0, 0);
        assert!(fallback.contains(r#"data-link-page="page-2""#));
        assert!(fallback.contains("↗ page-2"));

        for title in [
            FrameTitleStyle::Inline,
            FrameTitleStyle::Banner,
            FrameTitleStyle::Pill,
            FrameTitleStyle::Hidden,
        ] {
            let node = card("frame", "Storefront", "Boundary")
                .size(360., 240.)
                .frame_style(FrameStyle {
                    title,
                    ..Default::default()
                })
                .link_page("page-2");
            let svg = fragment_with_pages(&node, &lib, 0, 0, Some(&names));
            assert!(svg.contains(r#"data-link-page="page-2""#));
            assert!(svg.contains("↗ Details &amp; rules"));
        }

        let mut collapsed = card("group", "Storefront", "Boundary")
            .size(
                gpui_flow::COLLAPSED_BOUNDARY_WIDTH,
                gpui_flow::COLLAPSED_BOUNDARY_HEIGHT,
            )
            .link_page("page-2");
        collapsed.collapsed = true;
        let badge = fragment_with_pages(&collapsed, &lib, 2, 1, Some(&names));
        assert!(badge.contains(r#"data-link-page="page-2""#));
        assert!(badge.contains("2 items"));

        let state = FlowState::new(vec![linked], vec![]);
        let exported = svg_with_pages(&state, &lib, &names).unwrap();
        assert!(exported.contains(r#"data-link-page="page-2""#));
        assert!(exported.contains("Details &amp; rules"));
        let plain = svg(&state, &lib).unwrap();
        assert!(plain.contains(r#"data-link-page="page-2""#));
    }

    #[test]
    fn component_badges_emit_override_state_and_avoid_pin_and_lock_overlap() {
        let lib = Library::new();
        let mut node = card("inst", "Orders", "rectangle").component_id("comp-1");
        let synced = fragment_with_pages(&node, &lib, 0, 0, None);
        assert!(synced.contains(r#"data-component-id="comp-1""#));
        assert!(synced.contains(r#"data-component-overrides="0""#));
        assert!(synced.contains(r##"fill="#f5f3ff" stroke="#8b5cf6""##));
        assert!(
            synced.contains(r##"<polygon points="8,3.6 12.4,8 8,12.4 3.6,8" fill="#7c3aed"/>"##)
        );
        assert!(!synced.contains("#f59e0b"));

        node.component_overrides.label = true;
        node.component_overrides.fill = true;
        let overridden = fragment_with_pages(&node, &lib, 0, 0, None);
        assert!(overridden.contains(r#"data-component-overrides="2""#));
        assert!(overridden.contains(r##"<circle cx="13.2" cy="2.8" r="2.6" fill="#f59e0b""##));

        node.pinned = true;
        node.locked = true;
        let all_badges = fragment_with_pages(&node, &lib, 0, 0, None);
        let translate_x = |marker: &str| -> f32 {
            let start = all_badges
                .find(marker)
                .unwrap_or_else(|| panic!("missing {marker}"));
            let rest = &all_badges[start..];
            let offset = rest.find("translate(").unwrap() + "translate(".len();
            let tail = &rest[offset..];
            let end = tail.find(' ').unwrap();
            tail[..end].parse().unwrap()
        };
        let component_x = translate_x(r#"data-component-id="comp-1""#);
        let pin_x = translate_x(r#"data-pin="1""#);
        let lock_x = translate_x(r#"data-lock="1""#);
        assert!(component_x < pin_x && pin_x < lock_x);
        assert_eq!(pin_x - component_x, 18.0);
        assert_eq!(lock_x - pin_x, 18.0);
        assert!(component_x + 16.0 <= pin_x && pin_x + 16.0 <= lock_x);
    }

    #[test]
    fn rich_labels_render_emphasis_code_pills_and_typography_in_svg() {
        let lib = Library::new();
        let rich = card(
            "step",
            "Calls **Payments** via `POST /orders` (*async*)",
            "rectangle",
        );
        let svg = fragment(&rich, &lib);
        assert!(svg.contains("<tspan"));
        assert!(svg.contains(r#"font-weight="700">Payments</tspan>"#));
        assert!(svg.contains(r#"font-style="italic">async</tspan>"#));
        assert!(svg.contains(r#"rx="3""#));
        assert!(svg.contains(r#"font-family="JetBrains Mono, ui-monospace, monospace""#));
        assert!(svg.contains("POST /orders</tspan>"));
        assert!(!svg.contains("**"));
        assert!(svg.contains(r#"data-detail="system""#));

        let mut mono = card("note", "Plain label", "text").size(180., 44.);
        mono.text_style = TextStyle {
            font: TextFont::Mono,
            size: TextSize::Large,
            align: TextAlign::Left,
            bold: true,
            italic: true,
        };
        let mono_svg = fragment(&mono, &lib);
        assert!(mono_svg.contains(r#"text-anchor="start""#));
        assert!(mono_svg.contains(r#"x="8.0""#));
        assert!(mono_svg.contains(r#"font-family="JetBrains Mono, ui-monospace, monospace""#));
        assert!(mono_svg.contains(r#"font-weight="700""#));
        assert!(mono_svg.contains(r#"font-style="italic""#));
        assert!(mono_svg.contains(&format!(
            r#"font-size="{:.1}""#,
            13.0 * TextSize::Large.scale()
        )));

        let mut right = card("note", "Right aligned", "text").size(180., 44.);
        right.text_style.align = TextAlign::Right;
        let right_svg = fragment(&right, &lib);
        assert!(right_svg.contains(r#"text-anchor="end""#));
        assert!(right_svg.contains(r#"x="172.0""#));

        let mut hand = card("step", "Hand label", "rectangle");
        hand.text_style.font = TextFont::Hand;
        hand.text_style.align = TextAlign::Left;
        let hand_svg = fragment(&hand, &lib);
        assert!(hand_svg.contains(r#"font-family="Kalam, Chalkboard SE, cursive""#));
        assert!(hand_svg.contains(r#"text-anchor="start""#));
        assert!(hand_svg.contains(r#"x="12.0""#));
        assert!(hand_svg.contains(r#"font-size="17.0""#));

        let mut sans = card("step", "Sans label", "rectangle");
        sans.text_style.font = TextFont::Sans;
        sans.text_style.align = TextAlign::Right;
        let sans_svg = fragment(&sans, &lib);
        assert!(sans_svg.contains(r#"font-family="Inter, system-ui, sans-serif""#));
        assert!(sans_svg.contains(r#"text-anchor="end""#));
        assert!(sans_svg.contains(r#"x="164.0""#));

        for size in [
            TextSize::Small,
            TextSize::Medium,
            TextSize::Large,
            TextSize::XLarge,
        ] {
            let mut node = card("step", "Sized", "rectangle");
            node.text_style.size = size;
            let svg = fragment(&node, &lib);
            assert!(
                svg.contains(&format!(r#"font-size="{:.1}""#, 13.0 * size.scale())),
                "missing scaled size for {:?}",
                size
            );
        }

        let c4 = card(
            "api",
            "**Orders** API\nRust\nHandles `POST /orders`",
            "Container",
        );
        let c4_svg = fragment(&c4, &lib);
        assert!(c4_svg.contains("font-weight=\"700\">Orders</tspan>"));
        assert!(c4_svg.contains("Handles "));
        assert!(c4_svg.contains("POST /orders</tspan>"));
        assert!(c4_svg.contains(r#"data-detail="system""#));
        assert!(c4_svg.contains(r#"data-detail="detail""#));
        assert!(c4_svg.contains(r#"data-y-system="49""#));

        let frame = card("frame", "**Storefront**", "Boundary");
        let frame_svg = fragment(&frame, &lib);
        assert!(frame_svg.contains("font-weight=\"700\">Storefront</tspan>"));
        assert!(frame_svg.contains(r#"data-detail="system""#));

        let plain = card("step", "Receive", "rectangle");
        let plain_svg = fragment(&plain, &lib);
        assert!(plain_svg.contains(r#"data-detail="system">Receive</text>"#));
        assert!(!plain_svg.contains("<tspan"));
    }

    #[test]
    fn visual_styles_render_distinct_svg_with_expected_style_signatures() {
        use super::fragment_with_pages_styled;
        use gpui_flow::VisualStyle;
        let lib = Library::new();
        let shape = card("step", "Receive", "rectangle").size(200., 96.);
        let note = card("note", "Calls `POST /orders`", "text").size(220., 44.);
        let frame = boundary(FrameStyle::default());
        let render = |n: &FlowNode, style| fragment_with_pages_styled(n, &lib, 0, 0, None, style);
        let clean = render(&shape, VisualStyle::Clean);
        let pencil = render(&shape, VisualStyle::Pencil);
        let marker = render(&shape, VisualStyle::Marker);
        let notebook = render(&shape, VisualStyle::Notebook);
        let blueprint = render(&shape, VisualStyle::Blueprint);
        let architectural = render(&shape, VisualStyle::Architectural);
        let comic = render(&shape, VisualStyle::Comic);
        let all = [
            &clean,
            &pencil,
            &marker,
            &notebook,
            &blueprint,
            &architectural,
            &comic,
        ];
        for (i, a) in all.iter().enumerate() {
            for (j, b) in all.iter().enumerate() {
                if i != j {
                    assert_ne!(a, b, "styles {i} and {j} must differ");
                }
            }
        }

        assert!(pencil.contains("Kalam"));
        assert!(pencil.contains("stroke-linecap=\"round\""));

        assert!(marker.contains(r#"opacity="0.18""#));
        assert!(marker.contains(r#"stroke-width="2.75""#));
        assert!(marker.contains("Kalam"));
        assert!(!marker.contains(r#"stroke-opacity="0.28""#));

        assert!(notebook.contains("Kalam"));
        assert!(notebook.contains(r##"stroke="#24488a""##));
        assert!(notebook.contains(r#"stroke-opacity="0.16""#));

        assert!(blueprint.contains(r##"fill="#f0f8ff""##));
        assert!(blueprint.contains("JetBrains Mono"));
        assert!(
            blueprint.contains(r##"stroke="#7cc0f5" stroke-width="0.75" stroke-opacity="0.65""##)
        );
        assert!(blueprint.contains(r##"stroke="#d9efff" stroke-width="1.5""##));

        assert!(architectural.contains("JetBrains Mono"));
        assert!(architectural.contains(r##"stroke="#24292f" stroke-width="1.25""##));
        assert!(architectural.contains(r#"stroke-width="0.85" stroke-opacity="0.55""#));
        assert!(!architectural.contains("#dceaff"));

        assert!(comic.contains("Kalam"));
        assert!(comic.contains(r##"fill="#111827""##));
        assert!(comic.contains(r##"stroke="#111827" stroke-width="2.6""##));
        assert!(comic.contains("translate(4 4)"));

        let blueprint_note = render(&note, VisualStyle::Blueprint);
        assert!(blueprint_note.contains(r##"fill="#f0f8ff""##));
        assert!(blueprint_note.contains("JetBrains Mono"));
        assert!(blueprint_note.contains(r##"fill="#7cc0f5" fill-opacity="0.22""##));

        let notebook_note = render(&note, VisualStyle::Notebook);
        assert!(notebook_note.contains("Kalam"));
        let comic_note = render(&note, VisualStyle::Comic);
        assert!(comic_note.contains("Kalam"));
        assert!(comic_note.contains(r#"font-weight="700""#));

        let blueprint_frame = render(&frame, VisualStyle::Blueprint);
        assert!(blueprint_frame.contains(r##"stroke="#b8e0ff" stroke-width="1.5""##));
        assert!(
            blueprint_frame
                .contains(r##"stroke="#6eb6eb" stroke-width="0.75" stroke-dasharray="4 3""##)
        );
        assert!(blueprint_frame.contains("#0f3a66"));
        assert!(blueprint_frame.contains(r##"fill="#f0f8ff""##));
        assert!(blueprint_frame.contains("JetBrains Mono"));

        let architectural_frame = render(&frame, VisualStyle::Architectural);
        assert!(architectural_frame.contains("JetBrains Mono"));
        assert!(architectural_frame.contains(r##"stroke="#24292f" stroke-width="1.25""##));
        assert!(architectural_frame.contains(r#"stroke-width="0.85" stroke-opacity="0.55""#));

        let comic_frame = render(&frame, VisualStyle::Comic);
        assert!(comic_frame.contains("Kalam"));
        assert!(comic_frame.contains(r##"stroke="#111827" stroke-width="2.5""##));
        assert!(comic_frame.contains(r##"fill="#111827""##));
        assert!(comic_frame.contains(r#"font-weight="700""#));
    }

    #[test]
    fn default_design_system_without_roles_keeps_exact_legacy_svg() {
        use super::fragment_with_pages_with_design;
        use gpui_flow::{DesignSystem, VisualStyle};

        let lib = Library::new();
        let nodes = [
            card("rect", "Receive", "rectangle"),
            card("card", "Orders API\nRust", "Container"),
            card("frame", "Storefront", "Boundary"),
            card("note", "Plain note", "text").size(180., 44.),
        ];
        for style in [
            VisualStyle::Clean,
            VisualStyle::Pencil,
            VisualStyle::Marker,
            VisualStyle::Notebook,
            VisualStyle::Blueprint,
            VisualStyle::Architectural,
            VisualStyle::Comic,
        ] {
            let default = DesignSystem::default();
            for node in &nodes {
                let with_design =
                    fragment_with_pages_with_design(node, &lib, 0, 0, None, style, &default);
                let legacy = if style == VisualStyle::Clean {
                    fragment(node, &lib)
                } else {
                    super::fragment_with_pages_styled(node, &lib, 0, 0, None, style)
                };
                assert_eq!(with_design, legacy, "legacy output changed for {}", node.id);
                assert!(!with_design.contains("data-semantic-role"));
                assert!(!with_design.contains("data-role-tag"));
            }
        }
    }

    #[test]
    fn design_system_presets_apply_token_fill_stroke_width_radius_and_font() {
        use super::fragment_with_pages_with_design;
        use gpui_flow::{DesignSystem, DesignSystemPreset, SemanticRole, VisualStyle};

        let lib = Library::new();
        let service = card("svc", "Orders", "rectangle").semantic_role(SemanticRole::Service);
        let queue = card("queue", "Events", "rectangle").semantic_role(SemanticRole::Queue);

        let executive = DesignSystem::from_preset(DesignSystemPreset::ExecutiveSlate);
        let service_svg = fragment_with_pages_with_design(
            &service,
            &lib,
            0,
            0,
            None,
            VisualStyle::Clean,
            &executive,
        );
        assert!(service_svg.contains(r##"fill="#1e3a5f""##), "{service_svg}");
        assert!(
            service_svg.contains(r##"stroke="#0f2540""##),
            "{service_svg}"
        );
        assert!(service_svg.contains('Q'), "{service_svg}");
        let queue_svg = fragment_with_pages_with_design(
            &queue,
            &lib,
            0,
            0,
            None,
            VisualStyle::Clean,
            &executive,
        );
        assert!(queue_svg.contains(r##"fill="#334155""##), "{queue_svg}");
        assert!(queue_svg.contains(r##"stroke="#0f172a""##), "{queue_svg}");
        assert!(
            queue_svg.contains("JetBrains Mono, ui-monospace, monospace"),
            "{queue_svg}"
        );

        let contrast = DesignSystem::from_preset(DesignSystemPreset::HighContrast);
        let contrast_svg = fragment_with_pages_with_design(
            &service,
            &lib,
            0,
            0,
            None,
            VisualStyle::Clean,
            &contrast,
        );
        assert!(
            contrast_svg.contains(r##"fill="#ffffff""##),
            "{contrast_svg}"
        );
        assert!(
            contrast_svg.contains(r##"stroke="#000000""##),
            "{contrast_svg}"
        );
        assert!(
            contrast_svg.contains(r#"stroke-width="3""#),
            "{contrast_svg}"
        );
        assert!(contrast_svg.contains('Q'), "{contrast_svg}");

        let mono = DesignSystem::from_preset(DesignSystemPreset::PrintMono);
        let mono_svg =
            fragment_with_pages_with_design(&service, &lib, 0, 0, None, VisualStyle::Clean, &mono);
        assert!(mono_svg.contains(r##"fill="#f8fafc""##), "{mono_svg}");
        assert!(mono_svg.contains(r##"stroke="#1e293b""##), "{mono_svg}");
        assert!(
            mono_svg.contains("JetBrains Mono, ui-monospace, monospace"),
            "{mono_svg}"
        );
        assert!(mono_svg.contains('Q'), "{mono_svg}");
    }

    #[test]
    fn explicit_semantic_role_emits_tags_and_respects_custom_fill() {
        use super::fragment_with_pages_with_design;
        use gpui_flow::{DesignSystem, SemanticRole, VisualStyle};

        let lib = Library::new();
        let default = DesignSystem::default();
        let risk = card("risk", "Payments", "rectangle").semantic_role(SemanticRole::Risk);
        let svg =
            fragment_with_pages_with_design(&risk, &lib, 0, 0, None, VisualStyle::Clean, &default);
        assert!(svg.contains(r#"data-semantic-role="risk""#), "{svg}");
        assert!(svg.contains(r#"data-role-tag="risk""#), "{svg}");
        assert!(svg.contains(r#"text-anchor="start""#), "{svg}");
        assert!(svg.contains(r#"data-detail="detail""#), "{svg}");
        assert!(svg.contains(">RISK</text>"), "{svg}");
        assert!(svg.contains(r##"fill="#fbd9d0""##), "{svg}");

        let mut custom = risk.clone();
        custom.fill_color = Some(0x123456);
        let overridden = fragment_with_pages_with_design(
            &custom,
            &lib,
            0,
            0,
            None,
            VisualStyle::Clean,
            &default,
        );
        assert!(overridden.contains(r##"fill="#123456""##), "{overridden}");
        assert!(!overridden.contains(r##"fill="#fbd9d0""##), "{overridden}");

        let boundary =
            card("frame", "Storefront", "Boundary").semantic_role(SemanticRole::Boundary);
        let boundary_svg = fragment_with_pages_with_design(
            &boundary,
            &lib,
            0,
            0,
            None,
            VisualStyle::Clean,
            &default,
        );
        assert!(
            boundary_svg.contains(r#"data-semantic-role="boundary""#),
            "{boundary_svg}"
        );
        assert!(
            boundary_svg.contains(r#"data-role-tag="boundary""#),
            "{boundary_svg}"
        );
        assert!(boundary_svg.contains(">BOUNDARY</text>"), "{boundary_svg}");
    }
}
