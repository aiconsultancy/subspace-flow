//! Saved graph operations shared by transports. Coordinates are in world units.
use crate::spaces::{
    architecture::{brush::Appearance, formats::Drawing, stencils::Library},
    builder::document::{Document, write_file},
};
use gpui_flow::{FlowPoint, FlowState};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, fs, path::Path};

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Board {
    Architecture,
    Builder,
    Mindmap,
}

pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn lock(path: &Path) -> Result<fs::File, String> {
    let file = fs::File::options()
        .create(true)
        .append(true)
        .open(path.with_extension("lock"))
        .map_err(|e| e.to_string())?;
    file.try_lock().map_err(|_| "Document busy; retry")?;
    Ok(file)
}

pub fn read(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() && meta.len() <= 24 * 1024 * 1024 => {
            fs::read(path).map(Some).map_err(|e| e.to_string())
        }
        Ok(_) => Err("Expected a regular JSON document up to 24 MiB".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

pub struct Diagram {
    pub board: Board,
    pub state: FlowState,
    pub assets: Library,
    pub revision: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub revision: String,
    pub positions: HashMap<String, FlowPoint>,
    #[serde(default)]
    pub styles: HashMap<String, Appearance>,
}

impl Diagram {
    pub fn load(board: Board, path: &Path) -> Result<Self, String> {
        let bytes = read(path)?.ok_or("Document not found")?;
        Self::decode(board, &bytes)
    }

    pub fn decode(board: Board, bytes: &[u8]) -> Result<Self, String> {
        let (doc, assets) = match board {
            Board::Architecture => Drawing::decode(bytes)?,
            Board::Builder | Board::Mindmap => (Document::decode(bytes)?, Library::new()),
        };
        let mut state = FlowState::new(doc.nodes, doc.edges);
        state.viewport = doc.viewport;
        Ok(Self {
            board,
            state,
            assets,
            revision: digest(bytes),
        })
    }

    pub fn describe(&self, name: &str) -> Value {
        let mut artwork = serde_json::Map::new();
        let mut nodes = Vec::with_capacity(self.state.nodes.len());
        for n in &self.state.nodes {
            let (width, height) = n.dimensions();
            let mut node = json!({
                "id":n.id,"label":n.label,"kind":n.node_type,"parent":n.parent_id,
                "x":n.position.x,"y":n.position.y,"width":width,"height":height,
                "z":n.z_index,"hidden":n.hidden,"draggable":n.draggable,
                "fill":n.fill_color,"stroke":n.stroke_color,"sketch":n.sketch,
                "shape_style":n.shape_style,
                "shape":n.shape,"handles":n.handles,"stroke_points":n.stroke_points
            });
            if let Some(key) = n.node_type.as_deref()
                && let Some(icon) = self.assets.get(key)
            {
                artwork
                    .entry(key)
                    .or_insert_with(|| json!(icon.asset.data_uri()));
                node["asset"] = json!(key);
                node["kind"] = json!(format!("{}:{}", icon.asset.family, icon.asset.name));
            }
            nodes.push(node);
        }
        json!({"name":name,"board":self.board,"revision":self.revision,"nodes":nodes,
            "edges":self.state.edges,"assets":artwork,"viewport":self.state.viewport})
    }

    pub fn apply_layout(&mut self, layout: Layout) -> Result<Vec<usize>, String> {
        let mut styles = layout.styles;
        let mut painted = Vec::new();
        let mut positions = layout.positions;
        let mut updates = Vec::with_capacity(positions.len());
        for (index, node) in self.state.nodes.iter().enumerate() {
            if let Some(style) = styles.remove(node.id.as_ref()) {
                if self.board != Board::Architecture
                    || Appearance::read(node).is_none()
                    || !style.valid()
                {
                    return Err(format!("Invalid style for {}", node.id));
                }
                painted.push((index, style));
            }
            let Some(point) = positions.remove(node.id.as_ref()) else {
                continue;
            };
            if !node.draggable
                || !(-1e6..=1e6).contains(&point.x)
                || !(-1e6..=1e6).contains(&point.y)
            {
                return Err(format!("Invalid move for {}", node.id));
            }
            updates.push((index, point));
        }
        if !positions.is_empty() || !styles.is_empty() || (updates.is_empty() && painted.is_empty())
        {
            return Err("Supply positions or styles keyed by existing node IDs".into());
        }
        for (index, point) in updates {
            self.state.nodes[index].position = point;
        }
        Ok(painted
            .into_iter()
            .map(|(index, style)| {
                style.apply(&mut self.state.nodes[index]);
                index
            })
            .collect())
    }

    pub fn save(&self, path: &Path) -> Result<String, String> {
        let s = &self.state;
        let bytes = match self.board {
            Board::Architecture => Drawing::snapshot(s, &self.assets).encode()?.into_bytes(),
            Board::Builder | Board::Mindmap => {
                Document::new(s.nodes.clone(), s.edges.clone(), s.viewport).encode()?
            }
        };
        write_file(path, &bytes)?;
        Ok(digest(&bytes))
    }
}
