use super::{FlowNode, kind};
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

pub(super) fn size(n: &FlowNode) -> f32 {
    if n.sketch { 22. } else { 13. }
}
pub(super) fn leading(n: &FlowNode) -> f32 {
    if n.sketch { 28. } else { 18. }
}

pub(super) fn width(n: &FlowNode, text: &str) -> f32 {
    let face = if n.sketch { &*KALAM } else { &*INTER };
    let scale = size(n) / f32::from(face.units_per_em());
    text.chars()
        .map(|c| {
            face.glyph_index(c)
                .and_then(|g| face.glyph_hor_advance(g))
                .map_or(size(n), |a| f32::from(a) * scale)
        })
        .sum()
}

// Wrap in world coordinates so zoom and the host's installed fonts cannot
// change the breaks between native Draw, the browser scene and SVG export.
pub(super) fn lines(n: &FlowNode) -> Vec<&str> {
    let limit = (n.dimensions().0 - 16.).max(1.);
    let mut lines = Vec::new();
    for paragraph in n.label.split('\n') {
        let paragraph = paragraph.trim_end_matches('\r');
        let mut start = 0;
        let mut used = 0.;
        for (at, word) in paragraph.split_word_bound_indices() {
            let advance = width(n, word);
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
                let advance = width(n, cluster);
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

pub(crate) fn grow(n: &mut FlowNode) {
    let required = lines(n).len() as f32 * leading(n) + 12.;
    if required > n.dimensions().1 {
        n.height = Some(required);
    }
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

pub(crate) fn fit(n: &mut FlowNode) {
    if kind(n) != "text" {
        return;
    }
    if !n.label.contains('\n') {
        let current = n.dimensions().0;
        let desired = (width(n, &n.label).ceil() + 16.).min(420.);
        if desired > current {
            n.position.x -= (desired - current) / 2.;
            n.width = Some(desired);
        }
    }
    grow(n);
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
