//! Edit a tree of topics branching out from a central idea.

mod files;
pub(crate) mod mcp;
mod model;
pub(crate) mod render;
#[cfg(test)]
mod tests;

use gpui_flow::{BackgroundPattern, NodeId};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px, rgb,
};
use subspace_framework::dashboard::action::{self, Intent};
use subspace_framework::dashboard::settings::BoardSettings;
use subspace_framework::dashboard::{Dashboard, DashboardEvent, KeyHelp, Tokens};
use subspace_framework::lucide::IconName;

use crate::flow_space::{
    DEFAULT_FIT_HEIGHT, DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH, FlowSpaceCore, canvas_shell,
    dashboard_key_context, info_banner, sidebar_footer_toast, sidebar_heading, sidebar_panel, tb,
};
use crate::sketch;

use model::{
    BRANCH_THEMES, Side, add_child_branch, add_sibling_branch, branch_side, children_of,
    delete_branch, depth_of, flip_branch_side, initial_graph, is_root_node, recolor_branch,
    rename_topic, root_id, tidy_layout, topic_accent,
};

pub const ID: &str = "mindmap";

pub struct MindMapSpace {
    core: FlowSpaceCore,
    label_input: Entity<InputState>,
    synced_node_id: Option<NodeId>,
    synced_label: SharedString,
    label_edit_recorded: bool,
    file_busy: bool,
    toast_message: SharedString,
    _input_sub: Subscription,
}

impl MindMapSpace {
    fn add_branch(&mut self, side: Option<Side>, cx: &mut Context<Self>) {
        let added = self.core.state.update(cx, |state, cx| {
            let id = add_child_branch(state, side);
            if id.is_some() {
                cx.notify();
            }
            id
        });
        if added.is_some() {
            self.label_edit_recorded = false;
            self.toast_message = match side {
                Some(Side::Left) => "Added branch to the left.".into(),
                Some(Side::Right) => "Added branch to the right.".into(),
                None => "Added child branch.".into(),
            };
        } else {
            self.toast_message = "Unlock the canvas or add a root topic first.".into();
        }
        cx.notify();
    }

    fn add_sibling(&mut self, cx: &mut Context<Self>) {
        let added = self.core.state.update(cx, |state, cx| {
            let id = add_sibling_branch(state);
            if id.is_some() {
                cx.notify();
            }
            id
        });
        if added.is_some() {
            self.label_edit_recorded = false;
            self.toast_message = "Added sibling branch.".into();
        } else {
            self.toast_message = "Select a topic to add a sibling branch.".into();
        }
        cx.notify();
    }

    fn toggle_sketch(&mut self, cx: &mut Context<Self>) {
        let enabled = self.core.state.update(cx, |state, cx| {
            if !state.interactive || state.nodes.is_empty() {
                return None;
            }
            sketch::toggle(state);
            cx.notify();
            Some(sketch::active(state))
        });
        self.toast_message = match enabled {
            Some(true) => "Sketch mode enabled. New branches inherit sketch styling.".into(),
            Some(false) => "Sketch mode disabled.".into(),
            None => "Unlock the canvas to toggle sketch mode.".into(),
        };
        cx.notify();
    }

    fn run_tidy(&mut self, cx: &mut Context<Self>) {
        let changed = self.core.state.update(cx, |state, cx| {
            let ok = tidy_layout(state);
            if ok {
                let (w, h) = state
                    .canvas_size()
                    .unwrap_or((DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT));
                state.fit_view(DEFAULT_FIT_PADDING, w, h);
                cx.notify();
            }
            ok
        });
        self.toast_message = if changed {
            "Tidied branch layout around central topic.".into()
        } else {
            "Layout is already tidy.".into()
        };
        cx.notify();
    }

    fn toggle_collapse_selected(&mut self, cx: &mut Context<Self>) {
        let toggled = self.core.state.update(cx, |state, cx| {
            let id = state.selected_node_id().filter(|id| {
                state.interactive && state.edges.iter().any(|edge| edge.source == *id)
            })?;
            let collapsed = state.toggle_subtree_collapse(&id);
            cx.notify();
            Some(collapsed)
        });
        self.toast_message = match toggled {
            Some(true) => "Collapsed selected subtree.".into(),
            Some(false) => "Expanded selected subtree.".into(),
            None => "Select a topic with child branches to collapse.".into(),
        };
        cx.notify();
    }

    fn expand_all(&mut self, cx: &mut Context<Self>) {
        self.core.state.update(cx, |state, cx| {
            state.expand_all_subtrees();
            cx.notify();
        });
        self.toast_message = "Expanded all collapsed subtrees.".into();
        cx.notify();
    }

    fn flip_selected_side(&mut self, cx: &mut Context<Self>) {
        let flipped = self.core.state.update(cx, |state, cx| {
            let Some(id) = state.selected_node_id() else {
                return false;
            };
            let ok = flip_branch_side(state, &id);
            if ok {
                cx.notify();
            }
            ok
        });
        self.toast_message = if flipped {
            "Moved branch to the opposite side.".into()
        } else {
            "Select a non-root branch to flip sides.".into()
        };
        cx.notify();
    }

    fn delete_selected_branch(&mut self, cx: &mut Context<Self>) {
        let deleted = self.core.state.update(cx, |state, cx| {
            let Some(id) = state.selected_node_id() else {
                return false;
            };
            let ok = delete_branch(state, &id, true);
            if ok {
                cx.notify();
            }
            ok
        });
        if deleted {
            self.label_edit_recorded = false;
            self.toast_message = "Removed branch and its descendants.".into();
        } else {
            self.toast_message = "Select a branch to delete.".into();
        }
        cx.notify();
    }

    fn recolor_selected(&mut self, kind: &'static str, cx: &mut Context<Self>) {
        let updated = self.core.state.update(cx, |state, cx| {
            let Some(id) = state.selected_node_id() else {
                return false;
            };
            let ok = recolor_branch(state, &id, kind, true);
            if ok {
                cx.notify();
            }
            ok
        });
        if updated {
            self.toast_message = "Updated branch accent color.".into();
            cx.notify();
        }
    }

    fn fit_all(&mut self, cx: &mut Context<Self>) {
        self.core.state.update(cx, |state, cx| {
            let (w, h) = state
                .canvas_size()
                .unwrap_or((DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT));
            state.fit_view_animated(DEFAULT_FIT_PADDING, w, h, 180);
            cx.notify();
        });
        self.toast_message = "Framed entire mind map.".into();
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        let (nodes, edges) = initial_graph();
        self.core.reset_graph(nodes, edges, true, cx);
        self.synced_node_id = None;
        self.label_edit_recorded = false;
        self.toast_message = "Reset to sample mind map.".into();
        cx.notify();
    }

    fn sidebar_button(
        id: &'static str,
        label: impl Into<SharedString>,
        disabled: bool,
        active: bool,
        tokens: &Tokens,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label: SharedString = label.into();
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(label.clone())
            .focusable()
            .tab_stop(!disabled)
            .px(px(9.0))
            .py(px(6.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(if active { tokens.accent } else { tokens.line })
            .bg(if active {
                tokens.button_on
            } else {
                tokens.pane
            })
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(if disabled {
                tokens.muted
            } else {
                tokens.fg_strong
            })
            .when(!disabled, |el| {
                el.cursor_pointer()
                    .hover(|s| s.bg(tokens.button_hover))
                    .focus_visible(|s| s.border_color(tokens.fg_strong))
                    .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
            })
            .when(disabled, |el| el.opacity(0.5))
            .child(label)
            .into_any_element()
    }

    fn render_sidebar(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let state = self.core.state.read(cx);
        let interactive = state.interactive;
        let selected = state
            .selected_node_id()
            .and_then(|id| state.get_node(&id).cloned());
        let sketch_on = sketch::active(state);
        let total_nodes = state.nodes.len();
        let total_edges = state.edges.len();
        let collapsed_count = state
            .nodes
            .iter()
            .filter(|node| state.is_node_collapsed(&node.id))
            .count();

        let mut panel = sidebar_panel(256.0, true, tokens).flex_shrink_0();

        if let Some(node) = selected {
            let is_root = is_root_node(&node) || root_id(state).as_ref() == Some(&node.id);
            let depth = depth_of(state, &node.id);
            let side = branch_side(state, &node.id);
            let direct_children = children_of(state, &node.id).len();
            let descendants = state.descendant_count(&node.id);
            let collapsed = state.is_node_collapsed(&node.id);
            let active_accent = topic_accent(&node);
            let can_delete = interactive && !is_root;

            let meta_line = if is_root {
                format!("Central Topic · {direct_children} top branches")
            } else {
                format!(
                    "Level {depth} · {} side · {descendants} nested",
                    side.label()
                )
            };

            panel = panel
                .child(sidebar_heading("SELECTED TOPIC", true, tokens))
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .size(px(8.0))
                                .rounded_full()
                                .flex_shrink_0()
                                .bg(rgb(active_accent)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(tokens.muted)
                                .truncate()
                                .child(meta_line),
                        ),
                )
                .child(Input::new(&self.label_input).small().disabled(!interactive))
                .child(sidebar_heading("BRANCH ACTIONS", false, tokens));

            if is_root {
                panel = panel.child(
                    h_flex()
                        .gap_1p5()
                        .flex_wrap()
                        .child(Self::sidebar_button(
                            "mm-add-left",
                            "+ Left",
                            !interactive,
                            false,
                            tokens,
                            |this, cx| this.add_branch(Some(Side::Left), cx),
                            cx,
                        ))
                        .child(Self::sidebar_button(
                            "mm-add-right",
                            "+ Right",
                            !interactive,
                            false,
                            tokens,
                            |this, cx| this.add_branch(Some(Side::Right), cx),
                            cx,
                        ))
                        .child(Self::sidebar_button(
                            "mm-add-auto",
                            "+ Auto",
                            !interactive,
                            false,
                            tokens,
                            |this, cx| this.add_branch(None, cx),
                            cx,
                        )),
                );
            } else {
                panel = panel.child(
                    h_flex()
                        .gap_1p5()
                        .flex_wrap()
                        .child(Self::sidebar_button(
                            "mm-add-child",
                            "+ Child",
                            !interactive,
                            false,
                            tokens,
                            |this, cx| this.add_branch(None, cx),
                            cx,
                        ))
                        .child(Self::sidebar_button(
                            "mm-add-sibling",
                            "+ Sibling",
                            !interactive,
                            false,
                            tokens,
                            Self::add_sibling,
                            cx,
                        ))
                        .child(Self::sidebar_button(
                            "mm-flip-side",
                            format!("Move {}", side.opposite().label()),
                            !interactive,
                            false,
                            tokens,
                            Self::flip_selected_side,
                            cx,
                        )),
                );
            }

            let collapse_label = if collapsed {
                format!("Expand (+{descendants})")
            } else {
                format!("Collapse ({descendants})")
            };
            panel = panel
                .child(
                    h_flex()
                        .gap_1p5()
                        .flex_wrap()
                        .child(Self::sidebar_button(
                            "mm-toggle-collapse",
                            collapse_label,
                            !interactive || descendants == 0,
                            collapsed,
                            tokens,
                            Self::toggle_collapse_selected,
                            cx,
                        ))
                        .child(Self::sidebar_button(
                            "mm-delete-branch",
                            "Delete Branch",
                            !can_delete,
                            false,
                            tokens,
                            Self::delete_selected_branch,
                            cx,
                        )),
                )
                .child(sidebar_heading("BRANCH COLOR", false, tokens))
                .child(h_flex().gap_2().flex_wrap().children(
                    BRANCH_THEMES.iter().enumerate().map(|(i, theme)| {
                        let is_active = active_accent == theme.color;
                        let kind = theme.kind;
                        div()
                            .id(("mm-swatch", i))
                            .role(Role::Button)
                            .aria_label(theme.name)
                            .focusable()
                            .tab_stop(interactive)
                            .size(px(24.0))
                            .rounded_full()
                            .bg(rgb(theme.color))
                            .border_2()
                            .border_color(if is_active {
                                tokens.fg_strong
                            } else {
                                tokens.pane
                            })
                            .when(interactive, |el| {
                                el.cursor_pointer()
                                    .focus_visible(|s| s.border_color(tokens.fg_strong))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.recolor_selected(kind, cx);
                                    }))
                            })
                    }),
                ));
        } else {
            panel = panel
                .child(sidebar_heading("MIND MAP", true, tokens))
                .child(
                    div()
                        .text_xs()
                        .text_color(tokens.muted)
                        .child("Select any topic on the canvas to rename it, grow branches, or change its color."),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .flex_wrap()
                        .child(Self::sidebar_button(
                            "mm-empty-add",
                            "+ Add Branch",
                            !interactive,
                            false,
                            tokens,
                            |this, cx| this.add_branch(None, cx),
                            cx,
                        ))
                        .child(Self::sidebar_button(
                            "mm-empty-tidy",
                            "Tidy Layout",
                            !interactive,
                            false,
                            tokens,
                            Self::run_tidy,
                            cx,
                        )),
                );
        }

        let summary = format!(
            "{total_nodes} topics · {total_edges} links{}",
            if collapsed_count > 0 {
                format!(" · {collapsed_count} collapsed")
            } else {
                String::new()
            }
        );
        let mode_line = if sketch_on {
            "Style: Sketch (hand-drawn)"
        } else {
            "Style: Clean (geometric)"
        };

        panel
            .child(
                v_flex()
                    .pt_2()
                    .border_t_1()
                    .border_color(tokens.line)
                    .gap_1()
                    .child(sidebar_heading("DOCUMENT", false, tokens))
                    .child(div().text_xs().text_color(tokens.fg).child(summary))
                    .child(div().text_xs().text_color(tokens.muted).child(mode_line)),
            )
            .child(sidebar_footer_toast(self.toast_message.clone(), tokens))
            .into_any_element()
    }
}

impl EventEmitter<DashboardEvent> for MindMapSpace {}

impl Focusable for MindMapSpace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.core.focus.clone()
    }
}

impl Render for MindMapSpace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (selected_id, current_label) = {
            let state = self.core.state.read(cx);
            let id = state.selected_node_id();
            let label = id
                .as_ref()
                .and_then(|id| state.get_node(id))
                .map(|node| node.label.clone())
                .unwrap_or_default();
            (id, label)
        };
        if selected_id != self.synced_node_id || current_label != self.synced_label {
            self.synced_node_id = selected_id;
            self.synced_label = current_label.clone();
            self.label_edit_recorded = false;
            self.label_input.update(cx, |input, cx| {
                input.set_value(current_label.to_string(), window, cx);
            });
        }

        let tokens = self.core.sync_theme(cx);
        let banner = info_banner(
            "Mind Map",
            "Topics stay linked here. For independent boxes and lines, use File → Export → Draw, then open the copy in Draw.",
            &tokens,
        );

        h_flex()
            .key_context(dashboard_key_context(cx.platform_info().os, Self::ID))
            .track_focus(&self.core.focus)
            .size_full()
            .min_h_0()
            .bg(tokens.bg)
            .child(self.render_sidebar(&tokens, cx))
            .child(
                canvas_shell(
                    self.core.flow.clone(),
                    self.core.controls.clone(),
                    self.core.minimap.clone(),
                    Some(banner),
                    &tokens,
                )
                .capture_key_down(cx.listener(
                    |this, event: &gpui_kit::KeyDownEvent, _, cx| {
                        let key = &event.keystroke;
                        if key.modifiers.platform && (key.key == "d" || key.key == "v") {
                            cx.stop_propagation();
                        } else if key.key == "delete" || key.key == "backspace" {
                            cx.stop_propagation();
                            if !event.is_held {
                                this.delete_selected_branch(cx);
                            }
                        }
                    },
                )),
            )
    }
}

impl Dashboard for MindMapSpace {
    crate::mcp::register!(Mindmap);
    const ID: &'static str = ID;
    const TITLE: &'static str = "Mind Map";
    const DESCRIPTION: &'static str = "Branching mind map editor with topic sidebar, auto-layout, sketch mode, and JSON/SVG export";

    fn settings() -> BoardSettings {
        BoardSettings {
            description: "Interactive mind map editor with contextual topic sidebar, bidirectional tree layout, sketch mode, and JSON/SVG export.",
            ..Default::default()
        }
    }

    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (nodes, edges) = initial_graph();
        let core = FlowSpaceCore::new_fit(
            nodes,
            edges,
            |graph, state| {
                let st = state.clone();
                graph
                    .no_node_chrome()
                    .context_menu(|menu, state, _, cx| {
                        let tokens = crate::flow_space::flow_tokens(cx);
                        let item = |id, label, f: fn(&mut gpui_flow::FlowState)| {
                            let state = state.clone();
                            crate::flow_space::menu_row(
                                id,
                                label,
                                "",
                                tokens.fg,
                                &tokens,
                                move |cx| {
                                    state.update(cx, |s, cx| {
                                        s.context_menu = None;
                                        if s.interactive {
                                            f(s);
                                        }
                                        cx.notify();
                                    });
                                },
                            )
                        };
                        let branch = menu
                            .node_id
                            .as_ref()
                            .and_then(|id| state.read(cx).get_node(id))
                            .is_some_and(|n| !is_root_node(n));
                        v_flex()
                            .w(px(184.))
                            .p_1()
                            .rounded_md()
                            .bg(tokens.surface)
                            .border_1()
                            .border_color(tokens.line)
                            .shadow_lg()
                            .when(menu.node_id.is_some(), |p| {
                                p.child(item("child", "Add child", |s| {
                                    add_child_branch(s, None);
                                }))
                            })
                            .when(branch, |p| {
                                p.child(item("sibling", "Add sibling", |s| {
                                    add_sibling_branch(s);
                                }))
                                .child(item(
                                    "delete-branch",
                                    "Delete branch",
                                    |s| {
                                        if let Some(id) = s.selected_node_id() {
                                            delete_branch(s, &id, true);
                                        }
                                    },
                                ))
                            })
                            .child(item("tidy", "Tidy map", |s| {
                                tidy_layout(s);
                            }))
                            .into_any_element()
                    })
                    .bg_pattern(BackgroundPattern::Dots)
                    .default_renderer(move |node, _w, cx| render::render_node(node, &st, cx))
                    .edge_toolbar(|_, _, _, _| div().into_any_element())
                    .validate_connection(|_, _| false)
            },
            cx,
        );

        core.state
            .update(cx, |state, _| state.delete_edge_on_drop = false);
        let state_fit = core.state.clone();
        window.on_next_frame(move |_, cx| {
            state_fit.update(cx, |state, cx| {
                let (w, h) = state
                    .canvas_size()
                    .unwrap_or((DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT));
                state.fit_view(DEFAULT_FIT_PADDING, w, h);
                cx.notify();
            });
        });

        let label_input = cx.new(|cx| InputState::new(window, cx).placeholder("Topic title…"));
        let st_input = core.state.clone();
        let input_sub =
            cx.subscribe(
                &label_input,
                move |this, input, event: &InputEvent, cx| match event {
                    InputEvent::Change => {
                        let text = input.read(cx).value().to_string();
                        let Some(target_id) = this.synced_node_id.clone() else {
                            return;
                        };
                        let push_undo = !this.label_edit_recorded;
                        let updated = st_input.update(cx, |state, cx| {
                            let ok = rename_topic(state, &target_id, &text, push_undo);
                            if ok {
                                cx.notify();
                            }
                            ok
                        });
                        if updated {
                            this.synced_label = text.into();
                            this.label_edit_recorded = true;
                        }
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } | InputEvent::Blur => {
                        this.label_edit_recorded = false;
                    }
                    InputEvent::Focus => {}
                },
            );

        cx.observe(&core.state, |_, _, cx| cx.notify()).detach();

        Self {
            core,
            label_input,
            synced_node_id: None,
            synced_label: SharedString::default(),
            label_edit_recorded: false,
            file_busy: false,
            toast_message: "Select any topic to edit or add branches.".into(),
            _input_sub: input_sub,
        }
    }

    fn render_toolbar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let compact = f32::from(window.viewport_size().width) < 1020.0;
        let state = self.core.state.read(cx);
        let can_undo = state.interactive && state.can_undo();
        let can_redo = state.interactive && state.can_redo();
        let sketch_on = sketch::active(state);
        let has_collapsed = state
            .nodes
            .iter()
            .any(|node| state.is_node_collapsed(&node.id));

        let btn_dis = |id: &'static str,
                       icon: IconName,
                       label: &'static str,
                       tip: &'static str,
                       disabled: bool,
                       f: fn(&mut Self, &mut Context<Self>),
                       cx: &mut Context<Self>| {
            let mut btn = action::toolbar_button(id, icon, tip, (Intent::Neutral, false), cx)
                .disabled(disabled)
                .on_click(cx.listener(move |this, _, _, cx| f(this, cx)));
            if !label.is_empty() {
                btn = btn.label(label);
            }
            btn
        };

        let owner = cx.weak_entity();
        let file = subspace_framework::dashboard::anchored::dropdown_menu(
            action::menu_button("map-file", IconName::File, "File", false),
            move |menu, w, cx| {
                let owner = owner.clone();
                let item = move |label: &'static str, run: fn(&mut Self, &mut Context<Self>)| {
                    let owner = owner.clone();
                    gpui_kit::component::menu::PopupMenuItem::new(label).on_click(
                        move |_, _, cx| {
                            let _ = owner.update(cx, run);
                        },
                    )
                };
                menu.item(item("New mind map", Self::new_document))
                    .item(item("Open…", Self::open_json))
                    .item(item("Save as JSON…", Self::save_json))
                    .submenu("Export", w, cx, move |menu, _, _| {
                        menu.item(item("Draw · editable copy…", Self::save_drawing))
                            .item(item("SVG image…", Self::export_svg_file))
                    })
            },
        );
        Some(
            h_flex()
                .items_center()
                .gap_1()
                .child(file)
                .child(btn_dis(
                    "mindmap-undo",
                    IconName::RotateCcw,
                    if compact { "" } else { "Undo" },
                    "Undo last mind map edit",
                    !can_undo,
                    |this, cx| {
                        let undone = this.core.state.update(cx, |state, cx| {
                            let ok = state.interactive && state.undo();
                            if ok {
                                cx.notify();
                            }
                            ok
                        });
                        if undone {
                            this.synced_node_id = None;
                            this.label_edit_recorded = false;
                            this.toast_message = "Undid last edit.".into();
                        }
                        cx.notify();
                    },
                    cx,
                ))
                .child(btn_dis(
                    "mindmap-redo",
                    IconName::RotateCw,
                    if compact { "" } else { "Redo" },
                    "Redo last undone edit",
                    !can_redo,
                    |this, cx| {
                        let redone = this.core.state.update(cx, |state, cx| {
                            let ok = state.interactive && state.redo();
                            if ok {
                                cx.notify();
                            }
                            ok
                        });
                        if redone {
                            this.synced_node_id = None;
                            this.label_edit_recorded = false;
                            this.toast_message = "Restored undone edit.".into();
                        }
                        cx.notify();
                    },
                    cx,
                ))
                .child(tb(
                    "mindmap-sketch",
                    IconName::Palette,
                    "Sketch",
                    "Toggle hand-drawn sketch rendering for nodes and edges",
                    sketch_on,
                    Self::toggle_sketch,
                    cx,
                ))
                .child(tb(
                    "mindmap-tidy",
                    IconName::GitBranch,
                    if compact { "" } else { "Tidy" },
                    "Auto-layout branches cleanly around the central topic",
                    false,
                    Self::run_tidy,
                    cx,
                ))
                .child(tb(
                    "mindmap-fit",
                    IconName::Maximize2,
                    if compact { "" } else { "Fit" },
                    "Frame the entire mind map in the viewport",
                    false,
                    Self::fit_all,
                    cx,
                ))
                .when(has_collapsed, |row| {
                    row.child(tb(
                        "mindmap-expand-all",
                        IconName::Plus,
                        if compact { "" } else { "Expand All" },
                        "Expand all collapsed subtrees",
                        false,
                        Self::expand_all,
                        cx,
                    ))
                })
                .child(tb(
                    "mindmap-reset",
                    IconName::RefreshCw,
                    if compact { "" } else { "Reset" },
                    "Reset to the sample mind map",
                    false,
                    Self::reset,
                    cx,
                ))
                .into_any_element(),
        )
    }

    fn status(&self, cx: &App) -> Option<SharedString> {
        self.core.status(cx)
    }

    fn keys(&self) -> &'static [KeyHelp] {
        const KEYS: &[KeyHelp] = &[
            KeyHelp::new("Click", "Select a topic to edit"),
            KeyHelp::new("Tab / Shift+Tab", "Cycle through topics and links"),
            KeyHelp::new("Enter / Space", "Toggle selection"),
            KeyHelp::new("Arrows / Shift+Arrows", "Move selected topics"),
            KeyHelp::new("Delete / Backspace", "Delete the selected branch"),
            KeyHelp::new("Cmd+Z / Cmd+Shift+Z", "Undo / Redo"),
            KeyHelp::new("Scroll / Drag", "Pan the canvas"),
            KeyHelp::new("Cmd+Scroll / Pinch", "Zoom toward cursor"),
        ];
        KEYS
    }

    fn reload(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.reset(cx);
    }
}
