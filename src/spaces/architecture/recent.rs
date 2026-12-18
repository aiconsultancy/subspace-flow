use super::{Architecture, Context, Task, canvas_file, document, stencils};
use gpui_kit::AppContext as _;
use std::{
    fs,
    path::{Path, PathBuf},
};

const LIMIT: usize = 10;

#[derive(Default)]
pub(super) struct History {
    pub entries: Vec<(String, PathBuf)>,
    pending: Option<Task<()>>,
}

pub(super) enum Change {
    Load,
    Remember(PathBuf),
    Rename { from: PathBuf, to: PathBuf },
    ForgetMissing(PathBuf),
    Clear,
}

fn update(root: &Path, change: Change) -> Result<Vec<PathBuf>, String> {
    let path = root.join("recent.json");
    let writing = !matches!(change, Change::Load);
    let _guard = if writing {
        fs::create_dir_all(root).map_err(|e| e.to_string())?;
        Some(crate::diagram::lock(&path)?)
    } else {
        None
    };
    let mut paths: Vec<PathBuf> = match crate::diagram::read(&path)? {
        Some(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
        None => vec![],
    };
    paths.retain(|p| p.is_absolute() && stencils::extension(p) == "json");
    match change {
        Change::Rename { from, to } => {
            paths.retain(|p| p != &from && p != &to);
            paths.insert(0, to);
        }
        Change::Remember(file) => {
            paths.retain(|p| p != &file);
            paths.insert(0, file);
        }
        Change::ForgetMissing(file) => {
            if let Ok(false) = file.try_exists() {
                paths.retain(|p| p != &file);
            }
        }
        Change::Clear => paths.clear(),
        Change::Load => {}
    }
    paths.truncate(LIMIT);
    if writing {
        document::write_file(
            &path,
            &serde_json::to_vec(&paths).map_err(|e| e.to_string())?,
        )?;
    }
    Ok(paths)
}

// Add only as much of the parent path as needed to distinguish matching names.
fn label(path: &Path, paths: &[PathBuf]) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let mut suffix = PathBuf::from(name.as_ref());
    for part in path.parent().into_iter().flat_map(|p| p.components().rev()) {
        if !paths
            .iter()
            .any(|other| other != path && other.ends_with(&suffix))
        {
            break;
        }
        suffix = Path::new(part.as_os_str()).join(suffix);
    }
    match suffix.parent().filter(|p| !p.as_os_str().is_empty()) {
        Some(parent) => format!("{name}  —  {}", parent.display()),
        None => name.into_owned(),
    }
}

impl Architecture {
    pub(super) fn update_recent(&mut self, change: Change, cx: &mut Context<Self>) {
        let previous = self.recent.pending.take();
        self.recent.pending = Some(cx.spawn(async move |this, cx| {
            if let Some(previous) = previous {
                previous.await
            }
            let result = cx
                .background_spawn(async move {
                    let directory = canvas_file::data_directory()
                        .ok_or_else(|| "No local data directory.".to_string())?;
                    update(&directory, change)
                })
                .await;
            _ = this.update(cx, |s, cx| {
                match result {
                    Ok(paths) => {
                        s.recent.entries = paths
                            .iter()
                            .map(|path| (label(path, &paths), path.clone()))
                            .collect()
                    }
                    Err(e) => {
                        if s.file.error.is_none() {
                            s.file.save_failed = false;
                            s.file.error = Some(format!("Recent drawings unavailable: {e}").into());
                        }
                    }
                }
                cx.notify();
            });
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::{Change, LIMIT, fs, label, update};

    #[test]
    fn recent_drawings_persist_in_order_and_clear_without_deleting_files() {
        let root = std::env::temp_dir().join(format!("draw-recent-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let original = root.join("original.json");
        fs::write(&original, b"invalid drawing").unwrap();
        let remember = |file| update(&root, Change::Remember(file)).unwrap();
        for n in 0..=LIMIT {
            remember(root.join(format!("{n}.json")));
        }
        let moved = root.join("4.json");
        remember(moved.clone());
        remember(original.clone());
        let entries = update(&root, Change::Load).unwrap();
        assert_eq!(entries.len(), LIMIT);
        assert_eq!(entries[..2], [original.clone(), moved.clone()]);
        assert_eq!(entries.iter().filter(|p| **p == moved).count(), 1);
        assert!(!entries.contains(&root.join("0.json")));
        assert_eq!(
            update(&root, Change::ForgetMissing(original.clone())).unwrap(),
            entries
        );
        assert!(
            !update(&root, Change::ForgetMissing(moved.clone()))
                .unwrap()
                .contains(&moved)
        );
        update(&root, Change::Clear).unwrap();
        assert!(update(&root, Change::Load).unwrap().is_empty());
        assert_eq!(fs::read(original).unwrap(), b"invalid drawing");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rename_replaces_the_old_entry_even_if_the_destination_was_recent() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let from = root.join("Old.json");
        let to = root.join("New.json");
        let other = root.join("Other.json");
        for path in [&to, &from, &other] {
            update(root, Change::Remember(path.clone())).unwrap();
        }
        update(
            root,
            Change::Rename {
                from,
                to: to.clone(),
            },
        )
        .unwrap();
        assert_eq!(update(root, Change::Load).unwrap(), [to, other]);
    }

    #[test]
    fn duplicate_names_show_the_shortest_distinct_parent_suffix() {
        let paths = [
            "/work/A/design/Flow.json",
            "/work/B/design/Flow.json",
            "/work/Orders/Flow.json",
            "/work/Other.json",
        ]
        .map(std::path::PathBuf::from);
        assert_eq!(label(&paths[0], &paths), "Flow.json  —  A/design");
        assert_eq!(label(&paths[1], &paths), "Flow.json  —  B/design");
        assert_eq!(label(&paths[2], &paths), "Flow.json  —  Orders");
        assert_eq!(label(&paths[3], &paths), "Other.json");
    }
}
