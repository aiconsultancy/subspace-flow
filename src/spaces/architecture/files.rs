use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::path::{Path, PathBuf};

pub(super) enum Source {
    Stencils,
    Drawing,
    Recent(PathBuf),
}

pub(super) enum Opened {
    Shapes(Library),
    Json(formats::DecodedDrawing, canvas_file::File),
    Drawing(formats::DecodedDrawing, Option<String>),
}
pub(super) fn open_path(path: &Path, stencil: bool) -> Result<Opened, String> {
    let ext = stencils::extension(path);
    if stencil
        || matches!(
            ext.as_str(),
            "png" | "vss" | "vssx" | "vsx" | "vssm" | "zip"
        )
    {
        return stencils::import(path).map(Opened::Shapes);
    }
    let bytes = stencils::read(
        std::fs::File::open(path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "File not found. If it moved, use File → Open to locate it.".to_owned()
            } else {
                e.to_string()
            }
        })?,
        64 * 1024 * 1024,
    )?;
    let native = |bytes: &[u8]| {
        formats::Drawing::decode_full(bytes).map(|decoded| Opened::Drawing(decoded, None))
    };
    match ext.as_str() {
        "json" => {
            let decoded = formats::Drawing::decode_full(&bytes)?;
            Ok(Opened::Json(
                decoded,
                canvas_file::File {
                    path: path.to_owned(),
                    revision: crate::diagram::digest(&bytes),
                },
            ))
        }
        "svg" => {
            let xml = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
            if let Some((_, tail)) = xml.split_once("<metadata id=\"subspace-architecture\">")
                && let Some((data, _)) = tail.split_once("</metadata>")
            {
                return native(&STANDARD.decode(data).map_err(|e| e.to_string())?);
            }
            stencils::import(path).map(Opened::Shapes)
        }
        "d2" | "mmd" | "mermaid" | "c4" | "txt" => {
            let source = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
            Ok(Opened::Drawing(
                formats::DecodedDrawing {
                    graph: formats::parse(source)?,
                    assets: Library::new(),
                    pages: Vec::new(),
                    active_page: formats::DEFAULT_PAGE_ID.to_owned(),
                },
                Some(source.to_owned()),
            ))
        }
        _ => Err("Choose JSON, D2, Mermaid C4, SVG or a shape library.".into()),
    }
}
impl Architecture {
    pub(super) fn load_packs(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let (mut packs, library) = cx
                .background_spawn(async move {
                    let mut library = Library::new();
                    let mut packs = vec![];
                    for p in stencils::PACKS {
                        if let Ok(lib) = stencils::cached(p.key) {
                            packs.push(p.key);
                            library.extend(lib);
                        }
                    }
                    if let Ok(custom) = stencils::cached("custom") {
                        library.extend(custom);
                    }
                    (packs, library)
                })
                .await;
            _ = this.update(cx, |s, cx| {
                s.packs.append(&mut packs);
                s.library.borrow_mut().extend(library);
                s.filter(cx);
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn install(&mut self, pack: &'static stencils::Pack, cx: &mut Context<Self>) {
        if self.installing {
            return;
        }
        self.installing = true;
        self.toast = format!("Installing {}…", pack.name).into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async move { pack.install() }).await;
            _ = this.update(cx, |s, cx| {
                s.installing = false;
                match result {
                    Ok(lib) => {
                        s.toast = format!(
                            "Installed {} shapes. Select {} to browse.",
                            lib.len(),
                            pack.name
                        )
                        .into();
                        s.library.borrow_mut().extend(lib);
                        s.packs.push(pack.key);
                        s.filter(cx);
                    }
                    Err(e) => s.toast = e.into(),
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn cloud(&mut self, install: bool, cx: &mut Context<Self>) {
        if self.installed {
            self.pane = Pane::Icons;
            self.refresh = true;
            cx.notify();
            return;
        }
        if self.installing {
            return;
        }
        self.installing = true;
        self.toast = "Loading cloud libraries…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { stencils::cloud(install) })
                .await;
            _ = this.update(cx, |s, cx| {
                s.installing = false;
                match result {
                    Ok(lib) => {
                        s.installed = true;
                        s.toast = format!("{} cloud shapes available offline.", lib.len()).into();
                        s.library.borrow_mut().extend(lib);
                        s.filter(cx);
                    }
                    Err(e) => s.toast = format!("Cloud pack: {e}").into(),
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn open(&mut self, source: Source, cx: &mut Context<Self>) {
        self.request += 1;
        let ticket = self.request;
        let (stencil, recent_path) = match source {
            Source::Stencils => (true, None),
            Source::Drawing => (false, None),
            Source::Recent(path) => (false, Some(path)),
        };
        let picker = recent_path.is_none().then(|| {
            cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: stencil,
                prompt: Some(
                    if stencil {
                        "Import shapes"
                    } else {
                        "Open drawing"
                    }
                    .into(),
                ),
            })
        });
        cx.spawn(async move |this, cx| {
            let paths = match picker {
                Some(picker) => {
                    let Ok(Ok(Some(paths))) = picker.await else {
                        return;
                    };
                    paths
                }
                None => recent_path.clone().into_iter().collect(),
            };
            let result = cx
                .background_spawn(async move {
                    let mut shapes = Library::new();
                    for path in paths {
                        match open_path(&path, stencil)? {
                            Opened::Shapes(lib) => shapes.extend(lib),
                            drawing => return Ok::<_, String>(drawing),
                        }
                    }
                    if !shapes.is_empty() {
                        let mut custom = stencils::cached("custom").unwrap_or_default();
                        custom.extend(shapes.clone());
                        stencils::cache("custom", &custom)?;
                    }
                    Ok(Opened::Shapes(shapes))
                })
                .await;
            _ = this.update(cx, |s, cx| {
                if ticket != s.request {
                    return;
                }
                match result {
                    Ok(Opened::Json(decoded, file)) => {
                        if s.core.state.read(cx).interactive {
                            s.update_recent(recent::Change::Remember(file.path.clone()), cx);
                            s.start_document(
                                Some(file),
                                decoded.graph,
                                decoded.assets,
                                decoded.pages,
                                decoded.active_page,
                                cx,
                            );
                            s.toast = "Drawing opened.".into();
                        }
                    }
                    Ok(Opened::Drawing(decoded, source)) => {
                        if s.core.state.read(cx).interactive {
                            s.clear_recovery(cx);
                            s.file = Default::default();
                            s.replace(decoded.graph, decoded.assets, source.is_none(), cx);
                            s.pending_source =
                                Some(source.unwrap_or_else(|| {
                                    formats::source(s.core.state.read(cx), false)
                                }));
                        } else {
                            s.toast = "Unlock the drawing before opening a file.".into();
                        }
                    }
                    Ok(Opened::Shapes(lib)) => {
                        if !stencil
                            && lib.len() == 1
                            && let Some((id, item)) = lib.first_key_value()
                        {
                            s.edit(cx, |st| {
                                insert(st, card(&st.unique_id("icon"), &item.asset.name, id))
                            });
                        }
                        s.toast = format!(
                            "Imported {} shapes. Unsupported artwork is skipped.",
                            lib.len()
                        )
                        .into();
                        s.library.borrow_mut().extend(lib);
                        s.pane = Pane::Icons;
                        s.refresh = true;
                    }
                    Err(e) => {
                        s.toast = format!("Open failed: {e}").into();
                        if let Some(path) = recent_path {
                            let name = path.file_name().unwrap_or_default().to_string_lossy();
                            s.toast = format!("Couldn’t open “{name}”: {e}").into();
                            s.update_recent(recent::Change::ForgetMissing(path), cx);
                        }
                        if !stencil {
                            s.file.save_failed = false;
                            s.file.error = Some(s.toast.clone());
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn export(&mut self, ext: &'static str, cx: &mut Context<Self>) {
        let page_names = self.page_names();
        let state = self.core.state.read(cx);
        let result = match ext {
            "svg" => paint::svg_with_pages(state, &self.library.borrow(), &page_names),
            _ => Ok(formats::source(state, ext == "mmd")),
        };
        let source = match result {
            Ok(data) => data,
            Err(e) => {
                self.toast = e.into();
                cx.notify();
                return;
            }
        };
        let picker = cx.prompt_for_new_path(
            &std::env::current_dir().unwrap_or_default(),
            Some(&format!("architecture.{ext}")),
        );
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = picker.await else {
                return;
            };
            let result = cx
                .background_spawn(async move { document::write_file(&path, source.as_bytes()) })
                .await;
            _ = this.update(cx, |s, cx| {
                s.toast = match result {
                    Ok(()) if matches!(ext, "mmd" | "d2") => {
                        "Exported topology. Use JSON for exact layout, icons and styles.".into()
                    }
                    Ok(()) => "Saved drawing.".into(),
                    Err(e) => format!("Save failed: {e}").into(),
                };
                cx.notify();
            });
        })
        .detach();
    }
}
