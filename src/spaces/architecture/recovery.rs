use super::*;
use crate::diagram::{lock, read};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

#[derive(Default)]
pub(super) struct Recovery {
    confirming: bool,
    available: Option<Draft>,
    active: Option<Arc<Mutex<Slot>>>,
    timer: Option<Task<()>>,
    sequence: u64,
}

struct Draft {
    slot: Slot,
    graph: document::Document,
    assets: Library,
    pages: Vec<formats::DrawingPage>,
    active_page: String,
}

// A running window owns its slot for the entire editing session. The OS
// releases the lock even when the process exits without running destructors.
struct Slot {
    path: PathBuf,
    _guard: fs::File,
    sequence: u64,
}

fn directory() -> Result<PathBuf, String> {
    canvas_file::data_directory()
        .map(|dir| dir.join("recovery"))
        .ok_or_else(|| "No local data directory.".into())
}

impl Slot {
    fn claim(path: PathBuf) -> Result<Self, String> {
        Ok(Self {
            _guard: lock(&path)?,
            path,
            sequence: 0,
        })
    }

    fn create(root: &Path) -> Result<Self, String> {
        let mut directory = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            directory.mode(0o700);
        }
        directory
            .recursive(true)
            .create(root)
            .map_err(|e| e.to_string())?;
        let time = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        Self::claim(root.join(format!("draw-{time}-{}.json", std::process::id())))
    }

    fn update(&mut self, sequence: u64, json: Option<&str>) -> Result<(), String> {
        // Encoding runs off-thread and can finish out of order, including after Save.
        if sequence <= self.sequence {
            return Ok(());
        }
        self.sequence = sequence;
        if let Some(json) = json {
            return document::write_file(&self.path, json.as_bytes());
        }
        match fs::remove_file(&self.path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
        let _ = fs::remove_file(self.path.with_extension("lock"));
        Ok(())
    }
}

fn latest(root: &Path) -> Result<Option<Draft>, String> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let mut paths = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = path.file_name()?.to_str()?;
            (name.starts_with("draw-") && name.ends_with(".json"))
                .then(|| (entry.metadata().and_then(|m| m.modified()).ok(), path))
        })
        .collect::<Vec<_>>();
    paths.sort_unstable();
    for (_, path) in paths.into_iter().rev() {
        let Ok(slot) = Slot::claim(path) else {
            continue;
        };
        let Ok(Some(bytes)) = read(&slot.path) else {
            continue;
        };
        let Ok(decoded) = formats::Drawing::decode_full(&bytes) else {
            continue;
        };
        return Ok(Some(Draft {
            slot,
            graph: decoded.graph,
            assets: decoded.assets,
            pages: decoded.pages,
            active_page: decoded.active_page,
        }));
    }
    Ok(None)
}

impl Architecture {
    pub(super) fn find_recovery(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async { latest(&directory()?) }).await;
            _ = this.update(cx, |s, cx| {
                match result {
                    Ok(draft) => s.recovery.available = draft,
                    Err(e) => s.recovery_error(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn recovery_error(&mut self, error: String) {
        if self.file.error.is_none() {
            self.file.error = Some(format!("Local recovery unavailable. {error}").into());
            self.file.save_failed = false;
        }
    }

    pub(super) fn queue_recovery(&mut self, cx: &mut Context<Self>) {
        if !self.file.dirty {
            if self.recovery.active.is_some() || self.recovery.timer.is_some() {
                self.clear_recovery(cx);
            }
            return;
        }
        self.recovery.confirming = false;
        self.recovery.timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(850))
                .await;
            _ = this.update(cx, |s, cx| {
                let state = s.core.state.read(cx);
                if !s.file.dirty
                    || state.drag_state.is_some()
                    || state.resize_state.is_some()
                    || state.waypoint_drag.is_some()
                {
                    return;
                }
                let drawing = formats::Drawing::snapshot_pages(
                    state,
                    &s.library.borrow(),
                    &s.doc_pages,
                    &s.active_page_id,
                );
                if s.recovery.active.is_none() {
                    match directory().and_then(|root| Slot::create(&root)) {
                        Ok(slot) => s.recovery.active = Some(Arc::new(Mutex::new(slot))),
                        Err(e) => {
                            s.recovery_error(e);
                            cx.notify();
                            return;
                        }
                    }
                }
                if let Some(slot) = s.recovery.active.clone() {
                    s.write_recovery(slot, Some(drawing), cx);
                }
            });
        }));
    }

    pub(super) fn clear_recovery(&mut self, cx: &mut Context<Self>) {
        self.recovery.confirming = false;
        self.recovery.timer = None;
        if let Some(slot) = self.recovery.active.take() {
            self.write_recovery(slot, None, cx);
        }
    }

    fn write_recovery(
        &mut self,
        slot: Arc<Mutex<Slot>>,
        drawing: Option<formats::Drawing>,
        cx: &mut Context<Self>,
    ) {
        self.recovery.sequence += 1;
        let sequence = self.recovery.sequence;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let json = drawing.map(|drawing| drawing.encode()).transpose()?;
                    slot.lock()
                        .map_err(|_| "Recovery writer stopped.")?
                        .update(sequence, json.as_deref())
                })
                .await;
            if let Err(e) = result {
                _ = this.update(cx, |s, cx| {
                    s.recovery_error(e);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn can_restore(&self, cx: &App) -> bool {
        let state = self.core.state.read(cx);
        state.interactive && state.nodes.is_empty() && !self.file.dirty && self.file.untitled()
    }

    fn discard_recovery(&mut self, cx: &mut Context<Self>) {
        if !self.can_restore(cx) || !self.recovery.confirming {
            return;
        }
        self.recovery.confirming = false;
        let Some(draft) = self.recovery.available.as_mut() else {
            return;
        };
        match draft.slot.update(draft.slot.sequence + 1, None) {
            Ok(()) => {
                self.recovery.available = None;
                self.find_recovery(cx);
            }
            Err(e) => self.recovery_error(e),
        }
        cx.notify();
    }

    pub(super) fn recovery_card(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let draft = self.recovery.available.as_ref()?;
        if !self.can_restore(cx) {
            return None;
        }
        let t = flow_tokens(cx);
        let confirming = self.recovery.confirming;
        let count = draft.graph.nodes.len();
        let summary = format!(
            "Unsaved drawing · {count} {}",
            if count == 1 { "object" } else { "objects" }
        );
        let title = draft
            .graph
            .nodes
            .iter()
            .map(|n| n.label.trim())
            .find(|s| !s.is_empty())
            .unwrap_or("Untitled drawing")
            .lines()
            .next()?
            .chars()
            .take(42)
            .collect::<String>();
        Some(
            v_flex()
                .absolute()
                .inset_0()
                .items_center()
                .justify_center()
                .gap_3()
                .child(div().text_sm().text_color(t.fg).child(if confirming {
                    "Delete this recovery copy?".to_owned()
                } else {
                    summary
                }))
                .child(
                    div()
                        .font_family("Kalam")
                        .text_size(px(29.))
                        .text_color(t.fg_strong)
                        .child(title),
                )
                .child(div().text_sm().text_color(t.fg).child(if confirming {
                    "You can’t undo this. The original file won’t change."
                } else {
                    "Restore a copy without changing the original file."
                }))
                .child(
                    h_flex()
                        .mt_2()
                        .gap_2()
                        .when(confirming, |row| row.flex_row_reverse())
                        .child(Self::button(
                            "restore-draft",
                            if confirming { "Cancel" } else { "Restore copy" },
                            true,
                            cx,
                            |s, w, cx| {
                                if !s.can_restore(cx) {
                                    return;
                                }
                                if s.recovery.confirming {
                                    s.recovery.confirming = false;
                                    cx.notify();
                                    return;
                                }
                                let Some(Draft {
                                    slot,
                                    graph,
                                    assets,
                                    pages,
                                    active_page,
                                }) = s.recovery.available.take()
                                else {
                                    return;
                                };
                                s.start_document(None, graph, assets, pages, active_page, cx);
                                s.file.recovered = true;
                                s.file.dirty = true;
                                s.recovery.active = Some(Arc::new(Mutex::new(slot)));
                                w.focus(&s.core.flow.focus_handle(cx), cx);
                                s.find_recovery(cx);
                            },
                        ))
                        .child(Self::button(
                            "discard-draft",
                            if confirming {
                                "Delete copy"
                            } else {
                                "Discard…"
                            },
                            false,
                            cx,
                            |s, _, cx| {
                                if s.recovery.confirming {
                                    s.discard_recovery(cx);
                                    return;
                                }
                                s.recovery.confirming = true;
                                cx.notify();
                            },
                        )),
                )
                .into_any_element(),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::{SAMPLE, Slot, formats, fs, latest};

    #[test]
    fn recovering_skips_active_windows_and_invalid_files_and_keeps_links() {
        let root = std::env::temp_dir().join(format!("draw-restart-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let mut slot = Slot::create(&root).unwrap();
        let graph = formats::parse(SAMPLE).unwrap();
        let count = graph.edges.len();
        assert!(count > 0);
        let json = formats::Drawing {
            graph,
            assets: vec![],
            pages: Vec::new(),
            active_page: None,
        }
        .encode()
        .unwrap();
        slot.update(1, Some(&json)).unwrap();
        assert!(latest(&root).unwrap().is_none());
        drop(slot);
        fs::write(root.join("draw-invalid.json"), b"{").unwrap();
        let mut draft = latest(&root).unwrap().unwrap();
        assert_eq!(draft.graph.edges.len(), count);
        assert!(latest(&root).unwrap().is_none());
        draft.slot.update(1, None).unwrap();
        assert!(latest(&root).unwrap().is_none());
        assert!(root.join("draw-invalid.json").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn delayed_writes_cannot_replace_a_newer_edit_or_resurrect_a_saved_draft() {
        let root = std::env::temp_dir().join(format!("draw-delayed-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let mut slot = Slot::create(&root).unwrap();
        slot.update(2, Some("second")).unwrap();
        slot.update(1, Some("first")).unwrap();
        assert_eq!(fs::read_to_string(&slot.path).unwrap(), "second");
        slot.update(4, None).unwrap();
        slot.update(3, Some("third")).unwrap();
        assert!(!slot.path.exists());
        fs::remove_dir(root).unwrap();
    }
}
