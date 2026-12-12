# Subspace Flow

Native macOS / GPUI desktop application built on **Subspace Framework** and **[gpui-flow](https://github.com/aiconsultancy/gpui-flow)** recreating React Flow (`reactflow.dev/examples`) across **12 interactive Spaces**, plus a live **GitHub Actions Workflow Visualizer**.

![Animated Edge Path Particles](https://raw.githubusercontent.com/aiconsultancy/subspace-flow/3739a6d7f6199fc154080c844c3c38c4a15b71a2/docs/changes/edge-particles/evidence/edge-particles.gif)

![GitHub Workflows Live Simulation](https://raw.githubusercontent.com/aiconsultancy/subspace-flow/2f64607024639bff23d37bc39a7e72fd3d2f0481/docs/changes/github-workflows-visualizer/evidence/workflows-run.gif)

## 12 Spaces & React Flow Parity Matrix

| # | Space | React Flow Equivalent | Key Capabilities |
|---|---|---|---|
| 1 | **Overview** (`overview`) | Overview, Background, Controls, MiniMap, NodeToolbar, Context Menu | Mixed nodes, animated/dashed edges, pattern switcher, properties inspector, floating `NodeToolbar`, right-click `Context Menu` |
| 2 | **Custom Nodes** (`custom-nodes`) | Custom Node, Color Selector, Turbo Flow | Bespoke GPUI node renderers, live accent propagation across nodes & edges |
| 3 | **Edge Types** (`edge-types`) | Edge Types, Markers, Floating Edges, Reconnectable Edges, Edge with Button | Bezier / SmoothStep / Straight, start/end markers (`ArrowClosed`, `ArrowOpen`, `Diamond`), draggable reconnect rings, floating perimeter edges, inline `×` delete button |
| 4 | **Auto Layout** (`layout`) | Dagre / Horizontal & Vertical Layout | Live TB ↔ LR re-layout with handle re-orientation, animated SmoothStep flows, inspector |
| 5 | **Force Layout** (`force`) | d3-force, Node Collisions | Live force-directed spring/repulsion physics + AABB collision avoidance + floating edges |
| 6 | **Subflows** (`subflows`) | Sub Flows, Node Resizer | Parent-child group dragging (`FlowNode::parent`), background group z-ordering, interactive corner/grip node resizer |
| 7 | **Flow Builder** (`builder`) | Drag & Drop, Save & Restore, Helper Lines, Proximity Connect | Palette node spawning, JSON save/restore, snap-to-grid, cyan smart alignment **Guides**, **Proximity** auto-connect, `Cmd+C/V/D` copy/paste, Arrow-key nudging, Undo/Redo |
| 8 | **Mind Map** (`mindmap`) | Mind Map, Expand & Collapse | Bidirectional topic tree, live GPUI Kit `Input` inline label editing, collapsible subtrees with `+N` descendant count badges |
| 9 | **Stress Test** (`stress`) | Stress Test, Viewport Culling, Pannable MiniMap | 100 / 400 / 1,000-node grid, viewport culling, live **Focus Node** search jump, interactive pannable & zoomable `Minimap` |
| 10 | **GitHub Workflows** (`workflows`) | Custom CI/CD DAG Visualizer | Built-in presets, real `.github/workflows/*.yml` disk parser & topological layouter, **Live 5s GitHub Actions polling** (`gh` CLI + `curl`), Run Picker (`Run 1/N`), wave-by-wave simulator, per-job Steps & YAML Inspector |
| 11 | **Computing Flows** (`computing`) | Computing Flows | Reactive RGB channel inputs → RGB Mixer compute node → live Primary & Complementary swatches with dynamic edge labels and glowing edge path particles |
| 12 | **Connection Rules** (`validation`) | Validation | Strongly-typed ports (`JSON`, `NUMBER`, `STRING`, `BOOLEAN`), DAG cycle guard, live validation log |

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
