use std::collections::{HashMap, HashSet, VecDeque};

use gpui_flow::{
    FlowEdge, FlowNode, FlowPoint, FlowState, FocusedElement, HandleDef, HandlePosition,
    HandleType, NodeId,
};

use crate::flow_space::{
    ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_EMERALD, ACCENT_ROSE, ACCENT_VIOLET,
};
use crate::spaces::builder::document::Document;

pub const ROOT_KIND: &str = "root";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "Left",
            Self::Right => "Right",
        }
    }

    pub fn root_handle_id(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    pub fn handles(self) -> (HandlePosition, HandlePosition) {
        match self {
            Self::Left => (HandlePosition::Right, HandlePosition::Left),
            Self::Right => (HandlePosition::Left, HandlePosition::Right),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BranchTheme {
    pub kind: &'static str,
    pub name: &'static str,
    pub color: u32,
}

pub const BRANCH_THEMES: &[BranchTheme] = &[
    BranchTheme {
        kind: "branch_blue",
        name: "Blue",
        color: ACCENT_BLUE,
    },
    BranchTheme {
        kind: "branch_emerald",
        name: "Emerald",
        color: ACCENT_EMERALD,
    },
    BranchTheme {
        kind: "branch_violet",
        name: "Violet",
        color: ACCENT_VIOLET,
    },
    BranchTheme {
        kind: "branch_amber",
        name: "Amber",
        color: ACCENT_AMBER,
    },
    BranchTheme {
        kind: "branch_rose",
        name: "Rose",
        color: ACCENT_ROSE,
    },
    BranchTheme {
        kind: "branch_cyan",
        name: "Cyan",
        color: ACCENT_CYAN,
    },
];

pub fn theme_by_kind(kind: &str) -> Option<&'static BranchTheme> {
    BRANCH_THEMES.iter().find(|theme| theme.kind == kind)
}

pub fn topic_accent(node: &FlowNode) -> u32 {
    if let Some(color) = node.fill_color {
        return color;
    }
    match node.node_type.as_deref() {
        Some(ROOT_KIND) => ACCENT_VIOLET,
        Some(kind) => theme_by_kind(kind).map_or(ACCENT_BLUE, |theme| theme.color),
        None => ACCENT_BLUE,
    }
}

pub fn is_root_node(node: &FlowNode) -> bool {
    node.node_type.as_deref() == Some(ROOT_KIND)
}

pub fn root_id(state: &FlowState) -> Option<NodeId> {
    state
        .nodes
        .iter()
        .find(|node| is_root_node(node))
        .map(|node| node.id.clone())
}

pub fn parent_edge<'a>(state: &'a FlowState, id: &NodeId) -> Option<&'a FlowEdge> {
    state
        .edges
        .iter()
        .find(|edge| &edge.target == id && &edge.source != id)
}

pub fn parent_id(state: &FlowState, id: &NodeId) -> Option<NodeId> {
    parent_edge(state, id).map(|edge| edge.source.clone())
}

pub fn children_of(state: &FlowState, id: &NodeId) -> Vec<NodeId> {
    let mut children: Vec<NodeId> = state
        .edges
        .iter()
        .filter(|edge| &edge.source == id && &edge.target != id)
        .map(|edge| edge.target.clone())
        .collect();
    children.sort_by(|a, b| {
        let ay = state.get_node(a).map_or(0.0, |node| node.position.y);
        let by = state.get_node(b).map_or(0.0, |node| node.position.y);
        ay.total_cmp(&by).then_with(|| a.cmp(b))
    });
    children.dedup();
    children
}

pub fn depth_of(state: &FlowState, id: &NodeId) -> usize {
    let mut visited = HashSet::new();
    let mut current = id.clone();
    let mut depth = 0;
    while visited.insert(current.clone()) {
        let Some(parent) = parent_id(state, &current) else {
            break;
        };
        depth += 1;
        current = parent;
    }
    depth
}

pub fn subtree_ids(state: &FlowState, start: &NodeId) -> Vec<NodeId> {
    let mut visited = HashSet::new();
    let mut order = Vec::new();
    let mut queue = VecDeque::new();
    if visited.insert(start.clone()) {
        queue.push_back(start.clone());
    }
    while let Some(current) = queue.pop_front() {
        order.push(current.clone());
        for child in children_of(state, &current) {
            if visited.insert(child.clone()) {
                queue.push_back(child);
            }
        }
    }
    order
}

pub fn branch_side(state: &FlowState, id: &NodeId) -> Side {
    let Some(root) = root_id(state) else {
        return Side::Right;
    };
    if id == &root {
        return Side::Right;
    }

    let mut visited = HashSet::new();
    let mut current = id.clone();
    while visited.insert(current.clone()) {
        let Some(edge) = parent_edge(state, &current) else {
            break;
        };
        if edge.source == root {
            if edge.source_handle.as_deref() == Some("left") {
                return Side::Left;
            }
            if edge.source_handle.as_deref() == Some("right") {
                return Side::Right;
            }
            break;
        }
        current = edge.source.clone();
    }

    let root_cx = state
        .get_node(&root)
        .map_or(420.0, |node| node.position.x + node.dimensions().0 * 0.5);
    let node_cx = state.get_node(id).map_or(root_cx + 1.0, |node| {
        node.position.x + node.dimensions().0 * 0.5
    });
    if node_cx < root_cx {
        Side::Left
    } else {
        Side::Right
    }
}

pub fn recommended_width(label: &str, is_root: bool) -> f32 {
    let chars = label.chars().count() as f32;
    if is_root {
        (chars * 9.0 + 48.0).clamp(168.0, 300.0)
    } else {
        (chars * 8.0 + 52.0).clamp(142.0, 280.0)
    }
}

fn root_handles() -> Vec<HandleDef> {
    vec![
        HandleDef::source(HandlePosition::Right).id("right"),
        HandleDef::source(HandlePosition::Left).id("left"),
    ]
}

fn branch_handles(side: Side) -> Vec<HandleDef> {
    let (in_pos, out_pos) = side.handles();
    vec![HandleDef::target(in_pos), HandleDef::source(out_pos)]
}

pub fn blank_document() -> (Vec<FlowNode>, Vec<FlowEdge>) {
    let mut root = FlowNode::new("root", 420.0, 240.0)
        .label("Central Topic")
        .node_type(ROOT_KIND)
        .size(184.0, 56.0)
        .handles(root_handles());
    root.selected = true;
    (vec![root], Vec::new())
}

pub fn initial_graph() -> (Vec<FlowNode>, Vec<FlowEdge>) {
    let (mut nodes, mut edges) = blank_document();
    nodes[0].label = "Product launch".into();
    for ((id, label, side, leaves), theme) in [
        ("r1", "Outreach", Side::Right, &["Email", "Press kit"][..]),
        ("r2", "Support", Side::Right, &["FAQ", "Live chat"]),
        ("r3", "Feedback", Side::Right, &[]),
        ("l1", "Pricing", Side::Left, &["Plans", "Free trial"]),
        ("l2", "Testing", Side::Left, &["Beta users"]),
    ]
    .into_iter()
    .zip(BRANCH_THEMES)
    {
        let branch = |id: &str, label: &str| {
            FlowNode::new(id, 0.0, 0.0)
                .label(label)
                .node_type(theme.kind)
                .size(recommended_width(label, false), 44.0)
                .handles(branch_handles(side))
        };
        nodes.push(branch(id, label));
        edges.push(
            FlowEdge::new(format!("e-root-{id}"), "root", id)
                .source_handle(side.root_handle_id())
                .color(theme.color)
                .stroke_width(2.5),
        );
        for (suffix, leaf) in ['a', 'b'].into_iter().zip(leaves) {
            let child = format!("{id}-{suffix}");
            nodes.push(branch(&child, leaf));
            edges.push(
                FlowEdge::new(format!("e-{child}"), id, child)
                    .color(theme.color)
                    .stroke_width(2.0),
            );
        }
    }
    let mut state = FlowState::new(nodes, edges);
    layout(&mut state, false);
    (state.nodes, state.edges)
}

fn next_root_theme(state: &FlowState, root: &NodeId) -> &'static BranchTheme {
    let children = children_of(state, root);
    let mut counts = [0usize; 6];
    for child_id in children {
        let Some(node) = state.get_node(&child_id) else {
            continue;
        };
        let Some(kind) = node.node_type.as_deref() else {
            continue;
        };
        if let Some(index) = BRANCH_THEMES.iter().position(|theme| theme.kind == kind) {
            counts[index] += 1;
        }
    }
    let best = counts
        .iter()
        .enumerate()
        .min_by_key(|&(_, count)| *count)
        .map_or(0, |(index, _)| index);
    &BRANCH_THEMES[best]
}

fn ensure_source_handle(node: &mut FlowNode, side: Side, is_root: bool) {
    if is_root {
        let id = side.root_handle_id();
        let pos = match side {
            Side::Left => HandlePosition::Left,
            Side::Right => HandlePosition::Right,
        };
        if !node.handles.iter().any(|handle| {
            handle.handle_type == HandleType::Source && handle.id.as_deref() == Some(id)
        }) {
            node.handles.push(HandleDef::source(pos).id(id));
        }
        return;
    }

    let (_, out_pos) = side.handles();
    if !node
        .handles
        .iter()
        .any(|handle| handle.handle_type == HandleType::Source && handle.position == out_pos)
    {
        node.handles.push(HandleDef::source(out_pos));
    }
}

fn select_only(state: &mut FlowState, id: &NodeId) {
    for node in &mut state.nodes {
        node.selected = &node.id == id;
    }
    for edge in &mut state.edges {
        edge.selected = false;
    }
    state.focused_element = Some(FocusedElement::Node(id.clone()));
}

pub fn add_child_branch(state: &mut FlowState, preferred_side: Option<Side>) -> Option<NodeId> {
    if !state.interactive {
        return None;
    }
    let parent_id = state.selected_node_id().or_else(|| root_id(state))?;
    add_child_to(state, &parent_id, preferred_side)
}

pub fn add_sibling_branch(state: &mut FlowState) -> Option<NodeId> {
    if !state.interactive {
        return None;
    }
    let selected = state.selected_node_id().or_else(|| root_id(state))?;
    let Some(parent) = parent_id(state, &selected) else {
        return add_child_to(state, &selected, None);
    };
    let side = branch_side(state, &selected);
    add_child_to(state, &parent, Some(side))
}

fn add_child_to(
    state: &mut FlowState,
    parent_id: &NodeId,
    preferred_side: Option<Side>,
) -> Option<NodeId> {
    let parent = state.get_node(parent_id)?.clone();
    let root = root_id(state);
    let parent_is_root = root.as_ref() == Some(parent_id) || is_root_node(&parent);

    let side = if parent_is_root {
        preferred_side.unwrap_or_else(|| {
            let children = children_of(state, parent_id);
            let left_count = children
                .iter()
                .filter(|child| branch_side(state, child) == Side::Left)
                .count();
            let right_count = children.len().saturating_sub(left_count);
            if left_count < right_count {
                Side::Left
            } else {
                Side::Right
            }
        })
    } else {
        branch_side(state, parent_id)
    };

    let (branch_kind, accent_color) = if parent_is_root {
        let theme = next_root_theme(state, parent_id);
        (theme.kind.to_owned(), theme.color)
    } else {
        let kind = parent
            .node_type
            .as_deref()
            .filter(|k| theme_by_kind(k).is_some())
            .unwrap_or("branch_blue")
            .to_owned();
        (kind, topic_accent(&parent))
    };

    let siblings_on_side: Vec<NodeId> = children_of(state, parent_id)
        .into_iter()
        .filter(|child| !parent_is_root || branch_side(state, child) == side)
        .collect();

    let (pw, ph) = parent.dimensions();
    let child_w = 156.0;
    let child_h = 44.0;
    let gap_x = 76.0;
    let child_x = match side {
        Side::Right => parent.position.x + pw + gap_x,
        Side::Left => parent.position.x - child_w - gap_x,
    };
    let child_y = if let Some(last_id) = siblings_on_side.last() {
        let last = state.get_node(last_id);
        last.map_or(parent.position.y, |node| {
            node.position.y + node.dimensions().1 + 22.0
        })
    } else {
        parent.position.y + (ph - child_h) * 0.5
    };

    let sketch = crate::sketch::active(state);
    let child_id = state.unique_id("topic");
    let edge_id = state.unique_id("edge");

    state.push_undo();
    if state.is_node_collapsed(parent_id) {
        state.toggle_subtree_collapse(parent_id);
    }
    if let Some(parent_mut) = state.get_node_mut(parent_id) {
        ensure_source_handle(parent_mut, side, parent_is_root);
    }

    let mut node = FlowNode::new(child_id.clone(), child_x, child_y)
        .label("New Topic")
        .node_type(branch_kind)
        .size(child_w, child_h)
        .handles(branch_handles(side));
    node.sketch = sketch;

    let mut edge = FlowEdge::new(edge_id, parent_id.clone(), child_id.clone())
        .color(accent_color)
        .stroke_width(if parent_is_root { 2.5 } else { 2.0 });
    if parent_is_root {
        edge = edge.source_handle(side.root_handle_id());
    }
    edge.sketch = sketch;

    state.nodes.push(node);
    state.edges.push(edge);
    state.rebuild_lookup();
    select_only(state, &child_id);
    Some(child_id)
}

pub fn recolor_branch(
    state: &mut FlowState,
    target_id: &NodeId,
    kind: &str,
    cascade: bool,
) -> bool {
    if !state.interactive {
        return false;
    }
    let Some(theme) = theme_by_kind(kind) else {
        return false;
    };
    let Some(target) = state.get_node(target_id) else {
        return false;
    };
    let target_is_root = is_root_node(target);
    let affected: HashSet<NodeId> = if target_is_root || !cascade {
        HashSet::from([target_id.clone()])
    } else {
        subtree_ids(state, target_id).into_iter().collect()
    };

    let mut changed = false;
    if target_is_root {
        if target.fill_color != Some(theme.color) {
            changed = true;
        }
    } else {
        for id in &affected {
            if let Some(node) = state.get_node(id)
                && (node.node_type.as_deref() != Some(theme.kind) || node.fill_color.is_some())
            {
                changed = true;
                break;
            }
        }
        if !changed {
            for edge in &state.edges {
                if affected.contains(&edge.target) && edge.color != Some(theme.color) {
                    changed = true;
                    break;
                }
            }
        }
    }

    if !changed {
        return false;
    }

    state.push_undo();
    if target_is_root {
        if let Some(node) = state.get_node_mut(target_id) {
            node.fill_color = Some(theme.color);
        }
        return true;
    }

    for node in &mut state.nodes {
        if affected.contains(&node.id) {
            node.node_type = Some(theme.kind.into());
            node.fill_color = None;
        }
    }
    for edge in &mut state.edges {
        if affected.contains(&edge.target) {
            edge.color = Some(theme.color);
        }
    }
    true
}

pub fn rename_topic(
    state: &mut FlowState,
    target_id: &NodeId,
    label: &str,
    push_undo: bool,
) -> bool {
    if !state.interactive {
        return false;
    }
    let Some(node) = state.get_node(target_id) else {
        return false;
    };
    if node.label.as_ref() == label {
        return false;
    }
    let is_root = is_root_node(node);
    let current_w = node.dimensions().0;
    let target_w = recommended_width(label, is_root).max(current_w.min(280.0));

    if push_undo {
        state.push_undo();
    }
    let Some(node) = state.get_node_mut(target_id) else {
        return false;
    };
    node.label = label.to_owned().into();
    node.width = Some(target_w);
    true
}

pub fn flip_branch_side(state: &mut FlowState, target_id: &NodeId) -> bool {
    if !state.interactive {
        return false;
    }
    let Some(root) = root_id(state) else {
        return false;
    };
    if target_id == &root {
        return false;
    }

    let mut visited = HashSet::new();
    let mut top_branch = target_id.clone();
    while visited.insert(top_branch.clone()) {
        let Some(parent) = parent_id(state, &top_branch) else {
            return false;
        };
        if parent == root {
            break;
        }
        top_branch = parent;
    }

    let new_side = branch_side(state, &top_branch).opposite();
    let subtree: HashSet<NodeId> = subtree_ids(state, &top_branch).into_iter().collect();

    state.push_undo();
    if let Some(root_mut) = state.get_node_mut(&root) {
        ensure_source_handle(root_mut, new_side, true);
    }
    for edge in &mut state.edges {
        if edge.source == root && edge.target == top_branch {
            edge.source_handle = Some(new_side.root_handle_id().into());
        }
    }
    for node in &mut state.nodes {
        if subtree.contains(&node.id) {
            node.handles = branch_handles(new_side);
        }
    }
    layout(state, false);
    true
}

pub fn delete_branch(state: &mut FlowState, target_id: &NodeId, cascade: bool) -> bool {
    if !state.interactive {
        return false;
    }
    let root = root_id(state);
    if root.as_ref() == Some(target_id) {
        return false;
    }
    if state.get_node(target_id).is_none() {
        return false;
    }

    let next_selection = parent_id(state, target_id).or(root);
    if !cascade {
        let removed = state.delete_node(target_id);
        if removed
            && let Some(sel) = next_selection
            && state.get_node(&sel).is_some()
        {
            select_only(state, &sel);
        }
        return removed;
    }

    let doomed: HashSet<NodeId> = subtree_ids(state, target_id).into_iter().collect();
    if doomed.is_empty() {
        return false;
    }
    state.push_undo();
    state.nodes.retain(|node| !doomed.contains(&node.id));
    state
        .edges
        .retain(|edge| !doomed.contains(&edge.source) && !doomed.contains(&edge.target));
    state.rebuild_lookup();
    if let Some(sel) = next_selection
        && state.get_node(&sel).is_some()
    {
        select_only(state, &sel);
    }
    true
}

// Parent-first order lets both layout passes run on the heap, even for a long chain.
struct Tree {
    root: usize,
    children: Vec<Vec<usize>>,
    order: Vec<usize>,
    sides: Vec<Side>,
}

impl Tree {
    fn from_graph(nodes: &[FlowNode], edges: &[FlowEdge]) -> Option<Self> {
        if nodes.len() != edges.len() + 1 {
            return None;
        }
        let root = nodes.iter().position(is_root_node)?;
        let indices: HashMap<_, _> = nodes
            .iter()
            .enumerate()
            .map(|(i, node)| (&node.id, i))
            .collect();
        let mut children = vec![Vec::new(); nodes.len()];
        let mut sides = vec![Side::Right; nodes.len()];
        for edge in edges {
            let parent = *indices.get(&edge.source)?;
            let child = *indices.get(&edge.target)?;
            children[parent].push(child);
            if parent == root && edge.source_handle.as_deref() == Some("left") {
                sides[child] = Side::Left;
            }
        }
        let mut order = vec![root];
        let mut seen = vec![false; nodes.len()];
        seen[root] = true;
        for i in 0..nodes.len() {
            let parent = *order.get(i)?;
            for &child in &children[parent] {
                if seen[child] {
                    return None;
                }
                seen[child] = true;
                if parent != root {
                    sides[child] = sides[parent];
                }
                order.push(child);
            }
        }
        Some(Self {
            root,
            children,
            order,
            sides,
        })
    }
}

pub fn tidy_layout(state: &mut FlowState) -> bool {
    state.interactive && layout(state, true)
}

fn layout(state: &mut FlowState, record_undo: bool) -> bool {
    const GAP_X: f32 = 64.0;
    const GAP_Y: f32 = 24.0;
    let nodes = &state.nodes;
    let Some(Tree {
        mut children,
        order,
        sides,
        ..
    }) = Tree::from_graph(nodes, &state.edges)
    else {
        return false;
    };
    let mut spans = vec![0.0; nodes.len()];
    for &i in order.iter().rev() {
        children[i].retain(|&j| !nodes[j].hidden);
        children[i].sort_by(|&a, &b| nodes[a].position.y.total_cmp(&nodes[b].position.y));
        // Include one trailing gap per subtree, so adjacent spans simply add.
        spans[i] =
            (nodes[i].dimensions().1 + GAP_Y).max(children[i].iter().map(|&j| spans[j]).sum());
    }
    let mut positions: Vec<_> = nodes.iter().map(|node| node.position).collect();
    for &i in &order {
        if nodes[i].hidden {
            continue;
        }
        let (w, h) = nodes[i].dimensions();
        let parent = positions[i];
        let center = parent.y + (h + GAP_Y) / 2.0;
        let mut cursor = [center; 2];
        for &j in &children[i] {
            cursor[sides[j] as usize] -= spans[j] / 2.0;
        }
        for &j in &children[i] {
            let (width, height) = nodes[j].dimensions();
            let x = match sides[j] {
                Side::Left => parent.x - GAP_X - width,
                Side::Right => parent.x + w + GAP_X,
            };
            let y = &mut cursor[sides[j] as usize];
            positions[j] = FlowPoint::new(x, *y + (spans[j] - height - GAP_Y) / 2.0);
            *y += spans[j];
        }
    }
    if nodes
        .iter()
        .zip(&positions)
        .all(|(node, pos)| node.position == *pos)
    {
        return false;
    }
    if record_undo {
        state.push_undo();
    }
    for (node, pos) in state.nodes.iter_mut().zip(positions) {
        node.position = pos;
    }
    true
}

pub fn apply_opened_document(state: &mut FlowState, mut document: Document) -> bool {
    if !state.interactive {
        return false;
    }
    let Some(tree) = Tree::from_graph(&document.nodes, &document.edges) else {
        return false;
    };
    for (i, node) in document.nodes.iter_mut().enumerate() {
        if node.parent_id.is_some() {
            return false;
        }
        node.handles = if i == tree.root {
            root_handles()
        } else if node.node_type.as_deref().and_then(theme_by_kind).is_some() {
            branch_handles(tree.sides[i])
        } else {
            return false;
        };
        // Collapse state is not part of the document. Reopen every branch expanded.
        node.hidden = false;
    }
    let root = &document.nodes[tree.root].id;
    for edge in &mut document.edges {
        if (&edge.source == root
            && !matches!(edge.source_handle.as_deref(), Some("left" | "right")))
            || (&edge.source != root && edge.source_handle.is_some())
            || edge.target_handle.is_some()
        {
            return false;
        }
        edge.hidden = false;
    }
    state.push_document_undo();
    state.clear_interactions();
    state.set_nodes(document.nodes);
    state.set_edges(document.edges);
    state.set_viewport(document.viewport);
    true
}
