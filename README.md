# Subspace Flow

Native macOS graph editor demos built on **Subspace Framework** and **[gpui-flow](https://github.com/aiconsultancy/gpui-flow)**. The [coverage checklist](docs/react-flow-parity.md) maps supported behaviors to React Flow examples and notes the gaps.

![Animated Edge Path Particles](https://raw.githubusercontent.com/aiconsultancy/subspace-flow/3739a6d7f6199fc154080c844c3c38c4a15b71a2/docs/changes/edge-particles/evidence/edge-particles.gif)

![GitHub Workflows Live Simulation](https://raw.githubusercontent.com/aiconsultancy/subspace-flow/2f64607024639bff23d37bc39a7e72fd3d2f0481/docs/changes/github-workflows-visualizer/evidence/workflows-run.gif)

## Spaces

| # | Space | React Flow Equivalent | Key Capabilities |
|---|---|---|---|
| 1 | **Overview** (`overview`) | Overview, Background, Controls, MiniMap, NodeToolbar, Context Menu | Mixed nodes, animated/dashed edges, pattern switcher, properties inspector, floating `NodeToolbar`, right-click `Context Menu` |
| 2 | **Custom Nodes** (`custom-nodes`) | Custom Node, Color Selector, Turbo Flow | Bespoke GPUI node renderers, live accent propagation across nodes & edges |
| 3 | **Edge Types** (`edge-types`) | Edge Types, Markers, Floating Edges, Reconnectable Edges, Edge with Button | Bezier / SmoothStep / Straight, start/end markers (`ArrowClosed`, `ArrowOpen`, `Diamond`), draggable reconnect rings, floating perimeter edges and undoable inspector edits |
| 4 | **Auto Layout** (`layout`) | Hierarchical Layout | Re-layout the edited graph in four directions, including graphs with cycles |
| 5 | **Force Layout** (`force`) | d3-force, Node Collisions | Live force-directed spring/repulsion physics + AABB collision avoidance + floating edges |
| 6 | **Subflows** (`subflows`) | Sub Flows, Node Resizer | Parent-child group dragging (`FlowNode::parent`), background group z-ordering, interactive corner/grip node resizer |
| 7 | **Flow Builder** (`builder`) | Drag & Drop, Save & Restore, Helper Lines, Proximity Connect | Drag or click a palette item; save and open native graph JSON with the viewport; export SVG or PNG |
| 8 | **Mind Map** (`mindmap`) | Mind Map, Expand & Collapse | Bidirectional topic tree, live GPUI Kit `Input` inline label editing, collapsible subtrees with `+N` descendant count badges |
| 9 | **Stress Test** (`stress`) | Stress Test, Viewport Culling, Pannable MiniMap | 100 / 400 / 1,000-node grid, viewport culling, live **Focus Node** search jump, interactive pannable & zoomable `Minimap` |
| 10 | **GitHub Workflows** (`workflows`) | Custom CI/CD DAG Visualizer | Browse static YAML or poll a selected Actions run every five seconds; dependency edges are shown when verified against the run’s workflow revision |
| 11 | **Computing Flows** (`computing`) | Computing Flows | Reactive RGB channel inputs → RGB Mixer compute node → live Primary & Complementary swatches with dynamic edge labels and glowing edge path particles |
| 12 | **Connection Rules** (`validation`) | Validation | Strongly-typed ports (`JSON`, `NUMBER`, `STRING`, `BOOLEAN`), DAG cycle guard, live validation log |
| 13 | **Whiteboard** (`whiteboard`) | Diagramming | Drag, resize, and connect shapes; open and export Excalidraw files or Mermaid flowcharts; preview conversion losses before applying an import |
| 14 | **Max Patcher** (`max-patcher`) | Patch-cord Editor | Live control-message and audio-signal visualization that follows supported patch cords |

## Editing shortcuts

Select a card and open **Style** in Builder, or **Inspector** in Overview, Edge Types or Auto Layout. **Inset** starts with 8 px on each side of the rail. **Flush** follows the left edge, **Outline** wraps the card, and **Off** hides the accent. Set text padding to **0** for a tight outline. **Continuous** corners ease into the straight sides; **Circular** uses a fixed-radius arc.

Changes apply to all selected cards in one undo step per click. Builder saves the styles in its editable graph file.

- In Builder, **N** adds a node near the center of the view. **E** extends the selected node, and **Shift+E** follows the False output of a condition. **I** inserts a node on a selected wire. Type to filter, use the arrow keys to choose, then press **Enter** or **Escape**.
- Drag a compatible template onto a wire to split it. Undo once to restore the original wire and selection. Hold **Option** to bypass insertion and snapping.

- **Hold T** on a selected node to trace dependencies. Use **← / →** to follow a link. Hold Shift for the last branch.
- Hold **Option** while moving nodes to suspend snapping and proximity connections. **Escape** cancels a drag, resize, bend or connection.
- **Shift+H** reveals the last offscreen undo or redo. **Shift+M** toggles reduced motion.
- In Whiteboard, select a conversion warning, choose an affected object and hold **Space** to see the original at the same zoom and position.
- In Workflows, **Simulate copy** runs locally. Live statuses stay read-only. Reveal a failed job and return to your previous view without stopping polling.

## Quickstart

```bash
# Run the desktop app (requires Rust 1.100.0 from rust-toolchain.toml)
cargo run

# Run unit tests & clippy
cargo test
cargo clippy -- -D warnings

# Capture isolated screenshots for visual PR verification
CAPTURE_THEME="Twilight Two" CAPTURE_SPACE=workflows ./scripts/capture.sh /tmp/out "wait:600;shot:workflows"
```

## Visual Verification Workflow

Every UI change in this repository uses **Capn** (`tools/capn/capn.py`) before-and-after review cards (and `scripts/make-gif.sh` for animations) stored under `docs/changes/<slug>/evidence/` and embedded into PR descriptions.
