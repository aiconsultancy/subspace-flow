use super::{formats::*, notes, stencils::Library};
use crate::flow_space::flow_tokens;
use crate::sketch;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use gpui_flow::{DetailLevel, FlowNode, FlowState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    component::{Colorize as _, Icon, h_flex, v_flex},
    *,
};
use subspace_framework::dashboard::Tokens;
use subspace_framework::lucide::IconName;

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
pub fn glyph(k: &str, fill: u32, sketch: bool) -> Img {
    sketch::image(
        176.,
        88.,
        silhouette(k, fill, sketch, k, None, (176., 88.), Default::default()),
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
fn corner_badges(n: &FlowNode, t: Tokens, z: f32) -> Option<AnyElement> {
    if !n.pinned && !n.locked {
        return None;
    }
    Some(
        h_flex()
            .absolute()
            .top(px(4.))
            .right(px(4.))
            .gap(px(4.))
            .when(n.pinned, |row| row.child(pin_pill(t, z)))
            .when(n.locked, |row| row.child(lock_pill(t, z)))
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
pub fn node(
    n: &FlowNode,
    lib: &Library,
    zoom: f32,
    detail: DetailLevel,
    child_count: usize,
    proxy_count: usize,
    state: Option<Entity<FlowState>>,
    cx: &App,
) -> AnyElement {
    let t = flow_tokens(cx);
    let k = kind(n);
    let label = n.label.lines().next().unwrap_or("").to_owned();
    if !n.stroke_points.is_empty() {
        let (w, h) = n.dimensions();
        return sketch::shape_ink(
            w,
            h,
            super::ink::render(n, crate::flow_space::hsla_to_u32(t.fg_strong)),
        )
        .into_any_element();
    }
    if k == "text" {
        let overview = detail == DetailLevel::System;
        let z = if overview { zoom.max(0.55) } else { zoom };
        let height = px(notes::leading(n) * z);
        let lines = notes::lines(n);
        let shown = if overview {
            let mut first = lines.first().copied().unwrap_or("").to_owned();
            if lines.len() > 1 && !first.ends_with('…') {
                first.push('…');
            }
            vec![first]
        } else {
            lines.into_iter().map(str::to_owned).collect()
        };
        return v_flex()
            .size_full()
            .relative()
            .items_center()
            .justify_center()
            .text_size(px(notes::size(n) * z))
            .line_height(height)
            .font_family(if n.sketch { "Kalam" } else { "Inter" })
            .font_weight(if n.sketch {
                FontWeight::NORMAL
            } else {
                FontWeight::SEMIBOLD
            })
            .text_color(n.fill_color.map_or(t.fg_strong, |c| rgb(c).into()))
            .children(shown.into_iter().map(|line| {
                div()
                    .h(height)
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .child(line)
            }))
            .when_some(corner_badges(n, t, 1.), |el, badges| el.child(badges))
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
    let text = div()
        .text_size(px(if boosted {
            if n.sketch { 19. * z } else { 15. * z }
        } else if n.stroke_color.is_some() {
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
        let stroke = n
            .stroke_color
            .unwrap_or_else(|| crate::flow_space::hsla_to_u32(t.muted));
        if n.collapsed {
            let active_ink = super::tools::active_ink(&t);
            let accent_bar = match n.stroke_color {
                Some(color) => rgb(color).into(),
                None => t.accent.mix_oklab(t.fg_strong, 0.5),
            };
            let border_col = match n.stroke_color {
                Some(color) => rgb(color).into(),
                None => t.line,
            };
            let items_label = if child_count == 0 {
                "Empty".to_owned()
            } else {
                format!(
                    "{child_count} {}",
                    if child_count == 1 { "item" } else { "items" }
                )
            };
            let top = h_flex()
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
                        .when_some(n.stroke_color, |row, color| {
                            row.child(div().bg(rgb(color)).size(px(10. * z)).rounded_sm())
                        })
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(13. * z))
                                .line_height(px(17. * z))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.fg_strong)
                                .child(n.label.lines().next().unwrap_or("").to_owned()),
                        ),
                )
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
                        .text_color(t.muted)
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
                });
            return v_flex()
                .size_full()
                .relative()
                .overflow_hidden()
                .rounded_lg()
                .bg(t.surface)
                .border_1()
                .border_color(border_col)
                .shadow_sm()
                .when_some(n.stroke_color, |card, color| {
                    card.child(div().absolute().inset_0().bg(rgba((color << 8) | 0x12)))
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
        return base
            .when(!n.sketch && n.stroke_color.is_none(), |b| {
                b.rounded_lg().border_1().border_color(rgb(stroke))
            })
            .when(!n.sketch && n.stroke_color.is_some(), |b| {
                b.child(
                    sketch::image(w, h, scope(w, h, stroke, n))
                        .absolute()
                        .inset_0()
                        .size_full(),
                )
            })
            .when(n.sketch, |b| {
                b.child(
                    sketch::image(w, h, sketch::frame(w, h, "none", stroke, &n.id))
                        .absolute()
                        .inset_0()
                        .size_full(),
                )
            })
            .when(n.stroke_color.is_none(), |b| {
                b.bg(t.button_hover.opacity(0.24))
            })
            .when_some(n.fill_color, |b, fill| b.bg(rgba((fill << 8) | 0x15)))
            .px_3()
            .pt_2()
            .text_color(t.fg)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .flex_1()
                            .when_some(n.stroke_color, |row, c| {
                                row.child(div().bg(rgb(c)).size(px(10. * z)).rounded_sm())
                            })
                            .child(text)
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
                            }),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .flex_shrink_0()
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
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation()
                                        })
                                        .on_click(move |_, _, cx| {
                                            state.update(cx, |s, cx| {
                                                s.toggle_boundary_collapse(&node_id);
                                                cx.notify();
                                            });
                                            cx.stop_propagation();
                                        }),
                                )
                            }),
                    ),
            )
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
            .into_any_element();
    }
    let fill = n.fill_color.unwrap_or_else(|| color(k));
    let ink = rgb(gpui_flow::readable_ink(fill));
    let mut body = v_flex()
        .relative()
        .w_full()
        .px(px(14. * z))
        .text_center()
        .text_color(ink)
        .child(text);
    if !simple(k) {
        if detail != DetailLevel::System {
            body = body.child(
                div()
                    .text_size(px(10. * z))
                    .line_height(px(14. * z))
                    .truncate()
                    .child(caption(n)),
            );
        }
        if detail == DetailLevel::Detail
            && let Some(description) = n.label.lines().nth(2)
        {
            body = body.child(
                div()
                    .text_size(px(10. * z))
                    .line_height(px(13. * z))
                    .truncate()
                    .child(description.to_owned()),
            );
        }
    }
    if visual(k) == "person" {
        body = body.mt(px(20. * z));
    }
    let size = outline_size(n);
    base.justify_center()
        .child(div().absolute().inset_0().child(sketch::shape_ink(
            size.0,
            size.1,
            silhouette(
                k,
                fill,
                n.sketch,
                &n.id,
                n.stroke_color,
                size,
                n.shape_style,
            ),
        )))
        .child(body)
        .when_some(corner_badges(n, t, z), |el, badges| el.child(badges))
        .into_any_element()
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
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
fn scope(w: f32, h: f32, stroke: u32, n: &FlowNode) -> String {
    let dash = if n.stroke_color.is_some() && n.parent_id.is_some() && n.fill_color.is_none() {
        r#" stroke-dasharray="8 5""#
    } else {
        ""
    };
    let radius = if n.stroke_color.is_some() { 1 } else { 8 };
    format!(
        r##"<rect x="1" y="1" width="{}" height="{}" rx="{radius}" fill="none" stroke="#{stroke:06x}" stroke-width="2"{dash}/>"##,
        (w - 2.).max(0.),
        (h - 2.).max(0.)
    )
}
pub fn svg(state: &FlowState, lib: &Library) -> Result<String, String> {
    let data = STANDARD.encode(Drawing::snapshot(state, lib).encode()?);
    let mut svg = state.export_svg_with_nodes(false, |n| {
        Some(fragment_with_counts(
            n,
            lib,
            state.boundary_descendant_count(n.id.as_str()),
            state.boundary_proxy_edge_count(n.id.as_str()),
        ))
    });
    svg = svg.replace(
        "</svg>",
        &format!(r#"<metadata id="subspace-architecture">{data}</metadata></svg>"#),
    );
    Ok(svg)
}

pub(crate) fn fragment(n: &FlowNode, lib: &Library) -> String {
    fragment_with_counts(n, lib, 0, 0)
}
pub(crate) fn fragment_with_counts(
    n: &FlowNode,
    lib: &Library,
    child_count: usize,
    proxy_count: usize,
) -> String {
    let (w, h) = n.dimensions();
    let (x, y) = (n.position.x, n.position.y);
    let k = kind(n);
    let text = escape(n.label.lines().next().unwrap_or(""));
    let cx = w / 2.;
    let content = if !n.stroke_points.is_empty() {
        super::ink::render(n, 0x273449)
    } else if k == "Boundary" && n.collapsed {
        let stroke = n.stroke_color.unwrap_or(0x526479);
        let has_stroke = n.stroke_color.is_some();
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
        format!(
            r##"<rect x="0.5" y="0.5" width="{card_w}" height="{card_h}" rx="10" fill="#ffffff" stroke="#{stroke:06x}" stroke-width="1.5"/><rect x="0.5" y="0.5" width="{card_w}" height="{card_h}" rx="10" fill="#{stroke:06x}" fill-opacity="0.06"/><rect x="1" y="1" width="4" height="{bar_h}" rx="2" fill="#{stroke:06x}"/>{dot}<text x="{title_x}" y="30" text-anchor="start" font-size="13" font-weight="600" fill="#182230" data-detail="system">{text}</text><text x="14" y="58" text-anchor="start" font-size="11" fill="#526479" data-detail="service">{summary}</text>"##
        )
    } else if k == "Boundary" {
        let stroke = n.stroke_color.unwrap_or(0x72859b);
        let frame = if n.sketch {
            sketch::frame(w, h, "none", stroke, &n.id)
        } else {
            scope(w, h, stroke, n)
        };
        let wash = n
            .fill_color
            .map(|color| {
                format!(
                    r##"<rect width="{w}" height="{h}" fill="#{color:06x}" fill-opacity=".08"/>"##
                )
            })
            .unwrap_or_default();
        let (badge, x) = match n.stroke_color {
            Some(color) => (
                format!(r##"<rect x="12" y="12" width="10" height="10" fill="#{color:06x}"/>"##),
                29,
            ),
            None => (String::new(), 12),
        };
        format!(
            r#"{wash}{frame}{badge}<text x="{x}" y="22" text-anchor="start" data-detail="system">{text}</text>"#
        )
    } else if k == "text" {
        let ink = n.fill_color.unwrap_or(0x263752);
        let lines = notes::lines(n);
        let lead = notes::leading(n);
        let size = notes::size(n);
        let first = (h - (lines.len() - 1) as f32 * lead) / 2. + size * 0.32;
        lines.into_iter().enumerate().map(|(i, line)| {
            let y = first + i as f32 * lead;
            let width = notes::width(n, line);
            let line = escape(line);
            let tier = if i == 0 { "system" } else { "service" };
            format!(r##"<text x="{cx}" y="{y}" font-size="{size}" fill="#{ink:06x}" xml:space="preserve" textLength="{width}" lengthAdjust="spacingAndGlyphs" data-detail="{tier}">{line}</text>"##)
        }).collect::<String>()
    } else if simple(k) {
        let fill = n.fill_color.unwrap_or_else(|| color(k));
        let ink = gpui_flow::readable_ink(fill);
        let size = outline_size(n);
        let outline = silhouette(
            k,
            fill,
            n.sketch,
            &n.id,
            n.stroke_color,
            size,
            n.shape_style,
        );
        format!(
            r##"<g transform="scale({} {})">{outline}</g><text x="{cx}" y="{}" fill="#{ink:06x}" data-detail="system">{text}</text>"##,
            w / size.0,
            h / size.1,
            h / 2. + 4.
        )
    } else if let Some(s) = lib.get(k) {
        format!(
            r#"<image width="{w}" height="{}" href="{}"/><text x="{cx}" y="{}">{text}</text>"#,
            (h - 20.).max(1.),
            s.asset.data_uri(),
            h - 3.
        )
    } else {
        let fill = n.fill_color.unwrap_or_else(|| color(k));
        let sub = escape(&caption(n));
        let description = n.label.lines().nth(2).map(escape).unwrap_or_default();
        let person = k.starts_with("Person");
        let has_desc = !description.is_empty();
        let sys_cy = if person { 59 } else { 49 };
        let svc_cy = if person { 52 } else { 41 };
        let svc_sub_y = svc_cy + 14;
        let det_cy = (if person { 55 } else { 44 }) - if has_desc { 7 } else { 0 };
        let det_sub_y = det_cy + 14;
        let det_desc_y = det_cy + 27;
        let ink = gpui_flow::readable_ink(fill);
        let desc = if has_desc {
            format!(
                r##"<text x="88" y="{det_desc_y}" font-size="10" data-detail="detail">{description}</text>"##
            )
        } else {
            String::new()
        };
        format!(
            r##"<g transform="scale({} {})" fill="#{ink:06x}">{}<text x="88" y="{det_cy}" data-detail="system" data-y-system="{sys_cy}" data-y-service="{svc_cy}" data-y-detail="{det_cy}">{text}</text><text x="88" y="{det_sub_y}" font-size="10" data-detail="service" data-y-service="{svc_sub_y}" data-y-detail="{det_sub_y}">{sub}</text>{desc}</g>"##,
            w / 176.,
            h / 88.,
            silhouette(
                k,
                fill,
                n.sketch,
                &n.id,
                n.stroke_color,
                (176., 88.),
                n.shape_style
            ),
        )
    };
    let font = if n.sketch && !lib.contains_key(k) {
        r#" font-family="Kalam, Chalkboard SE, cursive" font-size="17""#
    } else {
        ""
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
    let lock = if n.locked {
        lock_svg(lx, ly)
    } else {
        String::new()
    };
    let pin = if n.pinned {
        let px = if n.locked { (lx - 20.).max(0.) } else { lx };
        pin_svg(px, ly)
    } else {
        String::new()
    };
    format!(r#"<g transform="translate({x} {y})"{font}>{content}{pin}{lock}</g>"#)
}
