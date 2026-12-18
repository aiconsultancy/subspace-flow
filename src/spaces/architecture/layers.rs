use super::*;
use gpui_flow::LayerOrder;
use gpui_kit::component::{Colorize as _, Icon, tooltip::Tooltip};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LayerRow {
    pub id: SharedString,
    pub title: String,
    pub kind_badge: &'static str,
    pub depth: usize,
    pub is_boundary: bool,
    pub collapsed: bool,
    pub hidden: bool,
    pub user_hidden: bool,
    pub locked: bool,
    pub pinned: bool,
    pub isolated: bool,
    pub z_index: i32,
    pub context_only: bool,
}

fn layer_title(node: &FlowNode) -> String {
    let title = node.label.lines().next().unwrap_or("").trim();
    if title.is_empty() {
        node.id.to_string()
    } else {
        title.to_owned()
    }
}

fn layer_badge(k: &str, lib: &Library) -> &'static str {
    if let Some(badge) = search::KIND_SYNONYMS
        .iter()
        .find(|&&(key, _, _)| key == k)
        .map(|&(_, badge, _)| badge)
    {
        badge
    } else if lib.contains_key(k) {
        "Stencil"
    } else {
        "Shape"
    }
}

fn node_terms(state: &FlowState, lib: &Library, node: &FlowNode) -> (Vec<String>, Vec<String>) {
    let mut lines = node.label.lines();
    let raw_title = lines.next().unwrap_or("").trim().to_owned();
    let title = if raw_title.is_empty() {
        node.id.to_string()
    } else {
        raw_title
    };
    let tech = lines.next().unwrap_or("").trim().to_lowercase();
    let body = lines
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let k = formats::kind(node);
    let (badge, synonyms) = search::KIND_SYNONYMS
        .iter()
        .find(|&&(key, _, _)| key == k)
        .map(|&(_, badge, terms)| (badge, terms))
        .unwrap_or(("Shape", &[]));
    let mut content = vec![
        title.to_lowercase(),
        tech,
        body,
        k.to_lowercase(),
        badge.to_lowercase(),
        node.id.to_lowercase(),
    ];
    for term in synonyms {
        content.push((*term).to_owned());
    }
    if let Some(stencil) = lib.get(k) {
        content.push(stencil.asset.name.to_lowercase());
        content.push(stencil.asset.family.to_lowercase());
    }
    let mut states = Vec::new();
    if node.hidden || node.user_hidden {
        states.push("hidden".to_owned());
    }
    if !node.hidden {
        states.push("visible".to_owned());
    }
    if node.locked {
        states.push("locked".to_owned());
    }
    if !node.locked {
        states.push("unlocked".to_owned());
    }
    if node.pinned {
        states.push("pinned".to_owned());
    }
    if !node.pinned {
        states.push("unpinned".to_owned());
    }
    if state.isolated_layer.as_deref() == Some(node.id.as_str()) {
        states.push("isolated".to_owned());
    }
    if node.collapsed {
        states.push("collapsed".to_owned());
    }
    if k == "Boundary" {
        states.push("boundary".to_owned());
        states.push("group".to_owned());
    }
    if node.parent_id.is_none() {
        states.push("top-level".to_owned());
    }
    (content, states)
}

fn matches_tokens(tokens: &[String], content: &[String], states: &[String]) -> bool {
    tokens.iter().all(|token| {
        content.iter().any(|term| term.contains(token.as_str()))
            || states.iter().any(|term| term.starts_with(token.as_str()))
    })
}

struct LayerTree<'a> {
    state: &'a FlowState,
    lib: &'a Library,
    children: HashMap<Option<String>, Vec<usize>>,
    included: Vec<bool>,
    matched: Vec<bool>,
    visited: Vec<bool>,
    rows: Vec<LayerRow>,
}

impl LayerTree<'_> {
    fn visit(&mut self, index: usize, depth: usize) {
        if depth >= 32 || self.visited[index] || !self.included[index] {
            return;
        }
        self.visited[index] = true;
        let node = &self.state.nodes[index];
        let is_boundary = formats::kind(node) == "Boundary";
        self.rows.push(LayerRow {
            id: node.id.clone(),
            title: layer_title(node),
            kind_badge: layer_badge(formats::kind(node), self.lib),
            depth,
            is_boundary,
            collapsed: node.collapsed,
            hidden: node.hidden,
            user_hidden: node.user_hidden,
            locked: node.locked,
            pinned: node.pinned,
            isolated: self.state.isolated_layer.as_deref() == Some(node.id.as_str()),
            z_index: node.z_index,
            context_only: !self.matched[index],
        });
        let kids = self
            .children
            .get(&Some(node.id.to_string()))
            .cloned()
            .unwrap_or_default();
        for kid in kids {
            self.visit(kid, depth + 1);
        }
    }
}

/// Build the hierarchical, depth-first layer tree ordered frontmost-first at
/// every sibling level and filtered by the searchable layer query.
pub(crate) fn list_layers(state: &FlowState, lib: &Library, raw_query: &str) -> Vec<LayerRow> {
    let tokens: Vec<String> = raw_query
        .split_whitespace()
        .map(str::to_lowercase)
        .collect();
    let filtering = !tokens.is_empty();
    let mut children: HashMap<Option<String>, Vec<usize>> = HashMap::new();
    for (index, node) in state.nodes.iter().enumerate() {
        let parent = node
            .parent_id
            .as_ref()
            .filter(|pid| {
                state
                    .nodes
                    .iter()
                    .any(|p| p.id == **pid && formats::kind(p) == "Boundary")
            })
            .map(|pid| pid.to_string());
        children.entry(parent).or_default().push(index);
    }
    for indices in children.values_mut() {
        indices.sort_by(|&a, &b| {
            state.nodes[b]
                .z_index
                .cmp(&state.nodes[a].z_index)
                .then_with(|| a.cmp(&b))
        });
    }
    let mut roots = children.remove(&None).unwrap_or_default();
    roots.sort_by(|&a, &b| {
        let a_boundary = formats::kind(&state.nodes[a]) == "Boundary";
        let b_boundary = formats::kind(&state.nodes[b]) == "Boundary";
        a_boundary
            .cmp(&b_boundary)
            .then_with(|| state.nodes[b].z_index.cmp(&state.nodes[a].z_index))
            .then_with(|| a.cmp(&b))
    });

    let mut matched = vec![true; state.nodes.len()];
    let mut included = vec![true; state.nodes.len()];
    if filtering {
        matched.fill(false);
        included.fill(false);
        for (index, node) in state.nodes.iter().enumerate() {
            let (content, states) = node_terms(state, lib, node);
            if matches_tokens(&tokens, &content, &states) {
                matched[index] = true;
                included[index] = true;
            }
        }
        for index in 0..state.nodes.len() {
            if !matched[index] {
                continue;
            }
            let mut cursor = state.nodes[index].parent_id.clone();
            let mut seen: HashSet<SharedString> = HashSet::new();
            seen.insert(state.nodes[index].id.clone());
            let mut steps = 0;
            while let Some(parent_id) = cursor {
                if steps >= 32 || !seen.insert(parent_id.clone()) {
                    break;
                }
                steps += 1;
                let Some(parent_index) = state.nodes.iter().position(|n| n.id == parent_id) else {
                    break;
                };
                included[parent_index] = true;
                cursor = state.nodes[parent_index].parent_id.clone();
            }
        }
    }

    let mut tree = LayerTree {
        state,
        lib,
        children,
        included,
        matched,
        visited: vec![false; state.nodes.len()],
        rows: Vec::new(),
    };
    for root in roots {
        tree.visit(root, 0);
    }
    tree.rows
}

fn layer_icon_button(
    id: impl Into<gpui_kit::ElementId>,
    icon: IconName,
    label: &'static str,
    active: bool,
    disabled: bool,
    cx: &mut Context<Architecture>,
    on_click: impl Fn(&mut Architecture, &mut Window, &mut Context<Architecture>) + 'static,
) -> AnyElement {
    let t = flow_tokens(cx);
    let hover = t.button_hover;
    let ink = if disabled {
        t.muted.opacity(0.45)
    } else if active {
        t.accent.mix_oklab(t.fg_strong, 0.5)
    } else {
        t.muted
    };
    let bg = if active && !disabled {
        t.button_on
    } else {
        transparent_black()
    };
    let border = if active && !disabled {
        t.accent
    } else {
        transparent_black()
    };
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .flex()
        .items_center()
        .justify_center()
        .size(px(22.))
        .flex_shrink_0()
        .rounded_md()
        .border_1()
        .border_color(border)
        .bg(bg)
        .when(disabled, |el| el.opacity(0.45))
        .cursor_pointer()
        .when(!disabled, |el| el.hover(move |el| el.bg(hover)))
        .tooltip(move |w, cx| Tooltip::new(label).build(w, cx))
        .child(Icon::new(icon).size(px(12.)).text_color(ink))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |this, _, w, cx| {
            cx.stop_propagation();
            if !disabled {
                on_click(this, w, cx);
            }
        }))
        .into_any_element()
}

fn layer_order_button(
    order: LayerOrder,
    locked: bool,
    node_id: String,
    cx: &mut Context<Architecture>,
) -> AnyElement {
    let (id, icon, label, tip) = match order {
        LayerOrder::Back => (
            "layer-order-back",
            IconName::ArrowDownToLine,
            "Back",
            "Send to back",
        ),
        LayerOrder::Backward => (
            "layer-order-down",
            IconName::ChevronDown,
            "Down",
            "Move backward",
        ),
        LayerOrder::Forward => ("layer-order-up", IconName::ChevronUp, "Up", "Move forward"),
        LayerOrder::Front => (
            "layer-order-front",
            IconName::ArrowUpToLine,
            "Front",
            "Bring to front",
        ),
    };
    let t = flow_tokens(cx);
    let hover = t.button_hover;
    let ink = if locked { t.muted.opacity(0.45) } else { t.fg };
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(tip)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(3.))
        .flex_1()
        .h(px(24.))
        .rounded_md()
        .border_1()
        .border_color(t.line)
        .bg(t.pane)
        .when(locked, |el| el.opacity(0.45))
        .cursor_pointer()
        .when(!locked, |el| el.hover(move |el| el.bg(hover)))
        .tooltip(move |w, cx| Tooltip::new(tip).build(w, cx))
        .child(Icon::new(icon).size(px(11.)).text_color(ink))
        .child(div().text_size(px(10.)).text_color(ink).child(label))
        .on_click(cx.listener(move |s, _, _, cx| {
            cx.stop_propagation();
            if !locked {
                let id = node_id.clone();
                s.edit(cx, |st| {
                    st.reorder_layer(&id, order);
                });
            }
        }))
        .into_any_element()
}

fn layer_parent_chip(
    id: impl Into<gpui_kit::ElementId>,
    name: impl Into<SharedString>,
    active: bool,
    locked: bool,
    cx: &mut Context<Architecture>,
    on_click: impl Fn(&mut Architecture, &mut Context<Architecture>) + 'static,
) -> AnyElement {
    let t = flow_tokens(cx);
    let name: SharedString = name.into();
    let hover = t.button_hover;
    let ink = if locked {
        t.muted.opacity(0.45)
    } else if active {
        t.accent.mix_oklab(t.fg_strong, 0.5)
    } else {
        t.fg
    };
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(name.clone())
        .max_w(px(118.))
        .truncate()
        .px(px(6.))
        .py(px(2.))
        .rounded_md()
        .border_1()
        .border_color(if active && !locked { t.accent } else { t.line })
        .bg(if active && !locked {
            t.button_on
        } else {
            t.pane
        })
        .when(locked, |el| el.opacity(0.45))
        .cursor_pointer()
        .when(!locked, |el| el.hover(move |el| el.bg(hover)))
        .text_size(px(10.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .child(name)
        .on_click(cx.listener(move |s, _, _, cx| {
            cx.stop_propagation();
            if !locked {
                on_click(s, cx);
            }
        }))
        .into_any_element()
}

impl Architecture {
    pub(super) fn toggle_layers(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        self.discard_history_scrub(cx);
        if self.layout_open || self.layout_preview.is_some() {
            self.discard_layout_preview(cx);
        }
        self.views_open = false;
        self.renaming_bookmark = None;
        self.pages_open = false;
        self.renaming_page = None;
        self.components_open = false;
        self.component_renaming = None;
        self.present_open = false;
        self.editing_slide_id = None;
        self.design_system_open = false;
        self.ds_status = None;
        self.slash = None;
        self.branch = None;
        if self.layers_open {
            self.layers_open = false;
            self.layers_needs_focus = false;
            if let Some(window) = window {
                window.focus(&self.core.flow.focus_handle(cx), cx);
            }
            cx.notify();
            return;
        }
        if let Some(id) = self
            .core
            .state
            .read(cx)
            .nodes
            .iter()
            .find(|n| n.selected)
            .map(|n| n.id.clone())
        {
            self.layers_selected = Some(id);
        }
        self.layers_open = true;
        match window {
            Some(window) => {
                self.layers_needs_focus = false;
                window.focus(&self.layers_input.focus_handle(cx), cx);
            }
            None => {
                self.layers_needs_focus = true;
            }
        }
        cx.notify();
    }

    pub(super) fn close_layers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.layers_open = false;
        self.layers_needs_focus = false;
        window.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn clear_layers_state(&mut self, cx: &mut Context<Self>) {
        self.layers_open = false;
        self.layers_needs_focus = false;
        self.layers_clear_pending = true;
        self.layers_selected = None;
        self.core.state.update(cx, |state, cx| {
            state.clear_isolated_layer();
            cx.notify();
        });
        cx.notify();
    }

    fn select_layer_row(&mut self, id: SharedString, hidden: bool, cx: &mut Context<Self>) {
        self.layers_selected = Some(id.clone());
        if !hidden {
            let (cw, ch) = self
                .core
                .state
                .read(cx)
                .canvas_size()
                .unwrap_or((1100., 700.));
            let reduce = cx.reduce_motion();
            self.core.state.update(cx, |state, cx| {
                for node in &mut state.nodes {
                    node.selected = node.id == id;
                }
                for edge in &mut state.edges {
                    edge.selected = false;
                }
                let _ = state.focus_search_node(id.as_str(), cw, ch, reduce);
                cx.notify();
            });
        }
        cx.notify();
    }

    pub(super) fn layers_overlay(&self, cx: &mut Context<Self>) -> AnyElement {
        if !self.layers_open || self.focus || self.presenting {
            return div().into_any_element();
        }
        let t = flow_tokens(cx);
        let query = self.layers_input.read(cx).value().to_string();
        let (rows, total, isolated_title, selected, boundaries) = {
            let state = self.core.state.read(cx);
            let lib = self.library.borrow();
            let rows = list_layers(state, &lib, &query);
            let isolated_title = state
                .isolated_layer
                .as_ref()
                .and_then(|id| state.get_node(id))
                .map(layer_title);
            let selected_id = self
                .layers_selected
                .clone()
                .filter(|id| state.nodes.iter().any(|n| n.id == *id))
                .or_else(|| {
                    state
                        .nodes
                        .iter()
                        .find(|n| n.selected)
                        .map(|n| n.id.clone())
                });
            let selected = selected_id.as_ref().and_then(|id| {
                state
                    .get_node(id)
                    .map(|n| (id.clone(), layer_title(n), n.locked, n.parent_id.clone()))
            });
            let mut boundaries: Vec<(SharedString, String)> = state
                .nodes
                .iter()
                .filter(|n| formats::kind(n) == "Boundary")
                .map(|n| (n.id.clone(), layer_title(n)))
                .collect();
            boundaries.sort_by(|a, b| {
                let za = state.get_node(&a.0).map_or(0, |n| n.z_index);
                let zb = state.get_node(&b.0).map_or(0, |n| n.z_index);
                zb.cmp(&za).then_with(|| a.0.cmp(&b.0))
            });
            let boundaries = if let Some((id, _, _, _)) = &selected {
                boundaries
                    .into_iter()
                    .filter(|(bid, _)| {
                        bid != id
                            && !state.is_ancestor(id.as_str(), bid.as_str())
                            && state.node_parent_depth(bid.as_str()) < 32
                    })
                    .collect()
            } else {
                Vec::new()
            };
            (
                rows,
                state.nodes.len(),
                isolated_title,
                selected,
                boundaries,
            )
        };

        let mut overlay = v_flex()
            .id("layers-overlay")
            .absolute()
            .left(px(16.))
            .top(px(72.))
            .w(px(308.))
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
                    .justify_between()
                    .gap_2()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.fg_strong)
                                    .child("Layers"),
                            )
                            .child(
                                div()
                                    .rounded_full()
                                    .bg(t.pane)
                                    .border_1()
                                    .border_color(t.line)
                                    .px(px(6.))
                                    .py(px(1.))
                                    .text_size(px(10.))
                                    .text_color(t.muted)
                                    .child(total.to_string()),
                            ),
                    )
                    .child(layer_icon_button(
                        "layers-close",
                        IconName::X,
                        "Close layers",
                        false,
                        false,
                        cx,
                        |s, w, cx| s.close_layers(w, cx),
                    )),
            );

        if let Some(title) = isolated_title {
            let banner_hover = t.button_hover;
            overlay = overlay.child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px(px(8.))
                    .py(px(5.))
                    .rounded_md()
                    .border_1()
                    .border_color(t.accent.opacity(0.55))
                    .bg(t.button_on)
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .text_size(px(10.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.accent.mix_oklab(t.fg_strong, 0.5))
                            .child(format!("Isolated: {title}")),
                    )
                    .child(
                        div()
                            .id("layers-show-all")
                            .role(Role::Button)
                            .aria_label("Show all layers")
                            .flex_shrink_0()
                            .rounded_md()
                            .px(px(6.))
                            .py(px(1.))
                            .text_size(px(10.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.fg_strong)
                            .cursor_pointer()
                            .hover(move |el| el.bg(banner_hover))
                            .on_click(cx.listener(|s, _, _, cx| {
                                cx.stop_propagation();
                                s.core.state.update(cx, |state, cx| {
                                    state.clear_isolated_layer();
                                    cx.notify();
                                });
                                cx.notify();
                            }))
                            .child("Show all"),
                    ),
            );
        }

        overlay = overlay.child(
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
                        .child(Input::new(&self.layers_input).small()),
                ),
        );

        let selected_id = selected.as_ref().map(|(id, _, _, _)| id.clone());
        let mut list = v_flex()
            .id("layers-list")
            .gap(px(1.))
            .max_h(px(310.))
            .overflow_y_scroll();
        if rows.is_empty() {
            list = list.child(
                div()
                    .px_2()
                    .py_3()
                    .text_xs()
                    .text_color(t.muted)
                    .child("No matching layers."),
            );
        } else {
            for (index, row) in rows.iter().enumerate() {
                let row_selected = selected_id.as_deref() == Some(row.id.as_str());
                let row_ink = if row.hidden {
                    t.muted
                } else if row_selected {
                    t.accent.mix_oklab(t.fg_strong, 0.45)
                } else {
                    t.fg_strong
                };
                let mut hints = Vec::new();
                if row.user_hidden {
                    hints.push("Hidden");
                } else if row.hidden {
                    hints.push("Collapsed");
                }
                if row.locked {
                    hints.push("Locked");
                }
                if row.pinned {
                    hints.push("Pinned");
                }
                if row.context_only {
                    hints.push("Context");
                }
                let hints = hints.join(" · ");
                let row_id = row.id.clone();
                let hidden = row.hidden;
                let vis_id = row.id.to_string();
                let lock_id = row.id.to_string();
                let pin_id = row.id.to_string();
                let isolate_id = row.id.to_string();
                let vis_icon = if row.user_hidden {
                    IconName::EyeOff
                } else {
                    IconName::Eye
                };
                let lock_icon = if row.locked {
                    IconName::Lock
                } else {
                    IconName::LockOpen
                };
                list = list.child(
                    h_flex()
                        .id(("layer-row", index))
                        .role(Role::Button)
                        .aria_label(row.title.clone())
                        .items_center()
                        .gap_1()
                        .pl(px(6. + row.depth as f32 * 14.))
                        .pr(px(4.))
                        .py(px(3.))
                        .rounded_md()
                        .cursor_pointer()
                        .bg(if row_selected {
                            t.button_on
                        } else {
                            transparent_black()
                        })
                        .hover(move |el| {
                            if row_selected {
                                el.bg(t.button_on)
                            } else {
                                el.bg(t.button_hover)
                            }
                        })
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.select_layer_row(row_id.clone(), hidden, cx);
                        }))
                        .child(
                            div()
                                .flex_shrink_0()
                                .rounded_md()
                                .px(px(4.))
                                .py(px(1.))
                                .text_size(px(9.))
                                .bg(if row_selected { t.surface } else { t.pane })
                                .text_color(if row_selected { row_ink } else { t.muted })
                                .child(row.kind_badge),
                        )
                        .child(
                            v_flex()
                                .min_w_0()
                                .flex_1()
                                .child(
                                    div()
                                        .truncate()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(row_ink)
                                        .child(row.title.clone()),
                                )
                                .when(!hints.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .truncate()
                                            .text_size(px(9.))
                                            .text_color(t.muted)
                                            .child(hints),
                                    )
                                }),
                        )
                        .child(layer_icon_button(
                            ("layer-visibility", index),
                            vis_icon,
                            "Toggle layer visibility",
                            row.user_hidden,
                            false,
                            cx,
                            move |s, _, cx| {
                                let id = vis_id.clone();
                                s.edit(cx, |state| {
                                    state.toggle_node_user_hidden(&id);
                                });
                            },
                        ))
                        .child(layer_icon_button(
                            ("layer-lock", index),
                            lock_icon,
                            "Toggle layer lock",
                            row.locked,
                            false,
                            cx,
                            move |s, _, cx| {
                                let id = lock_id.clone();
                                s.edit(cx, |state| {
                                    state.toggle_node_locked(&id);
                                });
                            },
                        ))
                        .child(layer_icon_button(
                            ("layer-pin", index),
                            IconName::Pin,
                            "Toggle layout pin",
                            row.pinned,
                            row.locked,
                            cx,
                            move |s, _, cx| {
                                let id = pin_id.clone();
                                s.edit(cx, |state| {
                                    state.toggle_node_pinned(&id);
                                });
                            },
                        ))
                        .child(layer_icon_button(
                            ("layer-isolate", index),
                            IconName::Crosshair,
                            "Isolate layer",
                            row.isolated,
                            row.hidden,
                            cx,
                            move |s, _, cx| {
                                let id = isolate_id.clone();
                                s.core.state.update(cx, |state, cx| {
                                    state.toggle_isolated_layer(&id);
                                    cx.notify();
                                });
                                cx.notify();
                            },
                        )),
                );
            }
        }
        overlay = overlay.child(list);

        if let Some((id, title, locked, parent_id)) = selected {
            let node_id = id.to_string();
            let mut footer = v_flex()
                .gap_1p5()
                .pt_2()
                .border_t_1()
                .border_color(t.line)
                .child(
                    h_flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .truncate()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.fg_strong)
                                .child(title),
                        )
                        .when(locked, |el| {
                            el.child(
                                h_flex()
                                    .items_center()
                                    .gap_1()
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .bg(t.button_on)
                                    .border_1()
                                    .border_color(t.line)
                                    .px(px(6.))
                                    .py(px(1.))
                                    .child(
                                        Icon::new(IconName::Lock).size(px(9.)).text_color(t.muted),
                                    )
                                    .child(
                                        div().text_size(px(9.)).text_color(t.muted).child("Locked"),
                                    ),
                            )
                        }),
                );

            let mut order_row = h_flex().items_center().gap_1().child(
                div()
                    .w(px(42.))
                    .flex_shrink_0()
                    .text_size(px(10.))
                    .text_color(t.muted)
                    .child("Order"),
            );
            for order in [
                LayerOrder::Back,
                LayerOrder::Backward,
                LayerOrder::Forward,
                LayerOrder::Front,
            ] {
                order_row = order_row.child(layer_order_button(order, locked, node_id.clone(), cx));
            }
            footer = footer.child(order_row);

            let top_active = parent_id.is_none();
            let top_id = node_id.clone();
            let mut chips = h_flex().min_w_0().flex_1().flex_wrap().gap_1();
            chips = chips.child(layer_parent_chip(
                "layer-parent-top",
                "Top level",
                top_active,
                locked,
                cx,
                move |s, cx| {
                    let id = top_id.clone();
                    s.edit(cx, |state| {
                        state.reparent_node(&id, None);
                    });
                },
            ));
            for (index, (boundary_id, boundary_title)) in boundaries.into_iter().enumerate() {
                let active = parent_id
                    .as_ref()
                    .is_some_and(|current| current == &boundary_id);
                let child_id = node_id.clone();
                let parent = boundary_id.to_string();
                chips = chips.child(layer_parent_chip(
                    ("layer-parent", index),
                    boundary_title,
                    active,
                    locked,
                    cx,
                    move |s, cx| {
                        let id = child_id.clone();
                        let parent = parent.clone();
                        s.edit(cx, |state| {
                            state.reparent_node(&id, Some(parent.as_str()));
                        });
                    },
                ));
            }
            footer = footer.child(
                h_flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .w(px(42.))
                            .flex_shrink_0()
                            .text_size(px(10.))
                            .text_color(t.muted)
                            .child("Parent"),
                    )
                    .child(chips),
            );
            overlay = overlay.child(footer);
        }

        overlay.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{layer_title, list_layers};
    use crate::spaces::architecture::{
        FlowState,
        formats::{card, kind},
        stencils::Library,
    };
    use gpui_flow::{FlowNode, FlowPoint};

    fn hidden_card(id: &str, label: &str, kind: &str) -> FlowNode {
        let mut node = card(id, label, kind);
        node.user_hidden = true;
        node.hidden = true;
        node
    }

    fn sample() -> FlowState {
        let mut outer = card("outer", "Storefront", "Boundary").size(500., 360.);
        outer.position = FlowPoint::new(0., 0.);
        outer.z_index = -4;
        let mut inner = card("inner", "Core services", "Boundary").size(260., 200.);
        inner.parent_id = Some("outer".into());
        inner.position = FlowPoint::new(30., 40.);
        inner.z_index = -2;
        let mut b = card("b", "Edge gateway", "rectangle");
        b.parent_id = Some("outer".into());
        b.z_index = 1;
        let mut a = card("a", "Orders API", "rectangle");
        a.parent_id = Some("inner".into());
        a.z_index = 3;
        let mut db = card("db", "Orders\nPostgreSQL", "SystemDb");
        db.parent_id = Some("inner".into());
        db.z_index = 2;
        let mut front = card("front", "Loose front", "rectangle");
        front.z_index = 6;
        let mut back = card("back", "Loose back", "diamond");
        back.z_index = 1;
        let mut tie = card("tie", "Loose tie", "ellipse");
        tie.z_index = 1;
        FlowState::new(vec![outer, inner, b, a, db, front, back, tie], vec![])
    }

    #[test]
    fn tree_orders_siblings_by_z_descending_and_nests_boundaries() {
        let state = sample();
        let lib = Library::new();
        let rows = list_layers(&state, &lib, "");
        let order: Vec<_> = rows
            .iter()
            .map(|row| (row.id.as_str(), row.depth))
            .collect();
        assert_eq!(
            order,
            vec![
                ("front", 0),
                ("back", 0),
                ("tie", 0),
                ("outer", 0),
                ("b", 1),
                ("inner", 1),
                ("a", 2),
                ("db", 2),
            ]
        );
        assert!(rows.iter().all(|row| !row.context_only));
        let outer = rows.iter().find(|row| row.id == "outer").unwrap();
        assert!(outer.is_boundary && outer.z_index == -4);
        let inner = rows.iter().find(|row| row.id == "inner").unwrap();
        assert!(inner.is_boundary && inner.depth == 1);
        assert_eq!(
            rows.iter().find(|row| row.id == "db").unwrap().kind_badge,
            "Database"
        );
    }

    #[test]
    fn filter_matches_meaning_status_and_keeps_ancestor_context() {
        let mut state = sample();
        let lib = Library::new();

        let database = list_layers(&state, &lib, "database");
        let ids: Vec<_> = database
            .iter()
            .map(|row| (row.id.as_str(), row.depth, row.context_only))
            .collect();
        assert_eq!(
            ids,
            vec![("outer", 0, true), ("inner", 1, true), ("db", 2, false)]
        );

        assert!(state.set_node_locked("b", true));
        let locked = list_layers(&state, &lib, "locked");
        let ids: Vec<_> = locked
            .iter()
            .map(|row| (row.id.as_str(), row.context_only, row.locked))
            .collect();
        assert_eq!(ids, vec![("outer", true, false), ("b", false, true)]);

        assert!(state.set_node_user_hidden("a", true));
        let hidden = list_layers(&state, &lib, "hidden");
        let ids: Vec<_> = hidden
            .iter()
            .map(|row| {
                (
                    row.id.as_str(),
                    row.context_only,
                    row.hidden,
                    row.user_hidden,
                )
            })
            .collect();
        assert_eq!(
            ids,
            vec![
                ("outer", true, false, false),
                ("inner", true, false, false),
                ("a", false, true, true),
            ]
        );

        state.set_isolated_layer(Some("inner".into()));
        let isolated = list_layers(&state, &lib, "isolated");
        let ids: Vec<_> = isolated
            .iter()
            .map(|row| (row.id.as_str(), row.context_only, row.isolated))
            .collect();
        assert_eq!(ids, vec![("outer", true, false), ("inner", false, true)]);

        let unlocked = list_layers(&state, &lib, "unlocked");
        assert!(unlocked.iter().any(|row| row.id == "a"));
        assert!(!unlocked.iter().any(|row| row.id == "b"));

        assert!(state.set_node_pinned("a", true));
        let pinned = list_layers(&state, &lib, "pinned");
        assert!(pinned.iter().any(|row| row.id == "a" && row.pinned));
        assert!(!pinned.iter().any(|row| row.id == "b"));

        let none = list_layers(&state, &lib, "no-such-layer");
        assert!(none.is_empty());
    }

    #[test]
    fn collapsed_boundary_matches_state_and_title_falls_back_to_id() {
        let mut folded = card("folded", "", "Boundary");
        folded.collapsed = true;
        let mut hidden = hidden_card("hidden-child", "Noted", "text");
        hidden.parent_id = Some("folded".into());
        let state = FlowState::new(vec![folded, hidden], vec![]);
        let lib = Library::new();
        let rows = list_layers(&state, &lib, "collapsed");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "folded");
        assert!(rows[0].collapsed);
        assert_eq!(rows[0].title, "folded");
        assert_eq!(layer_title(&state.nodes[0]), "folded");
        let hidden_rows = list_layers(&state, &lib, "hidden");
        assert!(
            hidden_rows
                .iter()
                .any(|row| row.id == "hidden-child" && row.user_hidden)
        );
        assert!(
            hidden_rows
                .iter()
                .any(|row| row.id == "folded" && row.context_only)
        );
        assert!(kind(&state.nodes[0]) == "Boundary");
    }
}
