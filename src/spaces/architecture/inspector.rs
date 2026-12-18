use super::*;
use gpui_flow::{EdgeType, HandlePosition, HandleType};
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;

impl Architecture {
    pub(super) fn inspector(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = flow_tokens(cx);
        let state = self.core.state.read(cx);
        let selected_nodes: Vec<&FlowNode> = state.nodes.iter().filter(|n| n.selected).collect();
        let nodes = selected_nodes.len();
        let edges = state.edges.iter().filter(|e| e.selected).count();
        let count = nodes + edges;
        let locked_selection = selected_nodes.iter().any(|n| n.locked);
        let role_target = if nodes == 1 && edges == 0 && !locked_selection {
            selected_nodes
                .first()
                .filter(|node| node.stroke_points.is_empty())
                .map(|node| (node.id.clone(), node.semantic_role))
        } else {
            None
        };
        let design_system = state.design_system.clone();
        let first_edge_cardinality = state
            .edges
            .iter()
            .find(|e| e.selected)
            .map(|e| (e.source_cardinality.clone(), e.target_cardinality.clone()))
            .unwrap_or((None, None));
        let selected_edge = if edges == 1 {
            state.edges.iter().find(|e| e.selected).cloned()
        } else {
            None
        };
        let edge_ports = selected_edge.as_ref().and_then(|edge| {
            let source_ports: Vec<SharedString> = state
                .nodes
                .iter()
                .find(|n| n.id == edge.source)
                .map(|node| {
                    node.handles
                        .iter()
                        .filter(|h| h.handle_type == HandleType::Source)
                        .filter_map(|h| h.id.clone())
                        .collect()
                })
                .unwrap_or_default();
            let target_ports: Vec<SharedString> = state
                .nodes
                .iter()
                .find(|n| n.id == edge.target)
                .map(|node| {
                    node.handles
                        .iter()
                        .filter(|h| h.handle_type == HandleType::Target)
                        .filter_map(|h| h.id.clone())
                        .collect()
                })
                .unwrap_or_default();
            (!source_ports.is_empty()
                || !target_ports.is_empty()
                || edge.source_handle.is_some()
                || edge.target_handle.is_some())
            .then(|| (edge.clone(), source_ports, target_ports))
        });
        let node_ports = if nodes == 1 && edges == 0 && !locked_selection {
            selected_nodes.first().and_then(|node| {
                (kind(node) != "Boundary"
                    && node.stroke_points.is_empty()
                    && !kind(node).starts_with("icon:"))
                .then(|| {
                    let ports = node
                        .handles
                        .iter()
                        .filter_map(|h| h.id.clone().map(|id| (h.handle_type, id, h.position)))
                        .collect::<Vec<_>>();
                    (node.id.clone(), ports)
                })
            })
        } else {
            None
        };
        let port_chip_width = |label: &str| (label.chars().count() as f32 * 5.2 + 16.0).max(30.0);
        let all_locked =
            nodes > 0 && edges == 0 && locked_selection && selected_nodes.iter().all(|n| n.locked);
        let has_pin_targets = selected_nodes
            .iter()
            .any(|n| !n.locked && !n.hidden && !n.user_hidden && n.stroke_points.is_empty());
        let pin_label = if selected_nodes
            .iter()
            .filter(|n| !n.locked && !n.hidden && !n.user_hidden && n.stroke_points.is_empty())
            .any(|n| !n.pinned)
        {
            "Pin in layout"
        } else {
            "Unpin"
        };
        let link_nodes: Vec<SharedString> = selected_nodes
            .iter()
            .filter(|n| !n.locked && !n.hidden && !n.user_hidden && n.stroke_points.is_empty())
            .map(|n| n.id.clone())
            .collect();
        let link_picker = edges == 0 && nodes > 0 && link_nodes.len() == nodes;
        let component_node = if nodes == 1 && edges == 0 && !locked_selection {
            selected_nodes
                .first()
                .filter(|n| n.can_be_component())
                .map(|n| (*n).clone())
        } else {
            None
        };
        let component_master = component_node
            .as_ref()
            .and_then(|node| node.component_id.as_ref())
            .map(|component_id| {
                state
                    .components
                    .iter()
                    .find(|def| def.id == component_id.as_ref())
                    .map_or_else(|| component_id.to_string(), |def| def.name.clone())
            });
        let none_link_active = selected_nodes.iter().all(|n| n.link_page.is_none());
        let selected_link_target = if nodes == 0 {
            None
        } else {
            let first = selected_nodes.first().and_then(|n| n.link_page.clone());
            first.filter(|target| {
                selected_nodes
                    .iter()
                    .all(|n| n.link_page.as_ref() == Some(target))
            })
        };
        let link_page_options: Vec<(String, String, bool)> = self
            .doc_pages
            .iter()
            .filter(|page| page.id != self.active_page_id)
            .map(|page| {
                let active = selected_nodes
                    .iter()
                    .all(|n| n.link_page.as_deref() == Some(page.id.as_str()));
                (page.id.clone(), page.name.clone(), active)
            })
            .collect();
        let link_base_name = selected_nodes
            .iter()
            .find_map(|n| {
                let line = n.label.lines().next().unwrap_or("").trim();
                (!line.is_empty()).then(|| line.to_owned())
            })
            .unwrap_or_default();
        let text_nodes: Vec<SharedString> = selected_nodes
            .iter()
            .filter(|n| notes::editable(n))
            .map(|n| n.id.clone())
            .collect();
        let text_picker = edges == 0 && nodes > 0 && text_nodes.len() == nodes;
        let text_styles: Vec<gpui_flow::TextStyle> = if text_picker {
            selected_nodes.iter().map(|n| n.text_style).collect()
        } else {
            Vec::new()
        };
        let frame_target = if nodes == 1 && edges == 0 && !locked_selection {
            selected_nodes.first().and_then(|n| {
                (kind(n) == "Boundary"
                    && !n.locked
                    && !n.hidden
                    && !n.user_hidden
                    && n.stroke_points.is_empty())
                .then(|| (n.id.clone(), n.frame_style, n.fill_color, n.stroke_color))
            })
        } else {
            None
        };
        let locked_ids: Vec<SharedString> = selected_nodes
            .iter()
            .filter(|n| n.locked)
            .map(|n| n.id.clone())
            .collect();
        let simple_label = edges == 1
            || state
                .nodes
                .iter()
                .any(|n| n.selected && formats::simple(kind(n)));
        let heading = match count {
            0 => "Drawing".to_owned(),
            1 if nodes == 1 => {
                let n = state.nodes.iter().find(|n| n.selected).unwrap();
                if kind(n).starts_with("icon:") {
                    "Stencil".into()
                } else {
                    formats::title(kind(n)).into()
                }
            }
            1 => "Connection".into(),
            _ => format!("{count} selected"),
        };
        let stats = format!(
            "{} objects   ·   {} connections",
            state.nodes.len(),
            state.edges.len()
        );
        let outline: Vec<_> = state
            .nodes
            .iter()
            .filter(|n| !n.hidden)
            .map(|n| {
                (
                    n.id.clone(),
                    n.label.lines().next().unwrap_or("").to_owned(),
                    n.selected,
                    n.parent_id.is_some(),
                )
            })
            .collect();
        let mut panel = sidebar_panel(232., false, &t)
            .flex_shrink_0()
            .child(
                h_flex()
                    .justify_between()
                    .child(sidebar_heading(heading, true, &t))
                    .child(
                        h_flex()
                            .child(tb(
                                "undo",
                                IconName::Undo2,
                                "",
                                "Undo",
                                false,
                                |s, cx| {
                                    s.edit(cx, |g| {
                                        g.undo();
                                    })
                                },
                                cx,
                            ))
                            .child(tb(
                                "redo",
                                IconName::Redo2,
                                "",
                                "Redo",
                                false,
                                |s, cx| {
                                    s.edit(cx, |g| {
                                        g.redo();
                                    })
                                },
                                cx,
                            )),
                    ),
            )
            .child(div().text_xs().text_color(t.muted).child(stats));
        if count == 1 && !locked_selection {
            panel = panel
                .child(sidebar_heading(
                    if simple_label {
                        "Label"
                    } else {
                        "Name / technology / description"
                    },
                    false,
                    &t,
                ))
                .child(Textarea::new(&self.label).h(px(80.)).small())
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(t.muted)
                        .child("Supports **bold**, *italic*, `code`"),
                )
                .child(Self::button(
                    "set-label",
                    "Apply label",
                    true,
                    cx,
                    |s, _, cx| s.apply_label(cx),
                ));
        }
        if all_locked {
            panel = panel
                .child(sidebar_heading("Locked layer", true, &t))
                .child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .child(Icon::new(IconName::Lock).size(px(12.)).text_color(t.muted))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.fg_strong)
                                .child("Locked"),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(t.muted)
                        .child("Unlock this layer to edit its label, colour, or structure."),
                )
                .child(Self::button(
                    "unlock-layer",
                    "Unlock layer",
                    true,
                    cx,
                    move |s, _, cx| {
                        let ids = locked_ids.clone();
                        s.edit(cx, |st| {
                            for id in ids {
                                st.set_node_locked(id.as_str(), false);
                            }
                        });
                    },
                ));
        } else if count > 0 {
            let typography =
                text_picker.then(|| Self::typography_controls(&text_nodes, &text_styles, cx));
            let paintable = self
                .core
                .state
                .read(cx)
                .nodes
                .iter()
                .any(|n| n.selected && !kind(n).starts_with("icon:"));
            if let Some((frame_id, frame_style, frame_fill, frame_stroke)) = frame_target.clone() {
                panel = panel.child(sidebar_heading("Color", true, &t)).child(
                    Self::frame_colour_controls(
                        frame_id.clone(),
                        frame_style,
                        frame_fill,
                        frame_stroke,
                        cx,
                    ),
                );
                if let Some(section) = typography {
                    panel = panel
                        .child(sidebar_heading("Typography", true, &t))
                        .child(section);
                }
                panel = panel
                    .child(sidebar_heading("Frame", true, &t))
                    .child(Self::frame_option_controls(frame_id, frame_style, cx));
            } else if paintable || edges > 0 {
                panel = panel.child(sidebar_heading("Color", true, &t)).child(
                    h_flex().gap_1().children(
                        [
                            ("Blue", 0x226698),
                            ("Indigo", 0x5546a8),
                            ("Teal", 0x147565),
                            ("Amber", 0xa55b13),
                            ("Rose", 0xa13b55),
                            ("Slate", 0x546379),
                        ]
                        .map(|(name, color)| {
                            div()
                                .id(name)
                                .role(Role::Button)
                                .aria_label(name)
                                .focusable()
                                .tab_stop(true)
                                .size(px(28.))
                                .rounded_md()
                                .bg(rgb(color))
                                .border_1()
                                .border_color(t.line)
                                .cursor_pointer()
                                .hover(|s| s.border_color(t.fg))
                                .focus_visible(|s| s.border_color(t.fg))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.edit(cx, |s| {
                                        s.push_undo();
                                        for n in
                                            s.nodes.iter_mut().filter(|n| n.selected && !n.locked)
                                        {
                                            if kind(n) == "Boundary" {
                                                n.stroke_color = Some(color);
                                            } else if !kind(n).starts_with("icon:") {
                                                n.fill_color = Some(color);
                                            }
                                        }
                                        for e in s.edges.iter_mut().filter(|e| e.selected) {
                                            e.color = Some(color);
                                        }
                                    })
                                }))
                        }),
                    ),
                );
                if let Some(section) = typography {
                    panel = panel
                        .child(sidebar_heading("Typography", true, &t))
                        .child(section);
                }
            }
            if let Some((_, current_role)) = role_target {
                panel = panel.child(sidebar_heading("Role", true, &t));
                let mut chips = h_flex().gap_1().flex_wrap();
                chips = chips.child(Self::chip(
                    "inspector-role-none".into(),
                    "None",
                    frame_chip_width("None"),
                    current_role.is_none(),
                    cx,
                    move |s, _, cx| {
                        s.set_selected_semantic_role(None, cx);
                    },
                ));
                for role in gpui_flow::SemanticRole::ALL {
                    let token = design_system.token(role);
                    let active = current_role == Some(role);
                    chips = chips.child(
                        h_flex()
                            .id(format!("inspector-role-{}", role.id()))
                            .role(Role::Button)
                            .aria_label(format!("Role: {}", role.label()))
                            .focusable()
                            .tab_stop(true)
                            .cursor_pointer()
                            .items_center()
                            .gap(px(4.))
                            .h(px(24.))
                            .px(px(7.))
                            .flex_shrink_0()
                            .rounded_md()
                            .border_1()
                            .border_color(if active { t.accent } else { t.line })
                            .bg(if active { t.button_on } else { t.pane })
                            .hover(|el| el.bg(t.button_hover))
                            .text_size(px(10.))
                            .text_color(if active { t.fg_strong } else { t.fg })
                            .child(
                                div()
                                    .size(px(7.))
                                    .rounded_full()
                                    .bg(rgb(token.fill))
                                    .border_1()
                                    .border_color(rgb(token.stroke)),
                            )
                            .child(role.label())
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.set_selected_semantic_role(Some(role), cx);
                            })),
                    );
                }
                panel = panel.child(chips);
            }
            if link_picker {
                panel = panel.child(sidebar_heading("Link to page", true, &t));
                let mut chips = h_flex().gap_1().flex_wrap();
                let none_ids = link_nodes.clone();
                chips = chips.child(Self::chip(
                    "inspector-link-page-none".into(),
                    "None",
                    frame_chip_width("None"),
                    none_link_active,
                    cx,
                    move |s, _, cx| {
                        let ids = none_ids.clone();
                        s.edit(cx, |st| {
                            for id in ids {
                                st.set_node_link_page(&id, None);
                            }
                        });
                    },
                ));
                for (page_id, page_label, active) in link_page_options.clone() {
                    let ids = link_nodes.clone();
                    let target: Option<SharedString> = Some(page_id.clone().into());
                    chips = chips.child(Self::chip(
                        format!("inspector-link-page-{page_id}"),
                        page_label.clone(),
                        frame_chip_width(&page_label),
                        active,
                        cx,
                        move |s, _, cx| {
                            let ids = ids.clone();
                            let target = target.clone();
                            s.edit(cx, |st| {
                                for id in ids {
                                    st.set_node_link_page(&id, target.clone());
                                }
                            });
                        },
                    ));
                }
                panel = panel.child(chips);
                let new_name = self.unique_page_name(&link_base_name);
                let create_ids = link_nodes.clone();
                let mut actions = h_flex()
                    .items_center()
                    .flex_wrap()
                    .gap_1()
                    .child(Self::button(
                        "inspector-new-linked-page",
                        "+ New linked page",
                        false,
                        cx,
                        move |s, w, cx| {
                            let ids = create_ids.clone();
                            s.add_page(new_name.clone(), true, ids, Some(w), cx);
                        },
                    ));
                if let Some(target) = selected_link_target.clone() {
                    let open_target = target.clone();
                    actions = actions.child(Self::button(
                        "inspector-open-linked-page",
                        "Open ↗",
                        false,
                        cx,
                        move |s, w, cx| {
                            s.switch_page(open_target.as_ref(), pages::NavMode::Drill, Some(w), cx);
                        },
                    ));
                }
                panel = panel.child(actions);
            }
            if let Some(node) = component_node.clone() {
                panel = panel.child(sidebar_heading("Component", true, &t));
                if let Some(component_id) = node.component_id.clone() {
                    let master = component_master
                        .clone()
                        .unwrap_or_else(|| component_id.to_string());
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
                    panel = panel.child(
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
                    chips = chips.child(Self::button(
                        "inspector-component-instantiate",
                        "+ Instance",
                        false,
                        cx,
                        move |s, _, cx| {
                            s.instantiate_component_at(&comp_id, Some(&anchor), cx);
                        },
                    ));
                    if overrides > 0 {
                        chips = chips
                            .child(Self::button(
                                "inspector-component-push",
                                "Push to master",
                                false,
                                cx,
                                |s, _, cx| s.push_selected_to_component(cx),
                            ))
                            .child(Self::button(
                                "inspector-component-reset",
                                "Reset",
                                false,
                                cx,
                                |s, _, cx| s.reset_selected_component_overrides(cx),
                            ));
                    }
                    chips = chips.child(Self::button(
                        "inspector-component-detach",
                        "Detach",
                        false,
                        cx,
                        |s, _, cx| s.detach_selected_component(cx),
                    ));
                    panel = panel.child(chips);
                } else {
                    panel = panel.child(Self::button(
                        "inspector-make-component",
                        "Make component",
                        false,
                        cx,
                        |s, _, cx| s.make_component_from_selected(cx),
                    ));
                }
            }
            if let Some((node_id, ports)) = node_ports.clone() {
                panel = panel.child(sidebar_heading("Ports", true, &t));
                for (handle_role, id, handle_position) in ports {
                    let role_label = if handle_role == HandleType::Source {
                        "Out"
                    } else {
                        "In"
                    };
                    let side_label = match handle_position {
                        HandlePosition::Left => "L",
                        HandlePosition::Top => "T",
                        HandlePosition::Right => "R",
                        HandlePosition::Bottom => "B",
                    };
                    let next_position = match handle_position {
                        HandlePosition::Left => HandlePosition::Top,
                        HandlePosition::Top => HandlePosition::Right,
                        HandlePosition::Right => HandlePosition::Bottom,
                        HandlePosition::Bottom => HandlePosition::Left,
                    };
                    let renaming_this =
                        self.port_renaming
                            .as_ref()
                            .is_some_and(|(node, role, old_id)| {
                                node == &node_id && *role == handle_role && old_id == &id
                            });
                    let move_node = node_id.clone();
                    let move_id = id.clone();
                    let rename_node = node_id.clone();
                    let rename_id = id.clone();
                    let remove_node = node_id.clone();
                    let remove_id = id.clone();
                    panel = panel.child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .gap_1()
                            .child(
                                div()
                                    .w(px(24.))
                                    .flex_shrink_0()
                                    .text_size(px(9.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.muted)
                                    .child(role_label),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .truncate()
                                    .text_xs()
                                    .text_color(t.fg)
                                    .child(id.clone()),
                            )
                            .child(Self::chip(
                                format!("inspector-port-move-{node_id}-{role_label}-{id}"),
                                side_label,
                                22.,
                                false,
                                cx,
                                move |s, _, cx| {
                                    let node_id = move_node.clone();
                                    let id = move_id.clone();
                                    s.edit(cx, |st| {
                                        st.move_node_port(
                                            &node_id,
                                            handle_role,
                                            id.as_str(),
                                            next_position,
                                        );
                                    });
                                },
                            ))
                            .child(Self::chip(
                                format!("inspector-port-rename-{node_id}-{role_label}-{id}"),
                                "✎",
                                22.,
                                renaming_this,
                                cx,
                                move |s, w, cx| {
                                    let node_id = rename_node.clone();
                                    let id = rename_id.clone();
                                    s.port_input
                                        .update(cx, |input, cx| input.set_value(id.clone(), w, cx));
                                    s.port_renaming = Some((node_id, handle_role, id));
                                    w.focus(&s.port_input.focus_handle(cx), cx);
                                    cx.notify();
                                },
                            ))
                            .child(Self::chip(
                                format!("inspector-port-remove-{node_id}-{role_label}-{id}"),
                                "×",
                                22.,
                                false,
                                cx,
                                move |s, _, cx| {
                                    let node_id = remove_node.clone();
                                    let id = remove_id.clone();
                                    if s.port_renaming.as_ref().is_some_and(
                                        |(node, role, old_id)| {
                                            node == &node_id
                                                && *role == handle_role
                                                && old_id == &id
                                        },
                                    ) {
                                        s.port_renaming = None;
                                    }
                                    s.edit(cx, |st| {
                                        st.remove_node_port(&node_id, handle_role, id.as_str());
                                    });
                                },
                            )),
                    );
                }
                let role = self.port_role;
                let side = self.port_side;
                panel = panel
                    .child(div().mt_1().child(Input::new(&self.port_input).small()))
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1()
                            .child(div().text_size(px(10.0)).text_color(t.muted).child("Role"))
                            .child(Self::chip(
                                "inspector-port-role-in".into(),
                                "In",
                                30.,
                                role == HandleType::Target,
                                cx,
                                move |s, _, cx| {
                                    s.port_role = HandleType::Target;
                                    s.port_side = HandlePosition::Left;
                                    cx.notify();
                                },
                            ))
                            .child(Self::chip(
                                "inspector-port-role-out".into(),
                                "Out",
                                30.,
                                role == HandleType::Source,
                                cx,
                                move |s, _, cx| {
                                    s.port_role = HandleType::Source;
                                    s.port_side = HandlePosition::Right;
                                    cx.notify();
                                },
                            )),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1()
                            .child(div().text_size(px(10.0)).text_color(t.muted).child("Side"))
                            .children(
                                [
                                    ("L", HandlePosition::Left),
                                    ("T", HandlePosition::Top),
                                    ("R", HandlePosition::Right),
                                    ("B", HandlePosition::Bottom),
                                ]
                                .map(|(label, position)| {
                                    Self::chip(
                                        format!("inspector-port-side-{label}"),
                                        label,
                                        26.,
                                        side == position,
                                        cx,
                                        move |s, _, cx| {
                                            s.port_side = position;
                                            cx.notify();
                                        },
                                    )
                                }),
                            ),
                    );
                if self.port_renaming.is_some() {
                    panel = panel.child(
                        h_flex()
                            .gap_1()
                            .child(Self::chip(
                                "inspector-port-save".into(),
                                "Save",
                                44.,
                                true,
                                cx,
                                move |s, w, cx| s.commit_port_input(w, cx),
                            ))
                            .child(Self::chip(
                                "inspector-port-cancel".into(),
                                "Cancel",
                                50.,
                                false,
                                cx,
                                move |s, w, cx| s.cancel_port_input(w, cx),
                            )),
                    );
                } else {
                    panel = panel.child(h_flex().gap_1().child(Self::chip(
                        "inspector-port-add".into(),
                        "+ Add",
                        54.,
                        false,
                        cx,
                        move |s, w, cx| s.commit_port_input(w, cx),
                    )));
                }
            }
            if edges > 0 {
                panel = panel.child(sidebar_heading("Routing", true, &t)).child(
                    h_flex().gap_1().children(
                        [
                            ("Direct", EdgeType::Straight),
                            ("Elbow", EdgeType::Step { offset: 18. }),
                            ("Curve", EdgeType::SimpleBezier),
                        ]
                        .map(|(label, route)| {
                            Self::button(label, label, false, cx, move |s, _, cx| {
                                s.edit(cx, |s| {
                                    s.push_undo();
                                    for e in s.edges.iter_mut().filter(|e| e.selected) {
                                        e.edge_type = route;
                                        e.waypoints.clear();
                                    }
                                })
                            })
                        }),
                    ),
                );
                let mut source_row = h_flex().gap_1().flex_wrap();
                let mut target_row = h_flex().gap_1().flex_wrap();
                for (label, value) in [
                    ("None", None),
                    ("1", Some("1")),
                    ("0..1", Some("0..1")),
                    ("1..*", Some("1..*")),
                    ("0..*", Some("0..*")),
                    ("*", Some("*")),
                ] {
                    for is_source in [true, false] {
                        let next: Option<SharedString> = value.map(Into::into);
                        let active = if is_source {
                            first_edge_cardinality.0.as_deref() == value
                        } else {
                            first_edge_cardinality.1.as_deref() == value
                        };
                        let chip = Self::chip(
                            format!(
                                "inspector-edge-{}-card-{}",
                                if is_source { "src" } else { "tgt" },
                                value.unwrap_or("none")
                            ),
                            label,
                            frame_chip_width(label),
                            active,
                            cx,
                            move |s, _, cx| {
                                let next = next.clone();
                                s.edit(cx, |st| {
                                    let changed = st.edges.iter().any(|e| {
                                        e.selected
                                            && !e.hidden
                                            && e.selectable
                                            && if is_source {
                                                e.source_cardinality != next
                                            } else {
                                                e.target_cardinality != next
                                            }
                                    });
                                    if !changed {
                                        return;
                                    }
                                    st.push_undo();
                                    for e in st
                                        .edges
                                        .iter_mut()
                                        .filter(|e| e.selected && !e.hidden && e.selectable)
                                    {
                                        if is_source {
                                            e.source_cardinality = next.clone();
                                        } else {
                                            e.target_cardinality = next.clone();
                                        }
                                    }
                                });
                            },
                        );
                        if is_source {
                            source_row = source_row.child(chip);
                        } else {
                            target_row = target_row.child(chip);
                        }
                    }
                }
                panel = panel
                    .child(sidebar_heading("Cardinality", true, &t))
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(t.muted)
                            .child("Source"),
                    )
                    .child(source_row)
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(t.muted)
                            .child("Target"),
                    )
                    .child(target_row);
                if let Some((edge, source_ports, target_ports)) = edge_ports.as_ref() {
                    panel = panel.child(sidebar_heading("Ports", true, &t));
                    let edge_id = edge.id.clone();
                    let target_handle = edge.target_handle.clone();
                    let mut row = h_flex().gap_1().flex_wrap().child(Self::chip(
                        "inspector-edge-source-port-auto".into(),
                        "Auto",
                        36.,
                        edge.source_handle.is_none(),
                        cx,
                        move |s, _, cx| {
                            let edge_id = edge_id.clone();
                            let target_handle = target_handle.clone();
                            s.edit(cx, |st| {
                                st.set_edge_handles(&edge_id, None, target_handle);
                            });
                        },
                    ));
                    for port in source_ports {
                        let edge_id = edge.id.clone();
                        let target_handle = edge.target_handle.clone();
                        let port_value = port.clone();
                        row = row.child(Self::chip(
                            format!("inspector-edge-source-port-{port}"),
                            port.clone(),
                            port_chip_width(port),
                            edge.source_handle.as_ref() == Some(port),
                            cx,
                            move |s, _, cx| {
                                let edge_id = edge_id.clone();
                                let target_handle = target_handle.clone();
                                let port_value = port_value.clone();
                                s.edit(cx, |st| {
                                    st.set_edge_handles(&edge_id, Some(port_value), target_handle);
                                });
                            },
                        ));
                    }
                    panel = panel
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(t.muted)
                                .child("Source port"),
                        )
                        .child(row);
                    let edge_id = edge.id.clone();
                    let source_handle = edge.source_handle.clone();
                    let mut row = h_flex().gap_1().flex_wrap().child(Self::chip(
                        "inspector-edge-target-port-auto".into(),
                        "Auto",
                        36.,
                        edge.target_handle.is_none(),
                        cx,
                        move |s, _, cx| {
                            let edge_id = edge_id.clone();
                            let source_handle = source_handle.clone();
                            s.edit(cx, |st| {
                                st.set_edge_handles(&edge_id, source_handle, None);
                            });
                        },
                    ));
                    for port in target_ports {
                        let edge_id = edge.id.clone();
                        let source_handle = edge.source_handle.clone();
                        let port_value = port.clone();
                        row = row.child(Self::chip(
                            format!("inspector-edge-target-port-{port}"),
                            port.clone(),
                            port_chip_width(port),
                            edge.target_handle.as_ref() == Some(port),
                            cx,
                            move |s, _, cx| {
                                let edge_id = edge_id.clone();
                                let source_handle = source_handle.clone();
                                let port_value = port_value.clone();
                                s.edit(cx, |st| {
                                    st.set_edge_handles(&edge_id, source_handle, Some(port_value));
                                });
                            },
                        ));
                    }
                    panel = panel
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(t.muted)
                                .child("Target port"),
                        )
                        .child(row);
                }
            }
            if nodes >= 2
                || (nodes == 1
                    && self
                        .core
                        .state
                        .read(cx)
                        .nodes
                        .iter()
                        .any(|n| n.selected && kind(n) == "Boundary"))
            {
                panel = panel.child(Self::button(
                    "group",
                    if nodes == 1 { "Ungroup" } else { "Group" },
                    false,
                    cx,
                    |s, _, cx| s.group(cx),
                ));
            }
            if has_pin_targets {
                panel = panel.child(Self::button(
                    "pin-selection",
                    pin_label,
                    false,
                    cx,
                    |s, _, cx| {
                        s.edit(cx, |s| {
                            s.toggle_selected_pinned();
                        });
                    },
                ));
            }
            if nodes >= 2 {
                panel = panel.child(sidebar_heading("Align", true, &t)).child(
                    h_flex().gap_1().children(
                        [
                            ("Left", gpui_flow::AlignAction::Left),
                            ("Center", gpui_flow::AlignAction::CenterX),
                            ("Top", gpui_flow::AlignAction::Top),
                            ("Mid", gpui_flow::AlignAction::MiddleY),
                            ("Row", gpui_flow::AlignAction::Row),
                            ("Dist H", gpui_flow::AlignAction::DistributeH),
                            ("Dist V", gpui_flow::AlignAction::DistributeV),
                        ]
                        .map(|(label, action)| {
                            Self::button(label, label, false, cx, move |s, _, cx| {
                                s.edit(cx, |s| {
                                    s.apply_alignment(action);
                                });
                            })
                        }),
                    ),
                );
            }
            panel = panel.child(
                h_flex()
                    .gap_1()
                    .when(nodes > 0, |row| {
                        row.child(Self::button(
                            "duplicate",
                            "Duplicate",
                            false,
                            cx,
                            |s, _, cx| {
                                s.edit(cx, |s| {
                                    if s.copy_selected() > 0 {
                                        s.paste_clipboard();
                                    }
                                })
                            },
                        ))
                    })
                    .child(Self::button("delete", "Delete", false, cx, |s, _, cx| {
                        s.edit(cx, |s| {
                            s.delete_selected();
                        })
                    })),
            );
        } else {
            panel=panel.child(div().text_xs().text_color(t.fg).child("Pick a tool and drag to draw. Press V to select. Drag between ports to connect shapes."))
                .child(Self::button("arrange","Arrange drawing",false,cx,|s,_,cx|s.edit(cx,tools::arrange_all)));
        }
        panel
            .child(
                div()
                    .mt_2()
                    .pt_3()
                    .border_t_1()
                    .border_color(t.line)
                    .child(sidebar_heading("Outline", true, &t)),
            )
            .child(
                v_flex()
                    .id("outline")
                    .min_h_0()
                    .flex_1()
                    .overflow_y_scroll()
                    .children(outline.into_iter().enumerate().map(
                        |(i, (id, name, selected, nested))| {
                            div()
                                .id(("object", i))
                                .role(Role::Button)
                                .aria_label(name.clone())
                                .focusable()
                                .tab_stop(true)
                                .flex_shrink_0()
                                .truncate()
                                .text_xs()
                                .text_color(t.fg)
                                .px_2()
                                .py_1p5()
                                .rounded_md()
                                .when(nested, |el| el.pl_5())
                                .when(selected, |el| el.bg(t.button_on))
                                .hover(|s| s.bg(t.button_hover))
                                .focus_visible(|s| s.bg(t.button_on))
                                .cursor_pointer()
                                .child(if name.is_empty() {
                                    "Untitled".to_owned()
                                } else {
                                    name
                                })
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    this.core.state.update(cx, |s, cx| {
                                        for n in &mut s.nodes {
                                            n.selected = n.id == id;
                                        }
                                        for e in &mut s.edges {
                                            e.selected = false;
                                        }
                                        if let Some(n) = s.get_node(&id)
                                            && let Some((w, h)) = s.canvas_size()
                                        {
                                            let (x, y) = s.viewport.flow_to_screen(n.position);
                                            if x < 0. || y < 0. || x > w || y > h {
                                                s.focus_node(&id, w, h, s.viewport.zoom);
                                            }
                                        }
                                        cx.notify();
                                    });
                                    w.focus(&this.core.flow.focus_handle(cx), cx);
                                }))
                        },
                    )),
            )
            .into_any_element()
    }

    fn typography_controls(
        ids: &[SharedString],
        styles: &[gpui_flow::TextStyle],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = flow_tokens(cx);
        let caption =
            |name: &'static str| div().text_size(px(10.0)).text_color(t.muted).child(name);
        let mut panel = v_flex().gap_1();
        let mut font = h_flex().gap_1().flex_wrap();
        for value in [
            gpui_flow::TextFont::Auto,
            gpui_flow::TextFont::Sans,
            gpui_flow::TextFont::Hand,
            gpui_flow::TextFont::Mono,
        ] {
            let node_ids = ids.to_vec();
            let label = value.label();
            let active = styles.iter().all(|style| style.font == value);
            font = font.child(Self::chip(
                format!("inspector-text-font-{}", label.to_lowercase()),
                label,
                frame_chip_width(label),
                active,
                cx,
                move |s, _, cx| {
                    s.apply_text_style_change(node_ids.clone(), TextStyleChange::Font(value), cx);
                },
            ));
        }
        panel = panel.child(caption("Font")).child(font);
        let mut size = h_flex().gap_1().flex_wrap();
        for (value, id) in [
            (gpui_flow::TextSize::Small, "small"),
            (gpui_flow::TextSize::Medium, "medium"),
            (gpui_flow::TextSize::Large, "large"),
            (gpui_flow::TextSize::XLarge, "xlarge"),
        ] {
            let node_ids = ids.to_vec();
            let label = value.short_label();
            let active = styles.iter().all(|style| style.size == value);
            size = size.child(Self::chip(
                format!("inspector-text-size-{id}"),
                label,
                frame_chip_width(label),
                active,
                cx,
                move |s, _, cx| {
                    s.apply_text_style_change(node_ids.clone(), TextStyleChange::Size(value), cx);
                },
            ));
        }
        panel = panel.child(caption("Size")).child(size);
        let mut align_row = h_flex().gap_1().flex_wrap();
        for value in [
            gpui_flow::TextAlign::Left,
            gpui_flow::TextAlign::Center,
            gpui_flow::TextAlign::Right,
        ] {
            let node_ids = ids.to_vec();
            let label = value.label();
            let active = styles.iter().all(|style| style.align == value);
            align_row = align_row.child(Self::chip(
                format!("inspector-text-align-{}", label.to_lowercase()),
                label,
                frame_chip_width(label),
                active,
                cx,
                move |s, _, cx| {
                    s.apply_text_style_change(node_ids.clone(), TextStyleChange::Align(value), cx);
                },
            ));
        }
        let bold_active = styles.iter().all(|style| style.bold);
        let italic_active = styles.iter().all(|style| style.italic);
        let bold_ids = ids.to_vec();
        align_row = align_row.child(Self::chip(
            "inspector-text-bold".into(),
            "B",
            frame_chip_width("B"),
            bold_active,
            cx,
            move |s, _, cx| {
                s.apply_text_style_change(bold_ids.clone(), TextStyleChange::ToggleBold, cx);
            },
        ));
        let italic_ids = ids.to_vec();
        align_row = align_row.child(Self::chip(
            "inspector-text-italic".into(),
            "I",
            frame_chip_width("I"),
            italic_active,
            cx,
            move |s, _, cx| {
                s.apply_text_style_change(italic_ids.clone(), TextStyleChange::ToggleItalic, cx);
            },
        ));
        panel = panel.child(caption("Align & style")).child(align_row);
        panel.into_any_element()
    }

    fn frame_colour_controls(
        id: SharedString,
        _style: gpui_flow::FrameStyle,
        fill: Option<u32>,
        stroke: Option<u32>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = flow_tokens(cx);
        let mut panel = v_flex().gap_1();
        for (caption, channel, colors, current) in [
            ("Fill", palette::Channel::Fill, &palette::FILLS[..], fill),
            (
                "Stroke",
                palette::Channel::Stroke,
                &palette::STROKES[..],
                stroke,
            ),
        ] {
            let mut row = h_flex().items_center().gap_1();
            row = row.child(
                div()
                    .w(px(34.))
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(t.muted)
                    .child(caption),
            );
            for &(name, color) in colors {
                let node_id = id.clone();
                row = row.child(
                    div()
                        .id(format!("inspector-frame-{}-{name}", caption.to_lowercase()))
                        .role(Role::Button)
                        .aria_label(format!("{caption}: {name}"))
                        .focusable()
                        .tab_stop(true)
                        .cursor_pointer()
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .justify_center()
                        .size(px(20.))
                        .rounded_full()
                        .bg(rgb(color))
                        .border_1()
                        .border_color(if current == Some(color) {
                            t.fg_strong
                        } else {
                            t.line
                        })
                        .text_xs()
                        .text_color(rgb(gpui_flow::readable_ink(color)))
                        .when(current == Some(color), |el| el.child("✓"))
                        .hover(|el| el.border_color(t.fg_strong))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            let node_id = node_id.clone();
                            s.edit(cx, |st| {
                                let Some(n) = st.get_node(&node_id) else {
                                    return;
                                };
                                if n.locked || kind(n) != "Boundary" {
                                    return;
                                }
                                let mut next_style = n.frame_style;
                                let (next_fill, next_stroke) = match channel {
                                    palette::Channel::Fill => {
                                        if next_style.background == gpui_flow::FrameBackground::None
                                        {
                                            next_style.background =
                                                gpui_flow::FrameBackground::Tinted;
                                        }
                                        (Some(color), n.stroke_color)
                                    }
                                    palette::Channel::Stroke => (n.fill_color, Some(color)),
                                };
                                let _ = st.set_frame_appearance(
                                    &node_id,
                                    next_fill,
                                    next_stroke,
                                    next_style,
                                );
                            });
                        })),
                );
            }
            let reset_id = id.clone();
            row = row.child(Self::chip(
                format!("inspector-frame-reset-{}", caption.to_lowercase()),
                "Reset",
                frame_chip_width("Reset"),
                false,
                cx,
                move |s, _, cx| {
                    let node_id = reset_id.clone();
                    s.edit(cx, |st| {
                        let Some(n) = st.get_node(&node_id) else {
                            return;
                        };
                        if n.locked || kind(n) != "Boundary" {
                            return;
                        }
                        let (next_fill, next_stroke) = match channel {
                            palette::Channel::Fill => (None, n.stroke_color),
                            palette::Channel::Stroke => (n.fill_color, None),
                        };
                        let _ = st.set_frame_appearance(
                            &node_id,
                            next_fill,
                            next_stroke,
                            n.frame_style,
                        );
                    });
                },
            ));
            panel = panel.child(row);
        }
        panel.into_any_element()
    }

    fn frame_option_controls(
        id: SharedString,
        style: gpui_flow::FrameStyle,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = flow_tokens(cx);
        let caption =
            |name: &'static str| div().text_size(px(10.0)).text_color(t.muted).child(name);
        let mut panel = v_flex().gap_1();
        let mut background = h_flex().gap_1().flex_wrap();
        for (label, value) in FRAME_INSPECTOR_BACKGROUNDS {
            let node_id = id.clone();
            background = background.child(Self::chip(
                format!("inspector-frame-bg-{label}"),
                label,
                frame_chip_width(label),
                style.background == value,
                cx,
                move |s, _, cx| {
                    let node_id = node_id.clone();
                    s.edit(cx, |st| {
                        let Some(style) = st.get_node(&node_id).map(|n| n.frame_style) else {
                            return;
                        };
                        let mut next = style;
                        next.background = value;
                        let _ = st.set_frame_style(&node_id, next);
                    });
                },
            ));
        }
        panel = panel.child(caption("Background")).child(background);
        let mut title = h_flex().gap_1().flex_wrap();
        for (label, value) in FRAME_INSPECTOR_TITLES {
            let node_id = id.clone();
            title = title.child(Self::chip(
                format!("inspector-frame-title-{label}"),
                label,
                frame_chip_width(label),
                style.title == value,
                cx,
                move |s, _, cx| {
                    let node_id = node_id.clone();
                    s.edit(cx, |st| {
                        let Some(style) = st.get_node(&node_id).map(|n| n.frame_style) else {
                            return;
                        };
                        let mut next = style;
                        next.title = value;
                        let _ = st.set_frame_style(&node_id, next);
                    });
                },
            ));
        }
        panel = panel.child(caption("Title")).child(title);
        let mut padding = h_flex().gap_1().flex_wrap();
        for (label, value) in FRAME_INSPECTOR_PADDINGS {
            let node_id = id.clone();
            padding = padding.child(Self::chip(
                format!("inspector-frame-pad-{label}"),
                label,
                frame_chip_width(label),
                style.padding == value,
                cx,
                move |s, _, cx| {
                    let node_id = node_id.clone();
                    s.edit(cx, |st| {
                        let Some(style) = st.get_node(&node_id).map(|n| n.frame_style) else {
                            return;
                        };
                        let mut next = style;
                        next.padding = value;
                        let _ = st.set_frame_style(&node_id, next);
                    });
                },
            ));
        }
        panel = panel.child(caption("Padding")).child(padding);
        if style.reflow != gpui_flow::FrameReflow::None {
            let mut gap = h_flex().gap_1().flex_wrap();
            for (label, value) in FRAME_INSPECTOR_GAPS {
                let node_id = id.clone();
                gap = gap.child(Self::chip(
                    format!("inspector-frame-gap-{label}"),
                    label,
                    frame_chip_width(label),
                    style.gap == value,
                    cx,
                    move |s, _, cx| {
                        let node_id = node_id.clone();
                        s.edit(cx, |st| {
                            let Some(style) = st.get_node(&node_id).map(|n| n.frame_style) else {
                                return;
                            };
                            let mut next = style;
                            next.gap = value;
                            let _ = st.set_frame_style(&node_id, next);
                        });
                    },
                ));
            }
            panel = panel.child(caption("Gap")).child(gap);
        }
        let mut reflow = h_flex().gap_1().flex_wrap();
        for (label, value) in FRAME_INSPECTOR_REFLOWS {
            let node_id = id.clone();
            reflow = reflow.child(Self::chip(
                format!("inspector-frame-reflow-{label}"),
                label,
                frame_chip_width(label),
                style.reflow == value,
                cx,
                move |s, _, cx| {
                    let node_id = node_id.clone();
                    s.edit(cx, |st| {
                        let Some(style) = st.get_node(&node_id).map(|n| n.frame_style) else {
                            return;
                        };
                        let mut next = style;
                        next.reflow = value;
                        let _ = st.set_frame_style(&node_id, next);
                    });
                },
            ));
        }
        panel = panel.child(caption("Reflow")).child(reflow);
        panel.into_any_element()
    }
}
