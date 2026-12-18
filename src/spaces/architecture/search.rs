use super::*;
use gpui_flow::{EdgeType, FlowEdge, MarkerType, SearchHighlight};
use gpui_kit::component::{Colorize as _, Icon, tooltip::Tooltip};
use gpui_kit::prelude::FluentBuilder as _;
use serde_json::json;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SearchTarget {
    Node(SharedString),
    Edge(SharedString),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SearchMatch {
    pub target: SearchTarget,
    pub title: String,
    pub subtitle: String,
    pub badge: &'static str,
    pub collapsed_proxy: Option<SharedString>,
    pub score: u16,
    pub sort_y: i32,
    pub sort_x: i32,
}

/// Every Draw kind with its result badge and meaning-based search terms.
pub(crate) const KIND_SYNONYMS: &[(&str, &str, &[&str])] = &[
    (
        "Person",
        "Person",
        &["person", "user", "actor", "customer", "human"],
    ),
    (
        "Person_Ext",
        "External",
        &[
            "external person",
            "external",
            "third-party",
            "user",
            "actor",
            "customer",
        ],
    ),
    (
        "System",
        "System",
        &["software system", "system", "service", "app", "application"],
    ),
    (
        "System_Ext",
        "External",
        &[
            "external system",
            "external",
            "third-party",
            "vendor",
            "integration",
            "service",
        ],
    ),
    (
        "SystemDb",
        "Database",
        &[
            "system database",
            "database",
            "db",
            "datastore",
            "data store",
            "storage",
            "store",
            "sql",
            "persistence",
        ],
    ),
    (
        "SystemQueue",
        "Queue",
        &[
            "system queue",
            "queue",
            "message queue",
            "broker",
            "topic",
            "stream",
            "async",
            "event",
            "events",
            "bus",
        ],
    ),
    (
        "Container",
        "Container",
        &["container", "service", "app", "application", "deployable"],
    ),
    (
        "ContainerDb",
        "Database",
        &[
            "database",
            "db",
            "datastore",
            "data store",
            "storage",
            "store",
            "sql",
            "persistence",
            "container",
        ],
    ),
    (
        "ContainerQueue",
        "Queue",
        &[
            "message queue",
            "queue",
            "broker",
            "topic",
            "stream",
            "async",
            "event",
            "events",
            "bus",
            "container",
        ],
    ),
    ("Component", "Component", &["component", "module", "unit"]),
    (
        "ComponentDb",
        "Database",
        &[
            "component database",
            "database",
            "db",
            "datastore",
            "storage",
            "sql",
        ],
    ),
    (
        "ComponentQueue",
        "Queue",
        &[
            "component queue",
            "queue",
            "broker",
            "async",
            "event",
            "events",
        ],
    ),
    (
        "Boundary",
        "Boundary",
        &[
            "boundary", "group", "region", "zone", "frame", "scope", "cluster",
        ],
    ),
    (
        "rectangle",
        "Shape",
        &["rectangle", "box", "process", "step", "card", "shape"],
    ),
    (
        "diamond",
        "Decision",
        &[
            "diamond",
            "decision",
            "branch",
            "condition",
            "gateway",
            "if",
            "shape",
        ],
    ),
    (
        "ellipse",
        "Shape",
        &[
            "ellipse", "circle", "oval", "start", "end", "terminal", "shape",
        ],
    ),
    (
        "triangle",
        "Shape",
        &["triangle", "warning", "gateway", "direction", "shape"],
    ),
    (
        "text",
        "Note",
        &["note", "text", "annotation", "comment", "callout"],
    ),
    (
        "oval",
        "Shape",
        &["oval", "start", "end", "terminal", "ellipse"],
    ),
    (
        "cylinder",
        "Database",
        &[
            "cylinder",
            "data store",
            "datastore",
            "database",
            "db",
            "storage",
        ],
    ),
    (
        "parallelogram",
        "I/O",
        &["parallelogram", "input", "output", "io", "data"],
    ),
    (
        "document",
        "Document",
        &["document", "doc", "file", "report"],
    ),
    ("cloud", "Cloud", &["cloud", "network", "internet"]),
    ("hexagon", "Shape", &["hexagon", "preparation", "setup"]),
    (
        "pencil",
        "Ink",
        &["pencil", "ink", "sketch", "freehand", "stroke", "drawing"],
    ),
    (
        "arrow",
        "Arrow",
        &["arrow", "loose arrow", "pointer", "stroke", "ink"],
    ),
    ("line", "Line", &["line", "loose line", "stroke", "ink"]),
];

pub(crate) const EDGE_TERMS: &[&str] = &[
    "connector",
    "edge",
    "link",
    "relationship",
    "flow",
    "connection",
];

pub(crate) fn browser_taxonomy() -> serde_json::Value {
    let mut kinds = serde_json::Map::new();
    for &(kind, badge, terms) in KIND_SYNONYMS {
        kinds.insert(kind.to_owned(), json!({ "badge": badge, "terms": terms }));
    }
    json!({ "kinds": serde_json::Value::Object(kinds), "edgeTerms": EDGE_TERMS })
}

fn synonym(kind: &str) -> Option<(&'static str, &'static [&'static str])> {
    KIND_SYNONYMS
        .iter()
        .find(|&&(key, _, _)| key == kind)
        .map(|&(_, badge, terms)| (badge, terms))
}

fn word_prefix(haystack: &str, token: &str) -> bool {
    !token.is_empty()
        && haystack
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .any(|word| word.starts_with(token))
}

fn title_score(token: &str, title: &str) -> u16 {
    if title.is_empty() {
        0
    } else if title == token {
        120
    } else if title.starts_with(token) {
        95
    } else if word_prefix(title, token) {
        80
    } else if title.contains(token) {
        65
    } else {
        0
    }
}

fn detail_score(token: &str, field: &str) -> u16 {
    if field.is_empty() {
        0
    } else if word_prefix(field, token) {
        60
    } else if field.contains(token) {
        50
    } else {
        0
    }
}

fn term_score(token: &str, term: &str) -> u16 {
    if term.is_empty() {
        0
    } else if term == token {
        48
    } else if term.contains(token) {
        40
    } else {
        0
    }
}

fn edge_label_score(token: &str, label: &str) -> u16 {
    if label.is_empty() {
        0
    } else if label == token {
        115
    } else if label.starts_with(token) {
        90
    } else if word_prefix(label, token) {
        75
    } else if label.contains(token) {
        62
    } else {
        0
    }
}

fn endpoint_title(state: &FlowState, id: &str) -> String {
    state
        .get_node(&id.into())
        .and_then(|node| {
            let label = gpui_flow::strip_rich_markup(node.label.as_ref());
            label
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| id.to_owned())
}

fn edge_sort_point(state: &FlowState, edge: &FlowEdge) -> (i32, i32) {
    let center = |id: &str| {
        let resolved = state.resolved_endpoint_id(id)?;
        let node = state.get_node(&resolved)?;
        let (width, height) = node.dimensions();
        Some((
            node.position.x + width * 0.5,
            node.position.y + height * 0.5,
        ))
    };
    let point = match (center(edge.source.as_str()), center(edge.target.as_str())) {
        (Some((sx, sy)), Some((tx, ty))) => Some(((sx + tx) * 0.5, (sy + ty) * 0.5)),
        _ => gpui_flow::edges::edge_world_bounds(state, edge).map(|bounds| {
            (
                (bounds.min_x + bounds.max_x) * 0.5,
                (bounds.min_y + bounds.max_y) * 0.5,
            )
        }),
    };
    let (x, y) = point.unwrap_or((0.0, 0.0));
    (y.round() as i32, x.round() as i32)
}

fn target_id(target: &SearchTarget) -> &str {
    match target {
        SearchTarget::Node(id) | SearchTarget::Edge(id) => id.as_str(),
    }
}

/// Search visible shapes, collapsed-boundary proxies and connectors by meaning,
/// labels, roles, technology, ancestry and visual position.
pub(crate) fn query(state: &FlowState, lib: &Library, raw: &str) -> Vec<SearchMatch> {
    if raw.trim().is_empty() {
        return Vec::new();
    }
    let tokens: Vec<String> = raw.split_whitespace().map(str::to_lowercase).collect();
    if tokens.is_empty() {
        return Vec::new();
    }
    let mut matches = Vec::new();

    for node in &state.nodes {
        if node.hidden && !state.has_collapsed_boundary_ancestor(node.id.as_str()) {
            continue;
        }
        let stripped_label = gpui_flow::strip_rich_markup(node.label.as_ref());
        let mut lines = stripped_label.lines();
        let raw_title = lines.next().unwrap_or("").trim().to_string();
        let title = if raw_title.is_empty() {
            node.id.to_string()
        } else {
            raw_title
        };
        let tech = lines.next().unwrap_or("").trim().to_string();
        let tech_lower = tech.to_lowercase();
        let body = lines
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        let title_lower = title.to_lowercase();
        let kind = formats::kind(node);
        let (synonym_badge, synonym_terms) = synonym(kind).unwrap_or(("Shape", &[]));
        let stencil = lib.get(kind);
        let badge = if synonym(kind).is_some() {
            synonym_badge
        } else if stencil.is_some() {
            "Stencil"
        } else {
            "Shape"
        };

        let mut kind_terms: Vec<String> = vec![kind.to_lowercase(), badge.to_lowercase()];
        for term in synonym_terms {
            kind_terms.push((*term).to_owned());
        }
        if let Some(stencil) = stencil {
            kind_terms.push(stencil.asset.name.to_lowercase());
            kind_terms.push(stencil.asset.family.to_lowercase());
        }
        if node.collapsed {
            kind_terms.push("collapsed".to_owned());
        }
        if kind == "Boundary" && !node.collapsed {
            kind_terms.push("expanded".to_owned());
        }
        if let Some(component_id) = node.component_id.as_deref() {
            kind_terms.push("component".to_owned());
            kind_terms.push("instance".to_owned());
            if let Some(component) = state.component(component_id) {
                kind_terms.push(component.name.to_lowercase());
            }
            if !node.component_overrides.is_empty() {
                kind_terms.push("override".to_owned());
            }
        }
        if let Some(role) = node.semantic_role {
            kind_terms.push("role".to_owned());
            kind_terms.push(role.label().to_lowercase());
            kind_terms.push(role.id().to_owned());
        }

        let mut ancestors = Vec::new();
        let mut seen = HashSet::new();
        let mut cursor = node.parent_id.clone();
        let mut steps = 0;
        while let Some(parent_id) = cursor {
            if steps >= 32 || !seen.insert(parent_id.clone()) {
                break;
            }
            steps += 1;
            let Some(parent) = state.get_node(&parent_id) else {
                break;
            };
            let name = gpui_flow::strip_rich_markup(parent.label.as_ref())
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_lowercase();
            if !name.is_empty() {
                ancestors.push(name);
            }
            cursor = parent.parent_id.clone();
        }

        let node_id = node.id.to_lowercase();
        let mut total = 0u32;
        let mut matched = true;
        for token in &tokens {
            let mut best = title_score(token, &title_lower);
            best = best.max(detail_score(token, &tech_lower));
            best = best.max(detail_score(token, &body));
            for term in &kind_terms {
                best = best.max(term_score(token, term));
            }
            if ancestors.iter().any(|name| name.contains(token.as_str())) {
                best = best.max(32);
            }
            if node_id.contains(token.as_str()) {
                best = best.max(24);
            }
            if best == 0 {
                matched = false;
                break;
            }
            total += u32::from(best);
        }
        if !matched {
            continue;
        }

        let collapsed_proxy = state
            .collapsed_boundary_ancestors(node.id.as_str())
            .first()
            .cloned();
        let location = collapsed_proxy
            .as_ref()
            .and_then(|id| state.get_node(id))
            .or_else(|| node.parent_id.as_ref().and_then(|id| state.get_node(id)))
            .and_then(|boundary| {
                let label = gpui_flow::strip_rich_markup(boundary.label.as_ref());
                label
                    .lines()
                    .next()
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(str::to_owned)
            });
        let mut parts = Vec::new();
        if !tech.is_empty() {
            parts.push(tech.clone());
        }
        if let Some(location) = location {
            if collapsed_proxy.is_some() {
                parts.push(format!("in {location} (collapsed)"));
            } else {
                parts.push(format!("in {location}"));
            }
        }
        if parts.is_empty() {
            parts.push(formats::title(kind).to_owned());
        }
        let subtitle = parts.join(" · ");

        matches.push(SearchMatch {
            target: SearchTarget::Node(node.id.clone()),
            title,
            subtitle,
            badge,
            collapsed_proxy,
            score: total.min(u32::from(u16::MAX)) as u16,
            sort_y: node.position.y.round() as i32,
            sort_x: node.position.x.round() as i32,
        });
    }

    let collapsed_trunks: HashMap<gpui_flow::EdgeId, String> =
        gpui_flow::edges::detect_trunks(state)
            .into_iter()
            .filter(|trunk| !trunk.expanded)
            .flat_map(|trunk| {
                trunk
                    .edge_ids
                    .into_iter()
                    .map(move |edge_id| (edge_id, trunk.id.clone()))
            })
            .collect();

    for edge in &state.edges {
        if edge.temporary {
            continue;
        }
        let collapsed_trunk = (!edge.hidden)
            .then(|| collapsed_trunks.get(&edge.id).cloned())
            .flatten();
        let collapsed_proxy = if edge.hidden {
            if !state.has_collapsed_boundary_ancestor(edge.source.as_str()) {
                continue;
            }
            state
                .collapsed_boundary_ancestors(edge.source.as_str())
                .first()
                .cloned()
        } else {
            collapsed_trunk
                .as_ref()
                .map(|id| SharedString::from(id.clone()))
        };

        let primary = edge
            .label
            .as_deref()
            .map(str::trim)
            .filter(|label| !label.is_empty());
        let extras: Vec<&str> = edge
            .extra_labels
            .iter()
            .map(|extra| extra.text.trim())
            .filter(|text| !text.is_empty())
            .collect();
        let labels: Vec<String> = primary
            .into_iter()
            .chain(extras.iter().copied())
            .map(str::to_lowercase)
            .collect();
        let src_title = endpoint_title(state, edge.source.as_str());
        let tgt_title = endpoint_title(state, edge.target.as_str());
        let src_lower = src_title.to_lowercase();
        let tgt_lower = tgt_title.to_lowercase();

        let mut traits: Vec<String> = EDGE_TERMS.iter().map(|term| (*term).to_owned()).collect();
        match edge.edge_type {
            EdgeType::Straight => traits.push("straight".to_owned()),
            EdgeType::SmoothStep { .. } | EdgeType::Step { .. } => traits.push("elbow".to_owned()),
            EdgeType::SimpleBezier | EdgeType::Bezier { .. } => traits.push("curve".to_owned()),
        }
        if edge.dashed {
            for term in ["dashed", "async", "asynchronous", "event"] {
                traits.push(term.to_owned());
            }
        }
        if edge.marker_start != MarkerType::None && edge.marker_end != MarkerType::None {
            for term in ["bidirectional", "two-way"] {
                traits.push(term.to_owned());
            }
        }
        if edge.marker_start == MarkerType::Diamond || edge.marker_end == MarkerType::Diamond {
            traits.push("diamond".to_owned());
        }
        if edge.marker_start == MarkerType::None && edge.marker_end == MarkerType::None {
            traits.push("line".to_owned());
        } else {
            traits.push("arrow".to_owned());
        }
        if !edge.hidden && state.is_edge_proxied(edge) {
            traits.push("proxied".to_owned());
        }
        let edge_id = edge.id.to_lowercase();

        let mut total = 0u32;
        let mut matched = true;
        for token in &tokens {
            let mut best = 0;
            for label in &labels {
                best = best.max(edge_label_score(token, label));
            }
            if src_lower.contains(token.as_str()) || tgt_lower.contains(token.as_str()) {
                best = best.max(42);
            }
            if traits
                .iter()
                .any(|term| term == token || term.contains(token.as_str()))
            {
                best = best.max(36);
            }
            if edge_id.contains(token.as_str()) {
                best = best.max(22);
            }
            if best == 0 {
                matched = false;
                break;
            }
            total += u32::from(best);
        }
        if !matched {
            continue;
        }

        let title = if let Some(label) = primary {
            label.to_owned()
        } else if let Some(first) = extras.first() {
            (*first).to_owned()
        } else {
            format!("{src_title} → {tgt_title}")
        };
        let badge = if collapsed_trunk.is_some() {
            "Bundled"
        } else if edge.dashed {
            "Async link"
        } else {
            "Link"
        };
        let subtitle = if primary.is_some() || !extras.is_empty() {
            let mut parts = vec![format!("{src_title} → {tgt_title}")];
            if primary.is_some() && !extras.is_empty() {
                parts.push(extras.join(" · "));
            }
            if collapsed_trunk.is_some() {
                parts.push("In collapsed trunk".to_owned());
            } else if collapsed_proxy.is_some() {
                parts.push("collapsed".to_owned());
            }
            parts.join(" · ")
        } else {
            let base = if edge.dashed {
                "Dashed connector"
            } else {
                "Connector"
            };
            if collapsed_trunk.is_some() {
                format!("{base} · In collapsed trunk")
            } else {
                base.to_owned()
            }
        };
        let (sort_y, sort_x) = edge_sort_point(state, edge);

        matches.push(SearchMatch {
            target: SearchTarget::Edge(edge.id.clone()),
            title,
            subtitle,
            badge,
            collapsed_proxy,
            score: total.min(u32::from(u16::MAX)) as u16,
            sort_y,
            sort_x,
        });
    }

    matches.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.sort_y.cmp(&b.sort_y))
            .then_with(|| a.sort_x.cmp(&b.sort_x))
            .then_with(|| target_id(&a.target).cmp(target_id(&b.target)))
    });
    matches
}

pub(crate) fn build_highlight(matches: &[SearchMatch], active_index: usize) -> SearchHighlight {
    let mut highlight = SearchHighlight {
        active: true,
        ..Default::default()
    };
    for item in matches {
        match &item.target {
            SearchTarget::Node(id) => {
                highlight.nodes.insert(id.clone());
            }
            SearchTarget::Edge(id) => {
                highlight.edges.insert(id.clone());
            }
        }
    }
    if let Some(item) = matches.get(active_index) {
        match &item.target {
            SearchTarget::Node(id) => highlight.active_node = Some(id.clone()),
            SearchTarget::Edge(id) => highlight.active_edge = Some(id.clone()),
        }
    }
    highlight
}

fn find_icon_button(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    cx: &mut Context<Architecture>,
    on_click: impl Fn(&mut Architecture, &mut Window, &mut Context<Architecture>) + 'static,
) -> AnyElement {
    let t = flow_tokens(cx);
    let hover = t.button_hover;
    let muted = t.muted;
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .flex()
        .items_center()
        .justify_center()
        .size(px(24.))
        .flex_shrink_0()
        .rounded_md()
        .cursor_pointer()
        .hover(move |el| el.bg(hover))
        .tooltip(move |w, cx| Tooltip::new(label).build(w, cx))
        .child(Icon::new(icon).size(px(13.)).text_color(muted))
        .on_click(cx.listener(move |this, _, w, cx| on_click(this, w, cx)))
        .into_any_element()
}

impl Architecture {
    pub(super) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.discard_history_scrub(cx);
        self.slash = None;
        self.views_open = false;
        self.components_open = false;
        self.component_renaming = None;
        self.branch = None;
        self.renaming_bookmark = None;
        if self.find_clear_pending {
            self.find_clear_pending = false;
            self.find_input
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.find_open = true;
        self.find_needs_focus = false;
        window.focus(&self.find_input.focus_handle(cx), cx);
        if !self.find_input.read(cx).value().trim().is_empty() {
            self.update_find_results(false, cx);
        }
        cx.notify();
    }

    pub(super) fn toggle_find_deferred(&mut self, cx: &mut Context<Self>) {
        if self.find_open {
            self.find_open = false;
            self.find_needs_focus = false;
            self.find_matches.clear();
            self.find_active = 0;
            self.core.state.update(cx, |state, cx| {
                state.clear_search_highlight();
                cx.notify();
            });
            cx.notify();
            return;
        }
        self.discard_history_scrub(cx);
        self.slash = None;
        self.views_open = false;
        self.components_open = false;
        self.component_renaming = None;
        self.branch = None;
        self.renaming_bookmark = None;
        self.find_open = true;
        self.find_needs_focus = true;
        self.update_find_results(false, cx);
        cx.notify();
    }

    pub(super) fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find_open = false;
        self.find_needs_focus = false;
        self.find_matches.clear();
        self.find_active = 0;
        self.core.state.update(cx, |state, cx| {
            state.clear_search_highlight();
            cx.notify();
        });
        window.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn clear_find_state(&mut self, cx: &mut Context<Self>) {
        self.find_open = false;
        self.find_needs_focus = false;
        self.find_clear_pending = true;
        self.find_matches.clear();
        self.find_active = 0;
        self.core.state.update(cx, |state, cx| {
            state.clear_search_highlight();
            cx.notify();
        });
        cx.notify();
    }

    pub(super) fn update_find_results(&mut self, focus_top: bool, cx: &mut Context<Self>) {
        let raw = self.find_input.read(cx).value().to_string();
        if raw.trim().is_empty() {
            self.find_matches.clear();
            self.find_active = 0;
            self.core.state.update(cx, |state, cx| {
                state.clear_search_highlight();
                cx.notify();
            });
            cx.notify();
            return;
        }
        let matches = {
            let state = self.core.state.read(cx);
            let library = self.library.borrow();
            query(state, &library, &raw)
        };
        let previous = if focus_top {
            None
        } else {
            self.find_matches
                .get(self.find_active)
                .map(|item| item.target.clone())
        };
        self.find_matches = matches;
        self.find_active = if focus_top {
            0
        } else {
            previous
                .and_then(|target| {
                    self.find_matches
                        .iter()
                        .position(|item| item.target == target)
                })
                .unwrap_or(0)
        };
        let highlight = build_highlight(&self.find_matches, self.find_active);
        self.core.state.update(cx, |state, cx| {
            state.set_search_highlight(highlight);
            cx.notify();
        });
        if focus_top && !self.find_matches.is_empty() {
            self.focus_find_match(self.find_active, cx);
        }
        cx.notify();
    }

    pub(super) fn step_find(&mut self, delta: isize, cx: &mut Context<Self>) {
        let len = self.find_matches.len();
        if len == 0 {
            return;
        }
        let next = (self.find_active as isize + delta).rem_euclid(len as isize) as usize;
        self.focus_find_match(next, cx);
    }

    pub(super) fn focus_find_match(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.find_matches.len() {
            return;
        }
        self.find_active = index;
        let highlight = build_highlight(&self.find_matches, index);
        let target = self.find_matches[index].target.clone();
        let (cw, ch) = self
            .core
            .state
            .read(cx)
            .canvas_size()
            .unwrap_or((1100.0, 700.0));
        let reduce = cx.reduce_motion();
        self.core.state.update(cx, |state, cx| {
            state.set_search_highlight(highlight);
            let _ = match &target {
                SearchTarget::Node(id) => state.focus_search_node(id.as_str(), cw, ch, reduce),
                SearchTarget::Edge(id) => state.focus_edge_animated(id.as_str(), cw, ch, reduce),
            };
            cx.notify();
        });
        cx.notify();
    }

    pub(super) fn reveal_find_match(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(item) = self.find_matches.get(index).cloned() else {
            return;
        };
        let target_node = match &item.target {
            SearchTarget::Node(id) => id.clone(),
            SearchTarget::Edge(edge_id) => {
                let source = self
                    .core
                    .state
                    .read(cx)
                    .edges
                    .iter()
                    .find(|edge| edge.id == *edge_id)
                    .map(|edge| edge.source.clone());
                let Some(source) = source else {
                    return;
                };
                source
            }
        };
        self.find_active = index;
        let trunk_edge = match &item.target {
            SearchTarget::Edge(id) => Some(id.clone()),
            SearchTarget::Node(_) => None,
        };
        self.edit(cx, |state| {
            let needs_trunk = trunk_edge.as_ref().is_some_and(|id| {
                gpui_flow::edges::trunk_for_edge(state, id).is_some_and(|trunk| !trunk.expanded)
            });
            if needs_trunk {
                let ancestors = state.collapsed_boundary_ancestors(target_node.as_str());
                if ancestors.is_empty() {
                    if let Some(id) = &trunk_edge {
                        state.expand_trunk_for_edge(id);
                    }
                } else {
                    state.push_undo();
                    if let Some(id) = &trunk_edge
                        && let Some(trunk) = gpui_flow::edges::trunk_for_edge(state, id)
                    {
                        state.expanded_trunks.push(trunk.id);
                        state.expanded_trunks.sort();
                        state.expanded_trunks.dedup();
                        state
                            .expanded_trunks
                            .truncate(gpui_flow::MAX_EXPANDED_TRUNKS);
                    }
                    for ancestor in ancestors {
                        state.set_boundary_collapsed(ancestor.as_str(), false);
                    }
                }
            } else {
                state.expand_collapsed_ancestors(target_node.as_str());
            }
        });
        self.update_find_results(false, cx);
        let next = self
            .find_matches
            .iter()
            .position(|entry| entry.target == item.target)
            .unwrap_or(self.find_active);
        if next < self.find_matches.len() {
            self.focus_find_match(next, cx);
        }
    }

    pub(super) fn find_overlay(&self, cx: &mut Context<Self>) -> AnyElement {
        if !self.find_open {
            return div().into_any_element();
        }
        let t = flow_tokens(cx);
        let query = self.find_input.read(cx).value().to_string();
        let has_query = !query.trim().is_empty();
        let count_label = has_query.then(|| {
            if self.find_matches.is_empty() {
                "0 matches".to_owned()
            } else {
                let active = self.find_active.min(self.find_matches.len() - 1) + 1;
                format!("{active} / {}", self.find_matches.len())
            }
        });
        let canvas_w = self
            .core
            .state
            .read(cx)
            .canvas_size()
            .map_or(1100.0, |(w, _)| w);
        let top_offset = if self.focus {
            58.
        } else if canvas_w < 1200.0 {
            72.
        } else {
            16.
        };
        let mut overlay = v_flex()
            .id("find-overlay")
            .absolute()
            .right(px(16.))
            .top(px(top_offset))
            .w(px(332.))
            .occlude()
            .p_2()
            .gap_2()
            .rounded_xl()
            .border_1()
            .border_color(t.line)
            .bg(t.surface)
            .shadow_lg()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_1()
                    .child(
                        Icon::new(IconName::Search)
                            .size(px(13.))
                            .text_color(t.muted),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.find_input).small()),
                    )
                    .when_some(count_label, |el, label| {
                        el.child(
                            div()
                                .flex_shrink_0()
                                .px_1()
                                .text_size(px(10.))
                                .text_color(t.muted)
                                .child(label),
                        )
                    })
                    .child(find_icon_button(
                        "find-prev",
                        IconName::ChevronUp,
                        "Previous match",
                        cx,
                        |s, _, cx| s.step_find(-1, cx),
                    ))
                    .child(find_icon_button(
                        "find-next",
                        IconName::ChevronDown,
                        "Next match",
                        cx,
                        |s, _, cx| s.step_find(1, cx),
                    ))
                    .child(find_icon_button(
                        "find-close",
                        IconName::X,
                        "Close find",
                        cx,
                        |s, w, cx| s.close_find(w, cx),
                    )),
            );

        if has_query {
            let mut list = v_flex()
                .id("find-results")
                .gap(px(2.))
                .max_h(px(248.))
                .overflow_y_scroll();
            if self.find_matches.is_empty() {
                list = list.child(
                    div()
                        .px_2()
                        .py_3()
                        .text_xs()
                        .text_color(t.muted)
                        .child("No matching shapes, roles, or connectors."),
                );
            } else {
                let total = self.find_matches.len();
                let start = if total <= 6 {
                    0
                } else {
                    self.find_active.saturating_sub(2).min(total - 6)
                };
                let active = self.find_active.min(total - 1);
                for (index, item) in self.find_matches.iter().enumerate().skip(start).take(6) {
                    let selected = index == active;
                    let ink = if selected {
                        t.accent.mix_oklab(t.fg_strong, 0.5)
                    } else {
                        t.fg_strong
                    };
                    let title = item.title.clone();
                    let subtitle = item.subtitle.clone();
                    let badge = item.badge;
                    let mut row = h_flex()
                        .id(("find-hit", index))
                        .role(Role::Button)
                        .aria_label(title.clone())
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(if selected {
                            t.button_on
                        } else {
                            transparent_black()
                        })
                        .hover(move |el| {
                            if selected {
                                el.bg(t.button_on)
                            } else {
                                el.bg(t.button_hover)
                            }
                        })
                        .on_click(cx.listener(move |s, _, _, cx| s.focus_find_match(index, cx)))
                        .child(
                            div()
                                .flex_shrink_0()
                                .rounded_md()
                                .px(px(5.))
                                .py(px(1.))
                                .text_size(px(10.))
                                .bg(if selected { t.surface } else { t.pane })
                                .text_color(if selected { ink } else { t.muted })
                                .child(badge),
                        )
                        .child(
                            v_flex()
                                .min_w_0()
                                .flex_1()
                                .child(
                                    div()
                                        .truncate()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(ink)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_xs()
                                        .text_color(t.muted)
                                        .child(subtitle),
                                ),
                        );
                    if item.collapsed_proxy.is_some() {
                        let pill_hover = t.button_hover;
                        row = row.child(
                            div()
                                .id(("find-reveal", index))
                                .role(Role::Button)
                                .aria_label("Reveal match")
                                .flex_shrink_0()
                                .rounded_md()
                                .border_1()
                                .border_color(t.accent)
                                .bg(t.surface)
                                .px(px(6.))
                                .py(px(1.))
                                .text_size(px(10.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.accent.mix_oklab(t.fg_strong, 0.5))
                                .cursor_pointer()
                                .hover(move |el| el.bg(pill_hover))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    cx.stop_propagation();
                                    s.reveal_find_match(index, cx);
                                }))
                                .child("Reveal"),
                        );
                    }
                    list = list.child(row);
                }
            }
            overlay = overlay.child(list);
        }
        overlay.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{SearchMatch, SearchTarget, browser_taxonomy, build_highlight, query};
    use crate::spaces::architecture::formats::{self, card};
    use crate::spaces::architecture::stencils::Library;
    use gpui_flow::{FlowEdge, FlowPoint, FlowState};
    use serde_json::json;

    fn sample_state() -> FlowState {
        let graph = formats::parse(formats::SAMPLE).unwrap();
        FlowState::new(graph.nodes, graph.edges)
    }

    fn node_id(item: &SearchMatch) -> &str {
        match &item.target {
            SearchTarget::Node(id) => id.as_str(),
            SearchTarget::Edge(_) => panic!("expected node match"),
        }
    }

    #[test]
    fn meaning_based_search_matches_roles_tech_synonyms_ancestors_and_ties() {
        let state = sample_state();
        let lib = Library::new();

        let postgres = query(&state, &lib, "postgresql");
        let db = postgres
            .iter()
            .find(|item| item.title == "Orders")
            .expect("postgresql should find the Orders database");
        assert_eq!(db.badge, "Database");
        assert_eq!(node_id(db), "db");
        assert_eq!(db.subtitle, "PostgreSQL · in Storefront");

        let database = query(&state, &lib, "database");
        assert_eq!(database[0].title, "Orders");
        assert_eq!(database[0].badge, "Database");

        let external = query(&state, &lib, "external");
        assert_eq!(external.len(), 1);
        assert_eq!(external[0].title, "Payments");
        assert_eq!(external[0].badge, "External");
        assert_eq!(external[0].subtitle, "External system");

        let customer = query(&state, &lib, "customer");
        assert_eq!(customer[0].title, "Customer");

        let combined = query(&state, &lib, "storefront rust");
        assert_eq!(combined.len(), 1);
        assert_eq!(combined[0].title, "Orders API");
        assert_eq!(combined[0].subtitle, "Rust · in Storefront");

        let mut first = card("alpha-2", "Alpha", "rectangle");
        first.position = FlowPoint::new(200., 100.);
        let mut second = card("alpha-1", "Alpha", "rectangle");
        second.position = FlowPoint::new(50., 100.);
        let mut top = card("alpha-3", "Alpha", "rectangle");
        top.position = FlowPoint::new(300., 20.);
        let tied = FlowState::new(vec![first, second, top], vec![]);
        let ordered = query(&tied, &lib, "alpha");
        let ids: Vec<_> = ordered.iter().map(node_id).collect();
        assert_eq!(ids, ["alpha-3", "alpha-1", "alpha-2"]);

        assert!(query(&state, &lib, "zzzz-no-match").is_empty());
        assert!(query(&state, &lib, "   ").is_empty());

        let taxonomy = browser_taxonomy();
        assert_eq!(taxonomy["kinds"]["ContainerDb"]["badge"], json!("Database"));
        assert!(
            taxonomy["kinds"]["diamond"]["terms"]
                .as_array()
                .unwrap()
                .contains(&json!("decision"))
        );
        assert!(
            taxonomy["edgeTerms"]
                .as_array()
                .unwrap()
                .contains(&json!("connector"))
        );
    }

    #[test]
    fn connector_search_matches_labels_traits_endpoints_and_builds_highlight() {
        let state = sample_state();
        let lib = Library::new();

        let charges = query(&state, &lib, "charges");
        let edge = charges
            .iter()
            .find(|item| item.title == "Charges")
            .expect("charges should find the connector label");
        assert_eq!(edge.badge, "Link");
        assert_eq!(edge.subtitle, "Orders API → Payments");
        let edge_id = match &edge.target {
            SearchTarget::Edge(id) => id.clone(),
            SearchTarget::Node(_) => panic!("expected edge match"),
        };
        let active = charges
            .iter()
            .position(|item| item.target == edge.target)
            .unwrap();
        let highlight = build_highlight(&charges, active);
        assert!(highlight.is_active());
        assert!(highlight.matches_edge(&edge_id));
        assert_eq!(highlight.active_edge.as_ref(), Some(&edge_id));
        assert!(highlight.active_node.is_none());

        let endpoints = query(&state, &lib, "orders api payments");
        assert!(
            endpoints
                .iter()
                .any(|item| item.target == SearchTarget::Edge(edge_id.clone()))
        );

        let postgres = query(&state, &lib, "postgresql");
        let node_highlight = build_highlight(&postgres, 0);
        assert_eq!(
            node_highlight.active_node.as_ref().map(|id| id.as_str()),
            Some("db")
        );
        assert!(node_highlight.matches_node(&"db".into()));
        assert!(node_highlight.active_edge.is_none());

        let mut dashed_edge = FlowEdge::new("rel-dash", "a", "b");
        dashed_edge.label = Some("Notify".into());
        dashed_edge.dashed = true;
        let dashed = FlowState::new(
            vec![
                card("a", "Orders API", "rectangle"),
                card("b", "Payments", "rectangle"),
            ],
            vec![dashed_edge],
        );
        let dashed_hits = query(&dashed, &lib, "dashed");
        assert_eq!(dashed_hits.len(), 1);
        assert_eq!(dashed_hits[0].title, "Notify");
        assert_eq!(dashed_hits[0].badge, "Async link");
        assert_eq!(dashed_hits[0].subtitle, "Orders API → Payments");
        assert!(
            query(&dashed, &lib, "async")
                .iter()
                .any(|item| item.title == "Notify")
        );
    }

    #[test]
    fn collapsed_boundary_keeps_hidden_nodes_and_internal_edges_searchable_with_proxy() {
        let mut state = sample_state();
        assert!(state.toggle_boundary_collapse("shop"));
        let lib = Library::new();

        let hidden_node = query(&state, &lib, "postgres");
        let db = hidden_node
            .iter()
            .find(|item| item.title == "Orders")
            .expect("hidden database inside collapsed boundary should match");
        assert_eq!(
            db.collapsed_proxy.as_ref().map(|id| id.as_str()),
            Some("shop")
        );
        assert_eq!(db.subtitle, "PostgreSQL · in Storefront (collapsed)");

        let hidden_edge = query(&state, &lib, "sql");
        let link = hidden_edge
            .iter()
            .find(|item| item.title == "SQL")
            .expect("hidden internal connector should match");
        assert_eq!(
            link.collapsed_proxy.as_ref().map(|id| id.as_str()),
            Some("shop")
        );
        assert!(link.subtitle.contains("collapsed"));

        let mut hidden = FlowState::new(vec![card("secret", "Hidden thing", "rectangle")], vec![]);
        hidden.nodes[0].hidden = true;
        assert!(query(&hidden, &lib, "hidden").is_empty());
    }

    #[test]
    fn connector_search_matches_extra_labels_and_surfaces_them() {
        let lib = Library::new();
        let nodes = || {
            vec![
                card("a", "Orders API", "rectangle"),
                card("b", "Payments", "rectangle"),
            ]
        };
        let mut edge = FlowEdge::new("rel", "a", "b");
        edge.extra_labels = vec![
            gpui_flow::EdgeLabel::new("lbl-1", "1:N", 0.22),
            gpui_flow::EdgeLabel::new("lbl-2", "HTTPS", 0.78),
        ];
        let state = FlowState::new(nodes(), vec![edge.clone()]);
        let https = query(&state, &lib, "https");
        assert_eq!(https.len(), 1);
        assert_eq!(https[0].title, "1:N");
        assert_eq!(https[0].subtitle, "Orders API → Payments");
        assert_eq!(https[0].target, SearchTarget::Edge("rel".into()));
        let cardinality = query(&state, &lib, "1:n");
        assert_eq!(cardinality.len(), 1);
        assert_eq!(cardinality[0].title, "1:N");
        let combined = query(&state, &lib, "orders https");
        assert_eq!(combined.len(), 1);
        assert_eq!(combined[0].title, "1:N");

        edge.label = Some("Charges".into());
        let state = FlowState::new(nodes(), vec![edge]);
        let charges = query(&state, &lib, "charges");
        assert_eq!(charges.len(), 1);
        assert_eq!(charges[0].title, "Charges");
        assert_eq!(charges[0].subtitle, "Orders API → Payments · 1:N · HTTPS");
        for term in ["1:n", "https", "orders https"] {
            let hits = query(&state, &lib, term);
            assert_eq!(hits.len(), 1, "expected one connector for {term}");
            assert_eq!(hits[0].title, "Charges");
            assert!(hits[0].subtitle.contains("1:N"));
            assert!(hits[0].subtitle.contains("HTTPS"));
        }
    }

    #[test]
    fn collapsed_trunk_edges_search_as_bundled_and_reveal_through_the_trunk() {
        let lib = Library::new();
        let mut target = card("b", "Payments", "rectangle");
        target.position = FlowPoint::new(500., 0.);
        let state = FlowState::new(
            vec![card("a", "Orders API", "rectangle"), target],
            vec![
                FlowEdge::new("e1", "a", "b").label("Charges"),
                FlowEdge::new("e2", "a", "b").label("Refund"),
            ],
        );
        let trunk_id = gpui_flow::edges::detect_trunks(&state).remove(0).id;
        let bundled = query(&state, &lib, "refund");
        let hit = bundled
            .iter()
            .find(|item| item.title == "Refund")
            .expect("collapsed trunk member should match");
        assert_eq!(hit.badge, "Bundled");
        assert_eq!(hit.subtitle, "Orders API → Payments · In collapsed trunk");
        assert_eq!(
            hit.collapsed_proxy.as_ref().map(|id| id.as_str()),
            Some(trunk_id.as_str())
        );

        let mut expanded = state;
        assert!(expanded.toggle_trunk(trunk_id));
        let normal = query(&expanded, &lib, "refund");
        let hit = normal
            .iter()
            .find(|item| item.title == "Refund")
            .expect("expanded trunk member should match");
        assert_eq!(hit.badge, "Link");
        assert_eq!(hit.subtitle, "Orders API → Payments");
        assert!(hit.collapsed_proxy.is_none());
    }

    #[test]
    fn rich_labels_match_plain_text_and_strip_markup_in_results() {
        let lib = Library::new();
        let state = FlowState::new(
            vec![card("note", "**Payments** via `POST /orders`", "text")],
            vec![],
        );
        let payments = query(&state, &lib, "payments");
        assert_eq!(payments.len(), 1);
        assert_eq!(payments[0].title, "Payments via POST /orders");
        assert!(!payments[0].title.contains("**"));
        assert!(!payments[0].title.contains('`'));
        let post = query(&state, &lib, "post orders");
        assert_eq!(post.len(), 1);
        assert_eq!(post[0].title, "Payments via POST /orders");

        let mut group = card("group", "**Storefront**", "Boundary");
        group.position = FlowPoint::new(0., 0.);
        let mut child = card(
            "child",
            "`Orders` **API**\n*Rust*\nUses `POST /orders`",
            "Container",
        );
        child.parent_id = Some("group".into());
        child.position = FlowPoint::new(40., 60.);
        let state = FlowState::new(vec![group, child], vec![]);
        let storefront = query(&state, &lib, "storefront");
        assert_eq!(storefront[0].title, "Storefront");
        let rust = query(&state, &lib, "rust");
        let hit = rust
            .iter()
            .find(|item| item.title == "Orders API")
            .expect("rich C4 label should be searchable by technology");
        assert_eq!(hit.subtitle, "Rust · in Storefront");
        assert!(!hit.title.contains('`') && !hit.title.contains("**"));
        let orders = query(&state, &lib, "post");
        assert!(orders.iter().any(|item| item.title == "Orders API"));
    }

    #[test]
    fn semantic_roles_are_searchable_by_label_id_and_role_keyword() {
        let lib = Library::new();
        let nodes = vec![
            card("a", "Orders", "rectangle").semantic_role(gpui_flow::SemanticRole::Store),
            card("b", "Dispatch", "rectangle").semantic_role(gpui_flow::SemanticRole::Queue),
            card("c", "Stripe", "rectangle").semantic_role(gpui_flow::SemanticRole::External),
            card("d", "Failover", "rectangle").semantic_role(gpui_flow::SemanticRole::Risk),
        ];
        let state = FlowState::new(nodes, vec![]);
        for (term, title) in [
            ("risk", "Failover"),
            ("store", "Orders"),
            ("queue", "Dispatch"),
            ("external", "Stripe"),
            ("role", "Failover"),
        ] {
            let hits = query(&state, &lib, term);
            assert!(
                hits.iter().any(|item| item.title == title),
                "expected {term} to find {title}"
            );
        }
    }
}
