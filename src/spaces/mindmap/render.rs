use gpui_flow::{FlowNode, FlowState};
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, IntoElement as _, ParentElement as _, Styled as _, div,
    px, rgb,
};

use crate::flow_space::{flow_tokens, hsla_to_u32, node_display_label};
use crate::sketch;

use super::model::{is_root_node, topic_accent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodePalette {
    pub fill: u32,
    pub stroke: u32,
    pub ink: u32,
    pub accent: u32,
    pub is_root: bool,
}

pub fn node_palette(node: &FlowNode, pane: u32, fg: u32) -> NodePalette {
    let is_root = is_root_node(node);
    let accent = topic_accent(node);
    if is_root {
        let fill = accent;
        let stroke = darken(fill, 0.22);
        let ink = gpui_flow::readable_ink(fill);
        return NodePalette {
            fill,
            stroke,
            ink,
            accent,
            is_root: true,
        };
    }

    let fill = node.fill_color.unwrap_or(pane);
    let stroke = node.stroke_color.unwrap_or(accent);
    let ink = if node.fill_color.is_some() {
        gpui_flow::readable_ink(fill)
    } else {
        fg
    };
    NodePalette {
        fill,
        stroke,
        ink,
        accent,
        is_root: false,
    }
}

fn darken(color: u32, factor: f32) -> u32 {
    let scale = (1.0 - factor).clamp(0.0, 1.0);
    let r = (((color >> 16) & 0xff) as f32 * scale).round() as u32;
    let g = (((color >> 8) & 0xff) as f32 * scale).round() as u32;
    let b = ((color & 0xff) as f32 * scale).round() as u32;
    (r << 16) | (g << 8) | b
}

pub fn is_dark_theme(cx: &App) -> bool {
    let tokens = flow_tokens(cx);
    let bg = hsla_to_u32(tokens.bg);
    gpui_flow::readable_ink(bg) == 0xffffff
}

pub fn render_node(node: &FlowNode, state: &Entity<FlowState>, cx: &App) -> AnyElement {
    let tokens = flow_tokens(cx);
    let pane = hsla_to_u32(tokens.pane);
    let fg = hsla_to_u32(tokens.fg_strong);
    let palette = node_palette(node, pane, fg);
    let flow = state.read(cx);
    let zoom = flow.viewport.zoom;
    let scaled = |size| px(size * zoom);
    let label = node_display_label(node);

    let mut content = h_flex()
        .relative()
        .size_full()
        .items_center()
        .px(scaled(12.0))
        .gap(scaled(7.0))
        .when(palette.is_root, |row| row.justify_center());

    if !palette.is_root {
        content = content.child(
            div()
                .flex_shrink_0()
                .size(scaled(8.0))
                .rounded_full()
                .bg(rgb(palette.accent)),
        );
    }

    content = content.child(
        div()
            .min_w_0()
            .when(!palette.is_root, |el| el.flex_1())
            .truncate()
            .text_size(scaled(if palette.is_root { 16.0 } else { 14.0 }))
            .line_height(scaled(20.0))
            .font_weight(if palette.is_root {
                FontWeight::BOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(rgb(palette.ink))
            .when(node.sketch, |el| {
                el.font_family("Kalam")
                    .font_weight(FontWeight::NORMAL)
                    .text_size(scaled(if palette.is_root { 20. } else { 17. }))
            })
            .child(label),
    );

    if !palette.is_root && flow.is_node_collapsed(&node.id) {
        let descendants = flow.descendant_count(&node.id);
        content = content.child(
            div()
                .flex_shrink_0()
                .px(scaled(5.0))
                .line_height(scaled(18.0))
                .rounded_full()
                .bg(rgb(palette.accent))
                .text_size(scaled(11.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(gpui_flow::readable_ink(palette.accent)))
                .child(format!("+{descendants}")),
        );
    }

    let mut frame = div().relative().size_full().overflow_hidden();
    if node.sketch {
        frame = frame.child(
            sketch::panel(node, palette.fill, palette.stroke)
                .absolute()
                .inset_0()
                .size_full(),
        );
    } else {
        frame = frame
            .rounded(scaled(10.0))
            .bg(rgb(palette.fill))
            .border_1()
            .border_color(rgb(palette.stroke));
    }
    frame.child(content).into_any_element()
}

pub fn export_svg(state: &FlowState, dark_theme: bool) -> String {
    state.export_svg_with_nodes(dark_theme, |node| {
        Some(node_svg_fragment(node, state, dark_theme))
    })
}

pub fn node_svg_fragment(node: &FlowNode, state: &FlowState, dark_theme: bool) -> String {
    let (pane, fg) = if dark_theme {
        (0x22262f, 0xf8fafc)
    } else {
        (0xffffff, 0x0f172a)
    };
    let palette = node_palette(node, pane, fg);
    let (w, h) = node.dimensions();
    let x = node.position.x;
    let y = node.position.y;
    let cy = h * 0.5 + 4.0;
    let panel = sketch::panel_svg(node, palette.fill, palette.stroke);
    let label = escape_xml(&node_display_label(node));

    if palette.is_root {
        let cx = w * 0.5;
        return format!(
            r##"<g transform="translate({x} {y})">{panel}<text x="{cx}" y="{cy}" fill="#{:06x}" font-weight="700" text-anchor="middle">{label}</text></g>"##,
            palette.ink
        );
    }

    let dot_cy = h * 0.5;
    let mut body = format!(
        r##"{panel}<circle cx="16" cy="{dot_cy}" r="4" fill="#{:06x}"/><text x="28" y="{cy}" fill="#{:06x}" font-weight="500" text-anchor="start">{label}</text>"##,
        palette.accent, palette.ink
    );
    if state.is_node_collapsed(&node.id) {
        let descendants = state.descendant_count(&node.id);
        let badge_x = (w - 22.0).max(36.0);
        let badge_ink = gpui_flow::readable_ink(palette.accent);
        body.push_str(&format!(
            r##"<rect x="{}" y="{}" width="26" height="18" rx="9" fill="#{:06x}"/><text x="{}" y="{}" fill="#{badge_ink:06x}" font-size="10" font-weight="700" text-anchor="middle">+{descendants}</text>"##,
            badge_x - 13.0,
            dot_cy - 9.0,
            palette.accent,
            badge_x,
            dot_cy + 3.5,
        ));
    }
    format!(r#"<g transform="translate({x} {y})">{body}</g>"#)
}

fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
