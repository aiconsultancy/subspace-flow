use super::*;
use gpui_kit::component::{Icon, tooltip::Tooltip};

fn component_icon_button(
    id: impl Into<gpui_kit::ElementId>,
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

fn popover_chip(
    id: impl Into<gpui_kit::ElementId>,
    label: impl Into<SharedString>,
    violet: bool,
    cx: &mut Context<Architecture>,
    click: impl Fn(&mut Architecture, &mut Window, &mut Context<Architecture>) + 'static,
) -> AnyElement {
    let label: SharedString = label.into();
    let t = flow_tokens(cx);
    let hover = t.button_hover;
    let dark = t.bg.l < 0.5;
    let border = if violet {
        rgb(if dark { 0xa78bfa } else { 0x8b5cf6 }).into()
    } else {
        t.line
    };
    let bg = if violet {
        if dark {
            rgba((0x7c3aedu32 << 8) | 0x38).into()
        } else {
            rgb(0xf5f3ff).into()
        }
    } else {
        t.pane
    };
    let ink = if violet {
        rgb(if dark { 0xede9fe } else { 0x7c3aed }).into()
    } else {
        t.fg_strong
    };
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .focusable()
        .tab_stop(true)
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .h(px(24.))
        .px(px(8.))
        .rounded_md()
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_size(px(10.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .cursor_pointer()
        .hover(move |el| el.bg(hover))
        .on_click(cx.listener(move |this, _, w, cx| click(this, w, cx)))
        .child(label)
        .into_any_element()
}

impl Architecture {
    pub(super) fn single_selected_node(&self, cx: &App) -> Option<FlowNode> {
        let state = self.core.state.read(cx);
        let mut selected = state.nodes.iter().filter(|node| node.selected);
        let node = selected.next()?.clone();
        selected.next().is_none().then_some(node)
    }

    pub(super) fn make_component_from_selected(&mut self, cx: &mut Context<Self>) {
        let Some(node) = self.single_selected_node(cx) else {
            return;
        };
        if !node.can_be_component() || node.component_id.is_some() {
            return;
        }
        let mut created = None;
        self.edit(cx, |state| {
            created = state.create_component_from_node(&node.id, None);
        });
        if let Some(component_id) = created {
            let name = self
                .core
                .state
                .read(cx)
                .component(&component_id)
                .map_or_else(|| component_id.clone(), |def| def.name.clone());
            self.toast = format!("Created component “{name}”.").into();
        }
        cx.notify();
    }

    pub(super) fn instantiate_component_at(
        &mut self,
        component_id: &str,
        anchor_node: Option<&FlowNode>,
        cx: &mut Context<Self>,
    ) {
        let position = {
            let state = self.core.state.read(cx);
            let Some(def) = state.component(component_id) else {
                return;
            };
            if let Some(anchor) = anchor_node {
                FlowPoint::new(anchor.position.x + 28.0, anchor.position.y + 28.0)
            } else {
                let (width, height) = state.canvas_size().unwrap_or((920., 600.));
                let center = state.viewport.screen_to_flow(width * 0.5, height * 0.5);
                let offset = state.component_instance_count(component_id) as f32 * 24.0;
                FlowPoint::new(
                    center.x - def.width * 0.5 + offset,
                    center.y - def.height * 0.5 + offset,
                )
            }
        };
        let mut placed = false;
        self.edit(cx, |state| {
            placed = state
                .instantiate_component(component_id, position)
                .is_some();
        });
        if placed {
            let name = self
                .core
                .state
                .read(cx)
                .component(component_id)
                .map_or_else(|| component_id.to_owned(), |def| def.name.clone());
            self.toast = format!("Added instance of “{name}”.").into();
        }
        cx.notify();
    }

    pub(super) fn push_selected_to_component(&mut self, cx: &mut Context<Self>) {
        let Some(node) = self.single_selected_node(cx) else {
            return;
        };
        if node.component_id.is_none() {
            return;
        }
        let mut synced = 0usize;
        self.edit(cx, |state| {
            synced = state.push_instance_to_component(&node.id);
        });
        if synced > 0 {
            self.toast = format!(
                "Pushed to master · {synced} {} synced.",
                if synced == 1 { "instance" } else { "instances" }
            )
            .into();
        } else {
            self.toast = "No overrides to push.".into();
        }
        cx.notify();
    }

    pub(super) fn reset_selected_component_overrides(&mut self, cx: &mut Context<Self>) {
        let Some(node) = self.single_selected_node(cx) else {
            return;
        };
        let mut reset = false;
        self.edit(cx, |state| {
            reset = state.reset_instance_overrides(&node.id);
        });
        if reset {
            self.toast = "Reset instance to master.".into();
        }
        cx.notify();
    }

    pub(super) fn detach_selected_component(&mut self, cx: &mut Context<Self>) {
        let Some(node) = self.single_selected_node(cx) else {
            return;
        };
        let mut detached = false;
        self.edit(cx, |state| {
            detached = state.detach_component_instance(&node.id);
        });
        if detached {
            self.toast = "Detached from component.".into();
        }
        cx.notify();
    }

    pub(super) fn commit_component_rename(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(component_id) = self.component_renaming.clone() else {
            self.component_input
                .update(cx, |input, cx| input.set_value("", w, cx));
            w.focus(&self.core.flow.focus_handle(cx), cx);
            return;
        };
        let name = self.component_input.read(cx).value().trim().to_owned();
        if name.is_empty() {
            self.cancel_component_rename(w, cx);
            return;
        }
        if !gpui_flow::is_valid_component_name(&name) {
            self.toast = format!(
                "Component names must be 1–{} characters.",
                gpui_flow::MAX_COMPONENT_NAME_LEN
            )
            .into();
            cx.notify();
            return;
        }
        let mut renamed = false;
        self.edit(cx, |state| {
            renamed = state.rename_component(&component_id, &name);
        });
        self.component_renaming = None;
        self.component_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        if renamed {
            self.toast = format!("Renamed component to “{name}”.").into();
        }
        w.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn cancel_component_rename(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.component_renaming = None;
        self.component_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        w.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn delete_component_def(&mut self, component_id: &str, cx: &mut Context<Self>) {
        let id = component_id.to_owned();
        let mut deleted = false;
        self.edit(cx, |state| {
            deleted = state.delete_component(&id);
        });
        if deleted {
            if self.component_renaming.as_deref() == Some(component_id) {
                self.component_renaming = None;
            }
            self.toast = "Deleted component · instances were detached.".into();
        }
        cx.notify();
    }

    pub(super) fn toggle_components(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.discard_history_scrub(cx);
        if self.components_open {
            self.close_components(w, cx);
            return;
        }
        if self.layout_open || self.layout_preview.is_some() {
            self.discard_layout_preview(cx);
        }
        self.views_open = false;
        self.renaming_bookmark = None;
        self.pages_open = false;
        self.renaming_page = None;
        self.present_open = false;
        self.editing_slide_id = None;
        self.layers_open = false;
        self.layers_needs_focus = false;
        self.design_system_open = false;
        self.ds_status = None;
        self.slash = None;
        self.branch = None;
        self.components_open = true;
        self.component_renaming = None;
        self.component_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        w.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn close_components(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.components_open = false;
        self.component_renaming = None;
        self.component_input
            .update(cx, |input, cx| input.set_value("", w, cx));
        w.focus(&self.core.flow.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn components_popover(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.components_open {
            return None;
        }
        let t = flow_tokens(cx);
        let (interactive, components, counts, selected_node) = {
            let state = self.core.state.read(cx);
            let components = state.components.clone();
            let counts = components
                .iter()
                .map(|def| state.component_instance_count(&def.id))
                .collect::<Vec<_>>();
            let mut selected = state.nodes.iter().filter(|node| node.selected);
            let selected_node = selected
                .next()
                .cloned()
                .filter(|_| selected.next().is_none());
            (state.interactive, components, counts, selected_node)
        };
        let count = components.len();
        let mut popover = v_flex()
            .id("components-popover")
            .absolute()
            .bottom(px(56.))
            .left(px(16.))
            .w(px(284.))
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
                            .child("Components"),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .rounded_md()
                                    .border_1()
                                    .border_color(t.line)
                                    .px(px(5.))
                                    .py(px(1.))
                                    .text_size(px(10.))
                                    .text_color(t.muted)
                                    .child(format!("{count} / {}", gpui_flow::MAX_COMPONENTS)),
                            )
                            .child(component_icon_button(
                                "components-close",
                                IconName::X,
                                "Close components",
                                cx,
                                |s, w, cx| s.close_components(w, cx),
                            )),
                    ),
            );

        if let Some(node) = selected_node
            && node.can_be_component()
        {
            let mut section = v_flex()
                .gap(px(6.))
                .p_1()
                .rounded_md()
                .bg(t.pane)
                .border_1()
                .border_color(t.line);
            if let Some(component_id) = node.component_id.clone() {
                let master = components
                    .iter()
                    .find(|def| def.id == component_id.as_ref())
                    .map_or_else(|| component_id.to_string(), |def| def.name.clone());
                let overrides = node.component_overrides.count();
                let status = if overrides > 0 {
                    format!(
                        "{overrides} {}",
                        if overrides == 1 {
                            "override"
                        } else {
                            "overrides"
                        }
                    )
                } else {
                    "Synced".to_owned()
                };
                section = section.child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(0x8b5cf6))
                                .child("❖"),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .truncate()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.fg_strong)
                                .child(master),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(10.))
                                .text_color(if overrides > 0 {
                                    rgb(0xb45309).into()
                                } else {
                                    t.muted
                                })
                                .child(status),
                        ),
                );
                let mut chips = h_flex().gap_1().flex_wrap();
                let comp_id = component_id.to_string();
                let anchor = node.clone();
                chips = chips.child(popover_chip(
                    "components-instance",
                    "+ Instance",
                    false,
                    cx,
                    move |s, _, cx| {
                        s.instantiate_component_at(&comp_id, Some(&anchor), cx);
                    },
                ));
                if overrides > 0 {
                    chips = chips.child(popover_chip(
                        "components-push",
                        "Push",
                        true,
                        cx,
                        |s, _, cx| s.push_selected_to_component(cx),
                    ));
                    chips = chips.child(popover_chip(
                        "components-reset",
                        "Reset",
                        false,
                        cx,
                        |s, _, cx| s.reset_selected_component_overrides(cx),
                    ));
                }
                chips = chips.child(popover_chip(
                    "components-detach",
                    "Detach",
                    false,
                    cx,
                    |s, _, cx| s.detach_selected_component(cx),
                ));
                section = section.child(chips);
            } else if interactive {
                section = section.child(Self::button(
                    "components-make-selected",
                    "+ Make from selection",
                    true,
                    cx,
                    |s, _, cx| s.make_component_from_selected(cx),
                ));
            }
            popover = popover.child(section);
        }

        let mut list = v_flex()
            .id("components-list")
            .gap(px(2.))
            .max_h(px(240.))
            .overflow_y_scroll();
        if components.is_empty() {
            list = list.child(div().px_1().py_2().text_xs().text_color(t.muted).child(
                "No reusable components yet. Select a shape or boundary and make a component to reuse it.",
            ));
        } else {
            for (index, component) in components.iter().enumerate() {
                let name = component.name.clone();
                let component_id = component.id.clone();
                let renaming = self.component_renaming.as_deref() == Some(component_id.as_str());
                let mut row = h_flex().items_center().gap_1().rounded_md().px_1().py_1();
                row = row.child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(11.))
                        .text_color(rgb(0x8b5cf6))
                        .child("❖"),
                );
                if renaming {
                    row = row.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.component_input).small()),
                    );
                } else {
                    row = row.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(t.fg_strong)
                            .child(name.clone()),
                    );
                }
                row = row.child(
                    div()
                        .flex_shrink_0()
                        .rounded_md()
                        .border_1()
                        .border_color(t.line)
                        .px(px(5.))
                        .py(px(1.))
                        .text_size(px(10.))
                        .text_color(t.muted)
                        .child(format!("{}×", counts[index])),
                );
                if interactive {
                    let add_id = component.id.clone();
                    let add_label: SharedString = format!("Add instance of {name}").into();
                    let t_hover = t.button_hover;
                    let t_border = t.line;
                    let t_fg = t.fg_strong;
                    row = row.child(
                        div()
                            .id(("component-add", index))
                            .role(Role::Button)
                            .aria_label(add_label)
                            .focusable()
                            .tab_stop(true)
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .justify_center()
                            .h(px(22.))
                            .px(px(6.))
                            .rounded_md()
                            .border_1()
                            .border_color(t_border)
                            .bg(t.pane)
                            .text_size(px(10.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t_fg)
                            .cursor_pointer()
                            .hover(move |el| el.bg(t_hover))
                            .child("+ Add")
                            .on_click(cx.listener(move |this, _, w, cx| {
                                let anchor = this.single_selected_node(cx);
                                this.instantiate_component_at(&add_id, anchor.as_ref(), cx);
                                w.focus(&this.core.flow.focus_handle(cx), cx);
                            })),
                    );
                    let rename_id = component.id.clone();
                    let rename_name = component.name.clone();
                    row = row.child(component_icon_button(
                        ("component-rename", index),
                        IconName::Pencil,
                        "Rename component",
                        cx,
                        move |this, w, cx| {
                            if this.component_renaming.as_deref() == Some(rename_id.as_str()) {
                                this.commit_component_rename(w, cx);
                            } else {
                                this.component_renaming = Some(rename_id.clone());
                                this.component_input.update(cx, |input, cx| {
                                    input.set_value(rename_name.clone(), w, cx);
                                });
                                w.focus(&this.component_input.focus_handle(cx), cx);
                                cx.notify();
                            }
                        },
                    ));
                    let delete_id = component.id.clone();
                    row = row.child(component_icon_button(
                        ("component-delete", index),
                        IconName::Trash,
                        "Delete component",
                        cx,
                        move |this, _, cx| this.delete_component_def(&delete_id, cx),
                    ));
                }
                list = list.child(row);
            }
        }
        popover = popover.child(list).child(
            div()
                .text_size(px(10.))
                .text_color(t.muted)
                .child("Instances stay linked · ⇧K toggle · Esc close"),
        );
        Some(popover.into_any_element())
    }
}
