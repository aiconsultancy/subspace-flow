use super::*;
use gpui_flow::gestures::GestureMatch;
use gpui_flow::{Connection, EdgeType, MarkerType};
use gpui_kit::component::{Colorize as _, Icon, menu::PopupMenuItem, tooltip::Tooltip};
use subspace_framework::dashboard::{Tokens, action, anchored};

const TOOL_GROUPS: &[&[(&str, IconName, &str, &str)]] = &[
    &[
        ("select", IconName::MousePointer2, "v", "Select · V / Esc"),
        ("hand", IconName::Hand, "h", "Pan · H or hold Space"),
    ],
    &[
        ("rectangle", IconName::Square, "r", "Rectangle · R"),
        ("diamond", IconName::Diamond, "d", "Diamond · D"),
        ("ellipse", IconName::Circle, "o", "Ellipse · O"),
        ("triangle", IconName::Triangle, "y", "Triangle · Y"),
    ],
    &[
        (
            "arrow",
            IconName::ArrowRight,
            "a",
            "Connect shapes with an arrow · A",
        ),
        (
            "line",
            IconName::Minus,
            "l",
            "Connect shapes with a line · L",
        ),
    ],
    &[
        ("text", IconName::Type, "t", "Text · T"),
        ("pencil", IconName::Pencil, "p", "Pencil · P"),
        (
            "eraser",
            IconName::Eraser,
            "e",
            "Erase ink and connections · E",
        ),
    ],
];

pub(super) fn shortcut(key: &str) -> Option<&'static str> {
    TOOL_GROUPS
        .iter()
        .flat_map(|group| group.iter())
        .find(|t| t.2 == key)
        .map(|t| t.0)
}

pub(super) fn active_ink(t: &Tokens) -> Hsla {
    t.accent.mix_oklab(t.fg_strong, 0.5)
}

fn count_label(count: usize) -> String {
    format!("{count} {}", if count == 1 { "item" } else { "items" })
}

pub(super) fn arrange_all(s: &mut FlowState) {
    s.push_document_undo();
    arrange(&mut s.nodes, &s.edges);
    fit(s);
}

pub(crate) fn constrained(a: FlowPoint, b: FlowPoint, tool: &str, shift: bool) -> FlowPoint {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    if !shift || dx.hypot(dy) < 5. {
        return b;
    }
    match tool {
        "arrow" | "line" => {
            let step = std::f32::consts::FRAC_PI_4;
            let angle = (dy.atan2(dx) / step).round() * step;
            let len = dx.hypot(dy);
            FlowPoint::new(a.x + len * angle.cos(), a.y + len * angle.sin())
        }
        "text" | "pencil" | "eraser" => b,
        _ => {
            let side = dx.abs().max(dy.abs()).max(64.);
            FlowPoint::new(a.x + side.copysign(dx), a.y + side.copysign(dy))
        }
    }
}

fn bounds(a: FlowPoint, b: FlowPoint, tool: &str) -> (FlowPoint, f32, f32) {
    let (w, h) = ((a.x - b.x).abs(), (a.y - b.y).abs());
    if w.max(h) < 5. {
        let (w, h) = if tool == "text" {
            (160., 44.)
        } else {
            (160., 88.)
        };
        return (FlowPoint::new(a.x - w / 2., a.y - h / 2.), w, h);
    }
    (
        FlowPoint::new(a.x.min(b.x), a.y.min(b.y)),
        w.max(64.),
        h.max(44.),
    )
}

pub(super) fn place_shape(s: &mut FlowState, n: FlowNode, bypass: bool) {
    let split = insertion::plan(s, &n, bypass);
    place(s, n);
    if let Some(plan) = split {
        plan.apply(s);
    }
}

fn node_at(s: &FlowState, p: FlowPoint, margin: f32) -> Option<SharedString> {
    s.nodes
        .iter()
        .filter(|n| {
            let (w, h) = n.dimensions();
            !n.hidden
                && kind(n) != "Boundary"
                && n.stroke_points.is_empty()
                && (-margin..=w + margin).contains(&(p.x - n.position.x))
                && (-margin..=h + margin).contains(&(p.y - n.position.y))
        })
        .max_by_key(|n| n.z_index)
        .map(|n| n.id.clone())
}

pub(crate) enum LinkDrop {
    Loose,
    Blocked,
    Attached(Connection),
}

fn link_drop(s: &FlowState, a: FlowPoint, b: FlowPoint) -> LinkDrop {
    link_drop_at_zoom(s, a, b, s.viewport.zoom)
}

pub(crate) fn link_drop_at_zoom(s: &FlowState, a: FlowPoint, b: FlowPoint, zoom: f32) -> LinkDrop {
    let Some(source) = node_at(s, a, 0.) else {
        return LinkDrop::Loose;
    };
    target_at_zoom(s, source, b, zoom)
}
pub(super) fn target_drop(s: &FlowState, source: SharedString, b: FlowPoint) -> LinkDrop {
    target_at_zoom(s, source, b, s.viewport.zoom)
}

pub(crate) fn snap_node(s: &FlowState, point: FlowPoint, zoom: f32) -> Option<SharedString> {
    node_at(s, point, 0.).or_else(|| node_at(s, point, 10. / zoom))
}

pub(crate) fn target_at_zoom(
    s: &FlowState,
    source: SharedString,
    b: FlowPoint,
    zoom: f32,
) -> LinkDrop {
    let Some(target) = snap_node(s, b, zoom) else {
        return LinkDrop::Loose;
    };
    let connection = Connection {
        source,
        target,
        source_handle: None,
        target_handle: None,
    };
    if s.is_valid_connection(&connection) {
        LinkDrop::Attached(connection)
    } else {
        LinkDrop::Blocked
    }
}

pub(crate) fn append_link(
    s: &mut FlowState,
    connection: &Connection,
    id: SharedString,
    arrow: bool,
) -> bool {
    let sketch = s.style == gpui_flow::VisualStyle::Clean && sketch::active(s);
    let count = s.edges.len();
    s.add_edge_from_connection(connection, id);
    let Some(e) = s.edges.get_mut(count) else {
        return false;
    };
    e.floating = true;
    e.edge_type = EdgeType::Straight;
    e.marker_end = if arrow {
        crate::flow_space::ARROW_HEAD
    } else {
        MarkerType::None
    };
    e.sketch = sketch;
    true
}

pub(super) fn connect(s: &mut FlowState, connection: Connection, arrow: bool) {
    connect_with_defaults(
        s,
        connection,
        if arrow { "arrow" } else { "line" },
        &gpui_flow::ResolvedToolDefaults::default(),
    );
}

pub(super) fn connect_with_defaults(
    s: &mut FlowState,
    connection: Connection,
    tool: &str,
    defaults: &gpui_flow::ResolvedToolDefaults,
) {
    let id = s.unique_id("link");
    let index = s.edges.len();
    s.push_undo();
    if append_link(s, &connection, id.clone(), tool == "arrow")
        && let Some(e) = s.edges.get_mut(index)
    {
        let connector = defaults.connector(tool);
        e.edge_type = connector.route.to_edge_type();
        e.dashed = connector.dashed;
        e.marker_start = connector.start_marker;
        e.marker_end = connector.end_marker;
    }
    for n in &mut s.nodes {
        n.selected = false;
    }
    for e in &mut s.edges {
        e.selected = e.id == id;
    }
}

#[cfg(test)]
#[core::prelude::v1::test]
fn connect_and_remove_a_link_without_losing_either_box() {
    let a = card("a", "Start", "ellipse").sketch(true);
    let mut b = card("b", "Next", "rectangle").sketch(true);
    b.position = FlowPoint::new(300., 80.);
    let mut s = FlowState::new(vec![a, b], vec![]);
    let (from, to) = (FlowPoint::new(50., 20.), FlowPoint::new(350., 100.));
    assert!(matches!(link_drop(&s, from, from), LinkDrop::Blocked));
    s.viewport.zoom = 2.;
    assert!(matches!(
        link_drop(&s, from, FlowPoint::new(294., 100.)),
        LinkDrop::Loose
    ));
    let LinkDrop::Attached(connection) = link_drop(&s, from, FlowPoint::new(296., 100.)) else {
        panic!("target within ten screen pixels should snap")
    };
    connect(&mut s, connection, true);
    assert!(matches!(link_drop(&s, from, to), LinkDrop::Blocked));
    assert!(s.edges[0].sketch && s.edges[0].floating);
    assert!(s.delete_selected());
    assert_eq!(s.nodes.len(), 2);
    assert!(s.edges.is_empty());
    assert!(s.undo());
    assert_eq!(s.edges[0].marker_end, MarkerType::ArrowClosed);
}

#[cfg(test)]
#[core::prelude::v1::test]
fn tool_groups_cover_every_tool_and_shortcut_uniquely() {
    assert_eq!(TOOL_GROUPS.len(), 4);
    let mut ids = std::collections::HashSet::new();
    let mut keys = std::collections::HashSet::new();
    let mut count = 0;
    for (index, group) in TOOL_GROUPS.iter().enumerate() {
        assert!(!group.is_empty(), "group {index} should not be empty");
        for &(id, _, key, tip) in group.iter() {
            assert!(!tip.is_empty());
            assert!(ids.insert(id), "duplicate tool id {id}");
            assert!(keys.insert(key), "duplicate shortcut {key}");
            assert_eq!(shortcut(key), Some(id));
            count += 1;
        }
    }
    assert_eq!(count, 11);
    for (key, id) in [
        ("v", "select"),
        ("h", "hand"),
        ("r", "rectangle"),
        ("d", "diamond"),
        ("o", "ellipse"),
        ("y", "triangle"),
        ("a", "arrow"),
        ("l", "line"),
        ("t", "text"),
        ("p", "pencil"),
        ("e", "eraser"),
    ] {
        assert_eq!(shortcut(key), Some(id));
    }
    for unknown in ["", "z", "q", "V", "escape"] {
        assert_eq!(shortcut(unknown), None);
    }
}

impl Architecture {
    pub(super) fn end_pan(&self, cx: &mut Context<Self>) {
        self.core.state.update(cx, |st, cx| {
            st.pan_drag = None;
            cx.notify();
        });
        cx.notify();
    }

    pub(super) fn pan_layer(&self, cx: &mut Context<Self>) -> AnyElement {
        let panning = self.core.state.read(cx).pan_drag.is_some();
        div()
            .absolute()
            .inset_0()
            .occlude()
            .cursor(if panning {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::OpenHand
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, e: &MouseDownEvent, w, cx| {
                    w.focus(&s.core.flow.focus_handle(cx), cx);
                    s.core.state.update(cx, |st, cx| {
                        st.start_pan((e.position.x.as_f32(), e.position.y.as_f32()));
                        cx.notify();
                    });
                }),
            )
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                if s.core.state.read(cx).pan_drag.is_some() {
                    s.core.state.update(cx, |st, cx| {
                        st.update_pan((e.position.x.as_f32(), e.position.y.as_f32()));
                        cx.notify();
                    });
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, cx| s.end_pan(cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|s, _, _, cx| s.end_pan(cx)))
            .into_any_element()
    }
    pub(super) fn tools(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = flow_tokens(cx);
        let ink = active_ink(&t);
        let mut elements = Vec::with_capacity(TOOL_GROUPS.len() * 2 - 1);
        for (index, group) in TOOL_GROUPS.iter().enumerate() {
            if index > 0 {
                elements.push(
                    div()
                        .w(px(1.))
                        .h(px(20.))
                        .mx(px(4.))
                        .bg(t.line)
                        .into_any_element(),
                );
            }
            elements.push(
                h_flex()
                    .items_center()
                    .gap(px(2.))
                    .children(group.iter().map(|&(id, icon, key, tip)| {
                        let active = self.tool == id;
                        v_flex()
                            .id(id)
                            .role(Role::Button)
                            .aria_label(tip)
                            .focusable()
                            .tab_stop(true)
                            .cursor_pointer()
                            .items_center()
                            .justify_center()
                            .w(px(34.))
                            .h(px(38.))
                            .rounded_lg()
                            .gap(px(2.))
                            .border_1()
                            .border_color(if active {
                                t.accent.opacity(0.65)
                            } else {
                                transparent_black()
                            })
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
                            .active(move |el| el.bg(t.button_on))
                            .focus_visible(move |el| el.border_color(t.fg_strong))
                            .tooltip(move |w, cx| Tooltip::new(tip).build(w, cx))
                            .child(Icon::new(icon).size(px(15.)).text_color(if active {
                                ink
                            } else {
                                t.fg_strong
                            }))
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .line_height(px(11.))
                                    .font_weight(if active {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if active { ink } else { t.muted })
                                    .child(key.to_uppercase()),
                            )
                            .on_click(cx.listener(move |s, _, w, cx| s.select_tool(id, w, cx)))
                    }))
                    .into_any_element(),
            );
        }
        elements
    }
    pub(super) fn select_tool(
        &mut self,
        tool: &'static str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.discard_history_scrub(cx);
        if self.layout_open || self.layout_preview.is_some() {
            self.cancel_layout_preview(w, cx);
        }
        self.tool = tool;
        self.slash = None;
        self.defaults_menu_open = false;
        if tool != "select" {
            self.views_open = false;
            self.renaming_bookmark = None;
            self.components_open = false;
            self.component_renaming = None;
            self.core.state.update(cx, |st, cx| {
                let mut changed = false;
                for edge in &mut st.edges {
                    if edge.selected {
                        edge.selected = false;
                        changed = true;
                    }
                }
                if changed {
                    cx.notify();
                }
            });
        }
        self.pause = Default::default();
        self.branch = None;
        self.pen.clear();
        self.reset_pen_tracking();
        self.drag = None;
        w.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn reset_pen_tracking(&mut self) {
        self.pen_samples.clear();
        self.pen_start = None;
        self.force_pressure = None;
    }

    fn build_pencil_stroke(
        &self,
        id: &str,
        defaults: &gpui_flow::ResolvedToolDefaults,
        sketch_on: bool,
    ) -> FlowNode {
        let base_width = defaults.pencil.width.map_or(2.5, f32::from);
        let (pts, pressures) = gpui_flow::ink::process_stroke_samples(
            &self.pen_samples,
            gpui_flow::ink::StrokeOptions {
                base_width,
                taper: defaults.pencil.taper,
                smoothing: defaults.pencil.smoothing,
            },
        );
        let mut node = ink::stroke_with_pressures(id, "pencil", &pts, pressures).sketch(sketch_on);
        task_tray::apply_to_ink(defaults, &mut node);
        node
    }
    pub(super) fn file_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        use canvas_file::{Destination, FileAction};
        let owner = cx.weak_entity();
        let named = self.file.current_path().is_some();
        anchored::dropdown_menu(
            action::menu_button("draw-file", IconName::File, "File", false),
            move |menu, w, cx| {
                let item = |label: &'static str, run: fn(&mut Self, &mut Context<Self>)| {
                    let owner = owner.clone();
                    PopupMenuItem::new(label).on_click(move |_, _, cx| {
                        let _ = owner.update(cx, run);
                    })
                };
                let export = owner.clone();
                let action = |label: &'static str, action: FileAction| {
                    let owner = owner.clone();
                    PopupMenuItem::new(label)
                        .disabled(!named)
                        .on_click(move |_, w, cx| {
                            let owner = owner.clone();
                            w.defer(cx, move |w, cx| {
                                _ = owner.update(cx, |s, cx| s.file_action(action, w, cx));
                            });
                        })
                };
                let switch = |label: &'static str, destination: Destination| {
                    let owner = owner.clone();
                    PopupMenuItem::new(label).on_click(move |_, w, cx| {
                        let _ =
                            owner.update(cx, |s, cx| s.switch_document(destination.clone(), w, cx));
                    })
                };
                let recent_owner = owner.clone();
                let history_owner = owner.clone();
                menu.item(switch("New drawing", Destination::New))
                    .item(switch("Open…", Destination::Picker))
                    .submenu("Open Recent", w, cx, move |mut menu, _, cx| {
                        let Some(space) = recent_owner.upgrade() else {
                            return menu;
                        };
                        let space = space.read(cx);
                        if space.recent.entries.is_empty() {
                            return menu
                                .item(PopupMenuItem::new("No recent drawings").disabled(true));
                        }
                        for (label, path) in &space.recent.entries {
                            let owner = recent_owner.clone();
                            let current = space.file.current_path() == Some(path.as_path());
                            let path = path.clone();
                            menu = menu.item(
                                PopupMenuItem::new(label.clone()).checked(current).on_click(
                                    move |_, w, cx| {
                                        _ = owner.update(cx, |s, cx| {
                                            s.switch_document(
                                                Destination::Recent(path.clone()),
                                                w,
                                                cx,
                                            )
                                        });
                                    },
                                ),
                            );
                        }
                        let owner = recent_owner.clone();
                        menu.separator()
                            .item(PopupMenuItem::new("Clear Menu").on_click(move |_, _, cx| {
                                _ = owner
                                    .update(cx, |s, cx| s.update_recent(recent::Change::Clear, cx));
                            }))
                    })
                    .item(item("Save  ⌘S", |s, cx| s.save_drawing(false, cx)))
                    .item(item("Save As…  ⇧⌘S", |s, cx| {
                        s.save_drawing(true, cx)
                    }))
                    .item(action("Rename…", FileAction::Rename))
                    .item(action("Duplicate…", FileAction::Duplicate))
                    .submenu("Export", w, cx, move |mut menu, _, _| {
                        for (label, ext) in [
                            ("SVG image…", "svg"),
                            ("Mermaid C4…", "mmd"),
                            ("D2 source…", "d2"),
                        ] {
                            let owner = export.clone();
                            menu =
                                menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                                    let _ = owner.update(cx, |s, cx| s.export(ext, cx));
                                }));
                        }
                        menu
                    })
                    .separator()
                    .item(item("Open example drawing", |s, cx| s.load_sample(cx)))
                    .item(item("Edit diagram source", |s, cx| {
                        s.pane = Pane::Source;
                        cx.notify();
                    }))
                    .item(
                        PopupMenuItem::new("Version history…  ⇧V").on_click(move |_, w, cx| {
                            let owner = history_owner.clone();
                            _ = owner.update(cx, |s, cx| s.toggle_history(w, cx));
                        }),
                    )
            },
        )
        .into_any_element()
    }
    pub(super) fn paper_menu(&self, show_label: bool, cx: &mut Context<Self>) -> AnyElement {
        use gpui_flow::{PaperPattern, PaperTone};
        let paper = self.core.state.read(cx).paper;
        let interactive = self.core.state.read(cx).interactive;
        let owner = cx.weak_entity();
        let mut trigger = action::toolbar_button(
            "draw-paper",
            IconName::LayoutGrid,
            "Canvas grid and paper",
            (action::Intent::Neutral, false),
            cx,
        )
        .latched(!paper.is_default())
        .dropdown_caret(true);
        if show_label {
            trigger = trigger.label("Paper");
        }
        anchored::dropdown_menu(trigger, move |menu, _, _| {
            let pattern_item = |label: &'static str, pattern: PaperPattern| {
                let owner = owner.clone();
                PopupMenuItem::new(label)
                    .checked(paper.pattern == pattern)
                    .disabled(!interactive)
                    .on_click(move |_, _, cx| {
                        let _ = owner.update(cx, |s, cx| {
                            let next = gpui_flow::Paper {
                                pattern,
                                ..s.core.state.read(cx).paper
                            };
                            s.set_paper(next, cx);
                        });
                    })
            };
            let tone_item = |label: &'static str, tone: PaperTone| {
                let owner = owner.clone();
                PopupMenuItem::new(label)
                    .checked(paper.tone == tone)
                    .disabled(!interactive)
                    .on_click(move |_, _, cx| {
                        let _ = owner.update(cx, |s, cx| {
                            let next = gpui_flow::Paper {
                                tone,
                                ..s.core.state.read(cx).paper
                            };
                            s.set_paper(next, cx);
                        });
                    })
            };
            menu.item(pattern_item("Dots", PaperPattern::Dots))
                .item(pattern_item("Lines", PaperPattern::Lines))
                .item(pattern_item("Plain", PaperPattern::Plain))
                .separator()
                .item(tone_item("Theme paper", PaperTone::Theme))
                .item(tone_item("Warm paper", PaperTone::Warm))
                .item(tone_item("Cool paper", PaperTone::Cool))
        })
        .into_any_element()
    }
    pub(super) fn style_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        use gpui_flow::{DesignSystemPreset, VisualStyle};
        let style = self.active_style(cx);
        let design_system = self.core.state.read(cx).design_system.clone();
        let interactive = self.core.state.read(cx).interactive;
        let owner = cx.weak_entity();
        let label = if style.is_default() {
            "Style"
        } else {
            match style {
                VisualStyle::Architectural => "Arch",
                _ => style.label(),
            }
        };
        let trigger = action::toolbar_button(
            "arch-style",
            IconName::Palette,
            "Switch visual style · ⇧Y",
            (action::Intent::Neutral, false),
            cx,
        )
        .latched(!style.is_default() || !design_system.is_default())
        .dropdown_caret(true)
        .label(label);
        anchored::dropdown_menu(trigger, move |menu, _, _| {
            let mut menu = menu;
            for item in VisualStyle::ALL {
                let owner = owner.clone();
                menu = menu.item(
                    PopupMenuItem::new(item.label())
                        .checked(style == item)
                        .disabled(!interactive)
                        .on_click(move |_, _, cx| {
                            let _ = owner.update(cx, |s, cx| s.set_visual_style(item, cx));
                        }),
                );
            }
            menu = menu.separator();
            for preset in DesignSystemPreset::ALL {
                let owner = owner.clone();
                let active = design_system.preset == preset && design_system.overrides.is_empty();
                menu = menu.item(
                    PopupMenuItem::new(preset.label())
                        .checked(active)
                        .disabled(!interactive)
                        .on_click(move |_, _, cx| {
                            let _ =
                                owner.update(cx, |s, cx| s.set_design_system_preset(preset, cx));
                        }),
                );
            }
            let token_owner = owner.clone();
            menu.separator()
                .item(
                    PopupMenuItem::new("Design tokens… (⇧D)").on_click(move |_, _, cx| {
                        let _ = token_owner.update(cx, |s, cx| s.toggle_design_system(cx));
                    }),
                )
        })
        .into_any_element()
    }
    pub(super) fn sketch_on(&self, cx: &App) -> bool {
        let s = self.core.state.read(cx);
        if !self.empty_sketch && s.nodes.is_empty() {
            return false;
        }
        s.style == gpui_flow::VisualStyle::Clean
            && s.active_visual_style() == gpui_flow::VisualStyle::Pencil
    }
    pub(super) fn start_text(
        &mut self,
        a: FlowPoint,
        b: FlowPoint,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (p, width, height) = bounds(a, b, "text");
        let id = self.core.state.read(cx).unique_id("shape");
        let mut draft = card(&id, "", "text")
            .size(width, height)
            .sketch(self.sketch_on(cx));
        draft.position = p;
        let defaults = self.effective_tool_defaults(cx);
        task_tray::apply_to_note(&defaults, &mut draft);
        self.select_tool("select", w, cx);
        self.draft_text = Some(draft);
        self.begin_label(id, w, cx);
    }

    pub(super) fn point(&self, pos: Point<Pixels>, cx: &App) -> FlowPoint {
        let (x, y) = self.core.flow.read(cx).canvas_origin();
        self.core
            .state
            .read(cx)
            .viewport
            .screen_to_flow(pos.x.as_f32() - x, pos.y.as_f32() - y)
    }
    pub(super) fn preview(&self, a: FlowPoint, b: FlowPoint, cx: &App) -> AnyElement {
        let (viewport, detail, doc_style, design_system) = {
            let state = self.core.state.read(cx);
            (
                state.viewport,
                state.detail_level(),
                state.active_visual_style(),
                state.design_system.clone(),
            )
        };
        if self.tool == "eraser" {
            let path = self.pen.clone();
            let color = flow_tokens(cx).accent;
            let (x, y) = viewport.flow_to_screen(b);
            let r = eraser::RADIUS;
            return div()
                .absolute()
                .inset_0()
                .child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| {
                            let mut line = PathBuilder::stroke(px(r * 2.));
                            for (i, p) in path.iter().enumerate() {
                                let (x, y) = viewport.flow_to_screen(*p);
                                let pt = bounds.origin + point(px(x), px(y));
                                if i == 0 {
                                    line.move_to(pt);
                                } else {
                                    line.line_to(pt);
                                }
                            }
                            if let Ok(path) = line.build() {
                                window.paint_path(path, color.opacity(0.35));
                            }
                        },
                    )
                    .size_full(),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(x - r))
                        .top(px(y - r))
                        .size(px(r * 2.))
                        .rounded_full()
                        .border_2()
                        .border_color(color),
                )
                .into_any_element();
        }
        if self.tool == "pencil" {
            if self.pen_samples.len() < 2 {
                return div().into_any_element();
            }
            let defaults = self.effective_tool_defaults(cx);
            let mut n = self.build_pencil_stroke("preview", &defaults, self.sketch_on(cx));
            if defaults.pencil.gestures && self.drag.is_some() && self.pen.len() >= 6 {
                let state = self.core.state.read(cx);
                if matches!(
                    gpui_flow::gestures::recognize_gesture(state, &self.pen, state.viewport.zoom),
                    Some(GestureMatch::ScratchDelete { .. })
                ) {
                    n.stroke_color = Some(0xd94b4b);
                }
            }
            let (x, y) = viewport.flow_to_screen(n.position);
            let (w, h) = n.dimensions();
            return div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(w * viewport.zoom))
                .h(px(h * viewport.zoom))
                .child(paint::node(
                    &n,
                    &self.library.borrow(),
                    viewport.zoom,
                    detail,
                    0,
                    0,
                    None,
                    None,
                    doc_style,
                    &design_system,
                    cx,
                ))
                .into_any_element();
        }
        if self.branch.is_some() || matches!(self.tool, "arrow" | "line") {
            let (x, y) = viewport.flow_to_screen(a);
            let (u, v) = viewport.flow_to_screen(b);
            let (w, h) = ((x - u).abs() + 8., (y - v).abs() + 8.);
            let (left, top) = (x.min(u) - 4., y.min(v) - 4.);
            let color = crate::flow_space::hsla_to_u32(flow_tokens(cx).accent);
            let svg = format!(
                r##"<path d="M{} {}L{} {}" stroke="#{color:06x}" stroke-width="2" stroke-dasharray="5 3"/>"##,
                x - left,
                y - top,
                u - left,
                v - top
            );
            return div()
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(w))
                .h(px(h))
                .child(sketch::shape_ink(w, h, svg))
                .into_any_element();
        }
        let (p, w, h) = bounds(a, b, self.tool);
        let (x, y) = viewport.flow_to_screen(p);
        let mut n = card(
            "preview",
            if self.tool == "text" { "Text" } else { "" },
            self.tool,
        )
        .size(w, h)
        .sketch(self.sketch_on(cx));
        let defaults = self.effective_tool_defaults(cx);
        if self.tool == "text" {
            task_tray::apply_to_note(&defaults, &mut n);
        } else {
            task_tray::apply_to_shape(&defaults, self.tool, &mut n);
        }
        div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(w * viewport.zoom))
            .h(px(h * viewport.zoom))
            .opacity(0.75)
            .child(paint::node(
                &n,
                &self.library.borrow(),
                viewport.zoom,
                detail,
                0,
                0,
                None,
                None,
                doc_style,
                &design_system,
                cx,
            ))
            .into_any_element()
    }
    pub(super) fn drawing_layer(&self, raw: bool, cx: &mut Context<Self>) -> AnyElement {
        let t = flow_tokens(cx);
        let tool = self.tool;
        let link = matches!(tool, "arrow" | "line");
        let state = self.core.state.read(cx);
        let defaults = self.effective_tool_defaults(cx);
        let gesture = if tool == "pencil"
            && defaults.pencil.gestures
            && !raw
            && self.drag.is_some()
            && self.pen.len() >= 6
        {
            gpui_flow::gestures::recognize_gesture(state, &self.pen, state.viewport.zoom)
        } else {
            None
        };
        let drop = self
            .drag
            .filter(|_| link)
            .map(|(a, b)| link_drop(state, a, b));
        let recognized = self
            .pause
            .shape
            .as_ref()
            .filter(|_| tool == "pencil" && !raw && gesture.is_none());
        let hint: String = if tool == "brush" {
            "Format brush · Click shapes to apply the copied style".into()
        } else if let Some(gesture) = gesture.as_ref() {
            match gesture {
                GestureMatch::ScratchDelete { node_ids, edge_ids } => format!(
                    "Release to delete {} · Option keeps ink",
                    count_label(node_ids.len() + edge_ids.len())
                ),
                GestureMatch::LassoSelect { node_ids } => format!(
                    "Release to select {} · Option keeps ink",
                    count_label(node_ids.len())
                ),
                GestureMatch::AlignLine { node_ids, .. } => format!(
                    "Release to align {} shapes · Option keeps ink",
                    node_ids.len()
                ),
            }
        } else if recognized.is_some() {
            "Release for an editable shape · Option to keep ink".into()
        } else if let Some(ref drop) = drop {
            match drop {
                LinkDrop::Attached(_) => "Release to connect shapes",
                LinkDrop::Blocked => "Choose a different shape",
                LinkDrop::Loose if tool == "arrow" => "Release to draw a loose arrow",
                LinkDrop::Loose => "Release to draw a loose line",
            }
            .into()
        } else if link {
            "Drag to connect · Shift for 45° steps".into()
        } else if tool == "pencil" {
            if defaults.pencil.gestures {
                "Scratch to delete · Circle to lasso · Line across shapes to align · Option keeps ink"
                    .into()
            } else {
                "Draw a loop and pause to make a shape · Option keeps ink".into()
            }
        } else if tool == "eraser" {
            if defaults.eraser.whole {
                "Sweep to erase whole ink strokes and links · Partial to cut"
            } else {
                "Sweep to cut ink or remove links · Shift to erase whole strokes"
            }
            .into()
        } else if matches!(tool, "rectangle" | "diamond" | "ellipse" | "triangle") {
            "Click a link to insert · Option to bypass · Enter to place and label · Shift for equal sides".into()
        } else {
            "Click to place or drag to size · Shift for equal sides".into()
        };
        div()
            .absolute()
            .inset_0()
            .occlude()
            .cursor(CursorStyle::Crosshair)
            .on_modifiers_changed(cx.listener(|s, _, _, cx| {
                if s.drag.is_some() {
                    cx.notify();
                }
            }))
            .on_mouse_pressure(cx.listener(|s, e: &MousePressureEvent, _, cx| {
                if s.tool == "pencil" && s.drag.is_some() {
                    s.force_pressure = Some(gpui_flow::clamp_stroke_pressure(e.pressure));
                    if let Some(last) = s.pen_samples.last_mut() {
                        last.pressure = s.force_pressure;
                    }
                    cx.notify();
                }
            }))
            .when_some(self.drag, |el, (a, b)| {
                if let Some(n) = recognized {
                    let (x, y) = state.viewport.flow_to_screen(n.position);
                    let (w, h) = n.dimensions();
                    let z = state.viewport.zoom;
                    let detail = state.detail_level();
                    let doc_style = state.active_visual_style();
                    let child_count = if formats::kind(n) == "Boundary" {
                        paint::boundary_child_count(&state.nodes, n.id.as_str())
                    } else {
                        0
                    };
                    el.child(
                        div()
                            .absolute()
                            .left(px(x))
                            .top(px(y))
                            .w(px(w * z))
                            .h(px(h * z))
                            .child(paint::node(
                                n,
                                &self.library.borrow(),
                                z,
                                detail,
                                child_count,
                                0,
                                None,
                                None,
                                doc_style,
                                &state.design_system,
                                cx,
                            )),
                    )
                } else {
                    let mut el = el.child(self.preview(a, b, cx));
                    if matches!(tool, "rectangle" | "diamond" | "ellipse" | "triangle") {
                        let (p, w, h) = bounds(a, b, tool);
                        let mut n = card(&state.unique_id("shape"), "", tool).size(w, h);
                        n.position = p;
                        if let Some(plan) = insertion::plan(state, &n, raw) {
                            el = el.child(plan.preview(state, cx));
                        }
                    }
                    el
                }
            })
            .when_some(gesture.as_ref(), |mut el, gesture| {
                match gesture {
                    GestureMatch::ScratchDelete { node_ids, .. } => {
                        for id in node_ids {
                            let Some(node) = state.get_node(id) else {
                                continue;
                            };
                            let (x, y) = state.viewport.flow_to_screen(node.position);
                            let (w, h) = node.dimensions();
                            let z = state.viewport.zoom;
                            el = el.child(
                                div()
                                    .absolute()
                                    .left(px(x - 4.))
                                    .top(px(y - 4.))
                                    .w(px(w * z + 8.))
                                    .h(px(h * z + 8.))
                                    .rounded_md()
                                    .border_2()
                                    .border_color(rgb(0xd94b4b))
                                    .bg(rgba(0xd94b4b22)),
                            );
                        }
                    }
                    GestureMatch::LassoSelect { node_ids } => {
                        for id in node_ids {
                            let Some(node) = state.get_node(id) else {
                                continue;
                            };
                            let (x, y) = state.viewport.flow_to_screen(node.position);
                            let (w, h) = node.dimensions();
                            let z = state.viewport.zoom;
                            el = el.child(
                                div()
                                    .absolute()
                                    .left(px(x - 4.))
                                    .top(px(y - 4.))
                                    .w(px(w * z + 8.))
                                    .h(px(h * z + 8.))
                                    .rounded_md()
                                    .border_2()
                                    .border_color(t.accent)
                                    .bg(t.accent.opacity(0.10)),
                            );
                        }
                        if self.pen.len() >= 2 {
                            let points: Vec<(f32, f32)> = self
                                .pen
                                .iter()
                                .map(|point| state.viewport.flow_to_screen(*point))
                                .collect();
                            let min_x = points
                                .iter()
                                .map(|point| point.0)
                                .fold(f32::INFINITY, f32::min)
                                - 4.;
                            let min_y = points
                                .iter()
                                .map(|point| point.1)
                                .fold(f32::INFINITY, f32::min)
                                - 4.;
                            let max_x = points
                                .iter()
                                .map(|point| point.0)
                                .fold(f32::NEG_INFINITY, f32::max)
                                + 4.;
                            let max_y = points
                                .iter()
                                .map(|point| point.1)
                                .fold(f32::NEG_INFINITY, f32::max)
                                + 4.;
                            let (w, h) = ((max_x - min_x).max(1.), (max_y - min_y).max(1.));
                            let color = crate::flow_space::hsla_to_u32(t.accent);
                            let mut path = points
                                .iter()
                                .enumerate()
                                .map(|(index, (x, y))| {
                                    format!(
                                        "{}{:.2} {:.2}",
                                        if index == 0 { "M" } else { "L" },
                                        x - min_x,
                                        y - min_y
                                    )
                                })
                                .collect::<String>();
                            path.push('Z');
                            let svg = format!(
                                r##"<path d="{path}" fill="#{color:06x}" fill-opacity="0.10" stroke="#{color:06x}" stroke-width="2" stroke-dasharray="6 4" stroke-linecap="round" stroke-linejoin="round"/>"##
                            );
                            el = el.child(
                                div()
                                    .absolute()
                                    .left(px(min_x))
                                    .top(px(min_y))
                                    .w(px(w))
                                    .h(px(h))
                                    .child(sketch::shape_ink(w, h, svg)),
                            );
                        }
                    }
                    GestureMatch::AlignLine {
                        node_ids,
                        guide_start,
                        guide_end,
                        ..
                    } => {
                        for id in node_ids {
                            let Some(node) = state.get_node(id) else {
                                continue;
                            };
                            let (x, y) = state.viewport.flow_to_screen(node.position);
                            let (w, h) = node.dimensions();
                            let z = state.viewport.zoom;
                            el = el.child(
                                div()
                                    .absolute()
                                    .left(px(x - 4.))
                                    .top(px(y - 4.))
                                    .w(px(w * z + 8.))
                                    .h(px(h * z + 8.))
                                    .rounded_md()
                                    .border_2()
                                    .border_color(t.accent)
                                    .bg(t.accent.opacity(0.10)),
                            );
                        }
                        let (x1, y1) = state.viewport.flow_to_screen(*guide_start);
                        let (x2, y2) = state.viewport.flow_to_screen(*guide_end);
                        let left = x1.min(x2) - 8.;
                        let top = y1.min(y2) - 8.;
                        let w = ((x1 - x2).abs() + 16.).max(1.);
                        let h = ((y1 - y2).abs() + 16.).max(1.);
                        let color = crate::flow_space::hsla_to_u32(t.accent);
                        let svg = format!(
                            r##"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="#{color:06x}" stroke-width="2" stroke-dasharray="6 4" stroke-linecap="round"/>"##,
                            x1 - left,
                            y1 - top,
                            x2 - left,
                            y2 - top
                        );
                        el = el.child(
                            div()
                                .absolute()
                                .left(px(left))
                                .top(px(top))
                                .w(px(w))
                                .h(px(h))
                                .child(sketch::shape_ink(w, h, svg)),
                        );
                    }
                }
                el
            })
            .when_some(drop, |mut el, drop| {
                if let LinkDrop::Attached(c) = drop {
                    for id in [&c.source, &c.target] {
                        if let Some(n) = state.get_node(id) {
                            let (x, y) = state.viewport.flow_to_screen(n.position);
                            let (w, h) = n.dimensions();
                            el = el.child(
                                div()
                                    .absolute()
                                    .left(px(x - 4.))
                                    .top(px(y - 4.))
                                    .w(px(w * state.viewport.zoom + 8.))
                                    .h(px(h * state.viewport.zoom + 8.))
                                    .rounded_md()
                                    .border_2()
                                    .border_color(t.accent),
                            );
                        }
                    }
                }
                el
            })
            .child(
                div()
                    .absolute()
                    .bottom(px(70.))
                    .left(px(18.))
                    .bg(t.surface)
                    .rounded_md()
                    .px_3()
                    .py_1()
                    .text_xs()
                    .text_color(t.fg)
                    .child(format!("{hint}   ·   Esc to cancel")),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, e: &MouseDownEvent, w, cx| {
                    w.focus(&s.core.flow.focus_handle(cx), cx);
                    let p = s.point(e.position, cx);
                    if s.tool == "brush" {
                        if let Some(style) = s.copied_style
                            && let Some(id) = node_at(s.core.state.read(cx), p, 0.)
                        {
                            s.edit(cx, |st| style.paint(st, Some(&id)));
                        }
                        return;
                    }
                    s.pen.clear();
                    s.pen_samples.clear();
                    s.force_pressure = None;
                    s.pause = Default::default();
                    if s.tool == "pencil" {
                        s.pen_start = Some(std::time::Instant::now());
                        s.pen_samples.push(gpui_flow::ink::StrokeSample {
                            point: p,
                            pressure: None,
                            time_ms: 0.0,
                        });
                    } else {
                        s.pen_start = None;
                    }
                    if matches!(s.tool, "pencil" | "eraser") {
                        s.pen.push(p);
                    }
                    s.drag = Some((p, p));
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                if let Some((a, _)) = s.drag {
                    let p = s.point(e.position, cx);
                    if matches!(s.tool, "pencil" | "eraser")
                        && s.pen.len() < ink::MAX_POINTS - 1
                        && s.pen
                            .last()
                            .is_some_and(|last| (last.x - p.x).hypot(last.y - p.y) > 1.0)
                    {
                        s.pen.push(p);
                        if s.tool == "pencil" {
                            let time_ms = s
                                .pen_start
                                .map_or(0.0, |t| t.elapsed().as_secs_f64() * 1000.0);
                            s.pen_samples.push(gpui_flow::ink::StrokeSample {
                                point: p,
                                pressure: s.force_pressure,
                                time_ms,
                            });
                            s.pencil_moved(p, cx);
                        }
                    }
                    s.drag = Some((a, constrained(a, p, s.tool, e.modifiers.shift)));
                    cx.notify();
                }
            }))
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    s.drag = None;
                    s.pause = Default::default();
                    s.reset_pen_tracking();
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseUpEvent, w, cx| {
                    let Some((a, _)) = s.drag.take() else { return };
                    let b = constrained(a, s.point(e.position, cx), tool, e.modifiers.shift);
                    let drop = link.then(|| link_drop(s.core.state.read(cx), a, b));
                    let pause = std::mem::take(&mut s.pause);
                    let defaults = s.effective_tool_defaults(cx);
                    if tool == "pencil" {
                        let time_ms = s
                            .pen_start
                            .map_or(0.0, |t| t.elapsed().as_secs_f64() * 1000.0);
                        if s.pen
                            .last()
                            .is_none_or(|p| (p.x - b.x).hypot(p.y - b.y) > f32::EPSILON)
                        {
                            s.pen.push(b);
                        }
                        if s.pen_samples.last().is_none_or(|sample| {
                            (sample.point.x - b.x).hypot(sample.point.y - b.y) > f32::EPSILON
                        }) {
                            s.pen_samples.push(gpui_flow::ink::StrokeSample {
                                point: b,
                                pressure: s.force_pressure,
                                time_ms,
                            });
                        }
                    }
                    let gesture = if tool == "pencil"
                        && !e.modifiers.alt
                        && defaults.pencil.gestures
                    {
                        let state = s.core.state.read(cx);
                        gpui_flow::gestures::recognize_gesture(state, &s.pen, state.viewport.zoom)
                    } else {
                        None
                    };
                    if let Some(gesture) = gesture {
                        s.pen.clear();
                        s.pen_samples.clear();
                        s.pen_start = None;
                        s.force_pressure = None;
                        s.drag = None;
                        s.pause = Default::default();
                        let lasso = matches!(gesture, GestureMatch::LassoSelect { .. });
                        s.edit(cx, |st| {
                            st.apply_gesture(&gesture);
                        });
                        s.select_tool(if lasso { "select" } else { "pencil" }, w, cx);
                        return;
                    }
                    if tool == "pencil"
                        && !e.modifiers.alt
                        && let Some(shape) = pause.shape
                        && s.pen.last().is_some_and(|p| {
                            (p.x - b.x).hypot(p.y - b.y) * s.core.state.read(cx).viewport.zoom
                                < recognition::SLOP
                        })
                    {
                        s.edit(cx, |st| place(st, shape));
                    } else if tool == "eraser" {
                        s.pen.push(b);
                        let pen = s.pen.clone();
                        let whole = e.modifiers.shift || defaults.eraser.whole;
                        s.edit(cx, |st| eraser::erase(st, &pen, whole));
                    } else if let Some(LinkDrop::Attached(connection)) = drop {
                        s.edit(cx, move |st| {
                            connect_with_defaults(st, connection, tool, &defaults)
                        });
                    } else if matches!(drop, Some(LinkDrop::Blocked)) {
                        s.reset_pen_tracking();
                        cx.notify();
                        return;
                    } else if link || tool == "pencil" {
                        if tool != "pencil" {
                            s.pen.push(a);
                            s.pen.push(b);
                        }
                        if s.pen.len() <= 2 && (a.x - b.x).hypot(a.y - b.y) < 2. {
                            s.reset_pen_tracking();
                            cx.notify();
                            return;
                        }
                        let sketch_on = s.sketch_on(cx);
                        let id = s.core.state.read(cx).unique_id("stroke");
                        let node = if tool == "pencil" {
                            s.build_pencil_stroke(&id, &defaults, sketch_on)
                        } else {
                            let mut node = ink::stroke(&id, tool, &s.pen).sketch(sketch_on);
                            task_tray::apply_to_ink(&defaults, &mut node);
                            node
                        };
                        s.edit(cx, |st| place(st, node));
                    } else if tool == "text" {
                        s.reset_pen_tracking();
                        s.start_text(a, b, w, cx);
                        return;
                    } else {
                        let (p, width, height) = bounds(a, b, tool);
                        let sketch_on = s.sketch_on(cx);
                        let id = s.core.state.read(cx).unique_id("shape");
                        let bypass = e.modifiers.alt;
                        s.edit(cx, |st| {
                            let mut n = card(&id, "", tool).size(width, height).sketch(sketch_on);
                            n.position = p;
                            task_tray::apply_to_shape(&defaults, tool, &mut n);
                            place_shape(st, n, bypass);
                        });
                    }
                    s.select_tool(
                        if s.keep_tool || matches!(tool, "pencil" | "eraser") {
                            tool
                        } else {
                            "select"
                        },
                        w,
                        cx,
                    );
                }),
            )
            .into_any_element()
    }
}
