# Subspace Flow

## Subspace Diagrams

Run `cargo run --bin subspace-diagrams` for Draw and Mind Map. `cargo run --bin subspace-flow` opens the full example gallery. Both binaries share the editors and installed shape libraries.

**Draw** opens on a blank canvas. Choose **Try an example** for an editable C4 drawing. Click to place a shape or drag to size it. Hold Shift for equal sides or to snap a line to 45° increments. The padlock on the tool strip keeps a tool active. Pencil stays active until you switch tools.

While a drawing tool is active or multiple shapes are selected, a compact task-contextual tray appears directly beneath the floating tool dock with only the controls for the current task — shape fill and outline width, connector route, dashes and markers, pencil ink and width, eraser mode, note typography, or selection alignment and actions. The familiar tool dock, top toolbar and bottom HUD stay fixed and never move, resize or reorder when the task changes. Each tool remembers its own settings per drawing, and the `#task-tray` scope menu (`Default` / `Workspace` / `Doc`) saves a tool's current settings as a workspace default, resets the drawing override to the workspace value, or resets the workspace default.

| Select | Rectangle | Diamond | Ellipse | Triangle | Arrow | Line | Text | Pencil |
|---|---|---|---|---|---|---|---|---|
| V / Esc | R | D | O | Y | A | L | T | P |

To draw a flow from the keyboard, press **R** then **Enter**, type `Receive`, press **⌘Enter**, type `Validate`, press **⌘Enter**, type `Dispatch`, then press **Enter**. Each new step inherits the shape and colours of the previous one. With a single basic shape selected, use **⌘** plus an arrow key to branch in that direction, or click **+ Next** to continue right.

With one shape selected on the canvas, press **`]`** to cycle through rectangle, diamond, ellipse and triangle. Press **`[`** to go back. The label, size, colours and links stay in place. Each change takes one **⌘Z** to undo.

Select a basic or flowchart shape and choose **Fill** or **Stroke** above it. Pick a swatch, or click the circular arrow to reset just that colour. Hover over either preview for its hex value. In Sketch mode the stroke also colours the hatching.

Choose **Style** to cycle through outline widths and opacity levels. Rectangles also have a **Radius** control for square, slightly rounded or deeply rounded corners. The label stays fully opaque. Choose **Colours** to return to the swatches.

Select a basic or flowchart shape and choose **Brush**. Click other shapes to match its fill, outline, opacity, corner setting and sketch style. **Escape** puts the brush away. To style a selection in one undo step, copy with **⌥⌘C**, select the targets and press **⌥⌘V**. Labels, sizes and links stay in place.

Select a single **Boundary** to style its frame. Choose **Fill** or **Stroke** swatches (or **Reset**), or switch to **Frame** for background (**Tinted**, **Solid**, **None**), title (**Inline**, **Banner**, **Pill**, **Hide**), padding (**12**, **24**, **40**) and optional reflow (**Free**, **Row**, **Col**, **Grid**). The Inspector exposes the same controls with padding **0–48** and a gap (**12**, **20**, **32**) when reflow is active. Type `/` and choose **Frame** to insert a 360 × 240 container and label it immediately; frame colours, titles, padding, backgrounds and reflow save with the drawing JSON and SVG export.

Select a single ungrouped basic shape to see four round arrows. Click one to add a connected step on that side and type its label. Right-click the arrow to choose a rectangle, diamond, ellipse or triangle. Drag it onto an existing shape to connect the two. Releasing over empty space cancels the connection.

In Select mode, double-click blank canvas to type a note. **Shift+Enter** starts a new line. Press Enter or click away to save, or Escape to discard the draft. A single line widens its box up to 420 units before wrapping. Drag a side handle to rewrap the note. The box grows taller when needed, and the browser and SVG export use the same line breaks. Double-click a shape or press Enter or F2 on a selection to replace its label.

Select a shape, note, C4 card or boundary and choose **Text** in the selection bar or **Typography** in the Inspector to set **Auto**, **Sans**, **Hand** or **Mono** fonts, **S**/**M**/**L**/**XL** sizes, **Left**/**Center**/**Right** alignment, and bold or italic with **⌘B** / **⌘I**. Labels accept inline rich markup: `**bold**`, `*italic*` and `` `code` ``, rendered on the canvas, in the browser and in SVG export.

Drag an arrow or line from a shape toward another. Both shapes get an outline when the connection will attach. Release on open canvas for a loose stroke. Right-click a connection to remove it without deleting either shape.

To insert a decision, press **D** and click a connector, or drag an existing diamond until its centre meets the link. The preview outlines the two endpoints. In a tight row or column, Draw shows where the neighbours will move to make room. Release to insert, hold **Option** to bypass, or press **⌘Z** to undo the whole move. Both links inherit the original styling, and the incoming link keeps the label. Links with manual bends stay intact.

Press **E** and sweep across pencil marks to cut them into editable pieces. Hold **Shift** when releasing to remove whole strokes. The eraser removes loose arrows, lines and connectors without deleting the shapes they link. **⌘Z** reverses one sweep. **V** returns to Select.

Press **P** and draw a rectangle, diamond or ellipse. Close the loop and pause for just under half a second with the pointer still down. Release when the shape appears to make it editable. To keep your original ink, release without pausing or hold **Option** as you release. Moving again resumes the stroke. Press **V** to select and resize a recognised shape.

In Select mode, drag across empty canvas to select several shapes. **Row** aligns their tops and spaces them evenly. Press **H** for the hand tool or hold **Space** to pan temporarily. **V** returns to Select.

Drag a corner to resize both dimensions or a side grip to change one. Hold **Shift** to preserve proportions or **Option** to bypass alignment guides. Press **Escape** during a drag to cancel. Select a connector to edit its label, click **+ Label** to add up to five extra labels (such as endpoints, multiplicities or protocols), drag any label pill smoothly along or off the wire (within 10 units it snaps onto the route, and automatic collision avoidance keeps pills clear of cards, arrowheads and neighbouring labels), choose Straight, Elbow or Curve, toggle markers or dashes, or add a bend. Automatic Elbow routing detours cleanly around intermediate cards and collapsed boundaries as you move or resize shapes; manual bends always stay where you put them, and clearing bends or choosing Elbow restores automatic obstacle-aware routing. Crossing connectors arch cleanly over one another with semicircular bridges (staying clear of shared-endpoint junctions and arrowheads). Two or more parallel connectors between the same shapes group automatically into a shared trunk (**N links ▸**) with combined direction markers; click the trunk pill (or choose **Expand** / **Collapse trunk** on the connector bar) to fan them out into parallel lanes where each link can be selected and edited individually, undoable with **⌘Z** and saved with the drawing JSON and SVG export.

**Shapes** opens the C4, Visio and cloud libraries. Use the **Inspector** to change labels, colors, alignment and routing. **File → Export** offers SVG, Mermaid C4 and D2. The API board ID for Draw is `architecture`.

In Mind Map, right-click a topic to edit its branches. **Tidy** lays out the tree. To break links freely, choose **File → Export → Draw**, then open the JSON copy in Draw. The original mind map stays linked.

Use the **Style** menu between Shapes and Paper (or press **⇧Y**) to switch all seven visual styles: **Clean**, **Pencil**, **Marker**, **Notebook**, **Blueprint**, **Architectural** and **Comic**. The active style restyles shapes, C4 cards, boundaries, notes, loose ink and connectors, and is preserved in JSON, multi-page drawings and SVG export.

Press **⇧D** (or choose **Design tokens…** in the **Style** menu) to open the **Design System** popover. Apply one of five shared semantic presets — **Subspace Default**, **Executive Slate**, **Cloud Neon**, **High Contrast** or **Print Mono** — then tune per-role **fill**, **stroke**, **font** and **radius** tokens for **Service**, **Store**, **External**, **Decision**, **Queue**, **Risk** and **Boundary**. Assign a semantic **Role** to a selected shape from the Inspector, inspect the low-contrast role badge at Detail zoom, and use **Copy JSON** / **Paste JSON** to share tokens between drawings; invalid or locked edits reject atomically. Design systems and roles undo in one **⌘Z** step, save with the drawing JSON and multi-page documents, drive native and SVG rendering (including `data-semantic-role` and `data-role-tag` markers), and role labels, IDs and the keyword `role` are searchable with **⌘F**.

Press **⇧V** (or choose **Version history…** in the **File** menu) to open the **Version History** popover, capture named checkpoints, and scrub backward and forward across saved milestones and saved versions on a visual timeline without dirtying the drawing. While previewing a historical version, review deleted, modified and added objects, click an object to focus it, **Restore version** in one undo step, or recover an individual deleted or reverted modified node or connector from **Objects to recover** while keeping your current edits intact.

Use the **Paper** grid menu beside Style to choose **Dots**, **Lines** or **Plain** and switch between **Theme paper**, **Warm paper** and **Cool paper**. The grid adapts as you zoom so major intervals stay readable with subtle half-step subdivisions. Paper changes undo with **⌘Z** and save with the drawing JSON and SVG export.

Right-click a canvas, shape, boundary, connector or multi-selection to open the **radial context menu** around the pointer. Click a sector or press its digit **1**–**8** for the action, or hold the right button and flick in a compass direction to run it on release (drag back to the centre hub to cancel). A short right-click stays open as a sticky menu: hover or use the **arrow keys**, cycle available sectors with **Tab** / **Shift+Tab** (or **`[`** / **`]`**), press **Enter** or **Space** to run, and **Escape** or a click outside to dismiss. Press **⇧R** (or **Shift+F10**) on the canvas to open the same radial menu at the selected shape, selection bounds, connector midpoint or pointer.

Press **`/`** on the canvas to open the spatial slash palette at the pointer. Filter basic shapes, notes, starter layouts (**3-step flow**, **Decision branch**, **Hub and spoke**, **2×2 grid**), C4/flow shapes and installed library stencils, then use **↑**/**↓** and **Enter** (or click) to insert them at the anchor dot. Single shapes open inline labelling immediately; layouts insert all connected steps in one **⌘Z** undo step. **Escape** or clicking outside cancels.

Click **Views** beside the zoom controls (or press **B**) to save, rename or delete named viewport bookmarks. Press **1** to **9** to jump to saved views, including in Focus mode. Bookmarks undo with **⌘Z** and save with the drawing JSON. Camera transitions ease smoothly into the target view and stop immediately on pan, zoom, minimap navigation or **Escape**; press **Shift+M** (or enable macOS Reduce Motion) for instant jumps.

Press **M** (or click **Map** in the bottom-right corner) to toggle the navigable minimap. It displays named boundary regions with clickable label tabs that smoothly focus each region, highlights selected shapes, places clickable numbered pins for saved viewport bookmarks and shows collaborator cursors, selections and viewports when present. Click or drag on the minimap to pan immediately and scroll over it to zoom.

Semantic zoom adjusts card and connector detail automatically as you zoom (**System** below 55%, **Service** from 55% to 89%, and **Detail** at 90% and above). In **System** view, boundaries display child counts, C4 cards show bold titles, notes summarise to their first line and unselected connector labels stay out of the way. Click the **Auto · …** pill beside Views or press **Z** to cycle and pin **System**, **Service** or **Detail** without affecting saved labels or undo history.

Click the chevron in any **Boundary** header, choose **Collapse** in the selection bar or context menu, or select a boundary and press **C** to collapse it into a compact summary card showing its item and proxied-link counts. Internal shapes and internal links hide while external connections proxy cleanly to the collapsed card perimeter without changing their underlying endpoints. Dragging a collapsed boundary moves its hidden children with it, **⌘Z** undoes collapse or expand in one step, and collapsed state saves with the drawing JSON and SVG export.

Press **⌘F** (or click the **Search** icon at the right end of the toolbar) to find shapes, C4 technologies, notes, boundaries, installed stencils and connectors by meaning (such as `database`, `external`, `async`, `dashed` or a parent boundary name). Non-matching elements dim softly while matches glow amber and the active result highlights in blue across both the canvas and minimap. Use **Enter** / **⇧Enter**, **↓** / **↑** or **⌘G** / **⇧⌘G** to step between results with smooth interruptible camera transitions. Matches inside a collapsed boundary highlight their collapsed card without dirtying the file and offer an inline **Reveal** button (or **⌘Enter**) to expand the boundary in one undo step and focus the revealed item. Press **Escape** to dismiss search and restore full brightness.

Press **⇧L** (or click **Layers** beside Views at the bottom left) to open the searchable layer tree. Filter layers by name, technology, role or state (`hidden`, `locked`, `isolated`, `collapsed`, `boundary`). Toggle visibility with the eye icon without losing hidden state across boundary collapse or reopen, lock layers to prevent dragging, resizing, relabelling, styling, reordering or deletion while keeping them selectable to unlock, isolate a layer or boundary subtree non-destructively (press **Escape** or click **Show all** to clear), reorder unlocked layers (`Back`, `Down`, `Up`, `Front`) within their plane and reparent shapes into or out of boundaries in one **⌘Z** undo step. Visibility, lock, order and parent changes save with the drawing JSON and SVG export.

Press **⇧A** (or click **Layout** beside Layers at the bottom left) to preview and apply seven deterministic layouts (**Hierarchical**, **Horizontal**, **Radial**, **Grid**, **Swimlane**, **Dependency** and **Organic**) in both native Draw and the browser. Clicking any preset previews the rearranged shapes, resized expanded boundaries and rerouted connectors live without dirtying the file or pushing undo; **Escape** or **Cancel** restores the exact prior positions and camera, while **Apply** (or **Enter**) commits the layout in one **⌘Z** undo step. Press **⇧P** (or use **Pin** in the Layout menu, Layers panel, Inspector or context menu) to pin unlocked shapes in place across all layout runs while keeping them manually draggable and editable, marked with a top-right pin badge. Select two shapes and choose **Left of**, **Above**, **Same row**, **Same col** or **Keep offset** under **Pins & rules** to save persistent relative placement constraints that hold across all seven layouts and undo cleanly with **⌘Z**.

Select a shape or boundary and choose **Make component** in the Inspector (or **+ Make from selection** in the bottom-left **Components** popover) to turn it into a reusable master; the source becomes its first instance. Press **⇧K** (or click **Components** beside **Layout** at the bottom left) to instantiate copies with **+ Add** or **+ Instance**, rename or delete masters, and manage the selected instance. Editing an instance records override flags on its violet diamond badge (with an amber dot when overridden); choose **Push to master** to promote its changes to the master while keeping sibling overrides intact, **Reset** to restore the master's values, or **Detach** to keep its current look as a plain shape. Reusable components, instance overrides and instance links save with the drawing JSON, multi-page drawings and SVG export.

Select a connector to set endpoint cardinalities (`1`, `0..1`, `1..*`, `0..*`, `*`) from its floating bar or the Inspector. Select a shape in the Inspector to add named ports (`In`/`Out`, `L`/`T`/`R`/`B`), rename or remove them, or cycle a port around its sides; HTTP batches can update cardinalities, ports and connector endpoints atomically. Reconnecting a connector end snaps to named ports when nearby, and attaching or clearing ports uses the same undoable batches.

Link Draw boards into multi-page documents from the Inspector’s **Link to page** picker or the bottom-left **Pages** pill. Pick any page other than the active one (or **None**) for one or more selected cards, shapes or **Boundary** frames, then choose **+ New linked page** to create a page named after the selection and drill straight into it; **Open ↗** jumps to an already-linked page. Linked nodes show a compact clickable **↗ page** badge (bottom-right on cards and shapes, in the header or summary row on boundaries) and export as `<g data-link-page="…">` pills in SVG. The **Pages** popover adds, renames, reorders and deletes pages (up to 32 pages), showing live item counts; deleting a page clears links to it across every page. Navigation keeps a breadcrumb trail and per-page undo/redo history: press **⌘[** / **⌘]** (or **⌥←** / **⌥→**) for Back / Forward, **⌘↓** to drill into the selected linked node, and **⌘↑** to go up a breadcrumb. A floating top-left breadcrumb bar appears whenever the document has more than one page, and all pages, names, order, active page and embedded artwork save together in the drawing JSON (single-page documents keep the original compact format without `pages` or `active_page`). Autosave recovery preserves every page.

Press **⇧S** (or click **Present** beside Views) to build **Slides** with titles, optional presenter notes and progressive reveals. **Auto-build** generates a deterministic walkthrough from the diagram topology, **+ Capture** saves the current selection and camera, and each slide can be reordered, edited or deleted. Start a presentation with **⇧↵** or **▶ Present**: the chrome and dock hide, **←** / **→** (or **↑** / **↓** / **Enter** / **Page Up** / **Page Down**) step slides, **1–9** jump directly, **Space** pauses animated request journeys, and **Esc** (or **⇧↵**) exits. Slide definitions save with the drawing JSON and undo with **⌘Z**.

In Draw, **⌘S** saves the current JSON drawing. Choose a location the first time. **⇧⌘S** or **File → Save As** saves a separate copy and makes it the current drawing. The toolbar shows the filename and whether you have unsaved changes. Hover over the name for the full path.

If the file changes on disk, Draw stops the save so you can keep your edits with **Save As**. Opening an SVG, D2 or C4 file creates an untitled drawing. Use **File → Export** to write those formats.

Draw keeps a local recovery copy after you pause editing, even before the first save. On your next launch, **Restore copy** opens the draft as an independent drawing. Press **⌘S** to choose where to save it. **Discard…** asks before deleting the recovery copy. Neither action changes the original file.

**File → Open Recent** lists the last ten JSON drawings you opened or saved. Folder names distinguish drawings with the same filename. **Clear Menu** removes the history without deleting your files.

After saving a drawing, use **File → Rename** to change its name in the same folder. Unsaved edits stay on the canvas until you save. **File → Duplicate** opens an independent copy containing your current edits, with a fresh undo history. Both commands leave existing destination files alone.

### Create diagrams over MCP

For the macOS app, use `/Applications/Subspace Diagrams.app/Contents/MacOS/subspace-diagrams` as the MCP command and `["mcp"]` as its arguments. The full `subspace-flow mcp` build also includes Flow Builder. To restrict the server to one board, append `--board architecture`, `--board mindmap` or `--board builder`.

| Board | Tool | Actions |
|---|---|---|
| Architecture | `architecture_read` | `guide`, `list`, `inspect`, `stencils` |
| Architecture | `architecture_write` | `save`, `export` |
| Flow Builder | `builder_read` / `builder_write` | `guide`, `list`, `inspect` / `save`, `export` |
| Mind Map | `mindmap_read` / `mindmap_write` | `guide`, `list`, `inspect` / `save`, `export` |

Each `guide` returns a starter prompt. The server edits saved files under `~/Documents/Subspace Diagrams/<board>/` or `$SUBSPACE_DIAGRAMS_DIR/<board>/`. Open the returned JSON path in the matching editor. Changes to an open canvas are separate. To revise a file, send the complete graph from `inspect` with its `revision`, `name` and `action: "save"`. An outdated revision fails. `export` overwrites the sibling SVG.

Try this from a checkout after `cargo +1.100.0 build --bins`:

```sh
uv run scripts/diagram-mcp.py list architecture_write
uv run scripts/diagram-mcp.py architecture_write '{"action":"save","name":"orders","nodes":[{"id":"api","label":"Orders","kind":"Container","x":0,"y":0},{"id":"db","label":"Ledger","kind":"ContainerDb","x":280,"y":0}],"edges":[{"from":"api","to":"db","label":"SQL"}]}'
uv run scripts/diagram-mcp.py architecture_read '{"action":"inspect","name":"orders"}'
uv run scripts/diagram-mcp.py architecture_write '{"action":"export","name":"orders"}'
```

Install **Packs → Cloud** before searching for cloud stencils. [Model evaluation and replay requests](docs/changes/diagram-mcp/README.md) cover both reference architectures.

### Edit a saved layout in a browser

Run either binary with `web <architecture|mindmap|builder> <file.json> [port]`. For example, after creating `orders` above:

```sh
target/debug/subspace-diagrams web architecture "$HOME/Documents/Subspace Diagrams/architecture/orders.json"
```

Open the printed URL (default `http://127.0.0.1:7332/`). The server exposes one file on loopback. Use port `0` for an available port. Stop it with Ctrl+C.

Drag a box, drag a boundary header to move its contents, or focus a box and press the arrow keys (Shift moves ten units). Drag the background to pan and use the wheel to zoom. **Save** writes positions, labels and style edits back to the same file. Reopen it in the desktop editor to see the changes. Pan and zoom are local to the browser.

Press **F** (or **⌘\** / **Ctrl+\**, or click **Focus**) for focus mode. The header, footer and floating tool dock hide while keeping the drawing in place. Move the pointer to the top edge to reveal the tool dock, use **⌘S** / **⌘Z** as usual, and click **Exit focus** (or press **F**, **⌘\**, or **Escape** when idle) to restore the chrome.

Click **Paper** in Draw to pick **Dots**, **Lines** or **Plain** and switch between **Theme**, **Warm** and **Cool** paper. The grid uses the same zoom-adaptive spacing as desktop Draw, keeps connector labels crisp over the paper, participates in Undo/Redo and saves with the file.

Right-click on the Draw canvas, a shape or a connector for the same radial context menu, with right-drag flick gestures (release on a sector to run, pull back to the hub to cancel) and **⇧R** / **Shift+F10** keyboard access; the shared catalog is exposed as `radial` in `/api/scene`.

Press **`/`** on the Draw canvas to open the slash palette at the pointer. Filter basic shapes, notes, **Frame** containers and starter layouts (**3-step flow**, **Decision branch**, **Hub and spoke**, **2×2 grid**) from the shared server catalog (`slash` in `/api/scene`), then press **Enter** or click to insert them at the anchor dot. One Undo removes an entire inserted layout and its connectors, even across saves. **Escape** cancels.

Click **Views** in the footer (or press **B**) to save, rename or delete named viewport bookmarks and jump between them with **1** to **9** (including in Focus mode). Camera jumps animate smoothly and yield immediately to drag, wheel zoom, **Fit** or **Escape**, or snap instantly when `prefers-reduced-motion: reduce` is set or **Shift+M** is toggled. Bookmark edits undo, redo and save with the drawing file so desktop Draw and Chrome reopen the same saved views.

Press **M** (or click **Map** in the bottom-right corner) to toggle the navigable minimap. It mirrors desktop Draw with clickable named region tabs, live selection highlighting, clickable numbered bookmark pins, collaborator presence markers, click-and-drag panning and wheel zoom. The minimap auto-expands when content extends past the viewport, lifts clear of bottom toolbars and hides in Focus mode.

Browser Draw uses the same semantic zoom tiers (`semanticZoom` thresholds from `/api/scene`), switching cached SVG layers locally as you zoom with zero extra requests. Click the **Auto · …** pill in the footer or press **Z** to cycle and pin **System**, **Service** or **Detail**. Editing a C4 title in **System** or **Service** view preserves its technology and description lines on save.

Use the **Pages** pill beside **Views** in Chrome to add, rename, reorder or delete Draw pages, switch pages and drill into linked nodes through their **↗** badges. The top-left breadcrumb bar tracks the active drill-down trail and Back / Forward navigation, using the same multi-page drawing JSON as desktop Draw.

Click the top-right chevron button on a Draw **Boundary** (or select it and press **C**) to collapse or expand it in Chrome. Collapsed boundaries show a compact summary card with item and proxied-link counts, proxy external connectors to the card perimeter, move their hidden children when dragged, support Undo/Redo across saves and reopen identically in desktop Draw.

Press **⌘F** / **Ctrl+F** (or click **Find** in the header) to run the same meaning-based search locally in Chrome using the shared `search` taxonomy from `/api/scene`. Nodes, grouped `#lines` connectors and minimap overlays dim non-matches and highlight matches in amber and the active result in blue with zero extra network calls. Step through results with **Enter** / **⇧Enter**, **↓** / **↑** or **⌘G**, reveal hidden matches inside collapsed boundaries in one undoable edit with **Reveal** (or **⌘Enter**), and press **Escape** to clear search without leaving Focus mode.

Press **⇧L** (or click **Layers** in the footer) to open the searchable layer tree in Chrome. Hide or show layers while preserving full vector symbols on unhide, lock or unlock layers with lock badges and edit guards, isolate a layer or boundary subtree without dirtying the file, reorder unlocked layers (`Back`, `Down`, `Up`, `Front`) and reparent nodes into or out of boundaries with Undo/Redo across saves and full desktop Draw round-trips.

Automatic **Elbow** routing detours around intermediate cards and collapsed boundaries live in both desktop Draw and Chrome via the shared engine. Adding or dragging manual bends pins the route to your exact points even when obstacles move nearby, and clicking **Clear bend** (or **Elbow**) restores live obstacle-aware routing.

In Draw, choose **Rectangle (R)**, **Diamond (D)**, **Ellipse (O)** or **Triangle (Y)**. Click to place a shape or drag to size it. Hold **Shift** for equal sides. The tool returns to Select after placement. Press **V** to switch back or **Escape** to cancel a drag.

Choose **Pencil (P)** and drag to draw freehand. Close a rectangle, diamond or ellipse and hold still for 420 ms. Release when the preview appears to create an editable shape. Release quickly or hold **Option/Alt** to keep the ink. Move again to continue drawing, or press **Escape** to cancel the stroke.

Pencil ink responds to tablet and Force Touch pressure alongside pointer velocity, tapers stroke ends and smooths hand tremor; toggle **Taper** and **Smooth** in the pencil tray. Partial erasing preserves pressure and stroke width across the resulting pieces. Toggle optional **Gestures** in the pencil tray for undoable scratch-delete, lasso select, and alignment-line gestures; hold **Option/Alt** to keep raw ink.

Pencil stays active between strokes. Each stroke is one undo step. Press **V** to select, then double-click a recognised shape to label it. Click the ink itself to move or resize it. You can still select a shape inside a freehand loop.

Choose **Arrow (A)** or **Line (L)** and drag between shapes to connect them. Both shapes light up when the pointer snaps within ten screen pixels at any zoom. **Line** creates a connector without an arrowhead. Starting on blank canvas or releasing away from a shape draws a loose arrow or line instead. Hold **Shift** for 45° steps. Both tools return to Select after a drop, while blocked or very short drags keep the tool active. **Escape** cancels. Click a loose arrow or line to move or resize it.

Choose **Eraser (E)** and drag across standalone Pencil ink, loose arrows and lines, or connectors. Connectors and loose strokes that will be removed turn red. Release to remove them and cut Pencil ink into independently editable pieces. Hold **Shift** on release to remove whole Pencil strokes. The shapes at either end stay in place. **Escape** cancels the sweep. One Undo restores the ink, loose strokes and connectors together, even after saving in the same session.

Click a connector with a shape tool or drag an existing basic shape until its centre meets the line. The preview outlines both neighbours and shows where they will move if space is tight. Release to insert the shape, or hold **Option/Alt** to place it without splitting the connector. The incoming segment keeps the label. One Undo restores the connector and all three positions. Connectors with manual bends are skipped.

For keyboard placement, press the shape key and then **Enter**. Type the label and press **Enter** again. The new shape appears beside the selected shape or near the centre of the view if nothing is selected.

**Double-click blank canvas** to start a note at the pointer. Type your text and press **Enter** or click away to keep it. **Shift+Enter** adds a line. Escape and empty drafts leave the drawing and undo history untouched. Undo and redo work across saves until you reload.

To edit a shape or note, double-click it or focus it and press **Enter**. Type to replace the selected text. Editing a C4 title preserves the technology and description. Notes grow to fit the text and attached connectors follow.

Select a shape or note and drag a handle to resize it. Hold **Shift** on a corner to keep the proportions. Notes wrap to the new width and grow taller as needed. Attached connectors follow. **Escape** cancels the drag.

To add a connected step, select a top-level rectangle, diamond, ellipse or triangle and **click a round arrow**. You can also press **⌘ + Arrow** (Ctrl + Arrow on Windows and Linux). Draw copies the shape’s size and appearance, finds space in that direction and focuses the new label. Type and press **Enter**, or press **Escape** to leave the label blank. One undo removes the step and its arrow.

**Right-click a round arrow** to choose a different shape for the next step. Click a choice or use ↑ and ↓ followed by Enter. Escape closes the menu. To change the selected shape in place, press `[` or `]` to cycle through rectangle, diamond, ellipse and triangle. Its label, colours, size and connections stay in place.

To connect two existing shapes, **drag a round arrow** toward the second shape. Release when the target lights up and the dashed preview becomes a solid arrow. The pointer snaps within ten screen pixels at any zoom. Dropping on empty canvas, dragging back to the source or pressing **Escape** cancels the connection. Move or resize either shape and the arrow follows.

Select a basic or flowchart shape and choose **Fill** or **Stroke** in the bottom toolbar. Click a swatch to apply it, or hover to see its name and hex value. The reset arrow restores just the active colour. An automatic stroke follows the fill until you choose a stroke colour.

Choose **Style** to adjust outline width, opacity and, for rectangles, corner radius. Click a value to cycle through the desktop presets. Hover to see the next value. Choose **Colours** to return to the swatches.

Click a shape and choose **Brush**, or **Copy style** then Shift-click multiple targets and choose **Paste style**. The browser also accepts the desktop shortcuts (Ctrl+Alt+C/V on Windows and Linux).

Click a connector or its label to select it. Choose **Straight**, **Elbow** or **Curve** in the bottom toolbar. Choosing a route replaces manual bends, just as in desktop Draw. Undo restores them, even after saving in the same session. Press **Escape** to deselect. Drag the background to pan.

Choose **Dashed** to switch between solid and dashed strokes. Choose **Start** or **End** to cycle the source and target markers through `None`, `Arrow`, `Open` and `Diamond`. The opposite marker, label and bends stay in place. Undo restores each exact previous state, even across saves.

Drag either end ring on a selected Draw connector to another shape. The route previews the new attachment before you release. **Escape**, an empty drop or an invalid connection leaves the original in place. The label, manual bends and markers stay with the connector. Reconnection snaps to named ports when nearby and otherwise attaches to the shape perimeter; undo restores the previous port and endpoints in one step.

Choose **+ Bend** to add a waypoint. Drag the orange handle, or focus it and use the arrow keys to nudge it by one drawing unit. Hold **Shift** to move ten units. **Escape** cancels a drag. One Undo reverses the whole drag. Moving a connected shape leaves the waypoint in place. **Clear bend** removes the waypoint and returns to the previous routing mode. On connectors with several waypoints, **Clear bends** removes them all.

Press **Enter** on a selected connector, choose **Label** or double-click the connector or any label pill to edit its text. Choose **+ Label** to add up to five extra labels along the wire. Drag any label handle on a selected connector to reposition it along or off the path, or focus it and use the arrow keys (**Shift** for ten units) to nudge it; **Escape** cancels a drag, and one Undo reverses the whole move. Press **Enter** to apply text, **Escape** to cancel, or clear the text and press **Enter** to remove that label. Collision avoidance keeps labels off cards, markers and neighbouring pills in both desktop Draw and the browser. Crossing connectors render automatic bridge arches, and parallel connectors between the same shapes group into clickable **N links ▸** / **N links ▾** shared trunk pills (plus **Expand** / **Collapse trunk** on the connector bar) so you can inspect and edit individual parallel lanes with full Undo/Redo and save persistence.

| HTTP request | Result |
|---|---|
| `GET /api/diagram` | Renderer-independent JSON: board, revision, viewport, nodes, handles, edges and embedded artwork keyed by asset ID. |
| `GET /api/scene` | The same graph with SVG symbols and the routed connection layer used by the HTML client. |
| `POST /api/preview` | Return routed connections and updated SVG symbols without writing the file. |
| `PATCH /api/diagram` | Save positions, labels and styles atomically and return the new revision, connections, updated symbols and bounds. |

For Draw nodes with `editableLabel: true` in `/api/scene`, send `labels` keyed by node ID, for example `{"revision":"…","positions":{},"labels":{"api":{"text":"Checkout"}}}`. Supply the title only for shapes and the full text for notes. For nodes with `resize` limits, send `"sizes":{"api":[180,90]}` to set width and height in drawing units. The response includes the resulting bounds after size limits and note wrapping.

To create a Draw shape, include `"add_nodes":[{"id":"web-123","kind":"diamond","position":{"x":80,"y":40},"size":[160,88],"text":"Valid?","sketch":true}]`. Use a unique `web-` ID for `rectangle`, `diamond`, `ellipse` or `triangle`. For a note, use `kind: "text"` and a `note-` ID. The server fits notes and returns the resulting bounds. To undo a saved creation, send `"remove_nodes":["web-123"]`. Only editable, deletable, standalone nodes of these kinds with matching prefixes can be removed.

For a Pencil stroke, use `"add_nodes":[{"id":"ink-123","kind":"pencil","position":{"x":20,"y":30},"size":[108,58],"text":"","sketch":true,"samples":[{"x":24,"y":34},{"x":124,"y":84}]}]`. Supply 2–4,096 points in drawing coordinates. Draw normalises them inside the stroke bounds with four units of padding on each side. Loose `"arrow"` and `"line"` strokes use `stroke-` or `ink-` IDs with two `samples` at least two drawing units apart, padded by ten units for arrows and four units for lines. `position` and `size` place the result, with a minimum of eight units per side. Moving or resizing ink preserves its normalised points. Use `remove_nodes` with the `ink-` or `stroke-` ID to undo a saved stroke.

To preview a closed loop, send `recognize` with `samples` and the current `zoom` alongside `revision` and empty `positions` to `POST /api/preview`. The response contains `shape` with `kind`, `x`, `y`, `width` and `height`, or `null` if the stroke should stay ink. Commit the chosen shape or stroke with `add_nodes`.

To preview a sweep, send `"erase":{"samples":[{"x":80,"y":40},{"x":80,"y":120}],"zoom":1,"whole":false}` with the current edits to `POST /api/preview`. `links` lists the IDs of removable connectors and `highlight` contains the highlighted SVG when any are hit. `cuts` maps each touched `stroke-` or `ink-` ID to its remaining pieces. An empty list means removal.

Commit the sweep in one request with `remove_edges`, `remove_nodes` and `add_nodes`. Keep the original stroke ID for the first piece. For each piece, supply `ink` instead of `samples`: `points` contains the returned normalised `stroke_points`, `stroke` the original colour, `z` the stacking level, `index` the final zero-based node position and `selected` the selection flag.

To undo a saved connector removal, pass the ID and its zero-based drawing order, for example `"restore_edges":{"link-3":0}`. The loopback server keeps the removed connector in memory, including its ports, markers, bends and styling. Restoration requires the same running server and a continuous revision history. Restarting the server or changing the file externally ends that history.

To preview a connection from a shape handle, include `"probe":{"source":"api","point":{"x":300,"y":120},"zoom":1.5}` in `/api/preview`. To preview an Arrow or Line tool drag, send `"probe":{"start":{"x":80,"y":40},"point":{"x":300,"y":120},"zoom":1.5,"tool":"arrow","shift":false}` instead. The response reports `arrow.state` as `short`, `loose`, `blocked` or `attached`, plus the constrained `arrow.end` and `arrow.source`/`arrow.target` when attached. For an attached connector, use those IDs in `"add_edges":[{"id":"arrow-123","source":"api","target":"db"}]` (with `"end_markers":{"arrow-123":"None"}` for a plain line). Choose a unique `arrow-` ID. Send `"remove_edges":["arrow-123"]` to undo a saved arrow. You can create shapes and connect them in one request.

When the target is in `add_nodes`, include `"direction":"right"` on the new edge to have Draw place the target beside the source and avoid overlapping neighbours. The other directions are `left`, `up` and `down`. Read the resulting position from `bounds`.

To find a connector, send `"pick_edge":{"point":{"x":300,"y":120},"zoom":1.5}` to `/api/preview`. The response contains `edge` with its `id`, label `center` in drawing coordinates and optional `labelTarget` (`"primary"` or an extra label ID when a pill is hit), or `null` for a miss. Send `"edge_labels":{"arrow-123":"Approved"}` to label an existing connector or one in `add_edges`, or `"edge_label_layouts":{"arrow-123":{"label":"Approved","label_placement":{"t":0.5,"offset_x":0,"offset_y":-24},"extra_labels":[{"id":"lbl-1","text":"TLS 1.3","t":0.22}]}}` to update primary and extra labels and placements atomically (up to `maxExtraLabels` in `/api/scene`). Preview a label drag with `"drag_label":{"id":"arrow-123","target":"primary","point":{"x":280,"y":96}}` in `/api/preview`; the response includes the projected `labelDrag` placement and updated `highlight.labels`. An empty string clears the label.

To reroute a connector, send `"edge_routes":{"arrow-123":{"edge_type":"SimpleBezier","waypoints":[]}}`. The scene's `routes` map lists the desktop presets. Keep the prior `edge_type` and `waypoints` together for undo. Include `focus_edge` with a connector ID to request a highlighted SVG and its label centre. Selection does not change the saved stroke. To expand or collapse shared trunks, send `"expanded_trunks":["trunk::api::pay::right::left"]` (listed with live `badge` anchors and `edgeIds` under `trunks` in `/api/scene`, `/api/preview` and `PATCH /api/diagram`).

Send `"dashes":{"arrow-123":true}` to make a connector dashed, `"start_markers":{"arrow-123":"Diamond"}` for the source marker, and `"end_markers":{"arrow-123":"None"}` for the target marker. Supported marker values are listed in `/api/scene` under `markers` (`None`, `ArrowClosed`, `ArrowOpen` and `Diamond`). You can set dashes and markers in the same request that creates the connector.

To reconnect an existing edge, send `"endpoints":{"arrow-123":{"source":"shape-1","target":"shape-4"}}`. Send both node IDs, plus optional `"source_handle"` and `"target_handle"` named-port IDs. For a new connector, put the final IDs, handles, `"source_cardinality"` and `"target_cardinality"` in `add_edges`. Update cardinalities separately with `"source_cardinalities"` / `"target_cardinalities"` (`null` clears) and replace a node’s ports atomically with `"ports":{"shape-1":[{"id":"sql","handle_type":"Source","position":"Right","is_connectable":true}]}`; removed ports clear dangling edge handles unless that edge is overridden in the same batch. Preview a drop by including `"reconnect":{"id":"arrow-123","end":"target"}` in the connection probe (and optional `"source_handle"` for new connectors); named-port snap results include `handle`, `handleType` and `point`. /api/scene lists `cardinalities`, per-node `portsEditable` and `handles` in `visibility`, and returns `highlight.endpoints` for named-port connectors.

To preview insertion, include `"insert":{"node":"web-step","zoom":1}` with the proposed shape or move in `/api/preview`. `split` is `null` for a miss. Otherwise it gives the incoming ID, outgoing edge and proposed source and target positions. Save the edits together using `endpoints`, `positions` and `add_edges`. Set `inherit` on the new arrow to the incoming ID to copy its stroke and attachment style. Send route and target marker changes separately in the same request.

To change an existing basic shape, send `"kinds":{"web-123":"diamond"}`. The `shapeCycle` array in `/api/scene` lists the supported kinds in keyboard order.

For Draw, include an optional `styles` object keyed by target ID. Use a source node’s `resolved` value from `/api/scene` to copy its visible colours, or its `appearance` to preserve automatic colours. Send `positions: {}` for a style-only edit.

To change canvas paper and grid on Draw, send `"paper":{"pattern":"lines","tone":"warm"}` with `positions: {}` (or alongside other edits). Supported patterns are `dots`, `lines` and `plain`; supported tones are `theme`, `warm` and `cool`. `/api/scene` returns the active `paper`, `gridBase` and resolved `paperPalette`.

To update saved Draw viewport bookmarks, send `"bookmarks":[{"id":"view-1","name":"Overview","viewport":{"x":40,"y":60,"zoom":1.2}}]` with `positions: {}` (or alongside other edits). Up to 24 bookmarks are allowed, each with a unique ID, a non-empty name up to 64 characters and a finite viewport (`zoom > 0`). `/api/scene` includes `bookmarks`, `cameraTransitionMs`, `maxBookmarks`, `semanticZoom` thresholds and ephemeral `collaborators` presence entries.

To collapse or expand Draw boundaries over HTTP, send `"collapsed":{"plat":true}` with `positions: {}` (or alongside other edits). Preview and save responses return updated `connections` (with proxied external links), `symbols`, `bounds` and a `visibility` map covering affected boundaries and descendants.

Draw documents support up to 32 linked pages. `/api/scene` and `GET /api/diagram` expose `pages` (`id`, `name`, `nodeCount`), `activePage` and `maxPages`, and each node carries `linkPage` and `linkEditable` (also in the `visibility` map). Link or unlink nodes with `"link_pages":{"node-id":"page-2"}` (use `null` to clear); previews apply in memory, reject dangling or active-page targets atomically, and return updated `symbols` containing `<g data-link-page="page-2">` badges. Manage pages on save with `"page_action"`: `{"kind":"switch","page_id":"page-2"}`, `{"kind":"add","name":"Details","link_node":"node-id","switch":true}`, `{"kind":"rename","page_id":"page-2","name":"Details"}`, `{"kind":"reorder","order":["page-2","page-1"]}` or `{"kind":"delete","page_id":"page-2"}`. Page actions require saving (preview rejects them with `Page actions require saving`); save responses include `pages`, `activePage`, `createdPageId` for additions and a full `scene` refresh when the active page switches.

To preview a layout without modifying disk state, send `"layout_preview":{"preset":"radial"}` (from `/api/scene`'s `layoutPresets`: `hierarchical`, `horizontal`, `radial`, `grid`, `swimlane`, `dependency`, `organic`) to `POST /api/preview`. The response includes `layoutPreview` (`positions`, `sizes`, `movedCount`, `pinnedCount`, `constraintsApplied`) alongside rerouted `connections`, `trunks`, `symbols` and `bounds`. Commit an applied layout atomically via `PATCH /api/diagram` using `positions` and `sizes` (unlocked, uncollapsed boundaries can be resized in the same batch as their children). Send `"pinned":{"gw":true}` to pin unlocked nodes across layout runs (refreshing SVG symbols with `<g data-pin="1">`), and `"layout_constraints":[{"id":"lc-1","subject":"audit","anchor":"ledger","kind":"relative_offset","offset":{"x":0,"y":150}}]` to persist relative placement constraints (`left_of`, `right_of`, `above`, `below`, `same_row`, `same_column`, `relative_offset`). Update a frame with `"frames":{"group":{"padding":24,"gap":20,"title":"banner","background":"solid","reflow":"row","fill":2254488,"stroke":1340773}}` and trigger width-constrained wrapping with `"reflow_frames":[{"id":"group","constrain_width":480}]`; `/api/scene` exposes each boundary's `frame` and `resize`, and browser-created frames use `frame-*` IDs.

Both writes and previews take `Content-Type: application/json` with a body like `{"revision":"<revision from GET>","positions":{"api":{"x":40,"y":80}}}`. Positions are absolute top-left coordinates in diagram units. Include each moved child explicitly. A stale revision returns `409`; fetch the current graph before reapplying changes. Unknown IDs and invalid moves reject the entire batch with `422`.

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
| 15 | **Draw** (`architecture`) | Diagramming | Draw shapes, edit C4 or D2, group objects, use Visio stencils and install searchable cloud icon libraries |

## Architecture diagrams

Open **Draw → Shapes**. Click a library item to place it, then drag between ports to connect objects. Select an object or a connection to edit its label. For a C4 card, put its name, technology and description on separate lines.

**Group** wraps Cmd-clicked siblings in a boundary. Drag its header to move the contents, copy it to include its internal connections, or select the header and choose **Ungroup** to release the children. **Arrange** lays out each boundary and fits the result. Undo restores the previous drawing.

| Action | Result |
|---|---|
| **Save** / **Open** | Editable JSON with embedded artwork, groups, positions, connections and viewport |
| **SVG** | Standalone image with embedded drawing data. Open the original export to edit individual objects again. Other SVG files import as one reusable shape. |
| **File → Edit diagram source** | Paste D2 or Mermaid C4, or generate either from the canvas. **Apply to canvas** replaces the drawing in one undoable step. |
| **D2** / **C4** | Export the current graph as `.d2` or Mermaid `.mmd`. Open these files directly to convert them back into editable objects. |

Text conversion preserves the main shapes, boundaries and relationships. It regenerates IDs and layout. Use JSON for an exact copy: custom artwork, routing, styles, C4 directives and D2-specific constructs such as SQL tables and code blocks can be simplified or omitted. D2 import accepts one board at a time. C4 supports context, container and component diagrams.

### Shape libraries

For editable examples, install **Packs → Cloud**, then choose **AWS** or **Azure** under **Cloud examples**. AWS shows an application load balancer serving two availability zones with EC2 and DynamoDB. Azure routes IoT Hub telemetry through Stream Analytics to alerts, live data and archival storage. Each service is an editable stencil. Opening an example replaces the current drawing in one undo step. Saved JSON and SVG drawings include the artwork.

**Packs → Cloud** installs the [Diagrams](https://diagrams.mingrammer.com/) collection in one click: AWS, Azure, Google Cloud, Kubernetes, Oracle, IBM, DigitalOcean, Alibaba Cloud, Elastic, Firebase, OpenStack, Outscale, on-premises, SaaS, GIS, programming and generic symbols. **Library** searches by name, category and provider, e.g. `aws lambda`. Downloads are checksum-verified and stored locally for offline use.

Other packs include [C4 Visio masters](https://github.com/pihalve/c4model-visio-stencil) and the [Iconify](https://icon-sets.iconify.design/) Google Cloud, Kubernetes, SVG Logos, Devicon, Carbon, Lucide and Simple Icons collections. The individual collections retain their own licenses and trademark terms.

**Library → Import** accepts multiple SVG or PNG files, ZIP archives containing those formats, and Visio stencil files. Visio import uses `vss2xhtml` from `libvisio` (`brew install libvisio` on macOS). It extracts drawable masters from `.vssx` and `.vss` files, not Visio drawing pages. Embedded EMF/WMF artwork can be skipped. Imported artwork becomes a self-contained raster stencil, not an editable vector path or a live Visio ShapeSheet.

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
