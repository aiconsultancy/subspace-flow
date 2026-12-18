use super::{FlowNode, kind};
use gpui_flow::{DesignSystem, RichSpan, SpanStyle, TextFont, VisualStyle};
use std::sync::LazyLock;
use ttf_parser::Face;
use unicode_segmentation::UnicodeSegmentation;

static KALAM: LazyLock<Face> = LazyLock::new(|| {
    Face::parse(
        include_bytes!("../../../assets/fonts/kalam/Kalam-Regular.ttf"),
        0,
    )
    .unwrap()
});
static INTER: LazyLock<Face> = LazyLock::new(|| {
    Face::parse(include_bytes!("../../../../subspace/main/subspace-desktop/products/subspace/assets/fonts/Inter-SemiBold.ttf"),0).unwrap()
});
static JETBRAINS_MONO: LazyLock<Face> = LazyLock::new(|| {
    Face::parse(
        include_bytes!("../../../../subspace/main/subspace-desktop/products/subspace/assets/fonts/JetBrainsMono-Regular.ttf"),
        0,
    )
    .unwrap()
});

fn face_for_family(family: &str) -> &'static Face<'static> {
    match family {
        "Kalam" => &KALAM,
        "JetBrains Mono" => &JETBRAINS_MONO,
        _ => &INTER,
    }
}

fn auto_font_family(doc_style: VisualStyle, sketch: bool) -> &'static str {
    match doc_style.effective(sketch).auto_font() {
        TextFont::Sans => "Inter",
        TextFont::Hand => "Kalam",
        TextFont::Mono => "JetBrains Mono",
        TextFont::Auto => "Inter",
    }
}

fn measure(face: &Face, text: &str, font_size: f32) -> f32 {
    let scale = font_size / f32::from(face.units_per_em());
    text.chars()
        .map(|c| {
            face.glyph_index(c)
                .and_then(|g| face.glyph_hor_advance(g))
                .map_or(font_size, |a| f32::from(a) * scale)
        })
        .sum()
}

fn resolved_text_font(
    n: &FlowNode,
    doc_style: VisualStyle,
    design_system: &DesignSystem,
) -> TextFont {
    if !n.text_style.font.is_auto() {
        return n.text_style.font;
    }
    if let Some((_, token)) = design_system.resolve_node_token(n.semantic_role, kind(n))
        && !token.font.is_auto()
    {
        return token.font;
    }
    doc_style.effective(n.sketch).auto_font()
}

pub(super) fn font_family_with_design(
    n: &FlowNode,
    doc_style: VisualStyle,
    design_system: &DesignSystem,
) -> &'static str {
    match resolved_text_font(n, doc_style, design_system) {
        TextFont::Sans => "Inter",
        TextFont::Hand => "Kalam",
        TextFont::Mono => "JetBrains Mono",
        TextFont::Auto => auto_font_family(doc_style, n.sketch),
    }
}

pub(super) fn font_family_for(n: &FlowNode, doc_style: VisualStyle) -> &'static str {
    font_family_with_design(n, doc_style, &DesignSystem::default())
}

#[allow(dead_code)]
pub(super) fn font_family(n: &FlowNode) -> &'static str {
    font_family_for(n, VisualStyle::Clean)
}

fn svg_font_stack(font: TextFont) -> &'static str {
    match font {
        TextFont::Sans | TextFont::Auto => "Inter, system-ui, sans-serif",
        TextFont::Hand => "Kalam, Chalkboard SE, cursive",
        TextFont::Mono => "JetBrains Mono, ui-monospace, monospace",
    }
}

pub(super) fn svg_font_family_with_design(
    n: &FlowNode,
    doc_style: VisualStyle,
    design_system: &DesignSystem,
) -> &'static str {
    svg_font_stack(resolved_text_font(n, doc_style, design_system))
}

fn svg_font_family_for_raw(font: TextFont, sketch: bool, doc_style: VisualStyle) -> &'static str {
    svg_font_stack(match font {
        TextFont::Auto => doc_style.effective(sketch).auto_font(),
        font => font,
    })
}

#[allow(dead_code)]
pub(super) fn svg_font_family_for(n: &FlowNode, doc_style: VisualStyle) -> &'static str {
    svg_font_family_with_design(n, doc_style, &DesignSystem::default())
}

#[allow(dead_code)]
pub(super) fn svg_font_family(font: TextFont, sketch: bool) -> &'static str {
    svg_font_family_for_raw(font, sketch, VisualStyle::Clean)
}

pub(super) fn note_metrics(family: &str) -> (f32, f32) {
    match family {
        "Kalam" => (22., 28.),
        "JetBrains Mono" => (13., 19.),
        _ => (13., 18.),
    }
}

pub(super) fn shape_metrics(family: &str) -> (f32, f32) {
    match family {
        "Kalam" => (17., 22.),
        "JetBrains Mono" => (12.5, 17.),
        _ => (13., 17.),
    }
}

pub(super) fn size_for(n: &FlowNode, doc_style: VisualStyle) -> f32 {
    note_metrics(font_family_for(n, doc_style)).0 * n.text_style.size.scale()
}

#[allow(dead_code)]
pub(super) fn size(n: &FlowNode) -> f32 {
    size_for(n, VisualStyle::Clean)
}

pub(super) fn leading_for(n: &FlowNode, doc_style: VisualStyle) -> f32 {
    note_metrics(font_family_for(n, doc_style)).1 * n.text_style.size.scale()
}

#[allow(dead_code)]
pub(super) fn leading(n: &FlowNode) -> f32 {
    leading_for(n, VisualStyle::Clean)
}

pub(super) fn width_for(n: &FlowNode, text: &str, doc_style: VisualStyle) -> f32 {
    measure(
        face_for_family(font_family_for(n, doc_style)),
        text,
        size_for(n, doc_style),
    )
}

pub(super) fn width(n: &FlowNode, text: &str) -> f32 {
    width_for(n, text, VisualStyle::Clean)
}

pub(super) fn span_width_for(
    n: &FlowNode,
    span: &RichSpan,
    font_size: f32,
    doc_style: VisualStyle,
) -> f32 {
    if span.style.code {
        measure(&JETBRAINS_MONO, &span.text, font_size * 0.90) + 8.0
    } else {
        let width = measure(
            face_for_family(font_family_for(n, doc_style)),
            &span.text,
            font_size,
        );
        if span.style.bold || n.text_style.bold {
            width * 1.04
        } else {
            width
        }
    }
}

#[allow(dead_code)]
pub(super) fn span_width(n: &FlowNode, span: &RichSpan, font_size: f32) -> f32 {
    span_width_for(n, span, font_size, VisualStyle::Clean)
}

pub(super) fn rich_line_width_for(
    n: &FlowNode,
    spans: &[RichSpan],
    font_size: f32,
    doc_style: VisualStyle,
) -> f32 {
    spans
        .iter()
        .map(|span| span_width_for(n, span, font_size, doc_style))
        .sum()
}

pub(super) fn rich_line_width(n: &FlowNode, spans: &[RichSpan], font_size: f32) -> f32 {
    rich_line_width_for(n, spans, font_size, VisualStyle::Clean)
}

fn slice_spans(
    full: &str,
    segments: &[(usize, usize, SpanStyle)],
    start: usize,
    end: usize,
) -> Vec<RichSpan> {
    let mut out: Vec<RichSpan> = Vec::new();
    if start >= end {
        return out;
    }
    for &(segment_start, segment_end, style) in segments {
        let from = start.max(segment_start);
        let to = end.min(segment_end);
        if from >= to {
            continue;
        }
        let text = &full[from..to];
        if text.is_empty() {
            continue;
        }
        if let Some(last) = out.last_mut()
            && last.style == style
        {
            last.text.push_str(text);
        } else {
            out.push(RichSpan {
                text: text.to_owned(),
                style,
            });
        }
    }
    out
}

fn trim_end_spans(spans: &mut Vec<RichSpan>) {
    while let Some(last) = spans.last_mut() {
        let trimmed = last.text.trim_end().len();
        if trimmed == last.text.len() {
            break;
        }
        last.text.truncate(trimmed);
        if last.text.is_empty() {
            spans.pop();
        } else {
            break;
        }
    }
}

fn slice_width(
    n: &FlowNode,
    full: &str,
    segments: &[(usize, usize, SpanStyle)],
    start: usize,
    end: usize,
    font_size: f32,
    doc_style: VisualStyle,
) -> f32 {
    if start >= end {
        return 0.;
    }
    rich_line_width_for(
        n,
        &slice_spans(full, segments, start, end),
        font_size,
        doc_style,
    )
}

pub(super) fn rich_lines_for(n: &FlowNode, doc_style: VisualStyle) -> Vec<Vec<RichSpan>> {
    let limit = (n.dimensions().0 - 16.).max(1.);
    let font_size = size_for(n, doc_style);
    let mut lines = Vec::new();
    for paragraph in n.label.split('\n') {
        let paragraph = paragraph.trim_end_matches('\r');
        let parsed = gpui_flow::parse_rich_line(paragraph);
        let mut full = String::new();
        let mut segments: Vec<(usize, usize, SpanStyle)> = Vec::new();
        for span in &parsed {
            let start = full.len();
            full.push_str(&span.text);
            let end = full.len();
            if end > start {
                if let Some(last) = segments.last_mut()
                    && last.2 == span.style
                    && last.1 == start
                {
                    last.1 = end;
                } else {
                    segments.push((start, end, span.style));
                }
            }
        }
        if full.is_empty() {
            lines.push(Vec::new());
            continue;
        }
        let push_line = |lines: &mut Vec<Vec<RichSpan>>, range: (usize, usize), trim: bool| {
            let mut row = slice_spans(&full, &segments, range.0, range.1);
            if trim {
                trim_end_spans(&mut row);
            }
            lines.push(row);
        };
        let mut start = 0;
        for (at, word) in full.split_word_bound_indices() {
            let word_end = at + word.len();
            let candidate = slice_width(n, &full, &segments, start, word_end, font_size, doc_style);
            let word_advance = slice_width(n, &full, &segments, at, word_end, font_size, doc_style);
            if candidate > limit && at > start && !word.trim().is_empty() {
                push_line(&mut lines, (start, at), true);
                start = at;
            }
            if word_advance <= limit || word.trim().is_empty() {
                continue;
            }
            for (offset, cluster) in word.grapheme_indices(true) {
                let end = at + offset + cluster.len();
                let candidate = slice_width(n, &full, &segments, start, end, font_size, doc_style);
                if candidate > limit && at + offset > start {
                    push_line(&mut lines, (start, at + offset), false);
                    start = at + offset;
                }
            }
        }
        push_line(&mut lines, (start, full.len()), true);
    }
    lines
}

#[allow(dead_code)]
pub(super) fn rich_lines(n: &FlowNode) -> Vec<Vec<RichSpan>> {
    rich_lines_for(n, VisualStyle::Clean)
}

// Wrap in world coordinates so zoom and the host's installed fonts cannot
// change the breaks between native Draw, the browser scene and SVG export.
pub(super) fn lines_for(n: &FlowNode, doc_style: VisualStyle) -> Vec<&str> {
    let limit = (n.dimensions().0 - 16.).max(1.);
    let mut lines = Vec::new();
    for paragraph in n.label.split('\n') {
        let paragraph = paragraph.trim_end_matches('\r');
        let mut start = 0;
        let mut used = 0.;
        for (at, word) in paragraph.split_word_bound_indices() {
            let advance = width_for(n, word, doc_style);
            if used + advance > limit && at > start && !word.trim().is_empty() {
                lines.push(paragraph[start..at].trim_end());
                start = at;
                used = 0.;
            }
            if advance <= limit || word.trim().is_empty() {
                used += advance;
                continue;
            }
            for (offset, cluster) in word.grapheme_indices(true) {
                let advance = width_for(n, cluster, doc_style);
                if used + advance > limit && at + offset > start {
                    lines.push(&paragraph[start..at + offset]);
                    start = at + offset;
                    used = 0.;
                }
                used += advance;
            }
        }
        lines.push(paragraph[start..].trim_end());
    }
    lines
}

pub(super) fn lines(n: &FlowNode) -> Vec<&str> {
    lines_for(n, VisualStyle::Clean)
}

pub(crate) fn grow_for(n: &mut FlowNode, doc_style: VisualStyle) {
    let required = rich_lines_for(n, doc_style).len() as f32 * leading_for(n, doc_style) + 12.;
    if required > n.dimensions().1 {
        n.height = Some(required);
    }
}

pub(crate) fn grow(n: &mut FlowNode) {
    grow_for(n, VisualStyle::Clean);
}

pub(crate) fn resizable(n: &FlowNode) -> bool {
    !n.locked
        && n.resizable
        && (super::ink::editable(n)
            || (editable(n) && (kind(n) == "text" || super::formats::simple(kind(n)))))
}

pub(crate) fn editable(n: &FlowNode) -> bool {
    !n.locked
        && n.selectable
        && n.draggable
        && !n.hidden
        && n.stroke_points.is_empty()
        && !kind(n).starts_with("icon:")
}

pub(crate) fn replacement(n: &FlowNode, value: &str) -> String {
    if kind(n) != "text"
        && let Some((_, detail)) = n.label.split_once('\n')
    {
        return format!("{value}\n{detail}");
    }
    value.to_owned()
}

pub(crate) fn fit_for(n: &mut FlowNode, doc_style: VisualStyle) {
    if kind(n) != "text" {
        return;
    }
    if !n.label.contains('\n') {
        let current = n.dimensions().0;
        let spans = gpui_flow::parse_rich_line(&n.label);
        let desired = (rich_line_width_for(n, &spans, size_for(n, doc_style), doc_style).ceil()
            + 16.)
            .min(420.);
        if desired > current {
            n.position.x -= (desired - current) / 2.;
            n.width = Some(desired);
        }
    }
    grow_for(n, doc_style);
}

pub(crate) fn fit(n: &mut FlowNode) {
    fit_for(n, VisualStyle::Clean);
}

#[cfg(test)]
mod tests {
    use super::super::{Library, card, paint};
    use super::*;
    #[test]
    fn wraps_without_changing_the_source_and_preserves_blank_lines() {
        let label = "Queue & retry\n\nReview <failed> requests before sending";
        let mut note = card("note", label, "text").size(180., 44.).sketch(true);
        fit(&mut note);
        let rows = lines(&note);
        assert_eq!(&rows[..2], &["Queue & retry", ""]);
        assert_eq!(
            rows[2..].join(" "),
            "Review <failed> requests before sending"
        );
        assert!(rows.len() > 3);
        assert!(note.dimensions().1 >= rows.len() as f32 * leading(&note));
        let svg = paint::fragment(&note, &Library::new());
        let doc = roxmltree::Document::parse(&svg).unwrap();
        assert_eq!(
            doc.descendants()
                .filter(|e| e.has_tag_name("text"))
                .map(|e| e.text().unwrap_or_default())
                .collect::<Vec<_>>(),
            rows
        );
        assert_eq!(note.label.as_ref(), label);
    }
    #[test]
    fn narrow_notes_keep_combining_sequences_intact() {
        let label = "e\u{301}".repeat(20);
        let note = card("note", &label, "text").size(64., 44.);
        let rows = lines(&note);
        assert!(rows.len() > 1);
        assert!(rows.iter().all(|s| s.starts_with('e')));
        assert_eq!(rows.concat(), label);
    }
}
