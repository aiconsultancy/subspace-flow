# Subspace Flow

A Subspace desktop demo application built on `subspace-framework` and `gpui-flow`, recreating classic [React Flow](https://reactflow.dev/examples) examples as native Subspace Spaces.

## Spaces

1. **Overview** — Mixed input, default, output, and annotation nodes with Bezier, SmoothStep, and Straight edges, midpoint labels, minimap, controls, and background pattern switching.
2. **Custom Nodes** — Rich custom GPUI node renderers (color swatches, audio/pipeline controls, status badges, multi-handle ports) with live node selection and accent updates.
3. **Edge Types** — Side-by-side comparison of Bezier, SmoothStep, and Straight edges, custom colors/widths, interactive edge-type cycling, and connection validation rules.
4. **Auto Layout** — Hierarchical DAG with dynamic Top-to-Bottom (`TB`) and Left-to-Right (`LR`) layout switching, handle repositioning, and fit-view.
5. **Subflows** — Nested group containers (`z_index` layering) with child nodes, cross-group connections, and interactive node spawning inside groups.
6. **Flow Builder** — Sidebar node palette to add Trigger, Transform, Condition, Filter, and Output nodes, snap-to-grid toggle, JSON Save & Restore, and Undo/Redo.
7. **Mind Map** — Branching topic tree where you can add child branches to any selected node, cycle branch colors, and auto-arrange the tree.
8. **Stress Test** — Large graph benchmark (100 / 400 / 1,000 nodes) with viewport culling, minimap, and position shuffling.

## Running

```sh
cargo run
```
