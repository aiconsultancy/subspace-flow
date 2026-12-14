# React Flow → Native GPUI Rust Parity Checklist

Coverage checklist for selected [React Flow examples](https://reactflow.dev/examples) and APIs, across **`gpui-flow`** and **`subspace-flow`**. This is not a claim of full React Flow API or behavioral parity.

> **Status legend**: `Done` · `Partial` · `Missing` · `N/A (native)`
> `Done` covers the behavior described in the row. Separate platform or format limits are listed where they affect the result.

---

## 1. React Flow Examples (`reactflow.dev/examples`)

### Nodes
| React Flow Example | Status | Implementation / Gap Notes |
| --- | --- | --- |
| Custom Nodes | **Done** | `Custom Nodes` space (`src/spaces/custom_nodes.rs`) with live sliders, color picker, text input, status badges |
| Update Node | **Done** | `Custom Nodes` & `Computing Flows` live node data/label updates (`set_node_label`) |
| Stress Test | **Done** | `Stress Test` space (`src/spaces/stress.rs`) — 120-node grid with Focus Node jump & interactive minimap |
| Drag Handle | **Done** | `FlowNode::drag_handle_height(px)` & `can_start_drag_at(local_y)` (`gpui-flow#35`) + tactile `⋮⋮ DRAG HANDLE` bar in `Custom Nodes` |
| Moving Handles / Dynamic Handles | **Done** | `FlowNode::handles` dynamic mutation + `Flip Handles` runtime reposition button in `Custom Nodes` (`subspace-flow#50`) |
| Hidden Nodes | **Done** | `FlowNode::hidden` & `FlowEdge::hidden` + `Hide Blocked` toggle in `Edge Types` (`subspace-flow#43`) & Expand/Collapse in `Mind Map` |
| Add Node on Edge Drop | **Done** | `gpui-flow#28` (`FlowGraph::on_connect_end_on_pane`) + `Flow Builder` (`src/spaces/builder.rs`) |
| Proximity Connect | **Done** | `gpui-flow#20` (`proximity_connect_radius`, live emerald preview) + `Flow Builder` |
| Node Resizer | **Done** | `FlowNode::resizable` + `min_width`/`min_height`/`max_width`/`max_height`/`keep_aspect_ratio` (`gpui-flow#29`, `Subflows`, `Whiteboard`) |
| Node Toolbar | **Done** | `FlowGraph::node_toolbar` floating action bar above selected node (`Overview`, `Flow Builder`) |
| Rotatable Nodes | **N/A (native)** | Concrete GPUI platform limitation: `gpui-fast` `Div` layout elements do not expose 2D CSS affine `transform: rotate(...)` for arbitrary interactive widget subtrees |
| Easy Connect | **Done** | `FlowState::easy_connect` snaps whole-node drop targets to closest handle (`gpui-flow#37`, enabled in `Flow Builder`) |
| Connection Limit | **Done** | `HandleDef::max_connections(limit)` enforced in `find_snap_target` & `is_valid_connection` (`gpui-flow#30`, `Edge Types`) |
| Loose Connection Mode | **Done** | `FlowState::connection_mode = ConnectionMode::{Strict, Loose}` (`gpui-flow#30`, `Edge Types` `Mode: Strict/Loose` toggle) |
| Intersections / Collisions | **Done** | `FlowState::get_intersecting_nodes` + live rose drag-time collision highlight (`gpui-flow#37`) + `resolve_collisions` |
| Shapes / Diagramming Nodes | **Done** | `NodeShape::{Rectangle, RoundedRect, Ellipse, Diamond, Text}` + shape-aware SVG export (`gpui-flow#29`) + 13th Space `Whiteboard` |
| Delete Middle Node | **Done** | `FlowState::delete_node_reconnect` (`gpui-flow#32`) + `Bypass` action in `NodeToolbar` (`subspace-flow#43`) |

### Edges
| React Flow Example | Status | Implementation / Gap Notes |
| --- | --- | --- |
| Edge Types (`bezier`, `smoothstep`, `straight`, `step`, `simplebezier`) | **Done** | All 5 React Flow edge types (`Bezier`, `SimpleBezier`, `SmoothStep`, `Step`, `Straight`) in `gpui-flow#30` & `Edge Types` + `Inspector` |
| Custom Edges & Edge Labels | **Done** | Collision-aware `FlowEdge::label` placement, selected-edge toolbar and inspector label presets |
| Edge Markers | **Done** | `MarkerType::{None, ArrowClosed, ArrowOpen, Diamond}` on both `marker_start` and `marker_end` |
| Floating Edges | **Done** | `FlowEdge::floating(true)` dynamically attaches to closest perimeter side (`Edge Types`) |
| Reconnect Edge | **Done** | Draggable blue endpoint rings on selected edges update `source`/`target` in place |
| Delete Edge on Drop | **Done** | `gpui-flow#27` (`FlowState::delete_edge_on_drop`) deletes reconnecting edge dropped on empty canvas |
| Animating Edges (Marching Ants + Particles) | **Done** | Marching-ants `animated(true)` + glowing path pulse `particle(true)` (`gpui-flow#21`) |
| Editable Edges (Waypoints) | **Done** | `FlowEdge::waypoints`, draggable amber bend handles & `add_edge_waypoint`/`clear_edge_waypoints` (`gpui-flow#36`, `Edge Types` + `EdgeToolbar`) |
| Temporary Edges | **Done** | `FlowEdge::temporary(bool)` translucent dashed preview + `FlowState::clear_temporary_edges()` (`gpui-flow#37`) |
| Edge Toolbar | **Done** | `FlowGraph::edge_toolbar` (`gpui-flow#32`) + floating `Anim / Pulse / Delete` toolbar in `Edge Types` (`subspace-flow#43`) |
| Validation (`isValidConnection`) | **Done** | `FlowGraph::validate_connection` + 12th Space `Connection Rules` (typed ports + DAG cycle guard) |
| Connected-Path Highlighting | **Done** | `gpui-flow#24` (`highlight_connected_edges`) highlights incident edges & dims unrelated edges |

### Layout & Subflows
| React Flow Example | Status | Implementation / Gap Notes |
| --- | --- | --- |
| Dagre / Hierarchical Auto-Layout | **Partial** | Native hierarchical layout in `Auto Layout` (`src/spaces/layout.rs`). Dagre-specific placement and edge routing are not reproduced. |
| Force-Directed Layout | **Done** | `Force Layout` space (`src/spaces/force.rs`) — live `apply_force_step` physics simulation |
| Subflows / Nested Parent-Child Groups | **Done** | `Subflows` space (`src/spaces/subflows.rs`) — `parent_id`, `z_index`, group dragging & resizing |
| Expand & Collapse Subtrees | **Done** | `gpui-flow#18` (`toggle_subtree_collapse`, `descendant_count`) + `Mind Map` space |
| Helper Lines (Smart Alignment Guides) | **Done** | `gpui-flow#17` (`snap_helper_lines`, `HelperLines`) + `Flow Builder` |
| Align & Distribute Multi-Selection | **Done** | `gpui-flow#23` (`align_selected_left/top`, `distribute_selected_horizontally`) + `Flow Builder` |
| Mind Map App | **Done** | `Mind Map` space (`src/spaces/mindmap.rs`) |
| Computing Flows (Reactive Dataflow) | **Done** | `Computing Flows` evaluates the RGB mixer and swatches from the current connections. Its operators are specific to the demo. |

### Interaction, Viewport & Utilities
| React Flow Example | Status | Implementation / Gap Notes |
| --- | --- | --- |
| Overview / Kitchen Sink | **Done** | `Overview` space (`src/spaces/overview.rs`) |
| Drag & Drop Node Palette | **Done** | `Flow Builder` space (`src/spaces/builder.rs`) |
| Save & Restore (JSON) | **Done** | `Flow Builder` opens and saves native graph documents with nodes, edges, and viewport. |
| Undo & Redo | **Done** | `FlowState::undo/redo/undo_depth/redo_depth` + `Cmd+Z` / `Cmd+Shift+Z` + live badges |
| Copy, Paste & Duplicate | **Done** | `gpui-flow#16` (`Cmd+C/V/D`) remapping internal edges & `parent_id` |
| Context Menu | **Done** | `gpui-flow#19` (`FlowGraph::context_menu`) in `Overview` & `Flow Builder` |
| Interactive Minimap & Controls | **Done** | `gpui-flow#22` pannable/zoomable `Minimap` + `Controls` (+/−/Fit/Lock) |
| Zoom to Selection (`fit_selection`) | **Done** | `gpui-flow#28` (`FlowState::fit_selection`) + `Flow Builder` `Fit Sel` button |
| Drag-to-Select Rectangle (Selection Box) | **Done** | `SelectionBox` via `Shift+drag` on empty canvas (`selection_on_drag` without Shift is tracked below) |
| Interaction Props (`nodesDraggable`, `nodesConnectable`, `elementsSelectable`, `panOnScroll`, `zoomOnScroll`, `selectionOnDrag`) | **Done** | All 6 granular interaction toggles on `FlowState` (`gpui-flow#31`, `Overview` toolbar toggles) |
| Viewport & Node Extents (`translateExtent`, `nodeExtent`) | **Done** | `FlowState::{translate_extent, node_extent}` + `clamp_viewport_extent` / `clamp_node_position` (`gpui-flow#31`, `Overview` `Extents` toggle) |
| Animated Zoom / Fit Transitions | **Done** | Cubic ease-out `ViewportTransition` (`gpui-flow#34`: `fit_view_animated`, `fit_selection_animated`, `focus_node_animated`, `zoom_in/out_animated`, animated `Controls`) |
| Contextual Zoom (Zoom-level LOD) | **Done** | Zoom-threshold LOD rendering (`zoom < 0.75` compact pills vs `>= 0.75` full coordinate cards) in `Stress Test` (`subspace-flow#50`) |
| Viewport Portal | **Done** | `FlowGraph::viewport_portal(renderer)` rendering flow-coordinate overlays outside node wrappers (`gpui-flow#37`, `Flow Builder`) |
| Configurable Delete Key | **Done** | `FlowState::delete_key_codes: Vec<SharedString>` (default `["backspace", "delete"]`, `gpui-flow#31`) |
| Keyboard Accessibility | **Partial** | Keyboard focus cycling, visible focus, selection, nudging and editing shortcuts work in the graph. VoiceOver behavior requires separate runtime verification. |
| Download Image (SVG / PNG) | **Partial** | Both formats use the same document drawing, including routed edges, labels, and shapes. Custom GPUI widgets are represented by their document shapes and labels; animation is static. |
| Dark Mode Toggle Example | **Done** | All 13 Spaces live-sync with Subspace's 12 Light/Dark themes (`Twilight Two`, `Flexoki Light`, etc.) via `sync_flow_theme` |
| SSR / HTML / CSS-in-JS / React Hooks (`useReactFlow`, `ReactFlowProvider`) | **N/A (native)** | Web/React-specific; replaced natively by GPUI `Entity<FlowState>` + `gpui-kit` components |

---

## 2. Excalidraw-Style Whiteboard Track (Beyond React Flow)

| Milestone | Status | Notes |
| --- | --- | --- |
| Built-in Shape Nodes (`Rectangle`, `RoundedRect`, `Ellipse`, `Diamond`, `Text`) + `NodeResizer` `min`/`max`/`keepAspectRatio` | **Done** | `gpui-flow#29` |
| Whiteboard Space (freeform canvas, shape palette, color swatches, resize & connect) | **Done** | `subspace-flow#37` (`src/spaces/whiteboard.rs`) |
| Mermaid Flowchart Export & Import + Loss Report + Round-Trip Tests | **Done** | `subspace-flow#39` (`src/spaces/whiteboard_mermaid.rs` + 3 unit/round-trip tests + Whiteboard drawer) |
| Excalidraw `.excalidraw` JSON Export & Import + Loss Report + Round-Trip Tests | **Done** | `subspace-flow#41` (`src/spaces/whiteboard_excalidraw.rs` + 3 unit/round-trip tests + Whiteboard drawer) |
| Lossy Round-Trip Previews (`View as Mermaid` & `View as Excalidraw`) | **Done** | `subspace-flow#42`, `#48` & `#51` (clearly labeled native GPUI round-trip previews + directly verified against Mermaid CLI 11.17 & live Excalidraw.com renderer) |
