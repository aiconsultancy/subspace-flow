use super::*;
use gpui_flow::EdgeType;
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
            let paintable = self
                .core
                .state
                .read(cx)
                .nodes
                .iter()
                .any(|n| n.selected && !kind(n).starts_with("icon:"));
            if let Some((frame_id, frame_style, frame_fill, frame_stroke)) = frame_target.clone() {
                panel = panel
                    .child(sidebar_heading("Color", true, &t))
                    .child(Self::frame_colour_controls(
                        frame_id.clone(),
                        frame_style,
                        frame_fill,
                        frame_stroke,
                        cx,
                    ))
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
                            (
                                "Left",
                                FlowState::align_selected_left as fn(&mut FlowState) -> usize,
                            ),
                            ("Top", FlowState::align_selected_top),
                            ("Row", FlowState::align_selected_row),
                        ]
                        .map(|(label, action)| {
                            Self::button(label, label, false, cx, move |s, _, cx| {
                                s.edit(cx, |s| {
                                    action(s);
                                })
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
