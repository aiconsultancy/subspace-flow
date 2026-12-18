mod bookmarks;
mod branches;
pub(crate) mod brush;
mod canvas_file;
mod cloud;
mod components;
pub(crate) mod defaults_store;
mod design_system;
mod direct;
pub(crate) use direct::{CYCLE, Direction, change_shape};
pub(crate) mod eraser;
mod files;
pub(crate) mod formats;
mod history;
pub(crate) mod ink;
pub(crate) mod insertion;
mod inspector;
pub(crate) mod layers;
mod layout_picker;
pub(crate) mod mcp;
#[cfg(test)]
mod mcp_evaluation;
pub(crate) mod notes;
mod pages;
pub(crate) mod paint;
pub(crate) mod palette;
mod presentation;
pub(crate) mod radial;
mod recent;
pub(crate) mod recognition;
mod recovery;
pub(crate) mod search;
pub(crate) mod slash;
pub(crate) mod stencils;
pub(crate) mod task_tray;
#[cfg(test)]
mod tests;
pub(crate) mod tools;
use super::builder::document;
use crate::flow_space::{
    FlowSpaceCore, STANDARD_KEYS, edge_actions, flow_tokens, sidebar_footer_toast, sidebar_heading,
    sidebar_panel, tb,
};
use crate::sketch;
use formats::{C4, SAMPLE, VISIO, arrange, card, connector, kind};
use gpui_flow::{FlowNode, FlowPoint, FlowState, VisualStyle};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    component::{
        Sizable as _, h_flex,
        input::{Input, InputEvent, InputState, Textarea, TextareaState},
        v_flex,
    },
    *,
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use stencils::Library;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp, settings::BoardSettings};
use subspace_framework::lucide::IconName;

pub const ID: &str = "architecture";
#[derive(Clone, Copy, PartialEq)]
enum Pane {
    C4,
    Visio,
    Icons,
    Packs,
    Source,
}
pub(super) enum LabelTarget {
    Node(SharedString),
    Note(SharedString),
    Edge {
        id: SharedString,
        target: gpui_flow::EdgeLabelTarget,
        /// When `Some(t)`, submitting non-empty text appends a brand-new extra label at `t`
        /// (cancelling or submitting empty discards without polluting undo!).
        create_at_t: Option<f32>,
    },
}
pub struct Architecture {
    file_input: Option<WeakEntity<InputState>>,
    recent: recent::History,
    recovery: recovery::Recovery,
    file: canvas_file::Session,
    paint_channel: palette::Channel,
    show_style: bool,
    show_frame: bool,
    show_text: bool,
    copied_style: Option<brush::Appearance>,
    branch: Option<branches::Branch>,
    pen: Vec<FlowPoint>,
    pen_samples: Vec<gpui_flow::ink::StrokeSample>,
    pen_start: Option<std::time::Instant>,
    force_pressure: Option<f32>,
    pause: recognition::Pause,
    inline: Entity<InputState>,
    note: Entity<TextareaState>,
    editing: Option<LabelTarget>,
    draft_text: Option<FlowNode>,
    keep_tool: bool,
    workspace_defaults: gpui_flow::ToolDefaults,
    defaults_menu_open: bool,
    space_pan: bool,
    tool: &'static str,
    drag: Option<(FlowPoint, FlowPoint)>,
    empty_sketch: bool,
    show_library: bool,
    core: FlowSpaceCore,
    library: Rc<RefCell<Library>>,
    pane: Pane,
    label: Entity<TextareaState>,
    port_input: Entity<InputState>,
    port_role: gpui_flow::HandleType,
    port_side: gpui_flow::HandlePosition,
    port_renaming: Option<(SharedString, gpui_flow::HandleType, SharedString)>,
    pointer: Option<Point<Pixels>>,
    slash: Option<slash::SlashState>,
    slash_input: Entity<InputState>,
    radial: Option<radial::RadialMenu>,
    views_open: bool,
    bookmark_input: Entity<InputState>,
    renaming_bookmark: Option<String>,
    find_input: Entity<InputState>,
    find_open: bool,
    find_needs_focus: bool,
    find_clear_pending: bool,
    find_matches: Vec<search::SearchMatch>,
    find_active: usize,
    layers_open: bool,
    layers_needs_focus: bool,
    layers_clear_pending: bool,
    layers_input: Entity<InputState>,
    layers_selected: Option<SharedString>,
    layout_open: bool,
    layout_preview: Option<layout_picker::LayoutPreviewSession>,
    target: Option<(bool, SharedString, SharedString)>,
    search: Entity<InputState>,
    source: Entity<TextareaState>,
    pending_source: Option<String>,
    page: usize,
    toast: SharedString,
    installing: bool,
    installed: bool,
    packs: Vec<&'static str>,
    index: Vec<String>,
    refresh: bool,
    request: u64,
    properties: bool,
    focus: bool,
    dock_revealed: bool,
    focus_panels: Option<(bool, bool)>,
    doc_pages: Vec<formats::DrawingPage>,
    active_page_id: String,
    page_histories: HashMap<String, gpui_flow::PageHistory>,
    nav_back: Vec<pages::NavEntry>,
    nav_forward: Vec<pages::NavEntry>,
    breadcrumbs: Vec<String>,
    pages_open: bool,
    page_input: Entity<InputState>,
    renaming_page: Option<String>,
    components_open: bool,
    component_renaming: Option<String>,
    component_input: Entity<InputState>,
    design_system_open: bool,
    ds_selected_role: gpui_flow::SemanticRole,
    ds_status: Option<String>,
    history_open: bool,
    history_scrub: Option<history::HistoryScrubSession>,
    history_input: Entity<InputState>,
    history_renaming: Option<String>,
    history_status: Option<String>,
    present_open: bool,
    presenting: bool,
    present_panels: Option<(bool, bool)>,
    editing_slide_id: Option<String>,
    slide_title_input: Entity<InputState>,
    slide_notes_input: Entity<InputState>,
    slide_progressive: bool,
}

#[derive(Clone)]
struct ShapeDrag {
    key: String,
    name: String,
}
impl Render for ShapeDrag {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = flow_tokens(cx);
        div()
            .rounded_md()
            .px_3()
            .py_2()
            .bg(t.pane)
            .text_color(t.fg_strong)
            .border_1()
            .border_color(t.accent)
            .text_sm()
            .child(self.name.clone())
    }
}

pub(super) const FRAME_BAR_BACKGROUNDS: [(&str, gpui_flow::FrameBackground); 3] = [
    ("Tint", gpui_flow::FrameBackground::Tinted),
    ("Solid", gpui_flow::FrameBackground::Solid),
    ("None", gpui_flow::FrameBackground::None),
];
pub(super) const FRAME_BAR_TITLES: [(&str, gpui_flow::FrameTitleStyle); 4] = [
    ("Inline", gpui_flow::FrameTitleStyle::Inline),
    ("Banner", gpui_flow::FrameTitleStyle::Banner),
    ("Pill", gpui_flow::FrameTitleStyle::Pill),
    ("Hide", gpui_flow::FrameTitleStyle::Hidden),
];
pub(super) const FRAME_BAR_PADDINGS: [(&str, u16); 3] = [("12", 12), ("24", 24), ("40", 40)];
pub(super) const FRAME_BAR_REFLOWS: [(&str, gpui_flow::FrameReflow); 4] = [
    ("Free", gpui_flow::FrameReflow::None),
    ("Row", gpui_flow::FrameReflow::Row),
    ("Col", gpui_flow::FrameReflow::Column),
    ("Grid", gpui_flow::FrameReflow::Grid),
];
pub(super) const FRAME_INSPECTOR_BACKGROUNDS: [(&str, gpui_flow::FrameBackground); 3] = [
    ("Tinted", gpui_flow::FrameBackground::Tinted),
    ("Solid", gpui_flow::FrameBackground::Solid),
    ("None", gpui_flow::FrameBackground::None),
];
pub(super) const FRAME_INSPECTOR_TITLES: [(&str, gpui_flow::FrameTitleStyle); 4] = [
    ("Inline", gpui_flow::FrameTitleStyle::Inline),
    ("Banner", gpui_flow::FrameTitleStyle::Banner),
    ("Pill", gpui_flow::FrameTitleStyle::Pill),
    ("Hidden", gpui_flow::FrameTitleStyle::Hidden),
];
pub(super) const FRAME_INSPECTOR_PADDINGS: [(&str, u16); 5] =
    [("0", 0), ("12", 12), ("24", 24), ("36", 36), ("48", 48)];
pub(super) const FRAME_INSPECTOR_GAPS: [(&str, u16); 3] = [("20", 20), ("40", 40), ("64", 64)];
pub(super) const FRAME_INSPECTOR_REFLOWS: [(&str, gpui_flow::FrameReflow); 4] = [
    ("Free", gpui_flow::FrameReflow::None),
    ("Row", gpui_flow::FrameReflow::Row),
    ("Column", gpui_flow::FrameReflow::Column),
    ("Grid", gpui_flow::FrameReflow::Grid),
];

pub(super) fn frame_chip_width(label: &str) -> f32 {
    (label.chars().count() as f32 * 5.2 + 12.0).max(26.0)
}

fn target(s: &FlowState) -> Option<(bool, SharedString, SharedString)> {
    if let Some(n) = s.nodes.iter().find(|n| n.selected) {
        return Some((true, n.id.clone(), n.label.clone()));
    }
    s.edges
        .iter()
        .find(|e| e.selected)
        .map(|e| (false, e.id.clone(), e.label.clone().unwrap_or_default()))
}
fn fit(s: &mut FlowState) {
    fit_with_focus(s, false);
}
fn fit_with_focus(s: &mut FlowState, focus: bool) {
    let (w, h) = s.canvas_size().unwrap_or((920., 600.));
    let dock = if focus { 20_f32 } else { 68_f32 }.min(h / 3.);
    s.fit_view(44., w, h - dock);
    s.viewport.y += dock;
}
/// Edge-reveal hysteresis for the focus-mode tool dock.
pub(super) fn reveal_dock(currently_revealed: bool, canvas_y: f32, has_tray: bool) -> bool {
    if currently_revealed {
        let stay_open = if has_tray { 122.0 } else { 76.0 };
        (0.0..=stay_open).contains(&canvas_y)
    } else {
        (0.0..=18.0).contains(&canvas_y)
    }
}

pub(super) fn reveal_dock_with_defaults(
    currently_revealed: bool,
    canvas_y: f32,
    has_tray: bool,
    defaults_open: bool,
) -> bool {
    if defaults_open {
        return reveal_dock(false, canvas_y, has_tray)
            || (currently_revealed && (0.0..=260.0).contains(&canvas_y));
    }
    reveal_dock(currently_revealed, canvas_y, has_tray)
}
/// Restore the panels saved on entering focus mode, leaving current state when none exist.
pub(super) fn restore_focus_panels(
    current: (bool, bool),
    saved: Option<(bool, bool)>,
) -> (bool, bool) {
    saved.unwrap_or(current)
}
fn insert(s: &mut FlowState, n: FlowNode) {
    insert_toward(s, n, direct::Direction::Right);
}
fn insert_toward(s: &mut FlowState, mut n: FlowNode, direction: direct::Direction) {
    if !s.interactive {
        return;
    }
    let (w, h) = s.canvas_size().unwrap_or((920., 600.));
    let (nw, nh) = n.dimensions();
    let p = placement(s, &n, s.nodes.iter().find(|n| n.selected), direction);
    n.position = p;
    place(s, n);
    let (x, y) = s.viewport.flow_to_screen(p);
    let mut view = s.viewport;
    view.x += x.clamp(16., (w - nw * view.zoom - 16.).max(16.)) - x;
    view.y += y.clamp(84., (h - nh * view.zoom - 48.).max(84.)) - y;
    s.set_viewport(view);
}

pub(crate) fn placement(
    s: &FlowState,
    n: &FlowNode,
    source: Option<&FlowNode>,
    direction: Direction,
) -> FlowPoint {
    let (nw, nh) = n.dimensions();
    let origin = source.map_or_else(
        || {
            let (w, h) = s.canvas_size().unwrap_or((920., 600.));
            let mid = s.viewport.screen_to_flow(w / 2., h / 2.);
            FlowPoint::new(mid.x - nw / 2., mid.y - nh / 2.)
        },
        |old| {
            let (x, y) = (old.position.x, old.position.y);
            let (ow, oh) = old.dimensions();
            match direction {
                direct::Direction::Right => FlowPoint::new(x + ow + 64., y),
                direct::Direction::Left => FlowPoint::new(x - nw - 64., y),
                direct::Direction::Up => FlowPoint::new(x, y - nh - 64.),
                direct::Direction::Down => FlowPoint::new(x, y + oh + 64.),
            }
        },
    );
    let mut p = origin;
    for _ in 0..=s.nodes.len() {
        let Some(hit) = s.nodes.iter().find(|a| {
            let (aw, ah) = a.dimensions();
            a.id != n.id
                && a.z_index >= 0
                && p.x < a.position.x + aw + 12.
                && p.x + nw + 12. > a.position.x
                && p.y < a.position.y + ah + 12.
                && p.y + nh + 12. > a.position.y
        }) else {
            break;
        };
        match direction {
            direct::Direction::Up | direct::Direction::Down => {
                p.x = hit.position.x + hit.dimensions().0 + 32.
            }
            _ => p.y = hit.position.y + hit.dimensions().1 + 32.,
        }
    }
    p
}
fn place(s: &mut FlowState, mut n: FlowNode) {
    if !s.nodes.is_empty() && s.style == VisualStyle::Clean {
        n.sketch = sketch::active(s);
    }
    s.push_undo();
    for a in &mut s.nodes {
        a.selected = false;
    }
    for e in &mut s.edges {
        e.selected = false;
    }
    n.selected = true;
    s.nodes.push(n);
    s.rebuild_lookup();
}
#[derive(Clone, Copy)]
pub(super) enum TextStyleChange {
    Font(gpui_flow::TextFont),
    Size(gpui_flow::TextSize),
    Align(gpui_flow::TextAlign),
    ToggleBold,
    ToggleItalic,
}
impl Architecture {
    fn set_focus(&mut self, on: bool, w: Option<&mut Window>, cx: &mut Context<Self>) {
        self.show_text = false;
        self.defaults_menu_open = false;
        if on {
            self.stop_presentation_mode(None, cx);
            self.present_open = false;
            self.editing_slide_id = None;
            self.design_system_open = false;
            self.ds_status = None;
        }
        if on && (self.layout_open || self.layout_preview.is_some()) {
            self.discard_layout_preview(cx);
        }
        if self.focus == on {
            return;
        }
        if on {
            self.views_open = false;
            self.renaming_bookmark = None;
            self.pages_open = false;
            self.renaming_page = None;
            self.components_open = false;
            self.component_renaming = None;
            self.design_system_open = false;
            self.ds_status = None;
            self.layers_open = false;
            self.layers_needs_focus = false;
            self.focus_panels = Some((self.show_library, self.properties));
            self.focus = true;
            self.dock_revealed = false;
            self.show_library = false;
            self.properties = false;
        } else {
            self.focus = false;
            self.dock_revealed = false;
            let restored = restore_focus_panels(
                (self.show_library, self.properties),
                self.focus_panels.take(),
            );
            self.show_library = restored.0;
            self.properties = restored.1;
        }
        if let Some(w) = w {
            w.focus(&self.core.flow.focus_handle(cx), cx);
        }
        cx.notify();
    }
    fn filter(&mut self, cx: &App) {
        let lib = self.library.borrow();
        let query = self.search.read(cx).value().to_lowercase();
        let mut entries: Vec<_> = lib
            .iter()
            .filter(|(_, s)| {
                let tag = format!("{} {}", s.asset.family, s.asset.name).to_lowercase();
                query.split_whitespace().all(|q| tag.contains(q))
            })
            .collect();
        entries.sort_by_key(|(_, s)| (&s.asset.family, &s.asset.name));
        self.index = entries.into_iter().map(|(id, _)| id.clone()).collect();
        self.page = 0;
    }
    fn edit(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut FlowState)) {
        if self.history_scrub.is_some() {
            self.discard_history_scrub(cx);
        }
        self.core.state.update(cx, |s, cx| {
            if s.interactive {
                f(s);
                s.sync_component_overrides();
                cx.notify();
            }
        });
        if self.find_open {
            self.update_find_results(false, cx);
        }
        cx.notify();
    }
    pub(super) fn apply_text_style_change(
        &mut self,
        ids: Vec<SharedString>,
        change: TextStyleChange,
        cx: &mut Context<Self>,
    ) {
        self.edit(cx, |st| {
            let current: Vec<(SharedString, gpui_flow::TextStyle)> = ids
                .iter()
                .filter_map(|id| {
                    st.nodes
                        .iter()
                        .find(|n| n.id == *id)
                        .filter(|n| notes::editable(n))
                        .map(|n| (n.id.clone(), n.text_style))
                })
                .collect();
            if current.is_empty() {
                return;
            }
            let all_bold = current.iter().all(|(_, style)| style.bold);
            let all_italic = current.iter().all(|(_, style)| style.italic);
            let updates: Vec<(SharedString, gpui_flow::TextStyle)> = current
                .into_iter()
                .filter_map(|(id, style)| {
                    let mut next = style;
                    match change {
                        TextStyleChange::Font(font) => next.font = font,
                        TextStyleChange::Size(size) => next.size = size,
                        TextStyleChange::Align(align) => next.align = align,
                        TextStyleChange::ToggleBold => next.bold = !all_bold,
                        TextStyleChange::ToggleItalic => next.italic = !all_italic,
                    }
                    (next != style).then_some((id, next))
                })
                .collect();
            if updates.is_empty() {
                return;
            }
            st.push_undo();
            let doc_style = st.active_visual_style();
            for (id, style) in updates {
                if let Some(node) = st.nodes.iter_mut().find(|n| n.id == id) {
                    node.text_style = style;
                    if kind(node) == "text" {
                        notes::fit_for(node, doc_style);
                    }
                }
            }
        });
    }
    pub(super) fn toggle_text_emphasis(
        &mut self,
        bold: bool,
        italic: bool,
        cx: &mut Context<Self>,
    ) {
        self.edit(cx, |st| {
            if st.toggle_selected_text_emphasis(bold, italic) {
                let doc_style = st.active_visual_style();
                for node in st
                    .nodes
                    .iter_mut()
                    .filter(|n| n.selected && kind(n) == "text")
                {
                    notes::fit_for(node, doc_style);
                }
            }
        });
    }
    fn commit_port_input(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let text = self.port_input.read(cx).value().trim().to_owned();
        let renaming = self.port_renaming.clone();
        if let Some((node_id, role, old_id)) = renaming {
            if !text.is_empty() && text != old_id.as_ref() {
                let new_id: SharedString = text.into();
                self.edit(cx, |st| {
                    st.rename_node_port(&node_id, role, old_id.as_str(), new_id);
                });
            }
        } else if !text.is_empty()
            && let Some(node_id) = self.core.state.read(cx).selected_node_id()
        {
            let role = self.port_role;
            let side = self.port_side;
            let id: SharedString = text.into();
            self.edit(cx, |st| {
                st.add_node_port(&node_id, id, role, side);
            });
        }
        self.port_renaming = None;
        self.port_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        w.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }
    fn cancel_port_input(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.port_renaming = None;
        self.port_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        w.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }
    fn replace(
        &mut self,
        graph: document::Document,
        assets: Library,
        native: bool,
        cx: &mut Context<Self>,
    ) {
        self.discard_history_scrub(cx);
        self.discard_layout_preview(cx);
        self.stop_presentation_mode(None, cx);
        self.show_style = false;
        self.show_frame = false;
        self.show_text = false;
        self.present_open = false;
        self.editing_slide_id = None;
        self.design_system_open = false;
        self.ds_status = None;
        if !self.core.state.read(cx).interactive {
            self.toast = "Unlock the drawing to make changes.".into();
            return;
        }
        self.slash = None;
        self.views_open = false;
        self.renaming_bookmark = None;
        self.port_renaming = None;
        self.pages_open = false;
        self.renaming_page = None;
        self.components_open = false;
        self.component_renaming = None;
        self.doc_pages = vec![formats::DrawingPage {
            id: formats::DEFAULT_PAGE_ID.to_owned(),
            name: formats::DEFAULT_PAGE_NAME.to_owned(),
            graph: formats::empty_page_document(),
        }];
        self.active_page_id = formats::DEFAULT_PAGE_ID.to_owned();
        self.page_histories.clear();
        self.nav_back.clear();
        self.nav_forward.clear();
        self.breadcrumbs = vec![self.active_page_id.clone()];
        self.clear_find_state(cx);
        self.clear_layers_state(cx);
        self.library.borrow_mut().extend(assets);
        self.filter(cx);
        let focus = self.focus;
        let presentation_frames = graph.presentation_frames;
        let components = graph.components;
        let style = graph.style;
        let design_system = graph.design_system.clone();
        let tool_defaults = graph.tool_defaults.clone();
        let versions = graph.versions;
        self.edit(cx, |s| {
            s.push_document_undo();
            s.set_nodes(graph.nodes);
            s.set_edges(graph.edges);
            s.paper = graph.paper.unwrap_or_default();
            s.style = style;
            s.design_system = design_system;
            s.tool_defaults = tool_defaults;
            s.set_expanded_trunks(graph.expanded_trunks);
            s.set_layout_constraints(graph.layout_constraints);
            s.presentation_frames = presentation_frames;
            s.set_components(components);
            s.set_version_snapshots(versions);
            if native {
                s.viewport = graph.viewport;
            } else {
                fit_with_focus(s, focus);
            }
        });
        self.keep_tool = self.effective_tool_defaults(cx).sticky;
        self.defaults_menu_open = false;
        self.toast = if native {
            "Drawing opened."
        } else {
            "Converted to editable objects. Layout and styling may differ. Undo to restore."
        }
        .into();
    }
    fn set_paper(&mut self, next: gpui_flow::Paper, cx: &mut Context<Self>) {
        if self.core.state.read(cx).paper == next {
            return;
        }
        self.edit(cx, |s| {
            s.push_undo();
            s.paper = next;
        });
    }
    pub(crate) fn active_style(&self, cx: &Context<Self>) -> VisualStyle {
        self.core.state.read(cx).active_visual_style()
    }
    pub(super) fn set_visual_style(&mut self, style: VisualStyle, cx: &mut Context<Self>) {
        self.empty_sketch = false;
        self.edit(cx, |s| {
            if s.set_visual_style(style) {
                let next = s.active_visual_style();
                for node in &mut s.nodes {
                    if kind(node) == "text" {
                        notes::grow_for(node, next);
                    }
                }
            }
        });
    }
    fn apply_label(&mut self, cx: &mut Context<Self>) {
        let Some((node, id, previous)) = self.target.clone() else {
            return;
        };
        let text = self.label.read(cx).value();
        if text == previous {
            return;
        }
        let doc_style = self.active_style(cx);
        self.edit(cx, |s| {
            s.push_undo();
            if node {
                if let Some(n) = s.get_node_mut(&id)
                    && !n.locked
                {
                    n.label = text;
                    notes::fit_for(n, doc_style);
                }
            } else {
                s.set_edge_label(&id, (!text.is_empty()).then_some(text));
            }
        });
    }
    fn group(&mut self, cx: &mut Context<Self>) {
        let result = self.core.state.update(cx, |s, cx| {
            cx.notify();
            let selected: Vec<_> = s.nodes.iter().filter(|n| n.selected && !n.hidden).collect();
            if let [n] = selected.as_slice()
                && kind(n) == "Boundary"
            {
                let id = n.id.clone();
                return s
                    .ungroup(&id)
                    .then_some("Ungrouped. The objects are still selected.");
            }
            let mut frame = card(&s.unique_id("group"), "Boundary", "Boundary");
            frame.sketch = s.style == VisualStyle::Clean && sketch::active(s);
            s.group_selected(frame)
                .then_some("Drag the boundary header to move its contents.")
        });
        self.toast = result
            .unwrap_or("Select two or more objects in the same parent, or one group to ungroup.")
            .into();
        cx.notify();
    }
    fn button(
        id: &'static str,
        name: impl Into<SharedString>,
        active: bool,
        cx: &mut Context<Self>,
        click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let name: SharedString = name.into();
        let t = flow_tokens(cx);
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(name.clone())
            .focusable()
            .tab_stop(true)
            .cursor_pointer()
            .rounded_md()
            .px_2()
            .py_1()
            .text_xs()
            .text_color(if active { t.fg_strong } else { t.fg })
            .border_1()
            .border_color(if active { t.accent } else { t.line })
            .focus_visible(|s| s.border_color(t.fg_strong))
            .bg(if active { t.button_on } else { t.pane })
            .hover(|s| s.bg(t.button_hover))
            .on_click(cx.listener(move |this, _, w, cx| click(this, w, cx)))
            .child(name)
            .into_any_element()
    }
    fn chip(
        id: String,
        name: impl Into<SharedString>,
        width: f32,
        active: bool,
        cx: &mut Context<Self>,
        click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let name: SharedString = name.into();
        let t = flow_tokens(cx);
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(name.clone())
            .focusable()
            .tab_stop(true)
            .cursor_pointer()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .w(px(width))
            .h(px(24.))
            .rounded_md()
            .text_size(px(10.0))
            .text_color(if active { t.fg_strong } else { t.fg })
            .border_1()
            .border_color(if active { t.accent } else { t.line })
            .focus_visible(|s| s.border_color(t.fg_strong))
            .bg(if active { t.button_on } else { t.pane })
            .hover(|s| s.bg(t.button_hover))
            .on_click(cx.listener(move |this, _, w, cx| click(this, w, cx)))
            .child(name)
            .into_any_element()
    }
    fn palette(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = flow_tokens(cx);
        let mut side = sidebar_panel(
            if self.pane == Pane::Source {
                340.
            } else {
                256.
            },
            true,
            &t,
        )
        .flex_shrink_0()
        .child(sidebar_heading(
            if self.pane == Pane::Source {
                "Source editor"
            } else {
                "Shapes"
            },
            true,
            &t,
        ))
        .child(
            h_flex().gap_1().children(
                [
                    ("C4", Pane::C4),
                    ("Visio", Pane::Visio),
                    ("Library", Pane::Icons),
                    ("Packs", Pane::Packs),
                ]
                .map(|(name, pane)| {
                    Self::button(name, name, self.pane == pane, cx, move |s, _, cx| {
                        s.pane = pane;
                        cx.notify();
                    })
                }),
            ),
        );
        if self.pane == Pane::C4 || self.pane == Pane::Packs {
            side = side
                .child(sidebar_heading("Cloud examples", false, &t))
                .child(h_flex().gap_1().children(["AWS", "Azure"].map(|provider| {
                    Self::button(provider, provider, false, cx, move |s, _, cx| {
                        s.open_example(provider, cx)
                    })
                })));
            if self.pane == Pane::C4 {
                side = side.child(sidebar_heading("C4 shapes", false, &t));
            }
        }
        if self.pane == Pane::Packs {
            let cloud = if self.installed {
                "✓ Cloud · 17 libraries"
            } else {
                "↓ Cloud · 17 libraries · 33 MB"
            };
            let help = "Select a pack to install it. Select an installed pack to browse. Visio needs libvisio.";
            let packs = stencils::PACKS
                .iter()
                .map(|pack| {
                    let installed = self.packs.contains(&pack.key);
                    let caption = format!("{}  {}", if installed { "✓" } else { "↓" }, pack.name);
                    Self::button(pack.key, caption, installed, cx, move |s, w, cx| {
                        if installed {
                            s.search
                                .update(cx, |input, cx| input.set_value(pack.name, w, cx));
                            s.pane = Pane::Icons;
                            s.filter(cx);
                        } else {
                            s.install(pack, cx);
                        }
                        cx.notify();
                    })
                })
                .collect::<Vec<_>>();
            let content = v_flex()
                .id("pack-list")
                .gap_2()
                .overflow_y_scroll()
                .min_h_0()
                .child(sidebar_heading("ONE-CLICK INSTALLS", true, &t))
                .child(Self::button(
                    "pack-cloud",
                    cloud,
                    self.installed,
                    cx,
                    |s, _, cx| s.cloud(true, cx),
                ))
                .child(
                    div()
                        .text_xs()
                        .text_color(t.muted)
                        .child("AWS, Azure, Google Cloud, Oracle, IBM, Kubernetes and more."),
                )
                .children(packs)
                .child(div().text_xs().text_color(t.muted).child(help));
            side = side.child(content);
        } else if self.pane == Pane::Source {
            let help = "Replaces the drawing in one undo step. Save JSON first to keep layout and artwork.";
            let load = h_flex()
                .gap_1()
                .child(Self::button(
                    "read-d2",
                    "Canvas → D2",
                    false,
                    cx,
                    |s, w, cx| s.read_canvas(false, w, cx),
                ))
                .child(Self::button(
                    "read-c4",
                    "Canvas → C4",
                    false,
                    cx,
                    |s, w, cx| s.read_canvas(true, w, cx),
                ));
            side = side
                .child(sidebar_heading("D2 or Mermaid C4", false, &t))
                .child(load)
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .child(Textarea::new(&self.source).h_full().small()),
                )
                .child(Self::button(
                    "apply-source",
                    "Apply to canvas",
                    true,
                    cx,
                    |s, _, cx| s.apply_source(cx),
                ))
                .child(div().text_xs().text_color(t.muted).child(help));
        } else {
            let lib = self.library.borrow();
            let mut shapes = Vec::new();
            if self.pane == Pane::Icons {
                if !self.installed {
                    side = side.child(Self::button(
                        "cloud-pack",
                        if self.installing {
                            "Installing…"
                        } else {
                            "Install 17 libraries · 33 MB"
                        },
                        true,
                        cx,
                        |s, _, cx| s.cloud(true, cx),
                    ));
                }
                side = side
                    .child(Self::button(
                        "import-icons",
                        "Import SVG, PNG, ZIP or Visio",
                        false,
                        cx,
                        |s, _, cx| s.open(files::Source::Stencils, cx),
                    ))
                    .child(Input::new(&self.search).small());
                let entries = &self.index;
                let start = self.page * 40;
                side = side.child(
                    h_flex()
                        .gap_1()
                        .child(sidebar_heading(
                            format!("{} shapes", entries.len()),
                            false,
                            &t,
                        ))
                        .children((start > 0).then(|| {
                            Self::button("back", "Prev", false, cx, |s, _, cx| {
                                s.page = s.page.saturating_sub(1);
                                cx.notify();
                            })
                        }))
                        .children((entries.len() > start + 40).then(|| {
                            Self::button("next", "Next", false, cx, |s, _, cx| {
                                s.page += 1;
                                cx.notify();
                            })
                        })),
                );
                if entries.is_empty() {
                    let help = if lib.is_empty() {
                        "Search by provider or service after installation."
                    } else {
                        "No matches. Try a shorter name."
                    };
                    side = side.child(div().text_xs().text_color(t.muted).child(help));
                }
                for id in entries.iter().skip(start).take(40) {
                    let s = &lib[id];
                    shapes.push((
                        id.clone(),
                        s.asset.name.clone(),
                        s.asset.family.clone(),
                        img(s.image.clone())
                            .object_fit(ObjectFit::Contain)
                            .size(px(32.))
                            .into_any_element(),
                    ));
                }
            } else {
                for &(k, title) in if self.pane == Pane::C4 { C4 } else { VISIO } {
                    shapes.push((k.to_owned(), title.to_owned(), String::new(), {
                        let s = self.core.state.read(cx);
                        let legacy = s.style == VisualStyle::Clean && sketch::active(s);
                        paint::glyph_styled(
                            k,
                            paint::color(k),
                            legacy,
                            s.active_visual_style(),
                            t.bg.l < 0.5,
                        )
                        .w(px(36.))
                        .h(px(19.))
                        .into_any_element()
                    }));
                }
                if self.pane == Pane::Visio {
                    side = side.child(Self::button(
                        "masters",
                        "Import Visio stencils…",
                        false,
                        cx,
                        |s, _, cx| s.open(files::Source::Stencils, cx),
                    ));
                }
            }
            let items = shapes
                .into_iter()
                .enumerate()
                .map(|(i, (key, name, family, image))| {
                    let label = name.clone();
                    h_flex()
                        .id(("shape", i))
                        .role(Role::Button)
                        .aria_label(label.clone())
                        .focus_visible(|s| s.bg(t.button_on))
                        .focusable()
                        .tab_stop(true)
                        .cursor_pointer()
                        .gap_2()
                        .px_1()
                        .py_2()
                        .rounded_md()
                        .flex_shrink_0()
                        .hover(|s| s.bg(t.button_hover))
                        .child(image)
                        .child(
                            v_flex()
                                .min_w_0()
                                .child(div().truncate().text_xs().text_color(t.fg).child(name))
                                .children((!family.is_empty()).then(|| {
                                    div().truncate().text_xs().text_color(t.muted).child(family)
                                })),
                        )
                        .on_drag(
                            ShapeDrag {
                                key: key.clone(),
                                name: label.clone(),
                            },
                            |drag, _, _, cx| cx.new(|_| drag.clone()),
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.select_tool("select", w, cx);
                            let sketch_on = this.sketch_on(cx);
                            this.edit(cx, |s| {
                                insert(
                                    s,
                                    card(&s.unique_id("shape"), &label, &key).sketch(sketch_on),
                                )
                            });
                            w.focus(&this.core.flow.focus_handle(cx), cx);
                        }))
                });
            side = side.child(
                v_flex()
                    .id(("stencils", self.page))
                    .min_h_0()
                    .flex_1()
                    .overflow_y_scroll()
                    .gap_1()
                    .children(items),
            );
        }
        side.child(sidebar_footer_toast(self.toast.clone(), &t))
            .into_any_element()
    }
    fn read_canvas(&self, c4: bool, window: &mut Window, cx: &mut Context<Self>) {
        let text = formats::source(self.core.state.read(cx), c4);
        self.source
            .update(cx, |input, cx| input.set_value(text, window, cx));
    }
    fn apply_source(&mut self, cx: &mut Context<Self>) {
        self.request += 1;
        let ticket = self.request;
        let text = self.source.read(cx).value();
        cx.spawn(async move |this, cx| {
            let parsed = cx
                .background_spawn(async move { formats::parse(&text) })
                .await;
            _ = this.update(cx, |s, cx| {
                if s.request != ticket {
                    return;
                }
                match parsed {
                    Ok(graph) => s.replace(graph, Library::new(), false, cx),
                    Err(e) => s.toast = e.chars().take(180).collect::<String>().into(),
                }
                cx.notify();
            });
        })
        .detach();
    }
}
impl Architecture {
    fn open_slash(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.discard_history_scrub(cx);
        self.discard_layout_preview(cx);
        self.views_open = false;
        self.renaming_bookmark = None;
        self.components_open = false;
        self.component_renaming = None;
        self.design_system_open = false;
        self.ds_status = None;
        self.defaults_menu_open = false;
        let (ox, oy) = self.core.flow.read(cx).canvas_origin();
        let (anchor, screen) = {
            let state = self.core.state.read(cx);
            if !state.interactive
                || self.editing.is_some()
                || self.branch.is_some()
                || self.drag.is_some()
            {
                return;
            }
            let canvas = state.canvas_size().unwrap_or((920., 600.));
            let screen = match self.pointer {
                Some(pos) => {
                    let (x, y) = (pos.x.as_f32() - ox, pos.y.as_f32() - oy);
                    if (0.0..canvas.0).contains(&x) && (0.0..canvas.1).contains(&y) {
                        (x, y)
                    } else {
                        (canvas.0 * 0.5, canvas.1 * 0.5)
                    }
                }
                None => (canvas.0 * 0.5, canvas.1 * 0.5),
            };
            (state.viewport.screen_to_flow(screen.0, screen.1), screen)
        };
        self.slash_input.update(cx, |input, cx| {
            input.set_value("", w, cx);
        });
        w.focus(&self.slash_input.focus_handle(cx), cx);
        self.slash = Some(slash::SlashState {
            anchor,
            screen,
            selected: 0,
        });
        cx.notify();
    }

    fn close_slash(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.slash = None;
        w.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    fn move_slash(&mut self, delta: isize, cx: &mut Context<Self>) {
        let query = self.slash_input.read(cx).value().to_string();
        let len = {
            let library = self.library.borrow();
            slash::search(&query, &library).len()
        };
        let Some(state) = self.slash.as_mut() else {
            return;
        };
        if len > 0 {
            state.selected = (state.selected as isize + delta).rem_euclid(len as isize) as usize;
        } else {
            state.selected = 0;
        }
        cx.notify();
    }

    fn commit_slash(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.slash.as_ref() else {
            return;
        };
        let anchor = state.anchor;
        let selected = state.selected;
        let query = self.slash_input.read(cx).value().to_string();
        let hits = {
            let library = self.library.borrow();
            slash::search(&query, &library)
        };
        let Some(hit) = hits.get(selected.min(hits.len().saturating_sub(1))) else {
            return;
        };
        let action = hit.action.clone();
        self.apply_slash(action, anchor, w, cx);
    }

    fn apply_slash(
        &mut self,
        action: slash::PaletteAction,
        anchor: FlowPoint,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.slash = None;
        match action {
            slash::PaletteAction::Shape(entry) => {
                if entry.kind == "text" {
                    self.start_text(anchor, anchor, w, cx);
                } else if entry.kind == "Boundary" {
                    let id = self.core.state.read(cx).unique_id("group");
                    let mut node = card(&id, "Frame", "Boundary")
                        .size(entry.width, entry.height)
                        .sketch(self.sketch_on(cx));
                    node.position =
                        FlowPoint::new(anchor.x - entry.width * 0.5, anchor.y - entry.height * 0.5);
                    self.edit(cx, |s| place(s, node));
                    self.begin_label(id, w, cx);
                } else {
                    let id = self.core.state.read(cx).unique_id("shape");
                    let mut node = card(&id, "", entry.kind)
                        .size(entry.width, entry.height)
                        .sketch(self.sketch_on(cx));
                    node.position =
                        FlowPoint::new(anchor.x - entry.width * 0.5, anchor.y - entry.height * 0.5);
                    self.edit(cx, |s| place(s, node));
                    self.begin_label(id, w, cx);
                }
            }
            slash::PaletteAction::Stencil {
                key,
                label,
                boundary,
            } => {
                let id =
                    self.core
                        .state
                        .read(cx)
                        .unique_id(if boundary { "group" } else { "shape" });
                let mut node = card(&id, &label, &key).sketch(self.sketch_on(cx));
                if boundary {
                    node = node.size(320., 220.);
                }
                let (nw, nh) = node.dimensions();
                node.position = FlowPoint::new(anchor.x - nw * 0.5, anchor.y - nh * 0.5);
                self.edit(cx, |s| place(s, node));
                w.focus(&self.core.flow.focus_handle(cx), cx);
            }
            slash::PaletteAction::Layout(entry) => {
                let sketch_on = self.sketch_on(cx);
                self.edit(cx, |s| {
                    slash::place_layout(s, entry, anchor, sketch_on);
                });
                w.focus(&self.core.flow.focus_handle(cx), cx);
            }
        }
    }

    fn slash_palette(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let state = self.slash.as_ref()?;
        let t = flow_tokens(cx);
        let ink = tools::active_ink(&t);
        let anchor = state.anchor;
        let (sx, sy) = state.screen;
        let (cw, ch) = self
            .core
            .state
            .read(cx)
            .canvas_size()
            .unwrap_or((920., 600.));
        let mut left = sx + 12.;
        if left + 284. > cw - 8. {
            left = sx - 12. - 284.;
        }
        let left = left.clamp(8., (cw - 292.).max(8.));
        let mut top = sy + 12.;
        if top + 332. > ch - 8. {
            top = sy - 12. - 332.;
        }
        let top = top.clamp(68., (ch - 340.).max(68.));
        let query = self.slash_input.read(cx).value().to_string();
        let hits = {
            let library = self.library.borrow();
            slash::search(&query, &library)
        };
        let selected = state.selected.min(hits.len().saturating_sub(1));
        let rows = if hits.is_empty() {
            vec![
                div()
                    .px_2()
                    .py_3()
                    .text_xs()
                    .text_color(t.muted)
                    .child("No matching shapes or layouts")
                    .into_any_element(),
            ]
        } else {
            hits.iter()
                .enumerate()
                .map(|(index, hit)| {
                    let active = index == selected;
                    let action = hit.action.clone();
                    let title = hit.title.clone();
                    let subtitle = hit.subtitle.clone();
                    let category = hit.category;
                    h_flex()
                        .id(("slash-hit", index))
                        .role(Role::Button)
                        .aria_label(title.clone())
                        .cursor_pointer()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .bg(if active {
                            t.button_on
                        } else {
                            transparent_black()
                        })
                        .hover(move |el| {
                            if active {
                                el.bg(t.button_on)
                            } else {
                                el.bg(t.button_hover)
                            }
                        })
                        .child(
                            v_flex()
                                .min_w_0()
                                .flex_1()
                                .child(
                                    div()
                                        .truncate()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if active { ink } else { t.fg_strong })
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_xs()
                                        .text_color(t.muted)
                                        .child(subtitle),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .rounded_md()
                                .px(px(5.))
                                .py(px(1.))
                                .text_size(px(10.))
                                .bg(if active { t.surface } else { t.pane })
                                .text_color(if active { ink } else { t.muted })
                                .child(category),
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.apply_slash(action.clone(), anchor, w, cx);
                        }))
                        .into_any_element()
                })
                .collect()
        };
        Some(
            div()
                .absolute()
                .inset_0()
                .child(
                    div()
                        .absolute()
                        .left(px(sx - 7.))
                        .top(px(sy - 7.))
                        .size(px(14.))
                        .rounded_full()
                        .bg(t.accent.opacity(0.18))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().size(px(6.)).rounded_full().bg(t.accent)),
                )
                .child(
                    v_flex()
                        .id("slash-palette")
                        .absolute()
                        .left(px(left))
                        .top(px(top))
                        .w(px(284.))
                        .occlude()
                        .gap_1()
                        .p_2()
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
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .size(px(22.))
                                        .rounded_md()
                                        .bg(t.button_on)
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(ink)
                                        .child("/"),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(Input::new(&self.slash_input).small()),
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
                                        .child("Esc"),
                                ),
                        )
                        .child(
                            v_flex()
                                .id("slash-results")
                                .gap(px(2.))
                                .max_h(px(268.))
                                .overflow_y_scroll()
                                .children(rows),
                        ),
                )
                .into_any_element(),
        )
    }
}

impl EventEmitter<DashboardEvent> for Architecture {}
impl Focusable for Architecture {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.file_input
            .as_ref()
            .and_then(WeakEntity::upgrade)
            .map_or_else(|| self.core.focus.clone(), |field| field.focus_handle(cx))
    }
}
impl Render for Architecture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.cancel_stale_branch(cx);
        if self.find_clear_pending {
            self.find_clear_pending = false;
            self.find_input
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        if self.find_needs_focus {
            self.find_needs_focus = false;
            window.focus(&self.find_input.focus_handle(cx), cx);
        }
        if self.layers_clear_pending {
            self.layers_clear_pending = false;
            self.layers_input
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        if self.layers_needs_focus {
            self.layers_needs_focus = false;
            window.focus(&self.layers_input.focus_handle(cx), cx);
        }
        if self.space_pan && !self.core.focus.contains_focused(window, cx) {
            self.space_pan = false;
            self.end_pan(cx);
        }
        if let Some(text) = self.pending_source.take() {
            self.source
                .update(cx, |input, cx| input.set_value(text, window, cx));
        }
        if self.presenting {
            let tick = {
                let state = self.core.state.read(cx);
                state.presentation.active
                    && !state.presentation.paused
                    && !state.presentation.journey_edges.is_empty()
                    && !cx.reduce_motion()
            };
            if tick {
                window.request_animation_frame();
            }
        }
        if self.refresh {
            self.refresh = false;
            self.search
                .update(cx, |input, cx| input.set_value("", window, cx));
            self.filter(cx);
        }
        let selected = target(self.core.state.read(cx));
        if self.target != selected {
            self.paint_channel = palette::Channel::Fill;
            self.show_style = false;
            self.show_frame = false;
            self.show_text = false;
            self.target = selected;
            let text = self
                .target
                .as_ref()
                .map(|t| t.2.clone())
                .unwrap_or_default();
            self.label
                .update(cx, |input, cx| input.set_value(text, window, cx));
        }
        let t = self.core.sync_theme(cx);
        let canvas = crate::flow_space::canvas_shell_with_chrome(
            self.core.flow.clone(),
            self.core.controls.clone(),
            self.core.minimap.clone(),
            None,
            &t,
            !self.focus && !self.presenting,
        )
        .relative()
        .track_focus(&self.core.focus)
        .key_context(subspace_framework::dashboard::RAW_KEYS_CONTEXT)
        .when(
            self.core.state.read(cx).nodes.is_empty()
                && self.tool == "select"
                && self.editing.is_none(),
            |el| el.child(self.welcome(cx)),
        )
        .when(self.space_pan || self.tool == "hand", |el| {
            el.child(self.pan_layer(cx))
        })
        .when(
            !self.space_pan
                && self.tool != "select"
                && self.tool != "hand"
                && self.core.state.read(cx).interactive,
            |el| el.child(self.drawing_layer(window.modifiers().alt, cx)),
        )
        .capture_any_mouse_up(cx.listener(|s, e: &MouseUpEvent, _, cx| {
            if e.button == MouseButton::Left
                && s.tool == "select"
                && !s.space_pan
                && let Some(plan) = insertion::drag_plan(s.core.state.read(cx), e.modifiers.alt)
            {
                // Run before FlowGraph closes its move gesture so one undo restores both.
                s.edit(cx, |state| plan.apply(state));
            }
        }))
        .on_modifiers_changed(cx.listener(|s, _, _, cx| {
            if s.core.state.read(cx).drag_state.is_some() {
                s.core.flow.update(cx, |_, cx| cx.notify());
            }
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|s, e: &MouseDownEvent, w, cx| {
                s.begin_radial_right_press(e, w, cx);
            }),
        )
        .on_mouse_up(
            MouseButton::Right,
            cx.listener(|s, e: &MouseUpEvent, w, cx| {
                s.finish_radial_right_press(e, w, cx);
            }),
        )
        .on_mouse_up_out(
            MouseButton::Right,
            cx.listener(|s, e: &MouseUpEvent, w, cx| {
                s.finish_radial_right_press(e, w, cx);
            }),
        )
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|s, e: &MouseDownEvent, w, cx| {
                s.pointer = Some(e.position);
                if s.radial.take().is_some() {
                    cx.notify();
                }
                if s.layout_preview.is_some() || s.layout_open {
                    s.cancel_layout_preview(w, cx);
                }
                if s.slash.is_some() {
                    s.slash = None;
                    cx.notify();
                }
                if s.views_open {
                    s.views_open = false;
                    s.renaming_bookmark = None;
                    cx.notify();
                }
                if s.pages_open {
                    s.pages_open = false;
                    s.renaming_page = None;
                    cx.notify();
                }
                if s.components_open {
                    s.components_open = false;
                    s.component_renaming = None;
                    cx.notify();
                }
                if s.design_system_open {
                    s.design_system_open = false;
                    s.ds_status = None;
                    cx.notify();
                }
                if s.defaults_menu_open {
                    s.defaults_menu_open = false;
                    cx.notify();
                }
                // Only a press on empty graph space starts a marquee.
                if e.click_count == 2
                    && e.modifiers == Modifiers::default()
                    && s.tool == "select"
                    && !s.space_pan
                    && s.history_scrub.is_none()
                    && s.editing.is_none()
                    && s.core.state.read(cx).interactive
                    && s.core.state.read(cx).selection_box.is_some()
                {
                    s.core.state.update(cx, |st, cx| {
                        st.selection_box = None;
                        cx.notify();
                    });
                    let p = s.point(e.position, cx);
                    s.start_text(p, p, w, cx);
                    cx.stop_propagation();
                }
            }),
        )
        .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
            s.pointer = Some(e.position);
            s.update_radial_drag(e, cx);
            if s.focus && s.drag.is_none() {
                let y = e.position.y.as_f32() - s.core.flow.read(cx).canvas_origin().1;
                let has_tray = s.has_task_tray(cx);
                let revealed =
                    reveal_dock_with_defaults(s.dock_revealed, y, has_tray, s.defaults_menu_open);
                if revealed != s.dock_revealed {
                    s.dock_revealed = revealed;
                    cx.notify();
                }
            }
            let state = s.core.state.read(cx);
            let Some(resize) = &state.resize_state else {
                return;
            };
            let Some(n) = state.get_node(&resize.node_id) else {
                return;
            };
            if kind(n) != "text" {
                return;
            }
            let id = n.id.clone();
            let top = resize.direction.1 < 0;
            s.core.state.update(cx, |st, cx| {
                let doc_style = st.active_visual_style();
                let Some(n) = st.get_node_mut(&id) else {
                    return;
                };
                let height = n.dimensions().1;
                notes::grow_for(n, doc_style);
                if top {
                    n.position.y -= n.dimensions().1 - height;
                }
                if height != n.dimensions().1 {
                    cx.notify();
                }
            });
        }))
        .capture_key_down(cx.listener(|this, event: &KeyDownEvent, w, cx| {
            let key = &event.keystroke;
            if this.presenting {
                let plain = !key.modifiers.platform && !key.modifiers.control && !key.modifiers.alt;
                let shift_m = plain && key.modifiers.shift && key.key.eq_ignore_ascii_case("m");
                if !shift_m {
                    if key.key == "escape" || (key.key == "enter" && plain && key.modifiers.shift) {
                        cx.stop_propagation();
                        if !event.is_held {
                            this.stop_presentation_mode(Some(w), cx);
                        }
                        return;
                    }
                    if matches!(key.key.as_str(), "right" | "down" | "pagedown")
                        || (key.key == "enter" && plain && !key.modifiers.shift)
                    {
                        cx.stop_propagation();
                        if !event.is_held {
                            this.step_presentation_mode(1, Some(w), cx);
                        }
                        return;
                    }
                    if matches!(key.key.as_str(), "left" | "up" | "pageup") {
                        cx.stop_propagation();
                        if !event.is_held {
                            this.step_presentation_mode(-1, Some(w), cx);
                        }
                        return;
                    }
                    if key.key == "space" {
                        cx.stop_propagation();
                        if !event.is_held {
                            this.toggle_presentation_pause_mode(cx);
                        }
                        return;
                    }
                    if plain
                        && !key.modifiers.shift
                        && key.key.len() == 1
                        && let Some(digit) =
                            key.key.chars().next().filter(|c| ('1'..='9').contains(c))
                    {
                        cx.stop_propagation();
                        if !event.is_held {
                            let index = digit as usize - '1' as usize;
                            this.jump_presentation_frame(index, Some(w), cx);
                        }
                        return;
                    }
                    cx.stop_propagation();
                    return;
                }
            }
            if this.present_open {
                let title_focused = this.slide_title_input.focus_handle(cx).is_focused(w);
                let notes_focused = this.slide_notes_input.focus_handle(cx).is_focused(w);
                if title_focused || notes_focused {
                    if key.key == "escape" {
                        cx.stop_propagation();
                        if !event.is_held {
                            let editing = this.editing_slide_id.is_some()
                                || !this.slide_title_input.read(cx).value().trim().is_empty()
                                || !this.slide_notes_input.read(cx).value().trim().is_empty();
                            if editing {
                                this.cancel_slide_input(Some(w), cx);
                            } else {
                                this.close_present_popover(Some(w), cx);
                            }
                        }
                        return;
                    }
                    if key.key == "enter"
                        && !key.modifiers.platform
                        && !key.modifiers.control
                        && !key.modifiers.alt
                    {
                        if title_focused {
                            if event.is_held {
                                cx.stop_propagation();
                            }
                            return;
                        }
                        cx.stop_propagation();
                        return;
                    }
                    return;
                }
                if key.key == "escape" {
                    cx.stop_propagation();
                    if !event.is_held {
                        if this.editing_slide_id.is_some() {
                            this.cancel_slide_input(Some(w), cx);
                        } else {
                            this.close_present_popover(Some(w), cx);
                        }
                    }
                    return;
                }
            }
            if this.layers_open && this.layers_input.focus_handle(cx).is_focused(w) {
                if key.key == "escape" {
                    this.close_layers(w, cx);
                    cx.stop_propagation();
                }
                return;
            }
            if this.find_open && this.find_input.focus_handle(cx).is_focused(w) {
                if key.key == "escape" {
                    this.close_find(w, cx);
                    cx.stop_propagation();
                } else if key.key == "enter"
                    && key.modifiers.platform
                    && !key.modifiers.alt
                    && !key.modifiers.control
                {
                    cx.stop_propagation();
                    if !event.is_held {
                        let active = this.find_active;
                        if this
                            .find_matches
                            .get(active)
                            .is_some_and(|item| item.collapsed_proxy.is_some())
                        {
                            this.reveal_find_match(active, cx);
                        } else {
                            this.close_find(w, cx);
                        }
                    }
                } else if key.key == "enter"
                    && !key.modifiers.platform
                    && !key.modifiers.alt
                    && !key.modifiers.control
                {
                    cx.stop_propagation();
                    if !event.is_held {
                        this.step_find(if key.modifiers.shift { -1 } else { 1 }, cx);
                    }
                } else if key.key == "down" {
                    cx.stop_propagation();
                    if !event.is_held {
                        this.step_find(1, cx);
                    }
                } else if key.key == "up" {
                    cx.stop_propagation();
                    if !event.is_held {
                        this.step_find(-1, cx);
                    }
                } else if key.modifiers.platform
                    && !key.modifiers.alt
                    && !key.modifiers.control
                    && key.key.eq_ignore_ascii_case("g")
                {
                    cx.stop_propagation();
                    if !event.is_held {
                        this.step_find(if key.modifiers.shift { -1 } else { 1 }, cx);
                    }
                }
                return;
            }
            if this.find_open
                && key.modifiers.platform
                && !key.modifiers.alt
                && !key.modifiers.control
                && key.key.eq_ignore_ascii_case("g")
            {
                cx.stop_propagation();
                if !event.is_held {
                    this.step_find(if key.modifiers.shift { -1 } else { 1 }, cx);
                }
                return;
            }
            if this.layout_open || this.layout_preview.is_some() {
                if key.key == "escape" {
                    this.cancel_layout_preview(w, cx);
                    cx.stop_propagation();
                    return;
                }
                if key.key == "enter"
                    && this.layout_preview.is_some()
                    && this.editing.is_none()
                    && !this.find_open
                {
                    this.apply_layout_preview(w, cx);
                    cx.stop_propagation();
                    return;
                }
            }
            if this.branch.is_some() {
                if key.key == "escape" {
                    this.branch = None;
                    cx.notify();
                }
                cx.stop_propagation();
                return;
            }
            if this.history_open {
                let input_focused = this.history_input.focus_handle(cx).is_focused(w);
                if input_focused {
                    if key.key == "escape" {
                        cx.stop_propagation();
                        if !event.is_held {
                            this.cancel_history_input(w, cx);
                        }
                        return;
                    }
                    if key.key == "enter"
                        && !key.modifiers.platform
                        && !key.modifiers.control
                        && !key.modifiers.alt
                    {
                        cx.stop_propagation();
                        if !event.is_held {
                            if this.history_renaming.is_some() {
                                this.commit_history_rename(w, cx);
                            } else {
                                this.capture_checkpoint(w, cx);
                            }
                        }
                        return;
                    }
                    return;
                }
                if key.key == "escape" {
                    cx.stop_propagation();
                    if !event.is_held {
                        this.cancel_history_scrub(w, cx);
                        this.history_open = false;
                        this.history_renaming = None;
                        this.history_status = None;
                        cx.notify();
                    }
                    return;
                }
                if key.modifiers.shift
                    && !key.modifiers.platform
                    && !key.modifiers.control
                    && !key.modifiers.alt
                    && key.key.eq_ignore_ascii_case("v")
                {
                    cx.stop_propagation();
                    if !event.is_held {
                        this.toggle_history(w, cx);
                    }
                    return;
                }
                if !key.modifiers.platform
                    && !key.modifiers.control
                    && !key.modifiers.alt
                    && matches!(key.key.as_str(), "left" | "[")
                {
                    cx.stop_propagation();
                    if !event.is_held {
                        this.step_history_scrub(-1, cx);
                    }
                    return;
                }
                if !key.modifiers.platform
                    && !key.modifiers.control
                    && !key.modifiers.alt
                    && matches!(key.key.as_str(), "right" | "]")
                {
                    cx.stop_propagation();
                    if !event.is_held {
                        this.step_history_scrub(1, cx);
                    }
                    return;
                }
                cx.stop_propagation();
                return;
            }
            let no_text_input = this.editing.is_none()
                && this.slash.is_none()
                && !this.history_input.focus_handle(cx).is_focused(w)
                && !this.search.focus_handle(cx).is_focused(w)
                && !this.page_input.focus_handle(cx).is_focused(w)
                && !this.bookmark_input.focus_handle(cx).is_focused(w)
                && !this.port_input.focus_handle(cx).is_focused(w)
                && !this.find_input.focus_handle(cx).is_focused(w)
                && !this.layers_input.focus_handle(cx).is_focused(w)
                && !this.component_input.focus_handle(cx).is_focused(w)
                && !this.slash_input.focus_handle(cx).is_focused(w)
                && !this.slide_title_input.focus_handle(cx).is_focused(w)
                && !this.slide_notes_input.focus_handle(cx).is_focused(w);
            if no_text_input && !key.modifiers.shift && !key.modifiers.control {
                let back = (key.modifiers.platform && !key.modifiers.alt && key.key == "[")
                    || (key.modifiers.alt && !key.modifiers.platform && key.key == "left");
                let forward = (key.modifiers.platform && !key.modifiers.alt && key.key == "]")
                    || (key.modifiers.alt && !key.modifiers.platform && key.key == "right");
                let drill = key.modifiers.platform && !key.modifiers.alt && key.key == "down";
                let up = key.modifiers.platform && !key.modifiers.alt && key.key == "up";
                if back {
                    cx.stop_propagation();
                    if !event.is_held {
                        this.navigate_back(Some(w), cx);
                    }
                    return;
                }
                if forward {
                    cx.stop_propagation();
                    if !event.is_held {
                        this.navigate_forward(Some(w), cx);
                    }
                    return;
                }
                if drill && this.selected_link_target(cx).is_some() {
                    cx.stop_propagation();
                    if !event.is_held {
                        this.drill_selected(Some(w), cx);
                    }
                    return;
                }
                if up && this.breadcrumbs.len() >= 2 {
                    cx.stop_propagation();
                    if !event.is_held {
                        this.navigate_up(Some(w), cx);
                    }
                    return;
                }
            }
            if key.modifiers.platform
                && !key.modifiers.alt
                && !key.modifiers.shift
                && !key.modifiers.control
                && this.tool == "select"
                && !this.space_pan
                && this.drag.is_none()
                && let Some(direction) = direct::Direction::shortcut(&key.key)
                && (this.editing.is_none()
                    || (key.key == "enter"
                        && matches!(this.editing, Some(LabelTarget::Node(_)))
                        && this.draft_text.is_none()))
                && direct::source_node(this.core.state.read(cx)).is_some()
            {
                cx.stop_propagation();
                if !event.is_held {
                    if this.editing.is_some() {
                        this.commit_label(cx);
                    }
                    this.add_step(direction, w, cx);
                }
                return;
            }
            if this.editing.is_some() {
                if key.key == "enter" && this.core.focus.is_focused(w) && !event.is_held {
                    if key.modifiers.shift && this.editing_note() {
                        this.note.update(cx, |input, cx| {
                            input.replace("\n", w, cx);
                            input.focus(w, cx);
                        });
                        cx.stop_propagation();
                        return;
                    }
                    this.commit_label(cx);
                    w.focus(&this.core.flow.focus_handle(cx), cx);
                    cx.stop_propagation();
                } else if key.key == "escape" {
                    if this.editing_note() {
                        this.core.flow.update(cx, |_, cx| cx.notify());
                    }
                    this.editing = None;
                    this.draft_text = None;
                    w.focus(&this.core.flow.focus_handle(cx), cx);
                    cx.stop_propagation();
                    cx.notify();
                }
                return;
            }
            if this.slash.is_some() {
                match key.key.as_str() {
                    "escape" => {
                        this.close_slash(w, cx);
                        cx.stop_propagation();
                    }
                    "up" => {
                        this.move_slash(-1, cx);
                        cx.stop_propagation();
                    }
                    "down" => {
                        this.move_slash(1, cx);
                        cx.stop_propagation();
                    }
                    "enter" => {
                        this.commit_slash(w, cx);
                        cx.stop_propagation();
                    }
                    _ => {}
                }
                return;
            }
            if this.radial.is_some() {
                if key.modifiers.shift
                    && !key.modifiers.platform
                    && !key.modifiers.control
                    && !key.modifiers.alt
                    && (key.key.eq_ignore_ascii_case("r") || key.key == "f10")
                {
                    cx.stop_propagation();
                    if !event.is_held {
                        this.close_radial(w, cx);
                    }
                    return;
                }
                cx.stop_propagation();
                if !event.is_held {
                    this.handle_radial_key(&key.key, key.modifiers.shift, w, cx);
                }
                return;
            }
            if !this.presenting
                && this.editing.is_none()
                && this.slash.is_none()
                && !this.find_open
                && !this.pages_open
                && !this.present_open
                && key.modifiers.platform
                && !key.modifiers.alt
                && !key.modifiers.control
                && !key.modifiers.shift
                && (key.key.eq_ignore_ascii_case("b") || key.key.eq_ignore_ascii_case("i"))
            {
                cx.stop_propagation();
                if !event.is_held {
                    if key.key.eq_ignore_ascii_case("b") {
                        this.toggle_text_emphasis(true, false, cx);
                    } else {
                        this.toggle_text_emphasis(false, true, cx);
                    }
                }
                return;
            }
            if this.views_open {
                match key.key.as_str() {
                    "escape" => {
                        if this.renaming_bookmark.is_some() {
                            this.renaming_bookmark = None;
                            this.bookmark_input
                                .update(cx, |input, cx| input.set_value("", w, cx));
                            cx.notify();
                        } else {
                            this.close_views(w, cx);
                        }
                        cx.stop_propagation();
                    }
                    "enter" => {
                        this.save_or_rename_bookmark(w, cx);
                        cx.stop_propagation();
                    }
                    _ => {}
                }
                return;
            }
            if this.pages_open {
                if key.key == "escape" {
                    if this.renaming_page.is_some() {
                        this.renaming_page = None;
                        this.page_input
                            .update(cx, |input, cx| input.set_value("", w, cx));
                        cx.notify();
                    } else {
                        this.close_pages(w, cx);
                    }
                    cx.stop_propagation();
                } else if key.key == "enter" {
                    this.commit_page_input(w, cx);
                    cx.stop_propagation();
                }
                return;
            }
            if this.components_open && this.component_input.focus_handle(cx).is_focused(w) {
                if key.key == "escape" {
                    cx.stop_propagation();
                    if !event.is_held {
                        this.cancel_component_rename(w, cx);
                    }
                    return;
                }
                if key.key == "enter"
                    && !key.modifiers.platform
                    && !key.modifiers.control
                    && !key.modifiers.alt
                {
                    cx.stop_propagation();
                    if !event.is_held {
                        this.commit_component_rename(w, cx);
                    }
                    return;
                }
                return;
            }
            if this.components_open && key.key == "escape" {
                cx.stop_propagation();
                if !event.is_held {
                    this.close_components(w, cx);
                }
                return;
            }
            if !this.presenting
                && !key.modifiers.platform
                && !key.modifiers.control
                && !key.modifiers.alt
                && key.modifiers.shift
                && key.key.eq_ignore_ascii_case("k")
                && !event.is_held
                && this.editing.is_none()
                && this.slash.is_none()
                && this.file_input.is_none()
                && !this.search.focus_handle(cx).is_focused(w)
                && !this.page_input.focus_handle(cx).is_focused(w)
                && !this.bookmark_input.focus_handle(cx).is_focused(w)
                && !this.port_input.focus_handle(cx).is_focused(w)
                && !this.layers_input.focus_handle(cx).is_focused(w)
                && !this.component_input.focus_handle(cx).is_focused(w)
                && !this.slash_input.focus_handle(cx).is_focused(w)
            {
                cx.stop_propagation();
                this.toggle_components(w, cx);
                return;
            }
            if !this.presenting
                && !this.focus
                && !key.modifiers.platform
                && !key.modifiers.control
                && !key.modifiers.alt
                && key.modifiers.shift
                && key.key.eq_ignore_ascii_case("s")
                && !event.is_held
                && this.editing.is_none()
                && this.slash.is_none()
                && !this.find_open
                && !this.layout_open
                && !this.views_open
                && !this.pages_open
                && !this.layers_open
                && this.file_input.is_none()
                && !this.search.focus_handle(cx).is_focused(w)
            {
                cx.stop_propagation();
                this.toggle_present_popover(w, cx);
                return;
            }
            if !this.presenting
                && !this.focus
                && key.key == "enter"
                && key.modifiers.shift
                && !key.modifiers.platform
                && !key.modifiers.control
                && !key.modifiers.alt
                && !event.is_held
                && this.editing.is_none()
                && this.slash.is_none()
                && !this.find_open
                && !this.layout_open
                && !this.views_open
                && !this.pages_open
                && !this.layers_open
                && !this.present_open
                && this.file_input.is_none()
                && !this.search.focus_handle(cx).is_focused(w)
            {
                cx.stop_propagation();
                this.start_presentation_mode(0, Some(w), cx);
                return;
            }
            if key.modifiers.platform
                && !key.modifiers.alt
                && !key.modifiers.control
                && !key.modifiers.shift
                && key.key == "\\"
                && this.drag.is_none()
            {
                cx.stop_propagation();
                if !event.is_held {
                    this.set_focus(!this.focus, Some(w), cx);
                }
                return;
            }
            // The canvas itself can hold focus instead of its graph child.
            if key.modifiers.platform
                && key.modifiers.alt
                && !key.modifiers.shift
                && !key.modifiers.control
                && matches!(key.key.as_str(), "c" | "v")
                && this.tool == "select"
                && !this.space_pan
                && (this.core.focus.is_focused(w) || this.core.flow.focus_handle(cx).is_focused(w))
            {
                cx.stop_propagation();
                if !event.is_held {
                    if key.key == "c" {
                        this.copy_style(false, w, cx);
                    } else if let Some(style) = this.copied_style {
                        this.edit(cx, |st| style.paint(st, None));
                    }
                }
                return;
            }
            if this.core.focus.is_focused(w)
                && key.modifiers.platform
                && key.key == "z"
                && !key.modifiers.alt
                && !key.modifiers.control
            {
                this.edit(cx, |s| {
                    if key.modifiers.shift {
                        s.redo();
                    } else {
                        s.undo();
                    }
                });
                cx.stop_propagation();
                return;
            }
            if !key.modifiers.platform
                && !key.modifiers.control
                && !key.modifiers.alt
                && (key.key == "f" || key.key == "F")
                && this.drag.is_none()
            {
                cx.stop_propagation();
                if !event.is_held {
                    this.set_focus(!this.focus, Some(w), cx);
                }
                return;
            }
            if !key.modifiers.platform
                && !key.modifiers.control
                && !key.modifiers.alt
                && key.modifiers.shift
                && key.key.eq_ignore_ascii_case("a")
                && !event.is_held
                && this.editing.is_none()
                && this.slash.is_none()
                && this.file_input.is_none()
                && !this.focus
            {
                cx.stop_propagation();
                this.toggle_layout_menu(w, cx);
                return;
            }
            if !key.modifiers.platform
                && !key.modifiers.control
                && !key.modifiers.alt
                && key.modifiers.shift
                && key.key.eq_ignore_ascii_case("l")
                && !this.focus
                && !event.is_held
            {
                cx.stop_propagation();
                this.toggle_layers(Some(w), cx);
                return;
            }
            if key.modifiers.shift
                && !key.modifiers.platform
                && !key.modifiers.control
                && !key.modifiers.alt
                && key.key.eq_ignore_ascii_case("p")
                && !event.is_held
                && !this.focus
                && this.editing.is_none()
                && this.slash.is_none()
                && this.file_input.is_none()
                && !this.search.focus_handle(cx).is_focused(w)
            {
                cx.stop_propagation();
                this.toggle_selected_pin(w, cx);
                return;
            }
            if !this.presenting
                && no_text_input
                && key.modifiers.shift
                && !key.modifiers.platform
                && !key.modifiers.control
                && !key.modifiers.alt
                && key.key.eq_ignore_ascii_case("v")
                && !event.is_held
                && this.editing.is_none()
                && this.slash.is_none()
                && this.file_input.is_none()
            {
                cx.stop_propagation();
                this.toggle_history(w, cx);
                return;
            }
            if key.modifiers.shift
                && !key.modifiers.platform
                && !key.modifiers.control
                && !key.modifiers.alt
                && key.key.eq_ignore_ascii_case("d")
                && !event.is_held
                && !this.focus
                && !this.presenting
                && !this.present_open
                && this.editing.is_none()
                && this.slash.is_none()
                && this.file_input.is_none()
                && !this.find_open
                && this.layout_preview.is_none()
                && !this.layers_input.focus_handle(cx).is_focused(w)
                && !this.search.focus_handle(cx).is_focused(w)
                && !this.page_input.focus_handle(cx).is_focused(w)
                && !this.bookmark_input.focus_handle(cx).is_focused(w)
                && !this.port_input.focus_handle(cx).is_focused(w)
                && !this.component_input.focus_handle(cx).is_focused(w)
                && !this.slash_input.focus_handle(cx).is_focused(w)
                && !this.slide_title_input.focus_handle(cx).is_focused(w)
                && !this.slide_notes_input.focus_handle(cx).is_focused(w)
            {
                cx.stop_propagation();
                this.toggle_design_system(cx);
                return;
            }
            if key.modifiers.shift
                && !key.modifiers.platform
                && !key.modifiers.control
                && !key.modifiers.alt
                && key.key.eq_ignore_ascii_case("y")
                && !event.is_held
                && !this.focus
                && !this.presenting
                && this.editing.is_none()
                && this.slash.is_none()
                && this.file_input.is_none()
                && !this.find_open
                && !this.pages_open
                && !this.views_open
                && !this.search.focus_handle(cx).is_focused(w)
                && !this.page_input.focus_handle(cx).is_focused(w)
                && !this.bookmark_input.focus_handle(cx).is_focused(w)
                && !this.port_input.focus_handle(cx).is_focused(w)
                && !this.layers_input.focus_handle(cx).is_focused(w)
                && !this.slash_input.focus_handle(cx).is_focused(w)
            {
                cx.stop_propagation();
                let current = this.active_style(cx);
                let index = VisualStyle::ALL
                    .iter()
                    .position(|style| *style == current)
                    .unwrap_or(0);
                this.set_visual_style(VisualStyle::ALL[(index + 1) % VisualStyle::ALL.len()], cx);
                return;
            }
            if no_text_input
                && !this.presenting
                && this.branch.is_none()
                && !key.modifiers.platform
                && !key.modifiers.control
                && !key.modifiers.alt
                && key.modifiers.shift
                && !event.is_held
                && (key.key.eq_ignore_ascii_case("r") || key.key == "f10")
            {
                cx.stop_propagation();
                this.open_radial_from_selection(w, cx);
                return;
            }
            if key.modifiers.platform
                || key.modifiers.control
                || key.modifiers.alt
                || key.modifiers.shift
            {
                return;
            }
            if key.key == "/"
                && !event.is_held
                && this.drag.is_none()
                && !this.space_pan
                && this.file_input.is_none()
            {
                this.open_slash(w, cx);
                cx.stop_propagation();
                return;
            }
            if key.key == "b"
                && !event.is_held
                && this.drag.is_none()
                && !this.space_pan
                && this.file_input.is_none()
            {
                this.toggle_views(w, cx);
                cx.stop_propagation();
                return;
            }
            if key.key == "m" && !this.focus {
                this.core.minimap.update(cx, |m, cx| m.toggle_expanded(cx));
                cx.stop_propagation();
                return;
            }
            if key.key == "z" && !event.is_held {
                this.core.state.update(cx, |s, cx| {
                    s.cycle_semantic_zoom();
                    cx.notify();
                });
                cx.stop_propagation();
                return;
            }
            if key.key == "c"
                && !event.is_held
                && this.drag.is_none()
                && !this.space_pan
                && this.file_input.is_none()
                && this.tool == "select"
            {
                let mut changed = false;
                this.core.state.update(cx, |s, cx| {
                    if !s.interactive {
                        return;
                    }
                    let mut selected: Vec<(String, bool, usize)> = s
                        .nodes
                        .iter()
                        .filter(|n| n.selected && !n.hidden && kind(n) == "Boundary")
                        .map(|n| {
                            let mut depth = 0usize;
                            let mut cursor = n.parent_id.clone();
                            while let Some(parent_id) = cursor {
                                depth += 1;
                                if depth >= 32 {
                                    break;
                                }
                                cursor = s
                                    .get_node(&parent_id)
                                    .and_then(|parent| parent.parent_id.clone());
                            }
                            (n.id.to_string(), !n.collapsed, depth)
                        })
                        .collect();
                    if selected.is_empty() {
                        return;
                    }
                    selected.sort_by_key(|(_, want, depth)| {
                        if *want {
                            (1u8, usize::MAX - *depth)
                        } else {
                            (0u8, *depth)
                        }
                    });
                    s.push_undo();
                    for (id, want, _) in selected {
                        if s.set_boundary_collapsed(&id, want) {
                            changed = true;
                        }
                    }
                    if changed {
                        s.sync_boundary_collapse();
                        cx.notify();
                    }
                });
                if changed {
                    cx.stop_propagation();
                    return;
                }
            }
            if key.key.len() == 1
                && matches!(key.key.as_bytes()[0], b'1'..=b'9')
                && !event.is_held
                && this.drag.is_none()
                && !this.space_pan
                && this.file_input.is_none()
            {
                let index = (key.key.as_bytes()[0] - b'1') as usize;
                if this.jump_bookmark(index, w, cx) {
                    cx.stop_propagation();
                    return;
                }
            }
            if matches!(key.key.as_str(), "[" | "]")
                && !event.is_held
                && this.tool == "select"
                && !this.space_pan
                && this.drag.is_none()
                && (this.core.focus.is_focused(w) || this.core.flow.focus_handle(cx).is_focused(w))
            {
                let mut changed = false;
                this.edit(cx, |s| changed = direct::cycle_shape(s, key.key == "["));
                if changed {
                    cx.stop_propagation();
                }
            } else if key.key == "space" && this.drag.is_none() {
                this.space_pan = true;
                cx.stop_propagation();
                cx.notify();
            } else if key.key == "escape" {
                if this.defaults_menu_open {
                    this.defaults_menu_open = false;
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
                if this.design_system_open {
                    this.design_system_open = false;
                    this.ds_status = None;
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
                if this.find_open {
                    this.close_find(w, cx);
                    cx.stop_propagation();
                    return;
                }
                if this.core.state.read(cx).isolated_layer.is_some() {
                    this.core.state.update(cx, |st, cx| {
                        st.clear_isolated_layer();
                        cx.notify();
                    });
                    cx.stop_propagation();
                    return;
                }
                if this.layers_open {
                    this.close_layers(w, cx);
                    cx.stop_propagation();
                    return;
                }
                let space_panning = this.space_pan;
                this.space_pan = false;
                let idle = {
                    let st = this.core.state.read(cx);
                    !space_panning
                        && this.drag.is_none()
                        && st.drag_state.is_none()
                        && st.resize_state.is_none()
                        && st.waypoint_drag.is_none()
                        && st.connecting.is_none()
                        && st.pan_drag.is_none()
                        && st.selection_box.is_none()
                        && st.context_menu.is_none()
                        && this.tool == "select"
                        && !st.nodes.iter().any(|n| n.selected)
                        && !st.edges.iter().any(|e| e.selected)
                };
                if idle && this.focus {
                    this.set_focus(false, Some(w), cx);
                } else {
                    this.core.state.update(cx, |st, cx| {
                        if !st.cancel_active_gesture()
                            && st.context_menu.take().is_none()
                            && this.tool == "select"
                        {
                            st.clear_selection();
                            st.clear_focus();
                        }
                        cx.notify();
                    });
                    this.select_tool("select", w, cx);
                }
                cx.stop_propagation();
            } else if key.key == "enter"
                && matches!(this.tool, "rectangle" | "diamond" | "ellipse" | "triangle")
                && this.drag.is_none()
                && !event.is_held
            {
                let mut next = None;
                let tool = this.tool;
                let sketch_on = this.sketch_on(cx);
                let defaults = this.effective_tool_defaults(cx);
                this.edit(cx, |st| {
                    let id = st.unique_id("shape");
                    let mut n = card(&id, "", tool).sketch(sketch_on);
                    task_tray::apply_to_shape(&defaults, tool, &mut n);
                    insert(st, n);
                    next = Some(id);
                });
                if let Some(id) = next {
                    this.select_tool("select", w, cx);
                    this.begin_label(id, w, cx);
                }
                cx.stop_propagation();
            } else if key.key == "enter" || key.key == "f2" {
                if let Some(id) = this.core.state.read(cx).selected_node_id() {
                    this.begin_label(id, w, cx);
                    cx.stop_propagation();
                } else if let Some(edge) = this
                    .core
                    .state
                    .read(cx)
                    .edges
                    .iter()
                    .find(|e| e.selected && !e.hidden)
                {
                    this.begin_edge_label(edge.id.clone(), w, cx);
                    cx.stop_propagation();
                }
            } else if let Some(tool) = tools::shortcut(&key.key) {
                cx.stop_propagation();
                if !event.is_held {
                    this.select_tool(tool, w, cx);
                }
            }
        }))
        .on_key_up(cx.listener(|s, e: &KeyUpEvent, _, cx| {
            if e.keystroke.key == "space" && s.space_pan {
                s.space_pan = false;
                s.end_pan(cx);
            }
        }))
        .when_some(self.inline_editor(cx), |el, editor| el.child(editor))
        .when_some(self.slash_palette(cx), |el, palette| el.child(palette))
        .when_some(self.breadcrumb_bar(cx), |el, bar| el.child(bar))
        .when_some(self.views_hud(cx), |el, hud| el.child(hud))
        .child(self.find_overlay(cx))
        .child(self.layers_overlay(cx))
        .when(
            self.editing.is_none()
                && !self.space_pan
                && self.tool == "select"
                && !self.presenting
                && !self.design_system_open
                && !self.history_open
                && self.radial.is_none(),
            |el| {
                el.when_some(self.selection_bar(cx), |el, bar| el.child(bar))
                    .when_some(self.branch_controls(cx), |el, controls| el.child(controls))
            },
        )
        .when(
            (!self.focus || self.dock_revealed) && !self.presenting,
            |el| {
                el.child(self.dock(cx))
                    .when_some(self.task_tray(cx), |el, tray| el.child(tray))
                    .when_some(self.defaults_popover(cx), |el, popover| el.child(popover))
            },
        )
        .child(self.design_system_popover(cx))
        .child(self.history_popover(cx))
        .when_some(self.radial_overlay(cx), |el, overlay| el.child(overlay))
        .when_some(self.focus_exit(cx), |el, exit| el.child(exit))
        .when_some(self.focus_reveal(cx), |el, reveal| el.child(reveal))
        .when_some(self.presentation_overlay(cx), |el, overlay| {
            el.child(overlay)
        })
        .when_some(self.file.error.clone(), |el, message| {
            el.child(
                div()
                    .absolute()
                    .bottom(px(64.))
                    .left(px(16.))
                    .max_w(px(480.))
                    .rounded_md()
                    .bg(t.surface)
                    .border_1()
                    .border_color(t.accent)
                    .shadow_md()
                    .text_sm()
                    .text_color(t.fg_strong)
                    .p_2()
                    .child(message)
                    .child(
                        h_flex()
                            .mt_2()
                            .gap_2()
                            .when(self.file.save_failed, |row| {
                                row.child(Self::button(
                                    "save-another-file",
                                    "Save As…",
                                    true,
                                    cx,
                                    |s, _, cx| s.save_drawing(true, cx),
                                ))
                            })
                            .child(Self::button(
                                "dismiss-file-error",
                                "Dismiss",
                                false,
                                cx,
                                |s, _, cx| {
                                    s.file.error = None;
                                    cx.notify();
                                },
                            )),
                    ),
            )
        })
        .id("drawing")
        .on_drop(cx.listener(|this, d: &ShapeDrag, w, cx| {
            let mouse = w.mouse_position();
            let (x, y) = this.core.flow.read(cx).canvas_origin();
            let sketch_on = this.sketch_on(cx);
            let alt = w.modifiers().alt;
            this.edit(cx, |s| {
                let p = s
                    .viewport
                    .screen_to_flow(mouse.x.as_f32() - x, mouse.y.as_f32() - y);
                let mut n = card(&s.unique_id("shape"), &d.name, &d.key);
                n.sketch = sketch_on;
                let (width, height) = n.dimensions();
                n.position = FlowPoint::new(p.x - width / 2., p.y - height / 2.);
                tools::place_shape(s, n, alt);
            });
            w.focus(&this.core.flow.focus_handle(cx), cx);
        }));
        let wide = window.viewport_size().width.as_f32() >= 1100.;
        h_flex()
            .size_full()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    if s.radial.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .capture_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                let k = &e.keystroke;
                if s.port_input.focus_handle(cx).is_focused(w) {
                    if k.key == "enter"
                        && !k.modifiers.platform
                        && !k.modifiers.alt
                        && !k.modifiers.control
                    {
                        cx.stop_propagation();
                        if !e.is_held {
                            s.commit_port_input(w, cx);
                        }
                        return;
                    } else if k.key == "escape" {
                        cx.stop_propagation();
                        s.cancel_port_input(w, cx);
                        return;
                    }
                }
                if s.page_input.focus_handle(cx).is_focused(w) {
                    if k.key == "enter"
                        && !k.modifiers.platform
                        && !k.modifiers.alt
                        && !k.modifiers.control
                    {
                        cx.stop_propagation();
                        if !e.is_held {
                            s.commit_page_input(w, cx);
                        }
                        return;
                    } else if k.key == "escape" {
                        cx.stop_propagation();
                        s.cancel_page_input(w, cx);
                        return;
                    }
                }
                if s.component_input.focus_handle(cx).is_focused(w) {
                    if k.key == "enter"
                        && !k.modifiers.platform
                        && !k.modifiers.alt
                        && !k.modifiers.control
                    {
                        cx.stop_propagation();
                        if !e.is_held {
                            s.commit_component_rename(w, cx);
                        }
                        return;
                    } else if k.key == "escape" {
                        cx.stop_propagation();
                        s.cancel_component_rename(w, cx);
                        return;
                    }
                }
                if !s.presenting
                    && !k.modifiers.platform
                    && !k.modifiers.control
                    && !k.modifiers.alt
                    && k.modifiers.shift
                    && k.key.eq_ignore_ascii_case("k")
                    && s.editing.is_none()
                    && s.slash.is_none()
                    && s.file_input.is_none()
                    && !s.search.focus_handle(cx).is_focused(w)
                    && !s.page_input.focus_handle(cx).is_focused(w)
                    && !s.bookmark_input.focus_handle(cx).is_focused(w)
                    && !s.port_input.focus_handle(cx).is_focused(w)
                    && !s.layers_input.focus_handle(cx).is_focused(w)
                    && !s.component_input.focus_handle(cx).is_focused(w)
                    && !s.slash_input.focus_handle(cx).is_focused(w)
                    && !s.slide_title_input.focus_handle(cx).is_focused(w)
                    && !s.slide_notes_input.focus_handle(cx).is_focused(w)
                {
                    cx.stop_propagation();
                    if !e.is_held {
                        s.toggle_components(w, cx);
                    }
                    return;
                }
                if k.modifiers.platform && !k.modifiers.alt && !k.modifiers.control && k.key == "s"
                {
                    cx.stop_propagation();
                    if !e.is_held {
                        if s.editing.is_some() {
                            s.commit_label(cx);
                            w.focus(&s.core.flow.focus_handle(cx), cx);
                        }
                        s.save_drawing(k.modifiers.shift, cx);
                    }
                } else if k.modifiers.platform
                    && !k.modifiers.alt
                    && !k.modifiers.control
                    && !k.modifiers.shift
                    && k.key.eq_ignore_ascii_case("f")
                {
                    cx.stop_propagation();
                    if !e.is_held {
                        if s.editing.is_some() {
                            s.commit_label(cx);
                            w.focus(&s.core.flow.focus_handle(cx), cx);
                        }
                        s.open_find(w, cx);
                    }
                }
            }))
            .key_context(crate::flow_space::dashboard_key_context(
                cx.platform_info().os,
                ID,
            ))
            .when(
                !self.focus
                    && !self.presenting
                    && (self.pane == Pane::Source
                        || (self.show_library && (wide || !self.properties))),
                |el| el.child(self.palette(cx)),
            )
            .child(canvas)
            .when(
                !self.focus && !self.presenting && self.properties && self.pane != Pane::Source,
                |el| el.child(self.inspector(cx)),
            )
    }
}
impl Dashboard for Architecture {
    crate::mcp::register!(Architecture);
    fn modal(&self, _: &App) -> Option<subspace_framework::dashboard::Modal> {
        self.file_input
            .as_ref()
            .and_then(WeakEntity::upgrade)
            .map(|_| subspace_framework::dashboard::Modal::Dialog)
    }
    const ID: &'static str = ID;
    const TITLE: &'static str = "Draw";
    const DESCRIPTION: &'static str = "Freeform shapes, flowcharts, C4 and cloud diagrams";
    fn settings() -> BoardSettings {
        BoardSettings {
            description: Self::DESCRIPTION,
            ..Default::default()
        }
    }
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let lib = Rc::new(RefCell::new(Library::new()));
        let library = lib.clone();
        let owner = cx.weak_entity();
        let core = FlowSpaceCore::new_fit(
            vec![],
            vec![],
            move |g, state| {
                let state = state.clone();
                let preview_state = state.clone();
                let edge_owner = owner.clone();
                let label_owner = owner.clone();
                g.no_node_chrome()
                    .quiet_ports()
                    .viewport_portal(move |_, window, cx| {
                        let state = preview_state.read(cx);
                        insertion::drag_plan(state, window.modifiers().alt)
                            .map_or_else(|| div().into_any_element(), |plan| plan.preview(state,cx))
                    })
                    .suppress_context_menu(true)
                    .default_renderer(move |n, _, cx| {
                        let id = n.id.clone();
                        let owner = owner.clone();
                        if kind(n) == "text" && owner.upgrade().is_some_and(|editor| {
                            matches!(&editor.read(cx).editing, Some(LabelTarget::Note(active)) if active == &id)
                        }) {
                            return div().size_full().into_any_element();
                        }
                        let (
                            zoom,
                            detail,
                            child_count,
                            proxy_count,
                            page_names,
                            doc_style,
                            design_system,
                        ) = {
                            let s = state.read(cx);
                            let page_names = owner
                                .upgrade()
                                .map(|editor| editor.read(cx).page_names())
                                .unwrap_or_default();
                            let boundary = formats::kind(n) == "Boundary";
                            (
                                s.viewport.zoom,
                                s.detail_level(),
                                if boundary {
                                    s.boundary_descendant_count(n.id.as_str())
                                } else {
                                    0
                                },
                                if boundary {
                                    s.boundary_proxy_edge_count(n.id.as_str())
                                } else {
                                    0
                                },
                                page_names,
                                s.active_visual_style(),
                                s.design_system.clone(),
                            )
                        };
                        let drill_owner = owner.clone();
                        let links = paint::LinkContext {
                            page_names,
                            on_drill: Rc::new(move |page_id, w, cx| {
                                let _ = drill_owner.update(cx, |s, cx| {
                                    s.switch_page(
                                        page_id.as_ref(),
                                        pages::NavMode::Drill,
                                        Some(w),
                                        cx,
                                    );
                                });
                            }),
                        };
                        div()
                            .size_full()
                            .child(paint::node(
                                n,
                                &lib.borrow(),
                                zoom,
                                detail,
                                child_count,
                                proxy_count,
                                Some(state.clone()),
                                Some(&links),
                                doc_style,
                                &design_system,
                                cx,
                            ))
                            .on_mouse_down(MouseButton::Left, move |e, w, cx| {
                                if e.click_count == 2 {
                                    let _ =
                                        owner.update(cx, |s, cx| s.begin_label(id.clone(), w, cx));
                                    cx.stop_propagation();
                                }
                            })
                            .into_any_element()
                    })
                    .on_edge_created(|_, id, s| {
                        let sketch = s.style == VisualStyle::Clean && sketch::active(s);
                        if let Some(e) = s.edges.iter_mut().find(|e| e.id == *id) {
                            connector(e);
                            e.sketch = sketch;
                        }
                    })
                    .on_edge_label_double_click(move |edge_id, target, w, cx| {
                        let _ = label_owner.update(cx, |s, cx| {
                            s.begin_edge_label_target(edge_id.clone(), target.clone(), w, cx)
                        });
                    })
                    .edge_toolbar(move |e, state, _, cx| {
                        let owner = edge_owner.clone();
                        let add_owner = edge_owner.clone();
                        let id = e.id.clone();
                        let add_id = e.id.clone();
                        edge_actions(
                            e,
                            state,
                            Some(Box::new(move |w, cx| {
                                let _ =
                                    owner.update(cx, |s, cx| s.begin_edge_label(id.clone(), w, cx));
                            })),
                            Some(Box::new(move |w, cx| {
                                let _ = add_owner
                                    .update(cx, |s, cx| s.begin_add_edge_label(add_id.clone(), w, cx));
                            })),
                            cx,
                        )
                    })
            },
            cx,
        );
        core.state.update(cx, |st, _| st.selection_on_drag = true);
        let inline = cx.new(|cx| InputState::new(window, cx).placeholder("Label"));
        let note = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 8)
                .submit_on_enter(true)
                .placeholder("Type a note")
        });
        cx.subscribe_in(&note, window, |s, _, event: &InputEvent, w, cx| {
            if matches!(
                event,
                InputEvent::Blur | InputEvent::PressEnter { shift: false, .. }
            ) && s.editing_note()
            {
                s.commit_label(cx);
                if matches!(event, InputEvent::PressEnter { .. }) {
                    w.focus(&s.core.flow.focus_handle(cx), cx);
                }
            }
        })
        .detach();
        cx.subscribe_in(&inline, window, |s, _, event: &InputEvent, w, cx| {
            if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. })
                && s.editing.is_some()
                && !s.editing_note()
            {
                s.commit_label(cx);
                if matches!(event, InputEvent::PressEnter { .. }) {
                    w.focus(&s.core.flow.focus_handle(cx), cx);
                }
            }
        })
        .detach();
        let slash_input = cx
            .new(|cx| InputState::new(window, cx).placeholder("Insert shape, stencil or layout…"));
        cx.subscribe_in(&slash_input, window, |s, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                if let Some(state) = s.slash.as_mut() {
                    state.selected = 0;
                }
                cx.notify();
            }
        })
        .detach();
        let bookmark_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Name this view…"));
        let find_input = cx
            .new(|cx| InputState::new(window, cx).placeholder("Find shapes, roles or connectors…"));
        cx.subscribe_in(&find_input, window, |s, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) && s.find_open {
                s.update_find_results(true, cx);
            }
        })
        .detach();
        let layers_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Filter layers (name, role, locked, hidden)…")
        });
        cx.subscribe_in(&layers_input, window, |_, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        let port_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Port name (e.g. sql)"));
        cx.subscribe_in(&port_input, window, |s, _, event: &InputEvent, w, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                s.commit_port_input(w, cx);
            }
        })
        .detach();
        let page_input = cx.new(|cx| InputState::new(window, cx).placeholder("New page name…"));
        cx.subscribe_in(&page_input, window, |s, _, event: &InputEvent, w, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                s.commit_page_input(w, cx);
            }
        })
        .detach();
        let component_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Component name…"));
        cx.subscribe_in(
            &component_input,
            window,
            |s, _, event: &InputEvent, w, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    s.commit_component_rename(w, cx);
                }
            },
        )
        .detach();
        let history_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Checkpoint name (optional)..."));
        cx.subscribe_in(&history_input, window, |_, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        let slide_title_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Slide title…"));
        cx.subscribe_in(
            &slide_title_input,
            window,
            |s, _, event: &InputEvent, w, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    s.commit_slide_input(w, cx);
                }
            },
        )
        .detach();
        let slide_notes_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Optional presenter note…"));
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search AWS, Azure, SQL…"));
        cx.subscribe(&search, |s, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                s.filter(cx);
                cx.notify();
            }
        })
        .detach();
        cx.observe(&core.state, |s, state, cx| {
            {
                let state = state.read(cx);
                let preview = s
                    .layout_preview
                    .as_ref()
                    .map(|session| session.baseline_nodes.as_slice());
                s.file
                    .refresh_with_nodes(state, preview, &s.doc_pages, &s.active_page_id);
            }
            s.queue_recovery(cx);
            cx.notify();
        })
        .detach();
        let workspace_defaults = defaults_store::default_path()
            .map(|path| defaults_store::load(&path))
            .unwrap_or_default();
        let keep_tool = workspace_defaults.sticky.unwrap_or(false);
        let mut space = Self {
            file_input: None,
            recent: Default::default(),
            recovery: Default::default(),
            file: Default::default(),
            paint_channel: palette::Channel::Fill,
            show_style: false,
            show_frame: false,
            show_text: false,
            copied_style: None,
            branch: None,
            inline,
            note,
            editing: None,
            draft_text: None,
            pen: Vec::new(),
            pen_samples: Vec::new(),
            pen_start: None,
            force_pressure: None,
            pause: Default::default(),
            keep_tool,
            workspace_defaults,
            defaults_menu_open: false,
            space_pan: false,
            tool: "select",
            drag: None,
            empty_sketch: false,
            show_library: false,
            core,
            library,
            pane: Pane::C4,
            pointer: None,
            slash: None,
            slash_input,
            radial: None,
            views_open: false,
            bookmark_input,
            renaming_bookmark: None,
            find_input,
            find_open: false,
            find_needs_focus: false,
            find_clear_pending: false,
            find_matches: Vec::new(),
            find_active: 0,
            layers_open: false,
            layers_needs_focus: false,
            layers_clear_pending: false,
            layers_input,
            layers_selected: None,
            layout_open: false,
            layout_preview: None,
            search,
            page: 0,
            label: cx.new(|cx| TextareaState::new(window, cx).rows(3)),
            port_input,
            port_role: gpui_flow::HandleType::Source,
            port_side: gpui_flow::HandlePosition::Right,
            port_renaming: None,
            source: cx.new(|cx| TextareaState::new(window, cx).rows(16)),
            target: None,
            pending_source: None,
            toast: "Click to insert or drag a shape onto the canvas.".into(),
            installing: false,
            installed: false,
            request: 0,
            properties: false,
            focus: false,
            dock_revealed: false,
            focus_panels: None,
            doc_pages: vec![formats::DrawingPage {
                id: formats::DEFAULT_PAGE_ID.to_owned(),
                name: formats::DEFAULT_PAGE_NAME.to_owned(),
                graph: formats::empty_page_document(),
            }],
            active_page_id: formats::DEFAULT_PAGE_ID.to_owned(),
            page_histories: HashMap::new(),
            nav_back: Vec::new(),
            nav_forward: Vec::new(),
            breadcrumbs: vec![formats::DEFAULT_PAGE_ID.to_owned()],
            pages_open: false,
            page_input,
            renaming_page: None,
            components_open: false,
            component_renaming: None,
            component_input,
            design_system_open: false,
            ds_selected_role: gpui_flow::SemanticRole::Service,
            ds_status: None,
            history_open: false,
            history_scrub: None,
            history_input,
            history_renaming: None,
            history_status: None,
            present_open: false,
            presenting: false,
            present_panels: None,
            editing_slide_id: None,
            slide_title_input,
            slide_notes_input,
            slide_progressive: true,
            packs: vec![],
            index: vec![],
            refresh: false,
        };
        Self::load_packs(cx);
        space.find_recovery(cx);
        space.update_recent(recent::Change::Load, cx);
        if stencils::cloud_path().is_ok_and(|p| p.exists()) {
            space.cloud(false, cx);
        }
        space
    }
    fn render_toolbar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let width = window.viewport_size().width.as_f32();
        let compact = width < 1100.;
        let paper_label = width >= 1360.;
        let focus_label = width >= 1340.;
        let bar = h_flex()
            .items_center()
            .gap_1()
            .child(self.document_title(compact, cx))
            .child(self.file_menu(cx))
            .child(tb(
                "libraries",
                IconName::Layers,
                if compact { "" } else { "Shapes" },
                "Shape libraries",
                self.show_library || self.pane == Pane::Source,
                move |s, cx| {
                    if s.focus {
                        s.focus = false;
                        s.dock_revealed = false;
                        s.focus_panels = None;
                    }
                    if s.pane == Pane::Source {
                        s.pane = Pane::C4;
                        s.show_library = true;
                    } else {
                        s.show_library = !s.show_library;
                    }
                    if compact && s.show_library {
                        s.properties = false;
                    }
                    cx.notify();
                },
                cx,
            ))
            .child(self.style_menu(cx))
            .child(self.paper_menu(paper_label, cx));
        Some(
            bar.child(tb(
                "properties",
                IconName::PanelRight,
                if compact { "" } else { "Inspector" },
                "Show or hide properties",
                self.properties && self.pane != Pane::Source,
                move |s, cx| {
                    if s.focus {
                        s.focus = false;
                        s.dock_revealed = false;
                        s.focus_panels = None;
                    }
                    if s.pane == Pane::Source {
                        s.pane = Pane::C4;
                        s.properties = true;
                    } else {
                        s.properties = !s.properties;
                    }
                    if compact && s.properties {
                        s.show_library = false;
                    }
                    cx.notify();
                },
                cx,
            ))
            .child(tb(
                "focus-mode",
                if self.focus {
                    IconName::Minimize2
                } else {
                    IconName::Maximize2
                },
                if focus_label { "Focus" } else { "" },
                if self.focus {
                    "Exit focus mode · F / Esc"
                } else {
                    "Focus mode · F"
                },
                self.focus,
                move |s, cx| s.set_focus(!s.focus, None, cx),
                cx,
            ))
            .child(tb(
                "find-in-diagram",
                IconName::Search,
                if width >= 1440. { "Find" } else { "" },
                "Find in diagram · ⌘F",
                self.find_open,
                move |s, cx| s.toggle_find_deferred(cx),
                cx,
            ))
            .into_any_element(),
        )
    }
    fn keys(&self) -> &'static [KeyHelp] {
        static KEYS: std::sync::LazyLock<Vec<KeyHelp>> = std::sync::LazyLock::new(|| {
            [
                KeyHelp::new("V / Esc", "Select or cancel drawing"),
                KeyHelp::new("R / D / O / Y", "Rectangle / diamond / ellipse / triangle"),
                KeyHelp::new("A / L", "Drag between shapes for an arrow / line"),
                KeyHelp::new("T", "Place text or double-click blank canvas"),
                KeyHelp::new(
                    "P",
                    "Draw freehand · Pause on a loop to shape it · Option keeps ink",
                ),
                KeyHelp::new("E", "Erase ink and links · Shift for whole strokes"),
                KeyHelp::new(
                    "Shape arrows",
                    "Click to add · Drag to connect · Right-click to choose",
                ),
                KeyHelp::new("Drag", "Select shapes on the canvas"),
                KeyHelp::new("H / Hold Space", "Pan the canvas"),
                KeyHelp::new("Shift / Option", "Resize proportionally / bypass snapping"),
                KeyHelp::new("Enter / F2", "Edit selected label on canvas"),
                KeyHelp::new("⌘B / ⌘I", "Bold / italic label"),
                KeyHelp::new("Shape key, Enter", "Place a shape and type its label"),
                KeyHelp::new("⌘S / ⇧⌘S", "Save drawing / Save As"),
                KeyHelp::new("/", "Open slash palette at pointer"),
                KeyHelp::new(
                    "⇧R",
                    "Open radial context menu (1–8, arrows, or right-drag flick)",
                ),
                KeyHelp::new("B / 1–9", "Saved views / jump to bookmark 1–9"),
                KeyHelp::new("M", "Toggle minimap"),
                KeyHelp::new("Z", "Cycle semantic zoom"),
                KeyHelp::new("C", "Collapse or expand boundary"),
                KeyHelp::new("⇧L", "Toggle layers panel"),
                KeyHelp::new("⇧K", "Reusable components & instances"),
                KeyHelp::new("⇧S", "Slides & request journeys"),
                KeyHelp::new("⇧↵", "Start / exit presentation"),
                KeyHelp::new("⇧A", "Preview and apply layouts"),
                KeyHelp::new("⇧P", "Pin or unpin shapes in layout"),
                KeyHelp::new("⇧Y", "Switch visual style"),
                KeyHelp::new("⇧D", "Design system tokens"),
                KeyHelp::new("⇧V", "Version history and object recovery"),
                KeyHelp::new("F / ⌘\\", "Toggle focus mode"),
                KeyHelp::new("⌘F", "Find in diagram"),
                KeyHelp::new("⌘[ / ⌘]", "Back / forward pages"),
                KeyHelp::new("⌘↓ / ⌘↑", "Drill into linked page / go up"),
                KeyHelp::new("[ / ]", "Cycle the selected basic shape backward / forward"),
                KeyHelp::new(
                    "⌘Enter / ⌘Arrow",
                    "Add a connected step to the right / in a direction",
                ),
                KeyHelp::new(
                    "Right-click",
                    "Show actions for a shape, connection or canvas",
                ),
            ]
            .into_iter()
            .chain(STANDARD_KEYS.iter().copied().filter(|key| {
                !["Hold T", "Scroll / Drag", "Cmd+R", "Enter / Space"].contains(&key.key)
            }))
            .collect()
        });
        &KEYS
    }
    fn status(&self, cx: &App) -> Option<SharedString> {
        self.core.status(cx)
    }
    fn reload(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        Self::load_packs(cx);
    }
}
