use std::path::Path;

use gpui_kit::{AppContext as _, Context, PathPromptOptions};

use crate::flow_space::{DEFAULT_FIT_HEIGHT, DEFAULT_FIT_PADDING, DEFAULT_FIT_WIDTH};
use crate::spaces::builder::document::{Document, write_file};

use super::MindMapSpace;
use super::model::{apply_opened_document, blank_document};
use super::render::{export_svg, is_dark_theme};
use crate::spaces::architecture::formats;

pub(super) fn freeform(state: &gpui_flow::FlowState) -> formats::Drawing {
    let nodes = state
        .nodes
        .iter()
        .map(|topic| {
            let (w, h) = topic.dimensions();
            let mut shape = formats::card(&topic.id, &topic.label, "rectangle").size(w, h);
            shape.position = topic.position;
            shape.sketch = topic.sketch;
            shape.fill_color = Some(super::topic_accent(topic));
            shape
        })
        .collect();
    let mut edges = state.edges.clone();
    for edge in &mut edges {
        edge.source_handle = None;
        edge.target_handle = None;
        edge.deletable = true;
        edge.selectable = true;
        edge.floating = true;
        edge.hidden = false;
    }
    formats::Drawing {
        graph: Document::new(nodes, edges, state.viewport),
        assets: vec![],
        pages: Vec::new(),
        active_page: None,
    }
}

impl MindMapSpace {
    pub(super) fn save_drawing(&mut self, cx: &mut Context<Self>) {
        match freeform(self.core.state.read(cx)).encode() {
            Ok(json) => self.save_file("drawing.json", json.into_bytes(), cx),
            Err(error) => {
                self.toast_message = error.into();
                cx.notify();
            }
        }
    }
    pub(super) fn new_document(&mut self, cx: &mut Context<Self>) {
        let applied = self.core.state.update(cx, |state, cx| {
            if !state.interactive {
                return false;
            }
            let (nodes, edges) = blank_document();
            state.push_document_undo();
            state.clear_interactions();
            state.set_nodes(nodes);
            state.set_edges(edges);
            let (w, h) = state
                .canvas_size()
                .unwrap_or((DEFAULT_FIT_WIDTH, DEFAULT_FIT_HEIGHT));
            state.fit_view(DEFAULT_FIT_PADDING, w, h);
            cx.notify();
            true
        });
        if applied {
            self.synced_node_id = None;
            self.label_edit_recorded = false;
            self.toast_message = "Created new mind map. Undo to restore previous map.".into();
        } else {
            self.toast_message = "Unlock the canvas before creating a new map.".into();
        }
        cx.notify();
    }

    pub(super) fn save_json(&mut self, cx: &mut Context<Self>) {
        let bytes = {
            let state = self.core.state.read(cx);
            Document::new(state.nodes.clone(), state.edges.clone(), state.viewport).encode()
        };
        match bytes {
            Ok(bytes) => self.save_file("mindmap.json", bytes, cx),
            Err(error) => {
                self.toast_message = format!("Save failed: {error}").into();
                cx.notify();
            }
        }
    }

    pub(super) fn export_svg_file(&mut self, cx: &mut Context<Self>) {
        let dark = is_dark_theme(cx);
        let svg = export_svg(self.core.state.read(cx), dark);
        self.save_file("mindmap.svg", svg.into_bytes(), cx);
    }

    fn save_file(&mut self, name: &'static str, bytes: Vec<u8>, cx: &mut Context<Self>) {
        if self.file_busy {
            return;
        }
        self.file_busy = true;
        let picker = cx.prompt_for_new_path(Path::new("."), Some(name));
        cx.spawn(async move |this, cx| {
            let message = match picker.await {
                Ok(Ok(Some(path))) => {
                    cx.background_spawn(async move {
                        match write_file(&path, &bytes) {
                            Ok(()) => format!("Saved {}", path.display()),
                            Err(error) => format!("Save failed: {error}"),
                        }
                    })
                    .await
                }
                Ok(Ok(None)) => "Save cancelled".to_owned(),
                _ => "Could not open the save dialog".to_owned(),
            };
            _ = this.update(cx, |this, cx| {
                this.file_busy = false;
                this.toast_message = message.into();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn open_json(&mut self, cx: &mut Context<Self>) {
        if self.file_busy {
            return;
        }
        self.file_busy = true;
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open mind map document".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = match picker.await {
                Ok(Ok(Some(paths))) => {
                    cx.background_spawn(async move {
                        let Some(path) = paths.first() else {
                            return Ok(None);
                        };
                        Document::read(path).map(Some)
                    })
                    .await
                }
                Ok(Ok(None)) => Ok(None),
                _ => Err("Could not open the file dialog".to_owned()),
            };
            _ = this.update(cx, |this, cx| {
                this.file_busy = false;
                match result {
                    Ok(Some(document)) => {
                        let opened = this.core.state.update(cx, |state, cx| {
                            let ok = apply_opened_document(state, document);
                            if ok {
                                cx.notify();
                            }
                            ok
                        });
                        if opened {
                            this.synced_node_id = None;
                            this.label_edit_recorded = false;
                            this.toast_message = "Opened mind map document.".into();
                        } else if !this.core.state.read(cx).interactive {
                            this.toast_message = "Unlock the canvas before opening a file.".into();
                        } else {
                            this.toast_message = "Open failed: expected a mind map with one central topic and connected branches.".into();
                        }
                    }
                    Ok(None) => this.toast_message = "Open cancelled".into(),
                    Err(error) => this.toast_message = format!("Open failed: {error}").into(),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
