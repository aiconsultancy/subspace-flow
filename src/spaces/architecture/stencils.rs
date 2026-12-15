use super::document::write_file;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use gpui_kit::{Image, ImageFormat};
use resvg::{tiny_skia, usvg};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use zip::ZipArchive;

const CLOUD: &str = "https://files.pythonhosted.org/packages/76/60/83bb3b6c9ed994e2e6829c01261b64fdcbc0b7e239434be5c417a5e05bb2/diagrams-0.25.1-py3-none-any.whl";
const DIGEST: &str = "90698eaa74c027dfffd8306ba7f08ee543959205024050a6357f34eae9961345";
const MIB: u64 = 1024 * 1024;
pub type Library = BTreeMap<String, Stencil>;

#[derive(Clone, Serialize, Deserialize)]
pub struct Asset {
    pub name: String,
    pub family: String,
    png: String,
}

#[derive(Clone)]
pub struct Stencil {
    pub asset: Asset,
    pub image: Arc<Image>,
}

pub fn load_asset(asset: Asset) -> Result<(String, Stencil), String> {
    let bytes = STANDARD.decode(&asset.png).map_err(|e| e.to_string())?;
    let (w, h) = image::ImageReader::with_format(Cursor::new(&bytes), image::ImageFormat::Png)
        .into_dimensions()
        .map_err(|e| e.to_string())?;
    if w.max(h) > 512 || bytes.len() > MIB as usize {
        return Err("Oversized stencil".into());
    }
    let key = format!(
        "icon:{:x}",
        Sha256::new()
            .chain_update(&asset.family)
            .chain_update([0])
            .chain_update(&asset.name)
            .chain_update([0])
            .chain_update(&bytes)
            .finalize()
    );
    Ok((
        key,
        Stencil {
            asset,
            image: Arc::new(Image::from_bytes(ImageFormat::Png, bytes)),
        },
    ))
}

impl Asset {
    pub fn data_uri(&self) -> String {
        format!("data:image/png;base64,{}", self.png)
    }
}

pub fn read(reader: impl Read, max: u64) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    reader
        .take(max + 1)
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    if buf.len() as u64 > max {
        return Err(format!("File exceeds {} MiB", max / MIB));
    }
    Ok(buf)
}

pub fn svg_png(bytes: &[u8], side: u32) -> Result<Vec<u8>, String> {
    let mut options = usvg::Options::default();
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);
    let tree = usvg::Tree::from_str(
        std::str::from_utf8(bytes).map_err(|e| e.to_string())?,
        &options,
    )
    .map_err(|e| e.to_string())?;
    let size = tree.size();
    let scale = side as f32 / size.width().max(size.height());
    let mut pixmap = tiny_skia::Pixmap::new(side, side).ok_or("Invalid image size")?;
    let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(
        (side as f32 - size.width() * scale) / 2.,
        (side as f32 - size.height() * scale) / 2.,
    );
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    if !pixmap.pixels().iter().any(|p| p.alpha() != 0) {
        return Err("No visible SVG geometry".into());
    }
    pixmap.encode_png().map_err(|e| e.to_string())
}

fn add(lib: &mut Library, family: &str, name: &str, bytes: &[u8]) -> Result<(), String> {
    let png = if bytes.starts_with(b"\x89PNG") {
        let mut reader =
            image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Png);
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        reader.limits(limits);
        let image = reader.decode().map_err(|e| e.to_string())?;
        if image.width().max(image.height()) <= 256 {
            bytes.to_vec()
        } else {
            let mut dst = Cursor::new(Vec::new());
            image
                .thumbnail(256, 256)
                .write_to(&mut dst, image::ImageFormat::Png)
                .map_err(|e| e.to_string())?;
            dst.into_inner()
        }
    } else {
        svg_png(bytes, 256)?
    };
    let (id, stencil) = load_asset(Asset {
        name: name.to_owned(),
        family: family.to_owned(),
        png: STANDARD.encode(png),
    })?;
    lib.insert(id, stencil);
    Ok(())
}

fn archive(bytes: &[u8], cloud: bool) -> Result<Library, String> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut lib = Library::new();
    let mut remaining = 160 * MIB;
    for i in 0..zip.len().min(20000) {
        let entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(path) = entry.enclosed_name() else {
            continue;
        };
        let ext = extension(&path);
        if !matches!(ext.as_str(), "png" | "svg")
            || entry.size() > 4 * MIB
            || path.starts_with("__MACOSX")
        {
            continue;
        }
        if cloud && (!path.starts_with("resources") || ext != "png") {
            continue;
        }
        let mut parts = path.iter().map(|s| s.to_string_lossy().to_string());
        let family = if cloud {
            let provider = parts.nth(1).unwrap_or_default().to_uppercase();
            let section = parts
                .next()
                .filter(|s| !s.ends_with(".png"))
                .unwrap_or_default();
            format!("{provider} {section}")
        } else {
            path.parent()
                .and_then(Path::file_name)
                .unwrap_or_default()
                .to_string_lossy()
                .to_string()
        };
        let data = read(entry, remaining.min(4 * MIB))?;
        remaining -= data.len() as u64;
        if cloud
            && let Ok((id, item)) = load_asset(Asset {
                name: stem(&path),
                family: family.clone(),
                png: STANDARD.encode(&data),
            })
        {
            lib.insert(id, item);
        } else {
            let _ = add(&mut lib, &family, &stem(&path), &data);
        }
        if lib.len() >= 4096 {
            break;
        }
    }
    if lib.is_empty() {
        return Err("No supported SVG or PNG shapes in archive".into());
    }
    Ok(lib)
}

fn visio(path: &Path, bytes: &[u8]) -> Result<Library, String> {
    let mut names = Vec::new();
    if let Ok(mut zip) = ZipArchive::new(Cursor::new(bytes))
        && let Ok(entry) = zip.by_name("visio/masters/masters.xml")
    {
        let xml = read(entry, 8 * MIB)?;
        if let Ok(doc) =
            roxmltree::Document::parse(std::str::from_utf8(&xml).map_err(|e| e.to_string())?)
        {
            names.extend(
                doc.descendants()
                    .filter(|n| n.tag_name().name() == "Master")
                    .map(|n| {
                        n.attribute("Name")
                            .or(n.attribute("NameU"))
                            .unwrap_or("Master")
                            .to_owned()
                    }),
            );
        }
    }
    let tool = [
        "/opt/homebrew/bin/vss2xhtml",
        "/usr/local/bin/vss2xhtml",
        "/usr/bin/vss2xhtml",
    ]
    .into_iter()
    .find(|p| Path::new(p).is_file())
    .unwrap_or("vss2xhtml");
    let mut process = Command::new(tool)
        .arg(path.canonicalize().map_err(|e| e.to_string())?)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Install libvisio (brew install libvisio) to read Visio stencils")?;
    let output = read(
        process.stdout.take().ok_or("Missing converter output")?,
        64 * MIB,
    );
    if output.is_err() {
        let _ = process.kill();
    }
    let status = process.wait().map_err(|e| e.to_string())?;
    let text = String::from_utf8(output?).map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("Visio could not decode this stencil file".into());
    }
    let mut lib = Library::new();
    let family = stem(path);
    for (idx, svg) in text.split_inclusive("</svg:svg>").take(4096).enumerate() {
        let Some(start) = svg.find("<svg:svg ") else {
            continue;
        };
        let name = names
            .get(idx)
            .cloned()
            .unwrap_or_else(|| format!("{family} {}", idx + 1));
        let _ = add(&mut lib, &family, &name, &svg.as_bytes()[start..]);
    }
    if lib.is_empty() {
        return Err("No drawable masters. Embedded EMF/WMF artwork is unsupported.".into());
    }
    Ok(lib)
}

pub fn extension(path: &Path) -> String {
    path.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
pub fn stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .replace(['-', '_'], " ")
}

pub fn import(path: &Path) -> Result<Library, String> {
    let bytes = read(
        std::fs::File::open(path).map_err(|e| e.to_string())?,
        64 * MIB,
    )?;
    match extension(path).as_str() {
        "vss" | "vssx" | "vssm" | "vsx" => visio(path, &bytes),
        "zip" => archive(&bytes, false),
        "png" | "svg" => {
            let mut lib = Library::new();
            add(&mut lib, "Custom", &stem(path), &bytes)?;
            Ok(lib)
        }
        _ => Err("Choose SVG, PNG, ZIP or Visio stencils (.vss, .vssx, .vssm, .vsx)".into()),
    }
}

pub fn cloud_path() -> Result<PathBuf, String> {
    Ok(dirs::data_local_dir()
        .ok_or("No local data directory")?
        .join("subspace-flow/stencils/diagrams-0.25.1.zip"))
}

pub fn cloud(install: bool) -> Result<Library, String> {
    let path = cloud_path()?;
    let bytes = if install {
        download(CLOUD, DIGEST)?
    } else {
        read(
            std::fs::File::open(&path).map_err(|e| e.to_string())?,
            40 * MIB,
        )?
    };
    if format!("{:x}", Sha256::digest(&bytes)) != DIGEST {
        return Err("Cloud pack checksum failed. Install again.".into());
    }
    let lib = archive(&bytes, true)?;
    if install {
        std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        write_file(&path, &bytes)?;
    }
    Ok(lib)
}

fn download(url: &str, digest: &str) -> Result<Vec<u8>, String> {
    let mut response = ureq::get(url)
        .config()
        .timeout_global(Some(std::time::Duration::from_secs(90)))
        .build()
        .call()
        .map_err(|e| e.to_string())?;
    let bytes = read(response.body_mut().as_reader(), 40 * MIB)?;
    if format!("{:x}", Sha256::digest(&bytes)) != digest {
        return Err("Library checksum failed".into());
    }
    Ok(bytes)
}

pub struct Pack {
    pub name: &'static str,
    pub key: &'static str,
    version: &'static str,
    digest: &'static str,
}
pub const PACKS: &[Pack] = &[
    Pack {
        name: "C4 Visio masters",
        key: "c4-visio",
        version: "a1a78e75fd123d891ab1f36102980cda0772f5ff",
        digest: "d7092cfeda042094a966eef4a94704c8f302ad30446af02abe0de5b4e24bcf22",
    },
    Pack {
        name: "Google Cloud",
        key: "gcp",
        version: "1.2.3",
        digest: "7bb3cebf30a93085762e300ff7f327358523fcb23b65a39c789ce755f6a8b554",
    },
    Pack {
        name: "Kubernetes",
        key: "k8s",
        version: "1.2.2",
        digest: "648a55031d8eaab8f0c1c51e2f22538fd97c280e138266e7b2f44467899132a0",
    },
    Pack {
        name: "Technology logos",
        key: "logos",
        version: "1.2.21",
        digest: "802b86d7f2c1643e54062df9d1e27c8449771fefea8105f4308e823b4fcdaffe",
    },
    Pack {
        name: "Devicon",
        key: "devicon",
        version: "1.2.91",
        digest: "fe025df0957ecf5484eeffc39d2256dc010e8e91283b49f59ba9127b80cedd84",
    },
    Pack {
        name: "IBM Carbon",
        key: "carbon",
        version: "1.2.30",
        digest: "50630d4b95c31611c81f97b96b315da99d0ae63f3b294a5aba39014038eafdff",
    },
    Pack {
        name: "Lucide",
        key: "lucide",
        version: "1.2.166",
        digest: "55c09c41747b9b65051a2fa7c49bd8637ede96b89c9caa097f1a2dc43f9bd355",
    },
    Pack {
        name: "Simple Icons",
        key: "simple-icons",
        version: "1.2.107",
        digest: "529bed9e0c92a79f4b51a2939a960a2e6dd316cae2e0c22fa7db970e804620c6",
    },
];

pub fn cache(key: &str, library: &Library) -> Result<(), String> {
    let path = cloud_path()?.with_file_name(format!("{key}.json"));
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let data = serde_json::to_vec(&library.values().map(|s| &s.asset).collect::<Vec<_>>())
        .map_err(|e| e.to_string())?;
    if data.len() > 96 * 1024 * 1024 {
        return Err("Library exceeds 96 MiB".into());
    }
    write_file(&path, &data)
}

pub fn cached(key: &str) -> Result<Library, String> {
    let path = cloud_path()?.with_file_name(format!("{key}.json"));
    let data = read(
        std::fs::File::open(path).map_err(|e| e.to_string())?,
        96 * MIB,
    )?;
    let assets: Vec<Asset> = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    assets.into_iter().map(load_asset).collect()
}

impl Pack {
    pub fn install(&self) -> Result<Library, String> {
        let mut lib = Library::new();
        if self.key == "c4-visio" {
            let url = format!(
                "https://raw.githubusercontent.com/pihalve/c4model-visio-stencil/{}/c4model-visio.vssx",
                self.version
            );
            let data = download(&url, self.digest)?;
            let path = cloud_path()?.with_file_name("C4 Visio masters.vssx");
            std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
            write_file(&path, &data)?;
            lib = visio(&path, &data)?;
        } else {
            let url = format!(
                "https://cdn.jsdelivr.net/npm/@iconify-json/{}@{}/icons.json",
                self.key, self.version
            );
            let data = download(&url, self.digest)?;
            let json: serde_json::Value =
                serde_json::from_slice(&data).map_err(|e| e.to_string())?;
            for (name, icon) in json["icons"].as_object().ok_or("No icons")? {
                if icon["hidden"] == true {
                    continue;
                }
                let dimension = |key: &str| icon[key].as_u64().or(json[key].as_u64()).unwrap_or(16);
                let (w, h) = (dimension("width"), dimension("height"));
                let body = icon["body"]
                    .as_str()
                    .ok_or("Missing artwork")?
                    .replace("currentColor", "#5484b6");
                let svg = format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}">{body}</svg>"#
                );
                let Ok(png) = svg_png(svg.as_bytes(), 128) else {
                    continue;
                };
                let (id, item) = load_asset(Asset {
                    name: name.replace('-', " "),
                    family: self.name.into(),
                    png: STANDARD.encode(png),
                })?;
                lib.insert(id, item);
            }
        }
        if lib.is_empty() {
            return Err("No drawable shapes".into());
        }
        cache(self.key, &lib)?;
        Ok(lib)
    }
}
