use super::*;
use gpui_kit::component::{Icon, tooltip::Tooltip};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct NavEntry {
    pub(super) page_id: String,
    pub(super) breadcrumbs: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NavMode {
    Drill,
    Breadcrumb(usize),
    Direct,
    Back,
    Forward,
    Up,
}

fn page_text_button(
    id: (&'static str, usize),
    label: &'static str,
    tip: &'static str,
    enabled: bool,
    t: subspace_framework::dashboard::Tokens,
    cx: &mut Context<Architecture>,
    click: impl Fn(&mut Architecture, &mut Window, &mut Context<Architecture>) + 'static,
) -> AnyElement {
    let mut button = div()
        .id(id)
        .role(Role::Button)
        .aria_label(tip)
        .flex()
        .items_center()
        .justify_center()
        .size(px(22.))
        .flex_shrink_0()
        .rounded_md()
        .text_size(px(12.))
        .text_color(if enabled {
            t.muted
        } else {
            t.muted.opacity(0.35)
        });
    if enabled {
        let hover = t.button_hover;
        button = button
            .cursor_pointer()
            .hover(move |el| el.bg(hover))
            .tooltip(move |w, cx| Tooltip::new(tip).build(w, cx))
            .on_click(cx.listener(move |s, _, w, cx| click(s, w, cx)));
    }
    button.child(label).into_any_element()
}

impl Architecture {
    pub(super) fn sync_active_page(&mut self, cx: &mut Context<Self>) {
        let graph = formats::document(self.core.state.read(cx));
        if let Some(page) = self
            .doc_pages
            .iter_mut()
            .find(|page| page.id == self.active_page_id)
        {
            page.graph = graph;
        }
    }

    pub(super) fn page_names(&self) -> HashMap<String, String> {
        self.doc_pages
            .iter()
            .map(|page| (page.id.clone(), page.name.clone()))
            .collect()
    }

    fn page_links_to(&self, source_page: &str, target_page: &str) -> bool {
        self.doc_pages
            .iter()
            .find(|page| page.id == source_page)
            .is_some_and(|page| {
                page.graph
                    .nodes
                    .iter()
                    .any(|node| node.link_page.as_deref() == Some(target_page))
            })
    }

    pub(super) fn switch_page(
        &mut self,
        target_id: &str,
        mode: NavMode,
        mut window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        let Some(target_index) = self.doc_pages.iter().position(|page| page.id == target_id) else {
            return;
        };
        let old_id = self.active_page_id.clone();
        if old_id == target_id {
            return;
        }
        self.commit_label(cx);
        self.discard_history_scrub(cx);
        self.history_open = false;
        self.history_renaming = None;
        self.stop_presentation_mode(None, cx);
        self.present_open = false;
        self.editing_slide_id = None;
        if self.layout_preview.is_some() || self.layout_open {
            self.discard_layout_preview(cx);
        }
        self.slash = None;
        self.branch = None;
        self.views_open = false;
        self.renaming_bookmark = None;
        self.pages_open = false;
        self.renaming_page = None;
        self.components_open = false;
        self.component_renaming = None;
        self.design_system_open = false;
        self.ds_status = None;
        if self.find_open {
            if let Some(w) = window.as_deref_mut() {
                self.close_find(w, cx);
            } else {
                self.find_open = false;
                self.clear_find_state(cx);
            }
        }
        let target = self.doc_pages[target_index].clone();
        self.sync_active_page(cx);
        let old_history = self
            .core
            .state
            .update(cx, |state, _| state.take_page_history());
        self.page_histories.insert(old_id.clone(), old_history);
        let prev_entry = NavEntry {
            page_id: old_id.clone(),
            breadcrumbs: self.breadcrumbs.clone(),
        };
        match mode {
            NavMode::Drill => {
                if let Some(index) = self.breadcrumbs.iter().position(|id| id == target_id) {
                    self.breadcrumbs.truncate(index + 1);
                } else {
                    self.breadcrumbs.push(target_id.to_owned());
                }
                self.nav_back.push(prev_entry);
                self.nav_forward.clear();
            }
            NavMode::Breadcrumb(index) => {
                if self
                    .breadcrumbs
                    .get(index)
                    .is_some_and(|id| id == target_id)
                {
                    self.breadcrumbs.truncate(index + 1);
                } else {
                    self.breadcrumbs.truncate(1);
                    self.breadcrumbs.push(target_id.to_owned());
                }
                self.nav_back.push(prev_entry);
                self.nav_forward.clear();
            }
            NavMode::Direct => {
                let root = self
                    .breadcrumbs
                    .first()
                    .cloned()
                    .unwrap_or_else(|| old_id.clone());
                if root != target_id && self.page_links_to(&root, target_id) {
                    self.breadcrumbs = vec![root, target_id.to_owned()];
                } else {
                    self.breadcrumbs = vec![target_id.to_owned()];
                }
                self.nav_back.push(prev_entry);
                self.nav_forward.clear();
            }
            NavMode::Back => {
                let restored = if self
                    .nav_back
                    .last()
                    .is_some_and(|entry| entry.page_id == target_id)
                {
                    self.nav_back.pop()
                } else if let Some(index) = self
                    .nav_back
                    .iter()
                    .rposition(|entry| entry.page_id == target_id)
                {
                    let entry = self.nav_back[index].clone();
                    self.nav_back.truncate(index);
                    Some(entry)
                } else {
                    None
                };
                self.breadcrumbs = match restored {
                    Some(entry) if !entry.breadcrumbs.is_empty() => entry.breadcrumbs,
                    _ => vec![target_id.to_owned()],
                };
                if self.breadcrumbs.last().map(String::as_str) != Some(target_id) {
                    self.breadcrumbs.push(target_id.to_owned());
                }
                self.nav_forward.push(prev_entry);
            }
            NavMode::Forward => {
                let restored = if self
                    .nav_forward
                    .last()
                    .is_some_and(|entry| entry.page_id == target_id)
                {
                    self.nav_forward.pop()
                } else if let Some(index) = self
                    .nav_forward
                    .iter()
                    .rposition(|entry| entry.page_id == target_id)
                {
                    let entry = self.nav_forward[index].clone();
                    self.nav_forward.truncate(index);
                    Some(entry)
                } else {
                    None
                };
                self.breadcrumbs = match restored {
                    Some(entry) if !entry.breadcrumbs.is_empty() => entry.breadcrumbs,
                    _ => vec![target_id.to_owned()],
                };
                if self.breadcrumbs.last().map(String::as_str) != Some(target_id) {
                    self.breadcrumbs.push(target_id.to_owned());
                }
                self.nav_back.push(prev_entry);
            }
            NavMode::Up => {
                if self.breadcrumbs.last().map(String::as_str) == Some(old_id.as_str()) {
                    self.breadcrumbs.pop();
                }
                if self.breadcrumbs.last().map(String::as_str) != Some(target_id) {
                    self.breadcrumbs.truncate(1);
                    self.breadcrumbs.push(target_id.to_owned());
                }
                self.nav_back.push(prev_entry);
                self.nav_forward.clear();
            }
        }
        let formats::DrawingPage { graph, .. } = target;
        let paper = graph.paper.unwrap_or_default();
        let style = graph.style;
        let design_system = graph.design_system;
        let target_tool_defaults = graph.tool_defaults;
        let bookmarks = graph.bookmarks;
        let expanded_trunks = graph.expanded_trunks;
        let layout_constraints = graph.layout_constraints;
        let presentation_frames = graph.presentation_frames;
        let components = graph.components;
        let versions = graph.versions;
        let viewport = graph.viewport;
        let nodes = graph.nodes;
        let edges = graph.edges;
        let history = self.page_histories.remove(target_id);
        self.core.state.update(cx, |state, cx| {
            state.open_document(nodes, edges, viewport);
            state.sync_boundary_collapse();
            state.paper = paper;
            state.style = style;
            state.design_system = design_system;
            state.tool_defaults = target_tool_defaults;
            state.bookmarks = bookmarks;
            state.set_expanded_trunks(expanded_trunks);
            state.set_layout_constraints(layout_constraints);
            state.presentation_frames = presentation_frames;
            state.set_components(components);
            state.set_version_snapshots(versions);
            if let Some(history) = history {
                state.restore_page_history(history);
            }
            cx.notify();
        });
        self.keep_tool = self.effective_tool_defaults(cx).sticky;
        self.defaults_menu_open = false;
        self.active_page_id = target_id.to_owned();
        self.refresh_dirty(cx);
        self.queue_recovery(cx);
        if let Some(w) = window {
            w.focus(&self.core.flow.focus_handle(cx), cx);
        }
        cx.notify();
    }

    pub(super) fn add_page(
        &mut self,
        name: String,
        switch: bool,
        link_nodes: Vec<SharedString>,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        self.discard_history_scrub(cx);
        self.history_open = false;
        self.history_renaming = None;
        let name = name.trim().to_owned();
        if !gpui_flow::is_valid_page_name(&name) {
            self.toast = format!(
                "Page names must be 1–{} characters.",
                gpui_flow::MAX_PAGE_NAME_LEN
            )
            .into();
            cx.notify();
            return;
        }
        if self.doc_pages.len() >= gpui_flow::MAX_PAGES {
            self.toast = format!("Page limit reached ({}).", gpui_flow::MAX_PAGES).into();
            cx.notify();
            return;
        }
        let mut n = 1usize;
        let id = loop {
            let candidate = format!("page-{n}");
            if !self.doc_pages.iter().any(|page| page.id == candidate) {
                break candidate;
            }
            n += 1;
        };
        let current_style = self.core.state.read(cx).active_visual_style();
        let current_design_system = self.core.state.read(cx).design_system.clone();
        let current_tool_defaults = self.core.state.read(cx).tool_defaults.clone();
        self.doc_pages.push(formats::DrawingPage {
            id: id.clone(),
            name: name.clone(),
            graph: formats::empty_page_document()
                .with_style(current_style)
                .with_design_system(current_design_system)
                .with_tool_defaults(current_tool_defaults),
        });
        self.sync_active_page(cx);
        let linked = !link_nodes.is_empty();
        if linked {
            let target: SharedString = id.clone().into();
            self.core.state.update(cx, |state, cx| {
                for node_id in &link_nodes {
                    let node_id = node_id.clone();
                    state.set_node_link_page(&node_id, Some(target.clone()));
                }
                cx.notify();
            });
            self.sync_active_page(cx);
        }
        if switch {
            self.switch_page(
                &id,
                if linked {
                    NavMode::Drill
                } else {
                    NavMode::Direct
                },
                window,
                cx,
            );
        } else {
            self.refresh_dirty(cx);
            self.queue_recovery(cx);
            cx.notify();
        }
        self.toast = format!("Added page “{name}”.").into();
    }

    pub(super) fn rename_page(&mut self, page_id: &str, new_name: String, cx: &mut Context<Self>) {
        let name = new_name.trim().to_owned();
        if !gpui_flow::is_valid_page_name(&name) {
            self.toast = format!(
                "Page names must be 1–{} characters.",
                gpui_flow::MAX_PAGE_NAME_LEN
            )
            .into();
            cx.notify();
            return;
        }
        let Some(page) = self.doc_pages.iter_mut().find(|page| page.id == page_id) else {
            return;
        };
        if page.name == name {
            return;
        }
        page.name = name;
        self.refresh_dirty(cx);
        self.queue_recovery(cx);
        cx.notify();
    }

    pub(super) fn reorder_page(&mut self, page_id: &str, delta: isize, cx: &mut Context<Self>) {
        let Some(index) = self.doc_pages.iter().position(|page| page.id == page_id) else {
            return;
        };
        let next = index as isize + delta;
        if next < 0 || next as usize >= self.doc_pages.len() || next as usize == index {
            return;
        }
        let page = self.doc_pages.remove(index);
        self.doc_pages.insert(next as usize, page);
        self.refresh_dirty(cx);
        self.queue_recovery(cx);
        cx.notify();
    }

    pub(super) fn delete_page(
        &mut self,
        page_id: &str,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        if self.doc_pages.len() <= 1 {
            self.toast = "A drawing needs at least one page.".into();
            cx.notify();
            return;
        }
        let Some(index) = self.doc_pages.iter().position(|page| page.id == page_id) else {
            return;
        };
        let was_active = self.active_page_id == page_id;
        self.doc_pages.remove(index);
        for page in &mut self.doc_pages {
            for node in &mut page.graph.nodes {
                if node.link_page.as_deref() == Some(page_id) {
                    node.link_page = None;
                }
            }
        }
        self.core.state.update(cx, |state, cx| {
            state.clear_links_to_page(page_id);
            cx.notify();
        });
        let prune_nav = |stack: &mut Vec<NavEntry>| {
            stack.retain(|entry| entry.page_id != page_id);
            for entry in stack.iter_mut() {
                entry.breadcrumbs.retain(|id| id != page_id);
                if entry.breadcrumbs.is_empty() {
                    entry.breadcrumbs.push(entry.page_id.clone());
                }
            }
        };
        self.page_histories.remove(page_id);
        prune_nav(&mut self.nav_back);
        prune_nav(&mut self.nav_forward);
        self.breadcrumbs.retain(|id| id != page_id);
        if self.renaming_page.as_deref() == Some(page_id) {
            self.renaming_page = None;
        }
        if was_active {
            let fallback = self.doc_pages[0].id.clone();
            self.switch_page(&fallback, NavMode::Direct, window, cx);
            self.page_histories.remove(page_id);
            prune_nav(&mut self.nav_back);
            prune_nav(&mut self.nav_forward);
            self.breadcrumbs.retain(|id| id != page_id);
            cx.notify();
        } else {
            self.sync_active_page(cx);
            self.refresh_dirty(cx);
            self.queue_recovery(cx);
            cx.notify();
        }
    }

    pub(super) fn navigate_back(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        let Some(target) = self.nav_back.last().map(|entry| entry.page_id.clone()) else {
            return;
        };
        self.switch_page(&target, NavMode::Back, window, cx);
    }

    pub(super) fn navigate_forward(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        let Some(target) = self.nav_forward.last().map(|entry| entry.page_id.clone()) else {
            return;
        };
        self.switch_page(&target, NavMode::Forward, window, cx);
    }

    pub(super) fn navigate_up(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        if self.breadcrumbs.len() < 2 {
            return;
        }
        let target = self.breadcrumbs[self.breadcrumbs.len() - 2].clone();
        self.switch_page(&target, NavMode::Up, window, cx);
    }

    pub(super) fn selected_link_target(&self, cx: &App) -> Option<SharedString> {
        let state = self.core.state.read(cx);
        let mut selected = state.nodes.iter().filter(|node| node.selected);
        let node = selected.next()?;
        if selected.next().is_some() {
            return None;
        }
        node.link_page.clone()
    }

    pub(super) fn drill_selected(
        &mut self,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(target) = self.selected_link_target(cx) else {
            return false;
        };
        self.switch_page(target.as_ref(), NavMode::Drill, window, cx);
        true
    }

    pub(super) fn unique_page_name(&self, base: &str) -> String {
        let base = base.trim();
        let base = if base.is_empty() {
            "Sub-page".to_owned()
        } else {
            base.chars()
                .map(|c| if c.is_control() { ' ' } else { c })
                .collect::<String>()
                .trim()
                .to_owned()
        };
        let mut candidate = base
            .chars()
            .take(gpui_flow::MAX_PAGE_NAME_LEN)
            .collect::<String>();
        if candidate.is_empty() {
            candidate = "Sub-page".to_owned();
        }
        let mut index = 2usize;
        while self.doc_pages.iter().any(|page| page.name == candidate) {
            let suffix = format!(" {index}");
            let room = gpui_flow::MAX_PAGE_NAME_LEN.saturating_sub(suffix.chars().count());
            let prefix: String = base.chars().take(room).collect();
            candidate = format!("{prefix}{suffix}");
            index += 1;
        }
        while candidate.chars().count() > gpui_flow::MAX_PAGE_NAME_LEN {
            candidate = candidate
                .chars()
                .take(gpui_flow::MAX_PAGE_NAME_LEN)
                .collect();
        }
        candidate
    }

    pub(super) fn commit_page_input(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let name = self.page_input.read(cx).value().trim().to_owned();
        if let Some(page_id) = self.renaming_page.take() {
            if !name.is_empty() {
                self.rename_page(&page_id, name, cx);
            }
        } else if !name.is_empty() {
            self.add_page(name, true, Vec::new(), Some(w), cx);
        }
        self.page_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        w.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn cancel_page_input(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.renaming_page.take().is_some() {
            self.page_input
                .update(cx, |input, cx| input.set_value("", w, cx));
            w.focus(&self.page_input.focus_handle(cx), cx);
            cx.notify();
            return;
        }
        self.pages_open = false;
        self.page_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        w.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn toggle_pages(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.discard_history_scrub(cx);
        if self.pages_open {
            self.close_pages(w, cx);
            return;
        }
        if self.layout_open || self.layout_preview.is_some() {
            self.discard_layout_preview(cx);
        }
        self.views_open = false;
        self.renaming_bookmark = None;
        self.components_open = false;
        self.component_renaming = None;
        self.present_open = false;
        self.editing_slide_id = None;
        self.design_system_open = false;
        self.ds_status = None;
        self.slash = None;
        self.branch = None;
        self.pages_open = true;
        self.renaming_page = None;
        self.page_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        w.focus(&self.page_input.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn close_pages(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.pages_open = false;
        self.renaming_page = None;
        self.page_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        w.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn breadcrumb_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.focus
            || self.presenting
            || (self.doc_pages.len() <= 1 && self.breadcrumbs.len() <= 1)
        {
            return None;
        }
        let t = flow_tokens(cx);
        let back_enabled = !self.nav_back.is_empty();
        let forward_enabled = !self.nav_forward.is_empty();
        let names = self.page_names();
        let mut bar = h_flex()
            .id("page-breadcrumbs")
            .absolute()
            .top(px(16.))
            .left(px(16.))
            .occlude()
            .h(px(32.))
            .items_center()
            .gap_1()
            .px(px(6.))
            .rounded_lg()
            .border_1()
            .border_color(t.line)
            .bg(t.surface)
            .shadow_md()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            );
        let mut back = div()
            .id("page-back")
            .role(Role::Button)
            .aria_label("Back page")
            .flex()
            .items_center()
            .justify_center()
            .size(px(24.))
            .flex_shrink_0()
            .rounded_md();
        if back_enabled {
            let hover = t.button_hover;
            back = back
                .cursor_pointer()
                .hover(move |el| el.bg(hover))
                .tooltip(move |w, cx| Tooltip::new("Back · ⌘[").build(w, cx))
                .on_click(cx.listener(|s, _, w, cx| s.navigate_back(Some(w), cx)));
        }
        bar =
            bar.child(
                back.child(Icon::new(IconName::ArrowLeft).size(px(13.)).text_color(
                    if back_enabled {
                        t.fg_strong
                    } else {
                        t.muted.opacity(0.4)
                    },
                )),
            );
        let mut forward = div()
            .id("page-forward")
            .role(Role::Button)
            .aria_label("Forward page")
            .flex()
            .items_center()
            .justify_center()
            .size(px(24.))
            .flex_shrink_0()
            .rounded_md();
        if forward_enabled {
            let hover = t.button_hover;
            forward = forward
                .cursor_pointer()
                .hover(move |el| el.bg(hover))
                .tooltip(move |w, cx| Tooltip::new("Forward · ⌘]").build(w, cx))
                .on_click(cx.listener(|s, _, w, cx| s.navigate_forward(Some(w), cx)));
        }
        bar = bar
            .child(
                forward.child(Icon::new(IconName::ArrowRight).size(px(13.)).text_color(
                    if forward_enabled {
                        t.fg_strong
                    } else {
                        t.muted.opacity(0.4)
                    },
                )),
            )
            .child(div().w(px(1.)).h(px(16.)).mx(px(2.)).bg(t.line));
        let len = self.breadcrumbs.len();
        for (index, id) in self.breadcrumbs.iter().enumerate() {
            if index > 0 {
                bar = bar.child(div().text_size(px(11.)).text_color(t.muted).child("›"));
            }
            let name = names.get(id).cloned().unwrap_or_else(|| id.clone());
            let last = index + 1 == len;
            let target_id = id.clone();
            let mut crumb = div()
                .id(("page-crumb", index))
                .role(Role::Button)
                .aria_label(format!("Go to {name}"))
                .px(px(4.))
                .h(px(22.))
                .flex()
                .items_center()
                .rounded_md()
                .text_xs()
                .max_w(px(150.))
                .min_w_0()
                .truncate()
                .child(name);
            if last {
                crumb = crumb
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.fg_strong);
            } else {
                let hover_bg = t.button_hover;
                let strong = t.fg_strong;
                crumb = crumb
                    .text_color(t.muted)
                    .cursor_pointer()
                    .hover(move |el| el.bg(hover_bg).text_color(strong))
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.switch_page(&target_id, NavMode::Breadcrumb(index), Some(w), cx);
                    }));
            }
            bar = bar.child(crumb);
        }
        Some(bar.into_any_element())
    }

    pub(super) fn pages_popover(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.pages_open {
            return None;
        }
        let t = flow_tokens(cx);
        let interactive = self.core.state.read(cx).interactive;
        let active_id = self.active_page_id.clone();
        let live_count = self.core.state.read(cx).nodes.len();
        let pages = self.doc_pages.clone();
        let renaming = self.renaming_page.is_some();
        let count = pages.len();
        let mut popover = v_flex()
            .id("pages-popover")
            .absolute()
            .bottom(px(56.))
            .left(px(16.))
            .w(px(292.))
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
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.fg_strong)
                            .child("Pages"),
                    )
                    .child(
                        div()
                            .rounded_md()
                            .border_1()
                            .border_color(t.line)
                            .px(px(5.))
                            .py(px(1.))
                            .text_size(px(10.))
                            .text_color(t.muted)
                            .child(format!("{count} / {}", gpui_flow::MAX_PAGES)),
                    ),
            );
        let mut list = v_flex()
            .id("pages-list")
            .gap(px(2.))
            .max_h(px(220.))
            .overflow_y_scroll();
        for (index, page) in pages.iter().enumerate() {
            let active = page.id == active_id;
            let node_count = if active {
                live_count
            } else {
                page.graph.nodes.len()
            };
            let name = page.name.clone();
            let page_id = page.id.clone();
            let main = h_flex()
                .id(("page-jump", index))
                .role(Role::Button)
                .aria_label(format!("Open page {name}"))
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_2()
                .px_1()
                .py_1()
                .rounded_md()
                .when(active, |el| el.bg(t.button_on))
                .cursor_pointer()
                .hover(move |el| el.bg(t.button_hover))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .when(active, |el| el.font_weight(FontWeight::SEMIBOLD))
                        .text_color(t.fg_strong)
                        .child(name),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .rounded_md()
                        .border_1()
                        .border_color(t.line)
                        .px(px(5.))
                        .py(px(1.))
                        .text_size(px(10.))
                        .text_color(t.muted)
                        .child(format!("{node_count}")),
                )
                .on_click(cx.listener(move |s, _, w, cx| {
                    if s.active_page_id != page_id {
                        s.switch_page(&page_id, NavMode::Direct, Some(w), cx);
                    }
                }));
            let mut row = h_flex().items_center().gap_1().rounded_md().child(main);
            if interactive {
                let up_id = page.id.clone();
                let down_id = page.id.clone();
                let rename_id = page.id.clone();
                let rename_name = page.name.clone();
                let delete_id = page.id.clone();
                let can_up = index > 0;
                let can_down = index + 1 < pages.len();
                row = row
                    .child(page_text_button(
                        ("page-up", index),
                        "↑",
                        "Move page up",
                        can_up,
                        t,
                        cx,
                        move |s, _, cx| s.reorder_page(&up_id, -1, cx),
                    ))
                    .child(page_text_button(
                        ("page-down", index),
                        "↓",
                        "Move page down",
                        can_down,
                        t,
                        cx,
                        move |s, _, cx| s.reorder_page(&down_id, 1, cx),
                    ))
                    .child(page_text_button(
                        ("page-rename", index),
                        "✎",
                        "Rename page",
                        true,
                        t,
                        cx,
                        move |s, w, cx| {
                            s.renaming_page = Some(rename_id.clone());
                            s.page_input.update(cx, |input, cx| {
                                input.set_value(rename_name.clone(), w, cx)
                            });
                            w.focus(&s.page_input.focus_handle(cx), cx);
                            cx.notify();
                        },
                    ))
                    .child(page_text_button(
                        ("page-delete", index),
                        "×",
                        "Delete page",
                        pages.len() > 1,
                        t,
                        cx,
                        move |s, w, cx| s.delete_page(&delete_id, Some(w), cx),
                    ));
            }
            list = list.child(row);
        }
        popover = popover.child(list);
        if interactive {
            let submit_label = if renaming { "Save" } else { "+ Add" };
            let at_limit = !renaming && pages.len() >= gpui_flow::MAX_PAGES;
            let mut submit = div()
                .id("page-submit")
                .role(Role::Button)
                .aria_label(submit_label)
                .flex()
                .items_center()
                .justify_center()
                .h(px(28.))
                .px(px(10.))
                .flex_shrink_0()
                .rounded_md()
                .border_1()
                .border_color(if at_limit { t.line } else { t.accent })
                .bg(if at_limit { t.pane } else { t.button_on })
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(if at_limit { t.muted } else { t.fg_strong })
                .child(submit_label);
            if !at_limit {
                let hover = t.button_hover;
                submit = submit
                    .cursor_pointer()
                    .hover(move |el| el.bg(hover))
                    .on_click(cx.listener(|s, _, w, cx| s.commit_page_input(w, cx)));
            }
            let mut row = h_flex()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(&self.page_input).small()),
                )
                .child(submit);
            if renaming {
                let hover = t.button_hover;
                let muted = t.muted;
                let line = t.line;
                row = row.child(
                    div()
                        .id("page-cancel")
                        .role(Role::Button)
                        .aria_label("Cancel rename")
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(28.))
                        .flex_shrink_0()
                        .rounded_md()
                        .border_1()
                        .border_color(line)
                        .cursor_pointer()
                        .hover(move |el| el.bg(hover))
                        .tooltip(move |w, cx| Tooltip::new("Cancel rename").build(w, cx))
                        .child(Icon::new(IconName::X).size(px(13.)).text_color(muted))
                        .on_click(cx.listener(|s, _, w, cx| s.cancel_page_input(w, cx))),
                );
            }
            popover = popover.child(row);
        }
        popover = popover.child(
            div()
                .text_size(px(10.))
                .text_color(t.muted)
                .child("Link shapes from the Inspector · ⌘↓ open · ⌘↑ up"),
        );
        Some(popover.into_any_element())
    }
}
