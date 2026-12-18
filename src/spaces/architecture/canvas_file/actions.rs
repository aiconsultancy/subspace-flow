use super::*;
use gpui_kit::component::WindowExt as _;
use rustix::fs::{CWD, RenameFlags, renameat_with};
use std::io::Write as _;

#[derive(Clone, Copy)]
pub(in crate::spaces::architecture) enum FileAction {
    Rename,
    Duplicate,
}

impl FileAction {
    fn verb(self) -> &'static str {
        match self {
            Self::Rename => "Rename",
            Self::Duplicate => "Duplicate",
        }
    }
}

fn destination(source: &Path, name: &str) -> Result<PathBuf, String> {
    let name = name.trim();
    let stem = match name.rsplit_once('.') {
        Some((stem, ext)) if ext.eq_ignore_ascii_case("json") => stem.trim(),
        _ => name,
    };
    if stem.is_empty()
        || stem.starts_with('.')
        || stem.contains(['/', '\\', ':'])
        || stem.chars().any(char::is_control)
    {
        return Err("Enter a filename without a folder path or leading dot.".into());
    }
    Ok(source.with_file_name(format!("{stem}.json")))
}

fn file_error(error: std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::AlreadyExists {
        return "That name is already in use. Choose another name.".into();
    }
    error.to_string()
}

fn rename(mut file: File, to: PathBuf) -> Result<File, String> {
    if file.path == to {
        return Ok(file);
    }
    let _source = lock(&file.path)?;
    let _target = lock(&to)?;
    file.check_revision()?;
    renameat_with(CWD, &file.path, CWD, &to, RenameFlags::NOREPLACE)
        .map_err(|e| file_error(e.into()))?;
    file.path = to;
    Ok(file)
}

fn duplicate(path: PathBuf, drawing: formats::Drawing) -> Result<(File, formats::Drawing), String> {
    let json = drawing.encode()?;
    let _target = lock(&path)?;
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Missing folder.")?)
        .map_err(file_error)?;
    temp.write_all(json.as_bytes()).map_err(file_error)?;
    temp.as_file().sync_all().map_err(file_error)?;
    temp.persist_noclobber(&path)
        .map_err(|e| file_error(e.error))?;
    Ok((
        File {
            path,
            revision: digest(json.as_bytes()),
        },
        drawing,
    ))
}

impl Architecture {
    pub(in crate::spaces::architecture) fn file_action(
        &mut self,
        action: FileAction,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.file.saving.is_some()
            || self.file.current.is_none()
            || self
                .file_input
                .as_ref()
                .and_then(WeakEntity::upgrade)
                .is_some()
        {
            return;
        }
        self.commit_label(cx);
        let name = self.file.name();
        let (suggestion, help) = match action {
            FileAction::Rename => (
                name,
                "Rename the file in its folder. Unsaved edits stay on the canvas.",
            ),
            FileAction::Duplicate => (
                format!("{name} copy"),
                "Open a new copy in the same folder, including unsaved edits.",
            ),
        };
        let input = cx.new(|cx| InputState::new(w, cx).placeholder("Drawing name"));
        self.file_input = Some(input.downgrade());
        let owner = cx.weak_entity();
        let field = input.clone();
        w.open_alert_dialog(cx, move |dialog, _, _| {
            let owner = owner.clone();
            let input = field.clone();
            dialog
                .confirm()
                .title(format!("{} drawing", action.verb()))
                .description(help)
                .child(Input::new(&input))
                .ok_text(action.verb())
                .on_ok(move |_, _, cx| {
                    let name = input.read(cx).value();
                    _ = owner.update(cx, |s, cx| s.apply_file_action(action, &name, cx));
                    true
                })
        });
        input.update(cx, |input, cx| {
            input.set_value(suggestion, w, cx);
            input.focus(w, cx);
            input.select_all(w, cx);
        });
    }

    fn apply_file_action(&mut self, action: FileAction, name: &str, cx: &mut Context<Self>) {
        let Some(file) = self.file.current.clone() else {
            return;
        };
        if self.file.saving.is_some() {
            return;
        }
        let from = file.path.clone();
        let to = destination(&from, name);
        let snapshot = match action {
            FileAction::Rename => None,
            FileAction::Duplicate => Some(formats::Drawing::snapshot_pages(
                self.core.state.read(cx),
                &self.library.borrow(),
                &self.doc_pages,
                &self.active_page_id,
            )),
        };
        self.request += 1;
        let ticket = self.request;
        self.file.saving = Some(ticket);
        self.file.error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    match snapshot {
                        None => rename(file, to?).map(|f| (f, None)),
                        Some(drawing) => {
                            duplicate(to?, drawing).map(|(f, drawing)| (f, Some(drawing)))
                        }
                    }
                })
                .await;
            _ = this.update(cx, |s, cx| {
                if s.file.saving != Some(ticket) {
                    return;
                }
                s.file.saving = None;
                match result {
                    Ok((file, None)) => {
                        s.update_recent(
                            recent::Change::Rename {
                                from,
                                to: file.path.clone(),
                            },
                            cx,
                        );
                        s.file.current = Some(file);
                    }
                    Ok((file, Some(drawing))) => {
                        s.update_recent(recent::Change::Remember(file.path.clone()), cx);
                        let formats::Drawing {
                            graph,
                            pages,
                            active_page,
                            ..
                        } = drawing;
                        s.file.saved_with_pages(
                            file,
                            graph,
                            pages,
                            active_page.unwrap_or_default(),
                        );
                        // Keep edits made during the write, but start a new undo history.
                        s.core.state.update(cx, |st, cx| {
                            let nodes = std::mem::take(&mut st.nodes);
                            let edges = std::mem::take(&mut st.edges);
                            let paper = st.paper;
                            let style = st.style;
                            st.open_document(nodes, edges, st.viewport);
                            st.paper = paper;
                            st.style = style;
                            cx.notify();
                        });
                        s.refresh_dirty(cx);
                        s.queue_recovery(cx);
                    }
                    Err(e) => {
                        s.file.error = Some(format!("{} failed. {e}", action.verb()).into());
                        s.file.save_failed = true;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{
        File, FlowState, Library, Path, card, destination, digest, duplicate, formats::Drawing,
        lock, rename,
    };
    use std::fs;

    #[test]
    fn rename_preserves_exact_bytes_and_rejects_busy_stale_or_occupied_paths() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Current.json");
        let target = destination(&source, "  Order flow.json  ").unwrap();
        assert_eq!(target, dir.path().join("Order flow.json"));
        let original = b"{\"drawing\":true}\n";
        fs::write(&source, original).unwrap();
        let file = File {
            path: source.clone(),
            revision: digest(original),
        };
        let guard = lock(&target).unwrap();
        assert!(rename(file.clone(), target.clone()).is_err());
        drop(guard);
        fs::write(&target, b"occupied").unwrap();
        assert!(
            rename(file.clone(), target.clone())
                .unwrap_err()
                .contains("already in use")
        );
        assert_eq!(fs::read(&target).unwrap(), b"occupied");
        fs::remove_file(&target).unwrap();
        fs::write(&source, b"external edit").unwrap();
        assert!(
            rename(file.clone(), target.clone())
                .unwrap_err()
                .contains("changed on disk")
        );
        assert_eq!(fs::read(&source).unwrap(), b"external edit");
        assert!(!target.exists());
        fs::write(&source, original).unwrap();
        let renamed = rename(file, target.clone()).unwrap();
        assert_eq!(renamed.path, target);
        assert!(!source.exists());
        assert_eq!(fs::read(target).unwrap(), original);
        renamed.check_revision().unwrap();
    }

    #[test]
    fn copy_uses_live_content_and_never_replaces_an_existing_name() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("Copy.json");
        let mut state = FlowState::new(vec![card("a", "Draft", "diamond")], vec![]);
        let (copy, _) =
            duplicate(target.clone(), Drawing::snapshot(&state, &Library::new())).unwrap();
        state.nodes[0].label = "Later edit".into();
        assert!(duplicate(target.clone(), Drawing::snapshot(&state, &Library::new())).is_err());
        copy.check_revision().unwrap();
        let (graph, _) = Drawing::decode(&fs::read(target).unwrap()).unwrap();
        assert_eq!(graph.nodes[0].label, "Draft");
        for invalid in [
            "",
            "   ",
            ".json",
            "..",
            "../elsewhere",
            "/outside",
            "a/b",
            "a\\b",
            "a:b",
        ] {
            assert!(destination(Path::new("Current.json"), invalid).is_err());
        }
    }
}
