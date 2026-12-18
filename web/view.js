// Browser renderer. The only dependency is the loopback diagram API.
const $ = (id) => document.getElementById(id);
const canvas = document.querySelector("main");
const world = $("world");
const trunksLayer = $("trunks"),
  trunkToggleButton = $("trunk-toggle");
const portsLayer = $("ports"),
  portsPopover = $("ports-popover"),
  portsToggle = $("ports-toggle"),
  portsList = $("ports-list"),
  portsForm = $("ports-form"),
  portsInput = $("ports-input"),
  portsRole = $("ports-role"),
  portsSide = $("ports-side"),
  portsSubmit = $("ports-submit"),
  portsCancelEdit = $("ports-cancel-edit"),
  portsNodeTitle = $("ports-node-title"),
  portsNodeName = $("ports-node-name"),
  portsClose = $("ports-close");
const breadcrumbsBar = $("breadcrumbs-bar"),
  breadcrumbsList = $("breadcrumbs-list"),
  navBack = $("nav-back"),
  navForward = $("nav-forward");
const linkBadgesLayer = $("link-badges");
const linkPageToggle = $("link-page-toggle"),
  linkPagePopover = $("link-page-popover"),
  linkPageTitle = $("link-page-title"),
  linkPageList = $("link-page-list"),
  linkPageClose = $("link-page-close"),
  linkPageCreate = $("link-page-create"),
  linkPageOpen = $("link-page-open");
const componentToggle = $("component-toggle"),
  componentToggleLabel = $("component-toggle-label"),
  componentPopover = $("component-popover"),
  componentPopoverClose = $("component-popover-close"),
  compMakePane = $("comp-make-pane"),
  compMakeForm = $("comp-make-form"),
  compMakeInput = $("comp-make-input"),
  compMakeBtn = $("comp-make-btn"),
  compInstPane = $("comp-inst-pane"),
  compInstName = $("comp-inst-name"),
  compInstStatus = $("comp-inst-status"),
  compInstTags = $("comp-inst-tags"),
  compInstAdd = $("comp-inst-add"),
  compInstPush = $("comp-inst-push"),
  compInstReset = $("comp-inst-reset"),
  compInstDetach = $("comp-inst-detach"),
  componentsWrap = $("components-wrap"),
  componentsBtn = $("components-btn"),
  componentsMenu = $("components-menu"),
  componentsCount = $("components-count"),
  componentsMenuBadge = $("components-menu-badge"),
  componentsMakeSelected = $("components-make-selected"),
  componentsList = $("components-list"),
  componentsEmpty = $("components-empty");
const roleToggle = $("role-toggle"),
  roleToggleDot = $("role-toggle-dot"),
  roleToggleLabel = $("role-toggle-label"),
  rolePopover = $("role-popover"),
  rolePopoverClose = $("role-popover-close"),
  roleList = $("role-list");
const pagesWrap = $("pages-wrap"),
  pagesBtn = $("pages-btn"),
  pagesMenu = $("pages-menu"),
  pagesCount = $("pages-count"),
  pagesTotal = $("pages-total"),
  pagesList = $("pages-list"),
  pagesForm = $("pages-form"),
  pagesInput = $("pages-input"),
  pagesSubmit = $("pages-submit"),
  pagesCancel = $("pages-cancel");
const presentWrap = $("present-wrap"),
  presentBtn = $("present-btn"),
  presentCount = $("present-count"),
  presentMenu = $("present-menu"),
  presentTotal = $("present-total"),
  presentStart = $("present-start"),
  presentAuto = $("present-auto"),
  presentCapture = $("present-capture"),
  presentList = $("present-list"),
  presentForm = $("present-form"),
  presentTitleInput = $("present-title-input"),
  presentNotesInput = $("present-notes-input"),
  presentProgressive = $("present-progressive"),
  presentUseSelection = $("present-use-selection"),
  presentUseCamera = $("present-use-camera"),
  presentSubmit = $("present-submit"),
  presentCancel = $("present-cancel"),
  exitPresent = $("exit-present"),
  presenterBar = $("presenter-bar"),
  presentPrev = $("present-prev"),
  presentNext = $("present-next"),
  presentCounter = $("present-counter"),
  presentTitle = $("present-title"),
  presentJourneyBadge = $("present-journey-badge"),
  presentNotes = $("present-notes"),
  presentPause = $("present-pause"),
  presentDots = $("present-dots"),
  journeyOverlay = $("journey-overlay");
const gestureOverlay = $("gesture-overlay");
const GESTURE_PREVIEW_THROTTLE_MS = 85;
let gesturePreviewController = null;
let gestureReleaseController = null;
let gesturePreviewSeq = 0;
let gestureReleaseSeq = 0;
let gestureFeedbackActive = false;
const SVG_NS = "http://www.w3.org/2000/svg";
const buttons = new Map();
const selection = new Set();
let selectionOrder = [];
const focus = { on: false, revealed: false };
// The server retains deleted connectors and nodes. Diff undo edits against
// their last saved properties, even across intervening saves.
const removedEdges = new WeakMap();
const removedNodes = new WeakMap();
const grips = document.createElement("div");
grips.id = "grips";
$("tools").before(grips);
for (const direction of ["nw", "ne", "se", "sw", "e", "w", "n", "s"]) {
  const grip = document.createElement("span");
  grip.dataset.direction = direction;
  grip.style.cursor = `${direction}-resize`;
  grips.append(grip);
}
for (const [side, arrow] of Object.entries({
  n: "↑",
  s: "↓",
  w: "←",
  e: "→",
})) {
  const handle = document.createElement("span");
  handle.dataset.connect = side;
  handle.textContent = arrow;
  grips.append(handle);
}
function showGrips() {
  renderPorts();
  const n = selection.size === 1 && [...selection][0];
  const bar = $("format");
  if (!bar.hidden) {
    // Keep the lower connection handle reachable on shapes near the footer.
    const toolsBar = $("tools");
    const toolsBottom = toolsBar.hidden
      ? 12
      : toolsBar.offsetTop + toolsBar.offsetHeight;
    const trayBottom = !taskTray.hidden
      ? taskTray.offsetTop + taskTray.offsetHeight
      : 0;
    const top = Math.max(toolsBottom, trayBottom) + 8;
    const clearance = bar.offsetHeight + 4 * zoom + 40;
    const above =
      n &&
      ty + (n.y + n.height) * zoom > canvas.clientHeight - clearance - 12 &&
      ty + n.y * zoom > top + clearance;
    bar.style.top = above ? `${top}px` : "";
    bar.style.bottom = above ? "auto" : "";
    if (rolePopoverOpen) positionRolePopover();
  }
  grips.hidden =
    !n?.resize ||
    Boolean(n?.locked) ||
    !!drag?.insert ||
    !!drag?.probe ||
    !!editor ||
    brushing ||
    tool !== "select" ||
    conflict ||
    saving ||
    historyScrub ||
    historyPending ||
    n.collapsed === true;
  if (grips.hidden) return;
  const w = n.width * zoom,
    h = n.height * zoom;
  for (const g of grips.children) {
    const dir = g.dataset.direction ?? g.dataset.connect;
    if (g.dataset.connect)
      g.title = branchSource()
        ? "Click to add a step · Right-click to choose shape · Drag to connect"
        : "Drag to connect";
    g.hidden = g.dataset.connect
      ? n.connectable === false
      : (dir.length === 1 && (dir === "w" || dir === "e" ? h : w) < 46) ||
        (n.kind === "text" && dir.includes("n")) ||
        ((w < 24 || h < 24) && dir !== "se");
    const offset = 4 * zoom + (g.dataset.connect ? 25 : 0);
    g.style.left = `${tx + n.x * zoom + (dir.includes("w") ? -offset : dir.includes("e") ? w + offset : w / 2)}px`;
    g.style.top = `${ty + n.y * zoom + (dir.includes("n") ? -offset : dir.includes("s") ? h + offset : h / 2)}px`;
  }
}
function syncFocusChrome() {
  $("focus").setAttribute("aria-pressed", String(focus.on));
  $("exit-focus").hidden = !focus.on;
  const hasTools = Boolean(graph?.shapes);
  $("tools").hidden = !hasTools || (focus.on && !focus.revealed);
  $("edge-cue").hidden = !(focus.on && !focus.revealed && hasTools);
  renderTaskTray();
  renderBreadcrumbs();
  renderMinimap();
}
function setFocus(on) {
  if (!graph || focus.on === on) return;
  textStyling = false;
  if (on) {
    if (presentState.active) stopPresentation();
    setHistoryMenu(false);
    if (layoutOpen || layoutPreview || layoutPending) cancelLayoutPreview();
    setPaperMenu(false);
    setStyleMenu(false);
    setViewsMenu(false);
    setPagesMenu(false);
    if (presentOpen) setPresentMenu(false);
    setLinkPagePopover(false);
    setPortsPopover(false);
    closeComponentPopover();
    if (componentsOpen) setComponentsMenu(false);
    closeSlash(false);
    setLayersPanel(false);
  }
  const topBefore = canvas.getBoundingClientRect().top;
  focus.on = on;
  focus.revealed = false;
  document.body.classList.toggle("focus", on);
  syncFocusChrome();
  const topAfter = canvas.getBoundingClientRect().top;
  ty += topBefore - topAfter;
  view();
  controls();
  canvas.focus({ preventScroll: true });
}
function setRevealed(on) {
  if (!focus.on || !graph?.shapes || focus.revealed === on) return;
  focus.revealed = on;
  syncFocusChrome();
  showGrips();
}
let copied,
  copiedTextStyle = null,
  brushing = false;
let editor, selectedEdge, picking, plainLines, linesVariants, linesRaw;
let tool = "select";
const tools = Array.from($("tools").querySelectorAll("button"));
const taskTray = $("task-tray");
let arrangePending = false;
let docToolDefaults = {};
let savedDocToolDefaults = {};
let workspaceToolDefaults = {};
let defaultsMenuOpen = false;
let defaultsMenuStatus = "";
let defaultsBusy = false;
let defaultsStatusTimer = 0;
const trayDefaultsPopover = $("tray-defaults-popover");
const SHAPE_TOOL_KEYS = ["rectangle", "diamond", "ellipse", "triangle"];
const CONNECT_TOOL_KEYS = ["arrow", "line"];
const TOOL_MARKERS = ["None", "ArrowClosed", "ArrowOpen", "Diamond"];
const NOTE_FONTS = ["auto", "sans", "hand", "mono"];
const NOTE_SIZES = ["small", "medium", "large", "xlarge"];
const SCOPE_LABELS = {
  document: "Doc",
  workspace: "Workspace",
  baseline: "Default",
};
const BASELINE_TOOL_DEFAULTS = {
  rectangle: { fill: null, stroke: null, stroke_width: null },
  diamond: { fill: null, stroke: null, stroke_width: null },
  ellipse: { fill: null, stroke: null, stroke_width: null },
  triangle: { fill: null, stroke: null, stroke_width: null },
  arrow: {
    route: "straight",
    dashed: false,
    start_marker: "None",
    end_marker: "ArrowClosed",
  },
  line: {
    route: "straight",
    dashed: false,
    start_marker: "None",
    end_marker: "None",
  },
  pencil: {
    color: null,
    width: null,
    recognize: true,
    taper: true,
    smoothing: true,
    gestures: false,
  },
  eraser: { whole: false },
  note: { font: "auto", size: "medium" },
  sticky: false,
};

function normalizeColor(value) {
  if (value == null || typeof value === "boolean") return null;
  if (typeof value === "string" && !value.trim()) return null;
  const n = typeof value === "number" ? value : Number(value);
  return Number.isInteger(n) && n >= 0 && n <= 0xffffff ? n : null;
}

function normalizeWidth(value) {
  if (value == null || typeof value === "boolean") return null;
  if (typeof value === "string" && !value.trim()) return null;
  const n = typeof value === "number" ? value : Number(value);
  return Number.isInteger(n) && n >= 1 && n <= 12 ? n : null;
}

function normalizeRoute(value) {
  if (typeof value !== "string") return null;
  const route = value.trim().toLowerCase();
  if (route === "straight") return "straight";
  if (route === "elbow") return "elbow";
  if (route === "curve") return "curve";
  return null;
}

function routeToUi(route) {
  const normalized = normalizeRoute(route);
  if (normalized === "elbow") return "Elbow";
  if (normalized === "curve") return "Curve";
  return "Straight";
}

function routeFromUi(route) {
  return normalizeRoute(route) ?? "straight";
}

function normalizeMarker(value) {
  return typeof value === "string" && TOOL_MARKERS.includes(value)
    ? value
    : null;
}

function normalizeShapeDefaults(raw) {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return null;
  const out = {};
  const fill = normalizeColor(raw.fill);
  if (fill !== null) out.fill = fill;
  const stroke = normalizeColor(raw.stroke);
  if (stroke !== null) out.stroke = stroke;
  const strokeWidth = normalizeWidth(raw.stroke_width ?? raw.strokeWidth);
  if (strokeWidth !== null) out.stroke_width = strokeWidth;
  return Object.keys(out).length ? out : null;
}

function normalizeConnectDefaults(raw) {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return null;
  const out = {};
  const route = normalizeRoute(raw.route);
  if (route) out.route = route;
  if (typeof raw.dashed === "boolean") out.dashed = raw.dashed;
  const startMarker = normalizeMarker(raw.start_marker ?? raw.startMarker);
  if (startMarker) out.start_marker = startMarker;
  const endMarker = normalizeMarker(raw.end_marker ?? raw.endMarker);
  if (endMarker) out.end_marker = endMarker;
  return Object.keys(out).length ? out : null;
}

function normalizePencilDefaults(raw) {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return null;
  const out = {};
  const color = normalizeColor(raw.color);
  if (color !== null) out.color = color;
  const width = normalizeWidth(raw.width);
  if (width !== null) out.width = width;
  if (typeof raw.recognize === "boolean") out.recognize = raw.recognize;
  if (typeof raw.taper === "boolean") out.taper = raw.taper;
  if (typeof raw.smoothing === "boolean") out.smoothing = raw.smoothing;
  if (typeof raw.gestures === "boolean") out.gestures = raw.gestures;
  return Object.keys(out).length ? out : null;
}

function normalizeEraserDefaults(raw) {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return null;
  const out = {};
  if (typeof raw.whole === "boolean") out.whole = raw.whole;
  return Object.keys(out).length ? out : null;
}

function normalizeNoteDefaults(raw) {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return null;
  const out = {};
  if (typeof raw.font === "string") {
    const font = raw.font.trim().toLowerCase();
    if (NOTE_FONTS.includes(font)) out.font = font;
  }
  if (typeof raw.size === "string") {
    const size = raw.size.trim().toLowerCase();
    if (NOTE_SIZES.includes(size)) out.size = size;
  }
  return Object.keys(out).length ? out : null;
}

function normalizeToolDefaults(raw) {
  const source =
    raw && typeof raw === "object" && !Array.isArray(raw) ? raw : {};
  const out = {};
  for (const key of SHAPE_TOOL_KEYS) {
    const value = normalizeShapeDefaults(source[key]);
    if (value) out[key] = value;
  }
  for (const key of CONNECT_TOOL_KEYS) {
    const value = normalizeConnectDefaults(source[key]);
    if (value) out[key] = value;
  }
  const pencil = normalizePencilDefaults(source.pencil);
  if (pencil) out.pencil = pencil;
  const eraser = normalizeEraserDefaults(source.eraser);
  if (eraser) out.eraser = eraser;
  const note = normalizeNoteDefaults(source.note);
  if (note) out.note = note;
  if (typeof source.sticky === "boolean") out.sticky = source.sticky;
  return out;
}

function cloneToolDefaults(defaults) {
  return normalizeToolDefaults(defaults);
}

function sameToolDefaults(a, b) {
  return (
    JSON.stringify(normalizeToolDefaults(a)) ===
    JSON.stringify(normalizeToolDefaults(b))
  );
}

function resolveToolDefaults(ws, doc) {
  const workspace = normalizeToolDefaults(ws);
  const documentDefaults = normalizeToolDefaults(doc);
  const resolved = {};
  for (const key of SHAPE_TOOL_KEYS) {
    resolved[key] = {
      ...BASELINE_TOOL_DEFAULTS[key],
      ...(workspace[key] ?? {}),
      ...(documentDefaults[key] ?? {}),
    };
  }
  for (const key of CONNECT_TOOL_KEYS) {
    resolved[key] = {
      ...BASELINE_TOOL_DEFAULTS[key],
      ...(workspace[key] ?? {}),
      ...(documentDefaults[key] ?? {}),
    };
  }
  resolved.pencil = {
    ...BASELINE_TOOL_DEFAULTS.pencil,
    ...(workspace.pencil ?? {}),
    ...(documentDefaults.pencil ?? {}),
  };
  resolved.eraser = {
    ...BASELINE_TOOL_DEFAULTS.eraser,
    ...(workspace.eraser ?? {}),
    ...(documentDefaults.eraser ?? {}),
  };
  resolved.note = {
    ...BASELINE_TOOL_DEFAULTS.note,
    ...(workspace.note ?? {}),
    ...(documentDefaults.note ?? {}),
  };
  resolved.sticky =
    typeof documentDefaults.sticky === "boolean"
      ? documentDefaults.sticky
      : typeof workspace.sticky === "boolean"
        ? workspace.sticky
        : false;
  return resolved;
}

function toolHasDefaults(defaults, tool) {
  if (!defaults || typeof defaults !== "object" || Array.isArray(defaults))
    return false;
  const key = tool === "text" ? "note" : tool;
  const entry = defaults[key];
  return Boolean(
    entry &&
    typeof entry === "object" &&
    !Array.isArray(entry) &&
    Object.keys(entry).length,
  );
}

function toolScope(tool, ws, doc) {
  if (toolHasDefaults(doc, tool)) return "document";
  if (toolHasDefaults(ws, tool)) return "workspace";
  return "baseline";
}

function clearToolInDefaults(defaults, tool) {
  const next = cloneToolDefaults(defaults);
  delete next[tool === "text" ? "note" : tool];
  return normalizeToolDefaults(next);
}

function copyToolToDefaults(defaults, tool, resolved) {
  const next = cloneToolDefaults(defaults);
  const key = tool === "text" ? "note" : tool;
  if (SHAPE_TOOL_KEYS.includes(key)) {
    const source = resolved?.[key] ?? {};
    const entry = {};
    const fill = normalizeColor(source.fill);
    if (fill !== null) entry.fill = fill;
    const stroke = normalizeColor(source.stroke);
    if (stroke !== null) entry.stroke = stroke;
    const strokeWidth = normalizeWidth(source.stroke_width);
    if (strokeWidth !== null) entry.stroke_width = strokeWidth;
    next[key] = entry;
    next.sticky = Boolean(resolved?.sticky);
  } else if (CONNECT_TOOL_KEYS.includes(key)) {
    const source = resolved?.[key] ?? {};
    const entry = {};
    const route = normalizeRoute(source.route);
    if (route) entry.route = route;
    if (typeof source.dashed === "boolean") entry.dashed = source.dashed;
    const startMarker = normalizeMarker(source.start_marker);
    if (startMarker) entry.start_marker = startMarker;
    const endMarker = normalizeMarker(source.end_marker);
    if (endMarker) entry.end_marker = endMarker;
    next[key] = entry;
    next.sticky = Boolean(resolved?.sticky);
  } else if (key === "pencil") {
    const source = resolved?.pencil ?? {};
    const entry = {};
    const color = normalizeColor(source.color);
    if (color !== null) entry.color = color;
    const width = normalizeWidth(source.width);
    if (width !== null) entry.width = width;
    if (typeof source.recognize === "boolean")
      entry.recognize = source.recognize;
    if (typeof source.taper === "boolean") entry.taper = source.taper;
    if (typeof source.smoothing === "boolean")
      entry.smoothing = source.smoothing;
    if (typeof source.gestures === "boolean") entry.gestures = source.gestures;
    next.pencil = entry;
  } else if (key === "eraser") {
    const entry = {};
    if (typeof resolved?.eraser?.whole === "boolean")
      entry.whole = resolved.eraser.whole;
    next.eraser = entry;
  } else if (key === "note") {
    const source = resolved?.note ?? {};
    const entry = {};
    if (typeof source.font === "string") entry.font = source.font;
    if (typeof source.size === "string") entry.size = source.size;
    next.note = entry;
  }
  return normalizeToolDefaults(next);
}

function activeDefaultsTool(task = resolveTaskTray()) {
  if (!task) return null;
  if (task.kind === "shape") return task.shape;
  if (task.kind === "connect") return task.tool;
  if (task.kind === "pencil") return "pencil";
  if (task.kind === "eraser") return "eraser";
  return null;
}

function toolDefaultsLabel(tool) {
  return (
    shapeTrayLabels?.[tool] ??
    {
      arrow: "Arrow",
      line: "Line",
      pencil: "Pencil",
      eraser: "Eraser",
      note: "Note",
    }[tool] ??
    tool
  );
}

function resetDefaultsMenuState() {
  if (defaultsStatusTimer) {
    clearTimeout(defaultsStatusTimer);
    defaultsStatusTimer = 0;
  }
  defaultsMenuOpen = false;
  defaultsMenuStatus = "";
}

function setDocToolDefaults(next) {
  const normalized = normalizeToolDefaults(next);
  if (sameToolDefaults(docToolDefaults, normalized)) {
    renderTaskTray();
    renderDefaultsPopover();
    return false;
  }
  const before = cloneToolDefaults(docToolDefaults);
  const after = cloneToolDefaults(normalized);
  docToolDefaults = after;
  undo.push({ toolDefaults: { before, after } });
  redo.length = 0;
  if (graph) {
    graph.toolDefaults = cloneToolDefaults(docToolDefaults);
    graph.workspaceDefaults = cloneToolDefaults(workspaceToolDefaults);
    graph.resolvedDefaults = resolveToolDefaults(
      workspaceToolDefaults,
      docToolDefaults,
    );
  }
  controls();
  renderDefaultsPopover();
  return true;
}

function patchDocToolDefaults(tool, patch) {
  if (!graph || saving || conflict) return false;
  const key = tool === "text" ? "note" : tool;
  const next = cloneToolDefaults(docToolDefaults);
  const entry = { ...(next[key] ?? {}) };
  for (const [field, value] of Object.entries(patch)) entry[field] = value;
  next[key] = entry;
  return setDocToolDefaults(next);
}

function toggleStickyDefault() {
  if (!graph || saving || conflict) return false;
  const resolved = resolveToolDefaults(workspaceToolDefaults, docToolDefaults);
  const next = cloneToolDefaults(docToolDefaults);
  next.sticky = !resolved.sticky;
  return setDocToolDefaults(next);
}
const paperMenu = $("paper-menu");
const paperButtons = Array.from(paperMenu.querySelectorAll("button"));
const styleWrap = $("style-wrap"),
  styleBtn = $("style-btn"),
  styleLabel = $("style-label"),
  styleMenu = $("style-menu"),
  styleList = $("style-list"),
  styleTabMedium = $("style-tab-medium"),
  styleTabTokens = $("style-tab-tokens"),
  stylePaneMedium = $("style-pane-medium"),
  stylePaneTokens = $("style-pane-tokens"),
  dsActiveBadge = $("ds-active-badge"),
  dsPresets = $("ds-presets"),
  dsReset = $("ds-reset"),
  dsRoleTabs = $("ds-role-tabs"),
  dsTokenEditor = $("ds-token-editor"),
  dsFillSwatches = $("ds-fill-swatches"),
  dsStrokeSwatches = $("ds-stroke-swatches"),
  dsFontSeg = $("ds-font-seg"),
  dsRadiusSeg = $("ds-radius-seg"),
  dsCopyJson = $("ds-copy-json"),
  dsImportToggle = $("ds-import-toggle"),
  dsImportBox = $("ds-import-box"),
  dsImportInput = $("ds-import-input"),
  dsImportApply = $("ds-import-apply"),
  dsImportCancel = $("ds-import-cancel"),
  dsImportError = $("ds-import-error");
const historyWrap = $("history-wrap"),
  historyBtn = $("history-btn"),
  historyCount = $("history-count"),
  historyMenu = $("history-menu"),
  historyBadge = $("history-badge"),
  historyClose = $("history-close"),
  historyCaptureForm = $("history-capture-form"),
  historyLabelInput = $("history-label-input"),
  historyCaptureBtn = $("history-capture-btn"),
  historyScrubber = $("history-scrubber"),
  historyPrev = $("history-prev"),
  historyRange = $("history-range"),
  historyNext = $("history-next"),
  historyStops = $("history-stops"),
  historyMeta = $("history-meta"),
  historyActions = $("history-actions"),
  historyRestore = $("history-restore"),
  historyLive = $("history-live"),
  historyDiffSection = $("history-diff-section"),
  historyDiffCounts = $("history-diff-counts"),
  historyDiffList = $("history-diff-list"),
  historyEmpty = $("history-empty"),
  historyNote = $("history-note");
const viewsWrap = $("views-wrap"),
  viewsMenu = $("views-menu"),
  viewsList = $("views-list"),
  viewNameInput = $("view-name"),
  viewAddBtn = $("view-add"),
  viewForm = $("view-form");
const slashPalette = $("slash-palette"),
  slashInput = $("slash-input"),
  slashList = $("slash-list"),
  slashAnchor = $("slash-anchor");
const radialMenu = $("radial-menu"),
  radialRing = radialMenu?.querySelector(".radial-ring"),
  radialSpokes = $("radial-spokes"),
  radialRay = $("radial-ray"),
  radialTip = $("radial-tip"),
  radialHub = $("radial-hub"),
  radialHubTitle = $("radial-hub-title"),
  radialHubHint = $("radial-hub-hint"),
  radialItemsEl = $("radial-items");
const layersBtn = $("layers-btn"),
  layersPanel = $("layers-panel"),
  layersList = $("layers-list"),
  layersFilter = $("layers-filter"),
  layersTotal = $("layers-total"),
  layersCount = $("layers-count"),
  layersIsolated = $("layers-isolated"),
  layersIsolatedName = $("layers-isolated-name"),
  layersActions = $("layers-actions"),
  layersSelectedName = $("layers-selected-name"),
  layersParent = $("layers-parent");
const layoutWrap = $("layout-wrap"),
  layoutBtn = $("layout-btn"),
  layoutMenu = $("layout-menu"),
  layoutList = $("layout-list"),
  layoutPinBtn = $("layout-pin-btn"),
  layoutRuleActions = $("layout-rule-actions"),
  layoutConstraintsList = $("layout-constraints-list"),
  layoutBadge = $("layout-badge"),
  layoutNote = $("layout-note"),
  layoutCancel = $("layout-cancel"),
  layoutApply = $("layout-apply");
const layerOrderButtons = {
  back: $("layer-back"),
  down: $("layer-down"),
  up: $("layer-up"),
  front: $("layer-front"),
};
let slashState = null;
let radialState = null;
let radialPointerAt = 0;
let radialDragListeners = null;
let lastPointer = null;
const defaultSlashShapes = [
  {
    id: "rectangle",
    title: "Rectangle",
    subtitle: "Process or step box",
    kind: "rectangle",
    keywords: "box process step square",
    width: 160,
    height: 88,
  },
  {
    id: "diamond",
    title: "Diamond",
    subtitle: "Decision or condition",
    kind: "diamond",
    keywords: "decision condition branch if",
    width: 160,
    height: 88,
  },
  {
    id: "ellipse",
    title: "Ellipse",
    subtitle: "Start, end or terminator",
    kind: "ellipse",
    keywords: "circle round oval start end",
    width: 160,
    height: 88,
  },
  {
    id: "triangle",
    title: "Triangle",
    subtitle: "Warning or emphasis",
    kind: "triangle",
    keywords: "alert warning",
    width: 160,
    height: 88,
  },
  {
    id: "note",
    title: "Note",
    subtitle: "Text note at pointer",
    kind: "text",
    keywords: "text annotation comment label",
    width: 160,
    height: 44,
  },
  {
    id: "frame",
    kind: "Boundary",
    title: "Frame",
    subtitle: "Container with padding, title & reflow",
    keywords: "frame boundary group container section box panel reflow",
  },
];
const DEFAULT_TASK_TRAY = {
  shapeWidths: [
    { label: "Thin", value: 1 },
    { label: "Med", value: null },
    { label: "Bold", value: 3 },
  ],
  pencilWidths: [
    { label: "Fine", value: 2 },
    { label: "Med", value: 3 },
    { label: "Bold", value: 5 },
  ],
  routes: ["Straight", "Elbow", "Curve"],
  alignActions: [
    { id: "left", label: "Left", minNodes: 2 },
    { id: "center-x", label: "Center", minNodes: 2 },
    { id: "top", label: "Top", minNodes: 2 },
    { id: "middle-y", label: "Mid", minNodes: 2 },
    { id: "row", label: "Row", minNodes: 2 },
    { id: "distribute-h", label: "Dist H", minNodes: 3 },
    { id: "distribute-v", label: "Dist V", minNodes: 3 },
  ],
  defaults: {
    arrowRoute: "Straight",
    arrowDashed: false,
    arrowStartMarker: "None",
    arrowEndMarker: "ArrowClosed",
    lineRoute: "Straight",
    lineDashed: false,
    lineStartMarker: "None",
    lineEndMarker: "None",
    pencilWidth: null,
    pencilRecognize: true,
    eraserWhole: false,
  },
};
function taskTrayCatalog() {
  return graph?.taskTray ?? DEFAULT_TASK_TRAY;
}
const DEFAULT_RADIAL_CATALOG = {
  deadZonePx: 24,
  radiusPx: 88,
  shortcut: "Shift+R",
  contexts: {
    canvas: [
      {
        dir: "north",
        digit: "1",
        id: "add-rectangle",
        label: "Rectangle",
        danger: false,
      },
      {
        dir: "north-east",
        digit: "2",
        id: "add-diamond",
        label: "Diamond",
        danger: false,
      },
      { dir: "east", digit: "3", id: "add-note", label: "Note", danger: false },
      {
        dir: "south-east",
        digit: "4",
        id: "add-frame",
        label: "Frame",
        danger: false,
      },
      {
        dir: "south",
        digit: "5",
        id: "fit-view",
        label: "Fit view",
        danger: false,
      },
      {
        dir: "west",
        digit: "7",
        id: "open-layout",
        label: "Layout",
        danger: false,
      },
    ],
    node: [
      {
        dir: "north",
        digit: "1",
        id: "edit-label",
        label: "Label",
        danger: false,
      },
      {
        dir: "north-east",
        digit: "2",
        id: "duplicate",
        label: "Duplicate",
        danger: false,
      },
      {
        dir: "east",
        digit: "3",
        id: "branch-right",
        label: "Branch",
        danger: false,
      },
      {
        dir: "south-east",
        digit: "4",
        id: "cycle-shape",
        label: "Next shape",
        danger: false,
      },
      { dir: "south", digit: "5", id: "delete", label: "Delete", danger: true },
      {
        dir: "south-west",
        digit: "6",
        id: "toggle-lock",
        label: "Lock",
        danger: false,
      },
      {
        dir: "west",
        digit: "7",
        id: "toggle-pin",
        label: "Pin",
        danger: false,
      },
      {
        dir: "north-west",
        digit: "8",
        id: "copy-style",
        label: "Copy style",
        danger: false,
      },
    ],
    multi: [
      {
        dir: "north",
        digit: "1",
        id: "align-row",
        label: "Align row",
        danger: false,
      },
      {
        dir: "north-east",
        digit: "2",
        id: "align-left",
        label: "Align left",
        danger: false,
      },
      {
        dir: "east",
        digit: "3",
        id: "duplicate",
        label: "Duplicate",
        danger: false,
      },
      { dir: "south", digit: "5", id: "delete", label: "Delete", danger: true },
      {
        dir: "south-west",
        digit: "6",
        id: "toggle-lock",
        label: "Lock",
        danger: false,
      },
      {
        dir: "west",
        digit: "7",
        id: "toggle-pin",
        label: "Pin",
        danger: false,
      },
    ],
    edge: [
      {
        dir: "north",
        digit: "1",
        id: "edit-label",
        label: "Label",
        danger: false,
      },
      {
        dir: "north-east",
        digit: "2",
        id: "add-label",
        label: "+ Label",
        danger: false,
      },
      {
        dir: "east",
        digit: "3",
        id: "cycle-route",
        label: "Route",
        danger: false,
      },
      { dir: "south", digit: "5", id: "delete", label: "Delete", danger: true },
      {
        dir: "south-west",
        digit: "6",
        id: "toggle-dashed",
        label: "Dashed",
        danger: false,
      },
      {
        dir: "west",
        digit: "7",
        id: "toggle-bend",
        label: "+ Bend",
        danger: false,
      },
      {
        dir: "north-west",
        digit: "8",
        id: "reverse-edge",
        label: "Reverse",
        danger: false,
      },
    ],
  },
};
const DEFAULT_LAYOUT_PRESETS = [
  {
    id: "hierarchical",
    label: "Hierarchical",
    summary: "Top-to-bottom flow ranks",
  },
  {
    id: "horizontal",
    label: "Horizontal",
    summary: "Left-to-right pipeline stages",
  },
  { id: "radial", label: "Radial", summary: "Hub-centered concentric rings" },
  { id: "grid", label: "Grid", summary: "Balanced rows and columns" },
  { id: "swimlane", label: "Swimlane", summary: "Grouped horizontal lanes" },
  {
    id: "dependency",
    label: "Dependency",
    summary: "Critical-path dependency tiers",
  },
  { id: "organic", label: "Organic", summary: "Force-settled natural cluster" },
];
function dsToken(
  fill,
  stroke,
  font = "auto",
  radius = null,
  stroke_width = null,
) {
  return { fill, stroke, font, radius, stroke_width };
}
const MAX_DESIGN_SYSTEM_NAME_LEN = 64;
const DEFAULT_SEMANTIC_ROLES = [
  { id: "service", label: "Service", tag: "SERVICE" },
  { id: "store", label: "Store", tag: "STORE" },
  { id: "external", label: "External", tag: "EXTERNAL" },
  { id: "decision", label: "Decision", tag: "DECISION" },
  { id: "queue", label: "Queue", tag: "QUEUE" },
  { id: "risk", label: "Risk", tag: "RISK" },
  { id: "boundary", label: "Boundary", tag: "BOUNDARY" },
];
const DEFAULT_DESIGN_SYSTEM_PRESETS = [
  {
    id: "default",
    label: "Subspace Default",
    summary: "Soft pastel shapes and classic C4 blue",
    tokens: {
      service: dsToken(0xdceaff, 0x263752),
      store: dsToken(0xcaf1df, 0x1f5f47),
      external: dsToken(0xe8e0ff, 0x4b3b8c),
      decision: dsToken(0xffedb5, 0x7a5410),
      queue: dsToken(0xffe1d6, 0x8c3b28),
      risk: dsToken(0xfbd9d0, 0x9f2336),
      boundary: dsToken(0xe2e8f0, 0x64748b, "auto", 8),
    },
  },
  {
    id: "executive-slate",
    label: "Executive Slate",
    summary: "Boardroom navy, deep teal and warm stone",
    tokens: {
      service: dsToken(0x1e3a5f, 0x0f2540, "sans", 6),
      store: dsToken(0x115e59, 0x0b3f3c, "sans", 6),
      external: dsToken(0x475569, 0x1e293b, "sans", 6),
      decision: dsToken(0xd97706, 0x92400e, "sans", 4),
      queue: dsToken(0x334155, 0x0f172a, "mono", 10),
      risk: dsToken(0x9f1239, 0x6b0d28, "sans", 6),
      boundary: dsToken(0xcbd5e1, 0x475569, "sans", 6),
    },
  },
  {
    id: "cloud-neon",
    label: "Cloud Neon",
    summary: "Cobalt, emerald and violet technical accents",
    tokens: {
      service: dsToken(0x1d4ed8, 0x60a5fa, "mono", 10),
      store: dsToken(0x047857, 0x34d399, "mono", 10),
      external: dsToken(0x6d28d9, 0xc4b5fd, "mono", 10),
      decision: dsToken(0xb45309, 0xfbbf24, "mono", 4),
      queue: dsToken(0x0e7490, 0x22d3ee, "mono", 12),
      risk: dsToken(0xbe123c, 0xfb7185, "mono", 8),
      boundary: dsToken(0x312e81, 0x818cf8, "mono", 10),
    },
  },
  {
    id: "high-contrast",
    label: "High Contrast",
    summary: "WCAG AAA bold outlines and high-contrast ink",
    tokens: {
      service: dsToken(0xffffff, 0x000000, "sans", 4, 3),
      store: dsToken(0xe0f2fe, 0x000000, "sans", 4, 3),
      external: dsToken(0xf3e8ff, 0x000000, "sans", 4, 3),
      decision: dsToken(0xfef08a, 0x000000, "sans", 0, 3),
      queue: dsToken(0xdcfce7, 0x000000, "sans", 12, 3),
      risk: dsToken(0xfecdd3, 0x991b1b, "sans", 4, 3),
      boundary: dsToken(0xf8fafc, 0x000000, "sans", 4, 3),
    },
  },
  {
    id: "print-mono",
    label: "Print Mono",
    summary: "Publication grayscale and crisp monospace",
    tokens: {
      service: dsToken(0xf8fafc, 0x1e293b, "mono", 2),
      store: dsToken(0xe2e8f0, 0x0f172a, "mono", 2),
      external: dsToken(0xcbd5e1, 0x0f172a, "mono", 2),
      decision: dsToken(0xf1f5f9, 0x0f172a, "mono", 0),
      queue: dsToken(0xdce3ec, 0x1e293b, "mono", 8),
      risk: dsToken(0x1e293b, 0x020617, "mono", 2),
      boundary: dsToken(0xf1f5f9, 0x334155, "mono", 2),
    },
  },
];
const DS_FILL_SWATCHES = [
  0x1e3a5f, 0x115e59, 0x6d28d9, 0xd97706, 0xbe123c, 0xdceaff, 0xcaf1df,
  0xf8fafc,
];
const DS_STROKE_SWATCHES = [
  0x0f172a, 0x1e3a5f, 0x115e59, 0x7c3aed, 0x9f1239, 0x60a5fa,
];
const DS_ROLE_FONTS = ["auto", "sans", "hand", "mono"];
const DS_FONT_OPTIONS = [
  { value: "auto", label: "Auto" },
  { value: "sans", label: "Sans" },
  { value: "hand", label: "Hand" },
  { value: "mono", label: "Mono" },
];
const DS_RADIUS_VALUES = [null, 0, 4, 8, 12];
const DS_PRESET_DOT_ROLES = [
  "service",
  "store",
  "external",
  "decision",
  "risk",
];
const undo = [],
  redo = [];
let savedPaper = { pattern: "dots", tone: "theme" };
let paperOpen = false;
let savedStyle = "clean";
let previewedStyle = "clean";
let styleOpen = false;
let styleTab = "medium";
let savedDesignSystem = normalizeDesignSystem(null);
let dsRoleTab = DEFAULT_SEMANTIC_ROLES[0].id;
let dsImportOpen = false;
let savedBookmarks = [];
let savedPresentationFrames = [];
let presentOpen = false;
let editingSlideId = null;
let presentAutoBusy = false;
let historyOpen = false;
let historyScrub = null;
let historyPending = false;
let historyAbort = null;
let historyNoteText = "";
let historyLinesCache = { key: "", uri: "" };
const presentState = {
  active: false,
  frameIndex: 0,
  paused: false,
  startedAt: 0,
  raf: 0,
  revealedNodes: new Set(),
  focusNodes: new Set(),
  revealedEdges: new Set(),
  journeyEdges: [],
  dimUnrevealed: false,
  pulseEls: [],
  pulseHops: [],
  pulseGroup: null,
};
let expandedTrunks = [];
let savedExpandedTrunks = [];
let trunks = [];
let viewsOpen = false;
let layoutOpen = false;
let layoutPreview = null;
let layoutPreviewAbort = null;
let layoutPending = false;
let layoutConstraints = [];
let savedLayoutConstraints = [];
const CONSTRAINT_SHORT_LABELS = {
  left_of: "Left of",
  right_of: "Right of",
  above: "Above",
  below: "Below",
  same_row: "Same row",
  same_column: "Same col",
  relative_offset: "Offset",
};
const layersState = {
  open: false,
  query: "",
  selectedId: null,
  isolatedId: null,
};
let renamingBookmarkId = null;
let cameraAnim = null;
let reducedMotionOverride = null;
const MINIMAP_W = 224,
  MINIMAP_H = 154,
  MINIMAP_PAD = 10;
const minimapWrap = $("minimap-wrap"),
  minimapEl = $("minimap"),
  minimapSvg = $("minimap-svg"),
  minimapOverlays = $("minimap-overlays"),
  minimapToggle = $("minimap-toggle"),
  minimapClose = $("minimap-close"),
  minimapBadge = $("minimap-badge");
let minimapExpanded = null;
let minimapDrag = null;
let graph,
  original,
  savedEdges,
  drag,
  saving = false,
  conflict = false;
let snapPortTarget = null,
  blockedPortTarget = null;
const portPins = new Map();
const linkBadgeButtons = new Map();
let portsPopoverOpen = false,
  portsPopoverNodeId = null,
  portEditState = { editing: null, role: "Source", side: "Right" };
let pageNav = { back: [], forward: [], breadcrumbs: [] };
const pageViewports = new Map();
let pagesOpen = false;
let renamingPageId = null;
let linkPagePopoverOpen = false,
  linkPagePopoverNodeId = null;
let savedComponents = [];
let componentsOpen = false;
let componentPopoverOpen = false;
let componentPopoverNodeId = null;
let rolePopoverOpen = false;
let rolePopoverNodeId = null;
let renamingComponentId = null;
let pageBusy = false;
let breadcrumbsSignature = "";
let zoom = 1,
  tx = 0,
  ty = 0;
let semanticZoomMode = "auto";
let currentDetailTier = "detail";
const detailTierNames = {
  system: "System",
  service: "Service",
  detail: "Detail",
};
const detailModes = ["auto", "system", "service", "detail"];
let generation = 0,
  previewing = false,
  pending;
let previewWaiters = [];
const pendingReflowFrames = new Map();
let frameStyling = false,
  textStyling = false,
  frameChannel = "fill",
  frameControlsId = null,
  nextFrameId = 1;
let collapseStatus = null;
const searchState = { open: false, query: "", matches: [], active: -1 };
let searchHighlight = {
  active: false,
  matchedNodeIds: new Set(),
  matchedEdgeIds: new Set(),
  activeNodeId: null,
  activeEdgeId: null,
  matchedKey: "",
};
let searchLinesCache = null;
let searchRevealTarget = null;
const status = (message) => ($("status").textContent = message);
const image = (svg) =>
  `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
const rgb = (n) => `#${n.toString(16).padStart(6, "0")}`;
const isStroke = (kind) =>
  kind === "pencil" || kind === "arrow" || kind === "line";
const isLinkTool = (t) => t === "arrow" || t === "line";
const TEXT_FONTS = ["auto", "sans", "hand", "mono"];
const TEXT_SIZES = ["small", "medium", "large", "xlarge"];
const TEXT_ALIGNS = ["left", "center", "right"];
const DEFAULT_TEXT_STYLE = {
  font: "auto",
  size: "medium",
  align: "center",
  bold: false,
  italic: false,
};
function defaultTextStyle() {
  return { ...DEFAULT_TEXT_STYLE };
}
function normalizeTextStyle(raw) {
  const value = raw && typeof raw === "object" ? raw : {};
  return {
    font: TEXT_FONTS.includes(value.font) ? value.font : "auto",
    size: TEXT_SIZES.includes(value.size) ? value.size : "medium",
    align: TEXT_ALIGNS.includes(value.align) ? value.align : "center",
    bold: Boolean(value.bold),
    italic: Boolean(value.italic),
  };
}
function cloneTextStyle(raw) {
  return normalizeTextStyle(raw);
}
function sameTextStyle(a, b) {
  const left = normalizeTextStyle(a);
  const right = normalizeTextStyle(b);
  return (
    left.font === right.font &&
    left.size === right.size &&
    left.align === right.align &&
    left.bold === right.bold &&
    left.italic === right.italic
  );
}
function serializeTextStyle(raw) {
  const style = normalizeTextStyle(raw);
  const out = {};
  if (style.font !== "auto") out.font = style.font;
  if (style.size !== "medium") out.size = style.size;
  if (style.align !== "center") out.align = style.align;
  if (style.bold) out.bold = true;
  if (style.italic) out.italic = true;
  return out;
}
function defaultTextEditable(node) {
  if (!node) return false;
  const kind = String(node.kind ?? "");
  if (node.locked || node.hidden || node.userHidden) return false;
  if (isStroke(kind) || kind.startsWith("icon:") || node.asset) return false;
  return true;
}
function textFontFamily(font) {
  return (
    {
      auto: "system-ui, -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif",
      sans: "Inter, 'Helvetica Neue', Arial, sans-serif",
      hand: "'Bradley Hand', 'Segoe Print', 'Comic Sans MS', cursive",
      mono: "'SF Mono', ui-monospace, SFMono-Regular, Menlo, monospace",
    }[font] ??
    "system-ui, -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif"
  );
}
function textFontSize(size) {
  return { small: 13, medium: 16, large: 20, xlarge: 26 }[size] ?? 16;
}
const RICH_MAX_DEPTH = 16;
function richStartsContent(input, index) {
  if (index >= input.length) return false;
  return !/[\t\n\f\r ]/.test(input[index]);
}
function richPrecededByDots(input, index) {
  return index >= 2 && input.slice(index - 2, index) === "..";
}
function findRichClosing(input, from, marker, italic) {
  let index = from;
  while (index < input.length) {
    const ch = input[index];
    if (ch === "\\") {
      const next = input[index + 1];
      if (next === "*" || next === "`" || next === "\\") {
        index += 2;
        continue;
      }
    } else if (ch === "`") {
      const nextTick = input.indexOf("`", index + 1);
      if (nextTick > index + 1) {
        index = nextTick + 1;
        continue;
      }
      index += 1;
      continue;
    }
    if (input.startsWith(marker, index)) {
      const precededByNonSpace =
        index > 0 && !/[\t\n\f\r ]/.test(input[index - 1]);
      if (italic) {
        const nextStar = input[index + 1] === "*";
        const prevStar = index > 0 && input[index - 1] === "*";
        const prevDots = index >= 2 && input.slice(index - 2, index) === "..";
        if (precededByNonSpace && !nextStar && !prevStar && !prevDots)
          return index;
      } else if (precededByNonSpace) {
        return index;
      }
    }
    index += 1;
  }
  return null;
}
function pushRichSpan(out, text, style) {
  if (!text) return;
  const last = out[out.length - 1];
  if (
    last &&
    last.style.bold === style.bold &&
    last.style.italic === style.italic &&
    last.style.code === style.code
  ) {
    last.text += text;
    return;
  }
  out.push({ text, style: { ...style } });
}
function parseRichInto(input, base, depth, out) {
  if (!input) return;
  if (depth >= RICH_MAX_DEPTH) {
    pushRichSpan(out, input, base);
    return;
  }
  let index = 0;
  while (index < input.length) {
    const ch = input[index];
    if (ch === "\\") {
      const next = input[index + 1];
      if (next === "*" || next === "`" || next === "\\") {
        pushRichSpan(out, next, base);
        index += 2;
        continue;
      }
      pushRichSpan(out, "\\", base);
      index += 1;
      continue;
    }
    if (ch === "`") {
      const relative = input.indexOf("`", index + 1) - (index + 1);
      if (relative > 0) {
        const end = index + 1 + relative;
        pushRichSpan(out, input.slice(index + 1, end), { ...base, code: true });
        index = end + 1;
        continue;
      }
      pushRichSpan(out, "`", base);
      index += 1;
      continue;
    }
    if (ch === "*") {
      if (input.startsWith("***", index)) {
        if (richStartsContent(input, index + 3)) {
          const end = findRichClosing(input, index + 3, "***", false);
          if (end != null) {
            parseRichInto(
              input.slice(index + 3, end),
              { ...base, bold: true, italic: true },
              depth + 1,
              out,
            );
            index = end + 3;
            continue;
          }
        }
        pushRichSpan(out, "***", base);
        index += 3;
        continue;
      }
      if (input.startsWith("**", index)) {
        if (richStartsContent(input, index + 2)) {
          const end = findRichClosing(input, index + 2, "**", false);
          if (end != null) {
            parseRichInto(
              input.slice(index + 2, end),
              { ...base, bold: true },
              depth + 1,
              out,
            );
            index = end + 2;
            continue;
          }
        }
        pushRichSpan(out, "**", base);
        index += 2;
        continue;
      }
      if (
        !richPrecededByDots(input, index) &&
        richStartsContent(input, index + 1)
      ) {
        const end = findRichClosing(input, index + 1, "*", true);
        if (end != null) {
          parseRichInto(
            input.slice(index + 1, end),
            { ...base, italic: true },
            depth + 1,
            out,
          );
          index = end + 1;
          continue;
        }
      }
      pushRichSpan(out, "*", base);
      index += 1;
      continue;
    }
    pushRichSpan(out, ch, base);
    index += 1;
  }
}
function parseRichLine(line) {
  const spans = [];
  parseRichInto(line, { bold: false, italic: false, code: false }, 0, spans);
  return spans;
}
function stripRichMarkup(text) {
  return String(text ?? "")
    .split("\n")
    .map((line) =>
      parseRichLine(line)
        .map((span) => span.text)
        .join(""),
    )
    .join("\n");
}
const strokeLabels = {
  pencil: "Pencil stroke",
  arrow: "Loose arrow",
  line: "Loose line",
};
const defaultPaperPalette = {
  theme: { bg: 0xf8fafc, major: 0xcbd5e1, minor: 0xe2e8f0 },
  warm: { bg: 0xf6ecd8, major: 0xd0bfa3, minor: 0xe5dac4 },
  cool: { bg: 0xecf3fb, major: 0xb6cce4, minor: 0xd4e2f2 },
};
const VISUAL_STYLE_IDS = [
  "clean",
  "pencil",
  "marker",
  "notebook",
  "blueprint",
  "architectural",
  "comic",
];
const DEFAULT_VISUAL_STYLES = [
  {
    id: "clean",
    label: "Clean",
    summary: "Crisp vector lines with soft shadows",
  },
  {
    id: "pencil",
    label: "Pencil",
    summary: "Warm paper with graphite sketch lines",
  },
  {
    id: "marker",
    label: "Marker",
    summary: "Bright fills with bold marker outlines",
  },
  {
    id: "notebook",
    label: "Notebook",
    summary: "Ruled cream paper with a margin line",
  },
  {
    id: "blueprint",
    label: "Blueprint",
    summary: "Cobalt drafting sheet with cyan ink",
  },
  {
    id: "architectural",
    label: "Architectural",
    summary: "Vellum grid with fine drafting lines",
  },
  {
    id: "comic",
    label: "Comic",
    summary: "Halftone pop with heavy ink outlines",
  },
];
const DEFAULT_STYLE_CANVASES = {
  clean: {
    theme: {
      bg: "#f8fafc",
      major: "#cbd5e1",
      minor: "#e2e8f0",
      pattern: "dots",
      marginRule: null,
      darkSurface: false,
    },
    warm: {
      bg: "#f6ecd8",
      major: "#d0bfa3",
      minor: "#e5dac4",
      pattern: "dots",
      marginRule: null,
      darkSurface: false,
    },
    cool: {
      bg: "#ecf3fb",
      major: "#b6cce4",
      minor: "#d4e2f2",
      pattern: "dots",
      marginRule: null,
      darkSurface: false,
    },
  },
  pencil: {
    theme: {
      bg: "#f7f4ec",
      major: "#cbc3b2",
      minor: "#ded8ca",
      pattern: "dots",
      marginRule: null,
      darkSurface: false,
    },
  },
  marker: {
    theme: {
      bg: "#fcfcfd",
      major: "#d0d6e0",
      minor: "#e3e7ee",
      pattern: "dots",
      marginRule: null,
      darkSurface: false,
    },
  },
  notebook: {
    theme: {
      bg: "#fbf7ea",
      major: "#b9d3ea",
      minor: "#d9e7f3",
      pattern: "ruled",
      marginRule: { x: 40, color: "#e5989b" },
      darkSurface: false,
    },
  },
  blueprint: {
    theme: {
      bg: "#0d3660",
      major: "#2c6ca8",
      minor: "#1a4d7f",
      pattern: "cross",
      marginRule: null,
      darkSurface: true,
    },
    warm: {
      bg: "#103557",
      major: "#326a99",
      minor: "#1d4d75",
      pattern: "cross",
      marginRule: null,
      darkSurface: true,
    },
    cool: {
      bg: "#092c54",
      major: "#2462a1",
      minor: "#144375",
      pattern: "cross",
      marginRule: null,
      darkSurface: true,
    },
  },
  architectural: {
    theme: {
      bg: "#f4f2ec",
      major: "#c2c0b6",
      minor: "#dcdad2",
      pattern: "cross",
      marginRule: null,
      darkSurface: false,
    },
  },
  comic: {
    theme: {
      bg: "#fffbec",
      major: "#e3d5b2",
      minor: "#f0e7cf",
      pattern: "dots",
      marginRule: null,
      darkSurface: false,
    },
  },
};
function normalizeVisualStyle(value) {
  return VISUAL_STYLE_IDS.includes(value) ? value : "clean";
}
function visualStyles() {
  const served = Array.isArray(graph?.styles) ? graph.styles : [];
  return VISUAL_STYLE_IDS.map((id) => {
    const fallback =
      DEFAULT_VISUAL_STYLES.find((item) => item.id === id) ??
      DEFAULT_VISUAL_STYLES[0];
    const match = served.find((item) => item && item.id === id);
    return {
      id,
      label: match?.label || fallback.label,
      summary: match?.summary || fallback.summary,
    };
  });
}
function normalizeSemanticRole(value) {
  return typeof value === "string" &&
    DEFAULT_SEMANTIC_ROLES.some((role) => role.id === value)
    ? value
    : null;
}
function semanticRoles() {
  const served = Array.isArray(graph?.semanticRoles) ? graph.semanticRoles : [];
  if (!served.length) return DEFAULT_SEMANTIC_ROLES;
  return DEFAULT_SEMANTIC_ROLES.map((role) => {
    const match = served.find((item) => item && item.id === role.id);
    return match
      ? {
          id: role.id,
          label: match.label || role.label,
          tag: match.tag || role.tag,
        }
      : role;
  });
}
function designSystemPresets() {
  const served = Array.isArray(graph?.designSystemPresets)
    ? graph.designSystemPresets
    : [];
  if (!served.length) return DEFAULT_DESIGN_SYSTEM_PRESETS;
  return DEFAULT_DESIGN_SYSTEM_PRESETS.map((fallback) => {
    const match = served.find((item) => item && item.id === fallback.id);
    if (!match) return fallback;
    const tokens = { ...fallback.tokens };
    if (match.tokens && typeof match.tokens === "object") {
      for (const role of DEFAULT_SEMANTIC_ROLES) {
        if (match.tokens[role.id])
          tokens[role.id] = normalizeRoleToken(match.tokens[role.id]);
      }
    }
    return {
      id: fallback.id,
      label: match.label || fallback.label,
      summary: match.summary || fallback.summary,
      tokens,
    };
  });
}
function presetDefaultToken(presetId, roleId) {
  const preset =
    DEFAULT_DESIGN_SYSTEM_PRESETS.find((item) => item.id === presetId) ??
    DEFAULT_DESIGN_SYSTEM_PRESETS[0];
  return {
    ...(preset.tokens[roleId] ??
      DEFAULT_DESIGN_SYSTEM_PRESETS[0].tokens[roleId]),
  };
}
function normalizeHexInt(value, fallback) {
  const number = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(number)) return fallback;
  const integer = Math.round(number);
  return integer >= 0 && integer <= 0xffffff ? integer : fallback;
}
function normalizeRoleToken(raw) {
  const source = raw && typeof raw === "object" ? raw : {};
  let radius = null;
  if (
    source.radius !== null &&
    source.radius !== undefined &&
    source.radius !== ""
  ) {
    const value = Number(source.radius);
    if (Number.isFinite(value))
      radius = Math.max(0, Math.min(32, Math.round(value)));
  }
  let strokeWidth = null;
  if (
    source.stroke_width !== null &&
    source.stroke_width !== undefined &&
    source.stroke_width !== ""
  ) {
    const value = Number(source.stroke_width);
    if (Number.isFinite(value))
      strokeWidth = Math.max(1, Math.min(8, Math.round(value)));
  }
  return {
    fill: normalizeHexInt(source.fill, 0xffffff),
    stroke: normalizeHexInt(source.stroke, 0x334155),
    font: DS_ROLE_FONTS.includes(source.font) ? source.font : "auto",
    radius,
    stroke_width: strokeWidth,
  };
}
function sameRoleToken(a, b) {
  const left = normalizeRoleToken(a);
  const right = normalizeRoleToken(b);
  return (
    left.fill === right.fill &&
    left.stroke === right.stroke &&
    left.font === right.font &&
    left.radius === right.radius &&
    left.stroke_width === right.stroke_width
  );
}
function normalizeDesignSystem(raw) {
  const source = raw && typeof raw === "object" ? raw : {};
  const presetIds = DEFAULT_DESIGN_SYSTEM_PRESETS.map((preset) => preset.id);
  const preset = presetIds.includes(source.preset) ? source.preset : "default";
  const rawName = typeof source.name === "string" ? source.name.trim() : "";
  const name = Array.from(rawName)
    .filter((char) => !/[\u0000-\u001f\u007f-\u009f]/.test(char))
    .slice(0, MAX_DESIGN_SYSTEM_NAME_LEN)
    .join("");
  const overrides = {};
  const sourceOverrides =
    source.overrides &&
    typeof source.overrides === "object" &&
    !Array.isArray(source.overrides)
      ? source.overrides
      : {};
  for (const role of DEFAULT_SEMANTIC_ROLES) {
    if (!Object.hasOwn(sourceOverrides, role.id)) continue;
    const token = normalizeRoleToken(sourceOverrides[role.id]);
    if (!sameRoleToken(token, presetDefaultToken(preset, role.id)))
      overrides[role.id] = token;
  }
  return { preset, name, overrides };
}
function cloneDesignSystem(ds) {
  const norm = normalizeDesignSystem(ds);
  const overrides = {};
  for (const [roleId, token] of Object.entries(norm.overrides))
    overrides[roleId] = { ...token };
  return { preset: norm.preset, name: norm.name, overrides };
}
function sameDesignSystem(a, b) {
  return (
    JSON.stringify(cloneDesignSystem(a)) ===
    JSON.stringify(cloneDesignSystem(b))
  );
}
function isDefaultDesignSystem(ds) {
  const norm = normalizeDesignSystem(ds);
  return (
    norm.preset === "default" &&
    norm.name === "" &&
    Object.keys(norm.overrides).length === 0
  );
}
function serializeRoleToken(token) {
  const norm = normalizeRoleToken(token);
  const out = { fill: norm.fill, stroke: norm.stroke };
  if (norm.font !== "auto") out.font = norm.font;
  if (norm.radius !== null) out.radius = norm.radius;
  if (norm.stroke_width !== null) out.stroke_width = norm.stroke_width;
  return out;
}
function serializeDesignSystem(ds) {
  const norm = normalizeDesignSystem(ds);
  const out = {};
  if (norm.preset !== "default") out.preset = norm.preset;
  if (norm.name) out.name = norm.name;
  const roles = DEFAULT_SEMANTIC_ROLES.map((role) => role.id).filter(
    (roleId) => norm.overrides[roleId],
  );
  if (roles.length) {
    out.overrides = {};
    for (const roleId of roles)
      out.overrides[roleId] = serializeRoleToken(norm.overrides[roleId]);
  }
  return out;
}
function resolvedDesignToken(ds, roleId) {
  const norm = normalizeDesignSystem(ds);
  if (norm.overrides[roleId]) return { ...norm.overrides[roleId] };
  return presetDefaultToken(norm.preset, roleId);
}
function designSystemDisplayName(ds) {
  const norm = normalizeDesignSystem(ds);
  if (norm.name) return norm.name;
  if (isDefaultDesignSystem(norm)) return "Default";
  const preset =
    DEFAULT_DESIGN_SYSTEM_PRESETS.find((item) => item.id === norm.preset) ??
    DEFAULT_DESIGN_SYSTEM_PRESETS[0];
  const count = Object.keys(norm.overrides).length;
  return count ? `${preset.label} · ${count} custom` : preset.label;
}
function parseDesignSystemJson(raw) {
  const text = String(raw ?? "").trim();
  if (!text) return { error: "Paste design tokens JSON to import" };
  let data;
  try {
    data = JSON.parse(text);
  } catch (e) {
    return { error: `Invalid JSON: ${e.message}` };
  }
  if (!data || typeof data !== "object" || Array.isArray(data))
    return { error: "Design system JSON must be an object" };
  const allowedKeys = ["preset", "name", "overrides"];
  for (const key of Object.keys(data)) {
    if (!allowedKeys.includes(key))
      return { error: `Unknown design system field: ${key}` };
  }
  const presetIds = DEFAULT_DESIGN_SYSTEM_PRESETS.map((preset) => preset.id);
  const result = { preset: "default", name: "", overrides: {} };
  if (Object.hasOwn(data, "preset")) {
    if (typeof data.preset !== "string" || !presetIds.includes(data.preset))
      return { error: "Unknown design system preset" };
    result.preset = data.preset;
  }
  if (Object.hasOwn(data, "name")) {
    if (typeof data.name !== "string")
      return { error: "Design system name must be a string" };
    if (/[\u0000-\u001f\u007f-\u009f]/.test(data.name))
      return { error: "Design system name cannot contain control characters" };
    const trimmed = data.name.trim();
    if (Array.from(trimmed).length > MAX_DESIGN_SYSTEM_NAME_LEN)
      return {
        error: `Design system name must be ${MAX_DESIGN_SYSTEM_NAME_LEN} characters or fewer`,
      };
    result.name = trimmed;
  }
  if (Object.hasOwn(data, "overrides")) {
    const rawOverrides = data.overrides;
    if (
      !rawOverrides ||
      typeof rawOverrides !== "object" ||
      Array.isArray(rawOverrides)
    )
      return { error: "Overrides must be an object keyed by semantic role" };
    const roleIds = DEFAULT_SEMANTIC_ROLES.map((role) => role.id);
    const tokenKeys = ["fill", "stroke", "font", "radius", "stroke_width"];
    const isHexInt = (value) =>
      typeof value === "number" &&
      Number.isInteger(value) &&
      value >= 0 &&
      value <= 0xffffff;
    for (const [roleId, rawToken] of Object.entries(rawOverrides)) {
      if (!roleIds.includes(roleId))
        return { error: `Unknown semantic role: ${roleId}` };
      if (!rawToken || typeof rawToken !== "object" || Array.isArray(rawToken))
        return { error: `Token for ${roleId} must be an object` };
      for (const key of Object.keys(rawToken)) {
        if (!tokenKeys.includes(key))
          return { error: `Unknown token field for ${roleId}: ${key}` };
      }
      if (!isHexInt(rawToken.fill) || !isHexInt(rawToken.stroke))
        return {
          error: `Fill and stroke for ${roleId} must be integers from 0 to 16777215`,
        };
      const token = {
        fill: rawToken.fill,
        stroke: rawToken.stroke,
        font: "auto",
        radius: null,
        stroke_width: null,
      };
      if (Object.hasOwn(rawToken, "font")) {
        if (!DS_ROLE_FONTS.includes(rawToken.font))
          return { error: `Invalid font for ${roleId}` };
        token.font = rawToken.font;
      }
      if (Object.hasOwn(rawToken, "radius") && rawToken.radius !== null) {
        if (
          typeof rawToken.radius !== "number" ||
          !Number.isInteger(rawToken.radius) ||
          rawToken.radius < 0 ||
          rawToken.radius > 32
        )
          return { error: `Radius for ${roleId} must be 0 to 32 or null` };
        token.radius = rawToken.radius;
      }
      if (
        Object.hasOwn(rawToken, "stroke_width") &&
        rawToken.stroke_width !== null
      ) {
        if (
          typeof rawToken.stroke_width !== "number" ||
          !Number.isInteger(rawToken.stroke_width) ||
          rawToken.stroke_width < 1 ||
          rawToken.stroke_width > 8
        )
          return {
            error: `Stroke width for ${roleId} must be 1 to 8 or null`,
          };
        token.stroke_width = rawToken.stroke_width;
      }
      result.overrides[roleId] = token;
    }
  }
  return { designSystem: normalizeDesignSystem(result) };
}
function cssColor(value, fallback = "#f8fafc") {
  if (typeof value === "number" && Number.isFinite(value)) return rgb(value);
  if (typeof value === "string" && value.trim()) return value.trim();
  return fallback;
}
function blendRgb(a, b, t) {
  const k = Math.max(0, Math.min(1, t));
  const mix = (shift) => {
    const from = (a >> shift) & 0xff;
    const to = (b >> shift) & 0xff;
    return Math.max(0, Math.min(255, Math.round(from + (to - from) * k)));
  };
  return (mix(16) << 16) | (mix(8) << 8) | mix(0);
}
function adaptiveGridStep(z) {
  const base = graph?.gridBase ?? 20;
  const clamped =
    Number.isFinite(z) && z > 0 ? Math.min(1000, Math.max(0.001, z)) : 1;
  const level = Math.ceil(-Math.log2(clamped));
  const worldMajor = base * 2 ** level;
  const screenMajor = worldMajor * clamped;
  const screenMinor = screenMajor * 0.5;
  const minorAlpha = Math.max(0, Math.min(1, (screenMajor - 22) / 18)) * 0.55;
  return { worldMajor, screenMajor, screenMinor, minorAlpha };
}
function paperColors(tone) {
  return (
    graph?.paperPalette?.[tone] ??
    defaultPaperPalette[tone] ??
    defaultPaperPalette.theme
  );
}
function styleCanvasFallback(style, tone) {
  const canvases =
    DEFAULT_STYLE_CANVASES[style] ?? DEFAULT_STYLE_CANVASES.clean;
  return canvases[tone] ?? canvases.theme;
}
function resolveCanvasStyle() {
  const style = normalizeVisualStyle(graph?.style);
  const paper = graph?.paper ?? { pattern: "dots", tone: "theme" };
  const tone =
    paper.tone === "warm" || paper.tone === "cool" ? paper.tone : "theme";
  const fallback = styleCanvasFallback(style, tone);
  const served = graph?.styleCanvases?.[style]?.[tone];
  let resolved = { ...fallback, ...(served ?? {}) };
  if (style === "clean") {
    const colors = paperColors(tone);
    resolved = {
      ...resolved,
      bg: cssColor(colors.bg),
      major: cssColor(colors.major),
      minor: cssColor(colors.minor),
      pattern: "dots",
      marginRule: null,
      darkSurface: false,
    };
  } else if (style !== "blueprint" && tone !== "theme") {
    const baseServed = graph?.styleCanvases?.[style]?.theme;
    const base = {
      ...styleCanvasFallback(style, "theme"),
      ...(baseServed ?? {}),
    };
    const colors = paperColors(tone);
    resolved = {
      ...resolved,
      bg: cssColor(colors.bg),
      major: cssColor(colors.major),
      minor: cssColor(colors.minor),
      pattern: base.pattern ?? resolved.pattern,
      marginRule: base.marginRule ?? resolved.marginRule,
      darkSurface: Boolean(base.darkSurface),
    };
  }
  const pattern = paper.pattern ?? "dots";
  if (pattern !== "dots") {
    resolved.pattern = pattern === "lines" ? "cross" : "plain";
    if (resolved.pattern !== "ruled") resolved.marginRule = null;
  }
  const marginRule =
    resolved.marginRule &&
    typeof resolved.marginRule === "object" &&
    Number.isFinite(Number(resolved.marginRule.x))
      ? resolved.marginRule
      : null;
  return {
    bg: cssColor(resolved.bg),
    major: cssColor(resolved.major),
    minor: cssColor(resolved.minor),
    pattern: resolved.pattern ?? "dots",
    marginRule,
    darkSurface: Boolean(resolved.darkSurface),
  };
}
function applyGrid() {
  const paper = graph?.paper ?? { pattern: "dots", tone: "theme" };
  const resolved = resolveCanvasStyle();
  const bg = resolved.bg;
  const majorHex = resolved.major;
  const minorHex = resolved.minor;
  canvas.style.backgroundColor = bg;
  canvas.dataset.paperPattern = paper.pattern;
  canvas.dataset.paperTone = paper.tone;
  canvas.dataset.visualStyle = normalizeVisualStyle(graph?.style);
  document.body.dataset.darkCanvas = resolved.darkSurface ? "1" : "0";
  document.body.classList.toggle("canvas-dark", Boolean(resolved.darkSurface));
  if (resolved.pattern === "plain") {
    canvas.style.backgroundImage = "none";
    canvas.style.backgroundSize = "";
    canvas.style.backgroundPosition = "";
    canvas.style.backgroundRepeat = "";
    return;
  }
  const step = adaptiveGridStep(zoom);
  const s = step.screenMajor;
  const m = step.screenMinor;
  const ox = ((tx % s) + s) % s;
  const oy = ((ty % s) + s) % s;
  const drawMinor = step.minorAlpha > 0.01;
  let images = [];
  let sizes = [];
  let positions = [];
  let repeats = [];
  if (resolved.pattern === "ruled") {
    if (resolved.marginRule) {
      const marginX = Number(resolved.marginRule.x) || 0;
      const marginColor = cssColor(resolved.marginRule.color, "#e5989b");
      images.push(
        `linear-gradient(to right, ${marginColor} 1.5px, transparent 1.5px)`,
      );
      sizes.push("2px 100%");
      positions.push(`${tx + marginX * zoom}px 0px`);
      repeats.push("no-repeat");
    }
    images.push(`linear-gradient(to bottom, ${majorHex} 1px, transparent 1px)`);
    sizes.push(`100% ${s}px`);
    positions.push(`0px ${oy}px`);
    repeats.push("repeat");
  } else if (resolved.pattern === "dots") {
    images = [
      `radial-gradient(circle, ${majorHex} 1.15px, transparent 1.25px)`,
    ];
    sizes = [`${s}px ${s}px`];
    positions = [`${ox - s / 2}px ${oy - s / 2}px`];
    repeats = ["repeat"];
    if (drawMinor) {
      images.push(
        `radial-gradient(circle, ${minorHex} 0.85px, transparent 0.95px)`,
      );
      sizes.push(`${m}px ${m}px`);
      positions.push(`${ox - m / 2}px ${oy - m / 2}px`);
      repeats.push("repeat");
    }
  } else {
    images = [
      `linear-gradient(to right, ${majorHex} 1px, transparent 1px)`,
      `linear-gradient(to bottom, ${majorHex} 1px, transparent 1px)`,
    ];
    sizes = [`${s}px ${s}px`, `${s}px ${s}px`];
    positions = [`${ox}px ${oy}px`, `${ox}px ${oy}px`];
    repeats = ["repeat", "repeat"];
    if (drawMinor) {
      images.push(
        `linear-gradient(to right, ${minorHex} 1px, transparent 1px)`,
        `linear-gradient(to bottom, ${minorHex} 1px, transparent 1px)`,
      );
      sizes.push(`${m}px ${m}px`, `${m}px ${m}px`);
      positions.push(`${ox}px ${oy}px`, `${ox}px ${oy}px`);
      repeats.push("repeat", "repeat");
    }
  }
  canvas.style.backgroundImage = images.join(", ");
  canvas.style.backgroundSize = sizes.join(", ");
  canvas.style.backgroundPosition = positions.join(", ");
  canvas.style.backgroundRepeat = repeats.join(", ");
}
function renderStyleMenu() {
  if (!styleList) return;
  const active = normalizeVisualStyle(graph?.style);
  styleList.replaceChildren();
  for (const item of visualStyles()) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "style-item";
    button.dataset.style = item.id;
    button.setAttribute("aria-pressed", String(item.id === active));
    const swatch = document.createElement("span");
    swatch.className = "style-swatch";
    swatch.dataset.style = item.id;
    swatch.setAttribute("aria-hidden", "true");
    const copy = document.createElement("span");
    copy.className = "style-copy";
    const name = document.createElement("span");
    name.className = "style-name";
    name.textContent = item.label;
    const summary = document.createElement("span");
    summary.className = "style-summary";
    summary.textContent = item.summary;
    copy.append(name, summary);
    button.append(swatch, copy);
    button.onclick = () => {
      setStyleMenu(false, true);
      setVisualStyle(item.id);
    };
    styleList.append(button);
  }
}
function renderDsSwatches(container, values, active, label, locked, key) {
  if (!container) return;
  if (container.dataset.built !== "true") {
    container.dataset.built = "true";
    container.replaceChildren();
    for (const value of values) {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "ds-swatch";
      button.dataset.value = String(value);
      button.style.setProperty("--swatch", rgb(value));
      button.onclick = () =>
        patchDesignSystemRoleToken(dsRoleTab, { [key]: value });
      container.append(button);
    }
  }
  for (const button of container.children) {
    const value = Number(button.dataset.value);
    const hex = rgb(value).toUpperCase();
    button.disabled = locked;
    button.setAttribute("aria-pressed", String(value === active));
    button.setAttribute("aria-label", `${label}: ${hex}`);
    button.title = `${label}: ${hex}`;
  }
}
function dsRadiusOptions(active) {
  const values = [...DS_RADIUS_VALUES];
  if (active !== null && !values.includes(active)) {
    values.push(active);
    values.sort((a, b) => (a === null ? -1 : b === null ? 1 : a - b));
  }
  return values.map((value) => ({
    value,
    label: value === null ? "Auto" : String(value),
  }));
}
function renderDsSeg(container, options, active, label, locked, onSelect) {
  if (!container) return;
  const signature = options.map((option) => option.label).join("|");
  if (container.dataset.built !== signature) {
    container.dataset.built = signature;
    container.replaceChildren();
    for (const option of options) {
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = option.label;
      button.onclick = () => onSelect(option.value);
      container.append(button);
    }
  }
  options.forEach((option, index) => {
    const button = container.children[index];
    if (!button) return;
    button.disabled = locked;
    button.setAttribute("aria-pressed", String(option.value === active));
    button.setAttribute("aria-label", `${label}: ${option.label}`);
    button.title = `${label}: ${option.label}`;
  });
}
function renderDesignSystemMenu() {
  if (!dsPresets || !graph) return;
  const ds = normalizeDesignSystem(graph.designSystem);
  graph.designSystem = ds;
  const locked = saving || conflict || Boolean(drag);
  const custom = !isDefaultDesignSystem(ds);
  if (dsActiveBadge) {
    const badge = designSystemDisplayName(ds);
    dsActiveBadge.textContent = badge;
    dsActiveBadge.title = badge;
    dsActiveBadge.classList.toggle("custom", custom);
  }
  dsPresets.replaceChildren();
  for (const preset of designSystemPresets()) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "ds-preset-btn";
    button.dataset.preset = preset.id;
    button.setAttribute("aria-pressed", String(preset.id === ds.preset));
    button.disabled = locked;
    const dots = document.createElement("span");
    dots.className = "ds-dots";
    dots.setAttribute("aria-hidden", "true");
    for (const roleId of DS_PRESET_DOT_ROLES) {
      const token =
        preset.tokens[roleId] ?? presetDefaultToken(preset.id, roleId);
      const dot = document.createElement("span");
      dot.className = "ds-dot";
      dot.style.setProperty("--role-fill", rgb(token.fill));
      dot.style.setProperty("--role-stroke", rgb(token.stroke));
      dots.append(dot);
    }
    const copy = document.createElement("span");
    copy.className = "ds-preset-copy";
    const name = document.createElement("span");
    name.className = "ds-preset-name";
    name.textContent = preset.label;
    const summary = document.createElement("span");
    summary.className = "ds-preset-summary";
    summary.textContent = preset.summary;
    copy.append(name, summary);
    button.append(dots, copy);
    button.onclick = () => setDesignSystemPreset(preset.id);
    dsPresets.append(button);
  }
  const overrideCount = Object.keys(ds.overrides).length;
  if (dsReset) {
    dsReset.hidden = overrideCount === 0;
    dsReset.disabled = locked;
  }
  if (dsRoleTabs) {
    if (!DEFAULT_SEMANTIC_ROLES.some((role) => role.id === dsRoleTab))
      dsRoleTab = DEFAULT_SEMANTIC_ROLES[0].id;
    dsRoleTabs.replaceChildren();
    for (const role of semanticRoles()) {
      const token = resolvedDesignToken(ds, role.id);
      const button = document.createElement("button");
      button.type = "button";
      button.className = "ds-role-tab";
      button.dataset.role = role.id;
      button.setAttribute("aria-pressed", String(role.id === dsRoleTab));
      button.title = role.label;
      const dot = document.createElement("span");
      dot.className = "role-dot";
      dot.setAttribute("aria-hidden", "true");
      dot.style.setProperty("--role-fill", rgb(token.fill));
      dot.style.setProperty("--role-stroke", rgb(token.stroke));
      const label = document.createElement("span");
      label.textContent = role.label;
      button.append(dot, label);
      button.onclick = () => {
        dsRoleTab = role.id;
        renderDesignSystemMenu();
      };
      dsRoleTabs.append(button);
    }
  }
  const token = resolvedDesignToken(ds, dsRoleTab);
  const overridden = Object.hasOwn(ds.overrides, dsRoleTab);
  if (dsTokenEditor) {
    dsTokenEditor.dataset.role = dsRoleTab;
    dsTokenEditor.classList.toggle("overridden", overridden);
    dsTokenEditor.title = overridden
      ? "Custom role token"
      : "Preset role token";
  }
  renderDsSwatches(
    dsFillSwatches,
    DS_FILL_SWATCHES,
    token.fill,
    "Fill",
    locked,
    "fill",
  );
  renderDsSwatches(
    dsStrokeSwatches,
    DS_STROKE_SWATCHES,
    token.stroke,
    "Stroke",
    locked,
    "stroke",
  );
  renderDsSeg(dsFontSeg, DS_FONT_OPTIONS, token.font, "Font", locked, (value) =>
    patchDesignSystemRoleToken(dsRoleTab, { font: value }),
  );
  renderDsSeg(
    dsRadiusSeg,
    dsRadiusOptions(token.radius),
    token.radius,
    "Radius",
    locked,
    (value) => patchDesignSystemRoleToken(dsRoleTab, { radius: value }),
  );
  for (const button of [
    dsCopyJson,
    dsImportToggle,
    dsImportApply,
    dsImportCancel,
  ])
    if (button) button.disabled = locked;
  if (dsImportBox) dsImportBox.hidden = !dsImportOpen;
  if (dsImportToggle)
    dsImportToggle.setAttribute("aria-expanded", String(dsImportOpen));
}
function syncStyleControls() {
  if (!styleWrap) return;
  const supported = Boolean(graph?.shapes);
  styleWrap.hidden = !supported;
  if (!supported) {
    setStyleMenu(false);
    return;
  }
  const active = normalizeVisualStyle(graph.style);
  graph.style = active;
  graph.designSystem = normalizeDesignSystem(graph.designSystem);
  const meta =
    visualStyles().find((item) => item.id === active) ??
    DEFAULT_VISUAL_STYLES[0];
  const dsCustom = !isDefaultDesignSystem(graph.designSystem);
  styleLabel.textContent =
    active === "clean" ? (dsCustom ? "Tokens" : "Style") : meta.label;
  styleBtn.classList.toggle("active", active !== "clean" || dsCustom);
  styleBtn.title =
    active === "clean"
      ? dsCustom
        ? `Design tokens: ${designSystemDisplayName(graph.designSystem)} (Shift+D)`
        : "Visual style (Shift+Y)"
      : `Visual style: ${meta.label} (Shift+Y)`;
  const locked = saving || conflict || Boolean(drag);
  styleBtn.disabled = locked;
  if (locked) setStyleMenu(false);
  for (const button of styleList.querySelectorAll(".style-item")) {
    button.disabled = locked;
    button.setAttribute(
      "aria-pressed",
      String(button.dataset.style === active),
    );
  }
}
function setStyleTab(tab) {
  styleTab = tab === "tokens" ? "tokens" : "medium";
  const medium = styleTab === "medium";
  if (styleTabMedium) {
    styleTabMedium.setAttribute("aria-selected", String(medium));
    styleTabMedium.tabIndex = medium ? 0 : -1;
  }
  if (styleTabTokens) {
    styleTabTokens.setAttribute("aria-selected", String(!medium));
    styleTabTokens.tabIndex = medium ? -1 : 0;
  }
  if (stylePaneMedium) stylePaneMedium.hidden = !medium;
  if (stylePaneTokens) stylePaneTokens.hidden = medium;
  if (!medium) renderDesignSystemMenu();
}
function setStyleMenu(open, refocus = false) {
  const next = Boolean(open && graph?.shapes && !saving && !conflict && !drag);
  if (!next && !styleOpen) {
    styleMenu.hidden = true;
    styleBtn.setAttribute("aria-expanded", "false");
    return;
  }
  if (next) {
    setHistoryMenu(false);
    if (layoutOpen || layoutPreview || layoutPending) cancelLayoutPreview();
    setPaperMenu(false);
    if (viewsOpen) setViewsMenu(false);
    if (pagesOpen) setPagesMenu(false);
    if (presentOpen) setPresentMenu(false);
    if (layersState.open) setLayersPanel(false);
    if (linkPagePopoverOpen) setLinkPagePopover(false);
    if (portsPopoverOpen) setPortsPopover(false);
    if (componentPopoverOpen) closeComponentPopover();
    if (componentsOpen) setComponentsMenu(false);
    closeRolePopover();
    closeSlash(false);
  }
  styleOpen = next;
  styleMenu.hidden = !styleOpen;
  styleBtn.setAttribute("aria-expanded", String(styleOpen));
  if (styleOpen) {
    setStyleTab(styleTab);
    renderStyleMenu();
    renderDesignSystemMenu();
    for (const button of styleList.querySelectorAll(".style-item"))
      button.disabled = saving || conflict || Boolean(drag) || !graph?.shapes;
  } else {
    if (document.activeElement && styleMenu.contains(document.activeElement))
      document.activeElement.blur?.();
    if (refocus && graph) canvas.focus({ preventScroll: true });
  }
}
function openStyleTokens() {
  if (!graph?.shapes || saving || conflict || drag) return;
  if (styleOpen && styleTab === "tokens") {
    setStyleMenu(false, true);
    return;
  }
  setStyleTab("tokens");
  setStyleMenu(true);
  if (styleOpen) {
    renderDesignSystemMenu();
    styleTabTokens?.focus({ preventScroll: true });
  }
}
function setVisualStyle(next) {
  if (!graph?.shapes || saving || drag || conflict) return;
  const style = normalizeVisualStyle(next);
  if (style === normalizeVisualStyle(graph.style)) return;
  undo.push({ style: normalizeVisualStyle(graph.style) });
  redo.length = 0;
  graph.style = style;
  applyGrid();
  syncStyleControls();
  controls();
  preview();
}
function cycleVisualStyle() {
  if (!graph?.shapes || saving || conflict || drag) return;
  const current = normalizeVisualStyle(graph.style);
  const index = VISUAL_STYLE_IDS.indexOf(current);
  const next = VISUAL_STYLE_IDS[(index + 1) % VISUAL_STYLE_IDS.length];
  setVisualStyle(next);
}
function setDesignSystem(next) {
  if (!graph || saving || drag || conflict) return false;
  const normalized = normalizeDesignSystem(next);
  if (sameDesignSystem(graph.designSystem, normalized)) {
    renderDesignSystemMenu();
    syncStyleControls();
    return false;
  }
  undo.push({ designSystem: cloneDesignSystem(graph.designSystem) });
  redo.length = 0;
  graph.designSystem = normalized;
  renderDesignSystemMenu();
  syncStyleControls();
  controls();
  preview();
  return true;
}
function setDesignSystemPreset(presetId) {
  if (
    typeof presetId !== "string" ||
    !DEFAULT_DESIGN_SYSTEM_PRESETS.some((preset) => preset.id === presetId)
  )
    return false;
  return setDesignSystem({ preset: presetId, name: "", overrides: {} });
}
function patchDesignSystemRoleToken(roleId, patch) {
  if (!graph || saving || drag || conflict) return false;
  if (!DEFAULT_SEMANTIC_ROLES.some((role) => role.id === roleId)) return false;
  const current = normalizeDesignSystem(graph.designSystem);
  const resolved = resolvedDesignToken(current, roleId);
  const updated = normalizeRoleToken({ ...resolved, ...patch });
  if (sameRoleToken(updated, resolved)) {
    renderDesignSystemMenu();
    return false;
  }
  const overrides = {};
  for (const [id, token] of Object.entries(current.overrides))
    overrides[id] = { ...token };
  if (sameRoleToken(updated, presetDefaultToken(current.preset, roleId)))
    delete overrides[roleId];
  else overrides[roleId] = updated;
  return setDesignSystem({ ...current, overrides });
}
function resetDesignSystemOverrides() {
  const current = normalizeDesignSystem(graph?.designSystem);
  if (!Object.keys(current.overrides).length) {
    renderDesignSystemMenu();
    return false;
  }
  return setDesignSystem({ ...current, overrides: {} });
}
function copyDesignSystemJson() {
  const text = JSON.stringify(
    serializeDesignSystem(graph?.designSystem ?? {}),
    null,
    2,
  );
  const fallback = () => {
    const field = document.createElement("textarea");
    field.value = text;
    field.setAttribute("readonly", "");
    field.style.position = "fixed";
    field.style.opacity = "0";
    field.style.pointerEvents = "none";
    document.body.append(field);
    field.select();
    try {
      document.execCommand("copy");
    } catch {
      // Clipboard access can be unavailable in embedded browsers.
    }
    field.remove();
  };
  try {
    const pending = navigator.clipboard?.writeText?.(text);
    if (pending?.catch) pending.catch(fallback);
    else if (!navigator.clipboard?.writeText) fallback();
  } catch {
    fallback();
  }
  status("Copied design tokens JSON");
  return text;
}
function showImportError(message) {
  if (dsImportError) {
    dsImportError.textContent = message;
    dsImportError.hidden = !message;
  }
  if (!dsImportInput) return;
  if (message) dsImportInput.setAttribute("aria-invalid", "true");
  else dsImportInput.removeAttribute("aria-invalid");
}
function setImportBoxOpen(open, focusField = true) {
  dsImportOpen = Boolean(open);
  if (dsImportBox) dsImportBox.hidden = !dsImportOpen;
  if (dsImportToggle)
    dsImportToggle.setAttribute("aria-expanded", String(dsImportOpen));
  showImportError("");
  if (dsImportOpen && focusField) dsImportInput?.focus({ preventScroll: true });
}
function closeImportBox(clear = true) {
  if (clear && dsImportInput) dsImportInput.value = "";
  setImportBoxOpen(false, false);
}
function applyImportedDesignSystem() {
  if (!dsImportInput) return false;
  const parsed = parseDesignSystemJson(dsImportInput.value);
  if (parsed.error) {
    showImportError(parsed.error);
    return false;
  }
  showImportError("");
  closeImportBox(true);
  const applied = setDesignSystem(parsed.designSystem);
  if (applied) status("Design system imported");
  return applied;
}
function setPaperMenu(open) {
  const next = Boolean(open && graph?.shapes && !saving && !conflict && !drag);
  if (!next && !paperOpen) {
    paperMenu.hidden = true;
    $("paper").setAttribute("aria-expanded", "false");
    return;
  }
  if (next) {
    setHistoryMenu(false);
    if (styleOpen) setStyleMenu(false);
  }
  paperOpen = next;
  paperMenu.hidden = !paperOpen;
  $("paper").setAttribute("aria-expanded", String(paperOpen));
  if (paperOpen) {
    if (presentOpen) setPresentMenu(false);
    if (pagesOpen) setPagesMenu(false);
    if (linkPagePopoverOpen) setLinkPagePopover(false);
    closeComponentPopover();
    if (componentsOpen) setComponentsMenu(false);
  }
}
function syncPaperControls() {
  $("paper-wrap").hidden = !graph?.shapes;
  if (!graph?.shapes) {
    setPaperMenu(false);
    return;
  }
  const paper = graph.paper;
  $("paper").classList.toggle(
    "active",
    paper.pattern !== "dots" || paper.tone !== "theme",
  );
  const locked = saving || conflict || Boolean(drag);
  $("paper").disabled = locked;
  for (const b of paperButtons) b.disabled = locked;
  if (locked) setPaperMenu(false);
  for (const b of paperMenu.querySelectorAll("[data-paper-pattern]"))
    b.setAttribute(
      "aria-pressed",
      String(b.dataset.paperPattern === paper.pattern),
    );
  for (const b of paperMenu.querySelectorAll("[data-paper-tone]"))
    b.setAttribute("aria-pressed", String(b.dataset.paperTone === paper.tone));
}
function setPaper(patch) {
  if (!graph?.shapes || saving || drag || conflict) return;
  const next = { ...graph.paper, ...patch };
  if (next.pattern === graph.paper.pattern && next.tone === graph.paper.tone)
    return;
  undo.push({ paper: { ...graph.paper } });
  redo.length = 0;
  graph.paper = next;
  applyGrid();
  controls();
  preview();
}
function cloneBookmarks(list) {
  return (list ?? []).map((b) => ({
    id: b.id,
    name: b.name,
    viewport: { ...b.viewport },
  }));
}
function setViewsMenu(open) {
  viewsOpen = open;
  viewsMenu.hidden = !viewsOpen;
  $("views").setAttribute("aria-expanded", String(viewsOpen));
  if (viewsOpen) {
    setHistoryMenu(false);
    if (layoutOpen || layoutPreview || layoutPending) cancelLayoutPreview();
    setPaperMenu(false);
    setStyleMenu(false);
    if (presentOpen) setPresentMenu(false);
    if (pagesOpen) setPagesMenu(false);
    if (linkPagePopoverOpen) setLinkPagePopover(false);
    closeComponentPopover();
    if (componentsOpen) setComponentsMenu(false);
    closeSlash(false);
    renamingBookmarkId = null;
    renderViews();
    if (!viewNameInput.disabled) viewNameInput.focus({ preventScroll: true });
  } else {
    renamingBookmarkId = null;
  }
}
function renderViews() {
  viewsWrap.hidden = !graph?.shapes;
  renderMinimap();
  if (!graph?.shapes) {
    if (viewsOpen) setViewsMenu(false);
    else viewsMenu.hidden = true;
    return;
  }
  const list = graph.bookmarks ?? [];
  const count = $("views-count");
  count.textContent = String(list.length);
  count.hidden = list.length === 0;
  $("views").classList.toggle("has-items", list.length > 0);
  const editLocked = saving || conflict || Boolean(drag);
  const max = graph.maxBookmarks ?? 24;
  const limit = list.length >= max;
  viewNameInput.disabled = editLocked || limit;
  viewAddBtn.disabled = editLocked || limit;
  viewNameInput.placeholder = limit ? "View limit reached" : "Name this view…";
  const focusedRename =
    document.activeElement?.classList.contains("view-rename-input");
  viewsList.replaceChildren();
  if (!list.length) {
    const empty = document.createElement("div");
    empty.className = "views-empty";
    empty.textContent = "Save the current camera as a view.";
    viewsList.append(empty);
    return;
  }
  list.forEach((b, i) => {
    const row = document.createElement("div");
    row.className = "view-row";
    row.setAttribute("role", "listitem");
    if (renamingBookmarkId === b.id) {
      const input = document.createElement("input");
      input.className = "view-rename-input";
      input.type = "text";
      input.maxLength = 64;
      input.value = b.name;
      input.setAttribute("aria-label", "Rename " + b.name);
      input.onkeydown = (e) => {
        e.stopPropagation();
        if (e.key === "Enter") {
          e.preventDefault();
          renameBookmark(b.id, input.value);
        } else if (e.key === "Escape") {
          e.preventDefault();
          renamingBookmarkId = null;
          renderViews();
        }
      };
      const saveBtn = document.createElement("button");
      saveBtn.type = "button";
      saveBtn.className = "view-act";
      saveBtn.textContent = "Save";
      saveBtn.disabled = editLocked;
      saveBtn.onclick = () => renameBookmark(b.id, input.value);
      const cancelBtn = document.createElement("button");
      cancelBtn.type = "button";
      cancelBtn.className = "view-act";
      cancelBtn.textContent = "Cancel";
      cancelBtn.onclick = () => {
        renamingBookmarkId = null;
        renderViews();
      };
      row.append(input, saveBtn, cancelBtn);
      viewsList.append(row);
      if (focusedRename) {
        input.focus({ preventScroll: true });
        input.setSelectionRange(input.value.length, input.value.length);
      }
      return;
    }
    const jump = document.createElement("button");
    jump.type = "button";
    jump.className = "view-jump";
    jump.title = "Jump to " + b.name;
    const key = document.createElement("span");
    key.className = "view-key";
    key.textContent = i < 9 ? String(i + 1) : "•";
    const label = document.createElement("span");
    label.className = "view-label";
    label.textContent = b.name;
    const z = document.createElement("span");
    z.className = "view-zoom";
    z.textContent = Math.round(b.viewport.zoom * 100) + "%";
    jump.append(key, label, z);
    jump.onclick = () => jumpToBookmark(i);
    const rename = document.createElement("button");
    rename.type = "button";
    rename.className = "view-act";
    rename.textContent = "Edit";
    rename.title = "Rename " + b.name;
    rename.disabled = editLocked;
    rename.onclick = () => {
      renamingBookmarkId = b.id;
      renderViews();
      const input = viewsList.querySelector(".view-rename-input");
      if (input) {
        input.focus({ preventScroll: true });
        input.setSelectionRange(input.value.length, input.value.length);
      }
    };
    const del = document.createElement("button");
    del.type = "button";
    del.className = "view-act";
    del.textContent = "×";
    del.title = "Delete " + b.name;
    del.setAttribute("aria-label", "Delete " + b.name);
    del.disabled = editLocked;
    del.onclick = () => deleteBookmark(b.id);
    row.append(jump, rename, del);
    viewsList.append(row);
  });
}
function commitBookmarks(next, statusMsg) {
  if (!graph?.shapes || saving || drag || conflict) return false;
  undo.push({ bookmarks: cloneBookmarks(graph.bookmarks) });
  redo.length = 0;
  graph.bookmarks = cloneBookmarks(next);
  renderViews();
  controls(statusMsg);
  preview();
  return true;
}
function addBookmark(rawName) {
  if (!graph?.shapes || saving || drag || conflict) return;
  const list = graph.bookmarks ?? [];
  if (list.length >= (graph.maxBookmarks ?? 24)) return;
  const name = rawName.trim() || "View " + (list.length + 1);
  const id =
    "view-" +
    (crypto.randomUUID?.() ??
      Date.now().toString(36) + "-" + Math.random().toString(36).slice(2, 10));
  const next = [
    ...cloneBookmarks(list),
    {
      id,
      name: name.slice(0, 64),
      viewport: { x: tx, y: ty, zoom },
    },
  ];
  if (commitBookmarks(next, 'Saved view "' + name.slice(0, 64) + '"'))
    viewNameInput.value = "";
}
function renameBookmark(id, rawName) {
  const name = rawName.trim();
  if (!name) return;
  const list = graph?.bookmarks ?? [];
  const index = list.findIndex((b) => b.id === id);
  if (index < 0) {
    renamingBookmarkId = null;
    renderViews();
    return;
  }
  const next = cloneBookmarks(list);
  next[index].name = name.slice(0, 64);
  renamingBookmarkId = null;
  if (next[index].name === list[index].name) renderViews();
  else if (!commitBookmarks(next)) renderViews();
}
function deleteBookmark(id) {
  const list = graph?.bookmarks ?? [];
  if (!list.some((b) => b.id === id)) return;
  if (renamingBookmarkId === id) renamingBookmarkId = null;
  commitBookmarks(
    list.filter((b) => b.id !== id),
    'Deleted view "' + (list.find((b) => b.id === id)?.name ?? "") + '"',
  );
}
function jumpToBookmark(index) {
  const b = graph?.bookmarks?.[index];
  if (!b) return false;
  setViewsMenu(false);
  animateViewportTo(b.viewport);
  controls("Jumped to " + b.name);
  return true;
}

function serializePresentationFrame(frame) {
  if (!frame || typeof frame !== "object") return null;
  const id = typeof frame.id === "string" ? frame.id : String(frame.id ?? "");
  const title = String(frame.title ?? "");
  const out = { id, title };
  const notes = typeof frame.notes === "string" ? frame.notes : "";
  if (notes) out.notes = notes;
  const viewport = frame.viewport;
  if (
    viewport &&
    Number.isFinite(Number(viewport.x)) &&
    Number.isFinite(Number(viewport.y)) &&
    Number.isFinite(Number(viewport.zoom)) &&
    Number(viewport.zoom) > 0
  ) {
    out.viewport = {
      x: Number(viewport.x),
      y: Number(viewport.y),
      zoom: Number(viewport.zoom),
    };
  }
  if (typeof frame.target_node === "string" && frame.target_node)
    out.target_node = frame.target_node;
  const reveal = Array.isArray(frame.reveal_nodes)
    ? [
        ...new Set(
          frame.reveal_nodes.filter(
            (item) => typeof item === "string" && item.length > 0,
          ),
        ),
      ]
    : [];
  if (reveal.length) out.reveal_nodes = reveal;
  if (frame.progressive) out.progressive = true;
  const journey = Array.isArray(frame.journey_edges)
    ? [
        ...new Set(
          frame.journey_edges.filter(
            (item) => typeof item === "string" && item.length > 0,
          ),
        ),
      ]
    : [];
  if (journey.length) out.journey_edges = journey;
  return out;
}
function clonePresentationFrame(frame) {
  return serializePresentationFrame(frame) ?? { id: "", title: "" };
}
function clonePresentationFrames(list) {
  if (!Array.isArray(list)) return [];
  return list
    .map((frame) => clonePresentationFrame(frame))
    .filter((frame) => frame.id);
}
function samePresentationFrames(a, b) {
  return (
    JSON.stringify(clonePresentationFrames(a)) ===
    JSON.stringify(clonePresentationFrames(b))
  );
}
function presentationFrameLimit() {
  const max = Number(graph?.maxPresentationFrames);
  return Number.isFinite(max) && max > 0 ? Math.floor(max) : 32;
}
function presentationFrameId() {
  return (
    "slide-" +
    (crypto.randomUUID?.() ??
      Date.now().toString(36) + "-" + Math.random().toString(36).slice(2, 10))
  );
}

function prunePresentationFrames() {
  if (!graph || !Array.isArray(graph.presentation_frames)) return false;
  const nodeIds = new Set((graph.nodes ?? []).map((node) => node.id));
  const edgeIds = new Set((graph.edges ?? []).map((edge) => edge.id));
  let changed = false;
  const next = clonePresentationFrames(graph.presentation_frames).map(
    (frame) => {
      const clean = clonePresentationFrame(frame);
      if (clean.target_node && !nodeIds.has(clean.target_node)) {
        delete clean.target_node;
        changed = true;
      }
      if (clean.reveal_nodes) {
        const kept = clean.reveal_nodes.filter((id) => nodeIds.has(id));
        if (kept.length !== clean.reveal_nodes.length) {
          changed = true;
          if (kept.length) clean.reveal_nodes = kept;
          else delete clean.reveal_nodes;
        }
      }
      if (clean.journey_edges) {
        const kept = clean.journey_edges.filter((id) => edgeIds.has(id));
        if (kept.length !== clean.journey_edges.length) {
          changed = true;
          if (kept.length) clean.journey_edges = kept;
          else delete clean.journey_edges;
        }
      }
      return clean;
    },
  );
  if (!changed) return false;
  graph.presentation_frames = next;
  if (editingSlideId && !next.some((frame) => frame.id === editingSlideId)) {
    editingSlideId = null;
    resetPresentForm(false);
  }
  renderPresentMenu();
  return true;
}

function resetPresentForm(render = true) {
  editingSlideId = null;
  if (presentTitleInput) presentTitleInput.value = "";
  if (presentNotesInput) presentNotesInput.value = "";
  if (presentProgressive) presentProgressive.checked = true;
  if (presentSubmit) presentSubmit.textContent = "+ Add";
  if (presentCancel) presentCancel.hidden = true;
  if (presentUseSelection) presentUseSelection.hidden = true;
  if (presentUseCamera) presentUseCamera.hidden = true;
  if (render && graph) renderPresentMenu();
}

function presentationFrameTrait(frame) {
  const hops = frame?.journey_edges?.length ?? 0;
  if (hops)
    return { label: `${hops} hop${hops === 1 ? "" : "s"}`, cls: "journey" };
  if (frame?.progressive) return { label: "Reveal", cls: "reveal" };
  if (frame?.target_node) return { label: "Focus", cls: "focus" };
  if (frame?.viewport) return { label: "Camera", cls: "camera" };
  return null;
}

function renderPresentMenu() {
  const supported = graph?.board === "architecture";
  presentWrap.hidden = !supported;
  if (!supported) {
    presentOpen = false;
    presentMenu.hidden = true;
    presentBtn.setAttribute("aria-expanded", "false");
    return;
  }
  const list = graph.presentation_frames ?? [];
  const max = presentationFrameLimit();
  const editLocked = saving || conflict || Boolean(drag);
  presentCount.textContent = String(list.length);
  presentCount.hidden = list.length === 0;
  presentBtn.classList.toggle("has-items", list.length > 0);
  presentTotal.textContent = `${list.length} / ${max}`;
  presentStart.disabled = editLocked || presentAutoBusy || !list.length;
  presentAuto.disabled = editLocked || presentAutoBusy;
  presentAuto.textContent = presentAutoBusy ? "Building…" : "Auto-build";
  const atLimit = !editingSlideId && list.length >= max;
  const busy = editLocked || presentAutoBusy;
  presentCapture.disabled = editLocked || presentAutoBusy || list.length >= max;
  presentTitleInput.disabled = busy || atLimit;
  presentNotesInput.disabled = busy || atLimit;
  presentProgressive.disabled = busy || atLimit;
  presentSubmit.disabled = busy || atLimit;
  presentUseSelection.disabled = busy;
  presentUseCamera.disabled = busy;
  presentTitleInput.placeholder =
    atLimit && list.length >= max ? "Slide limit reached" : "Slide title…";
  if (presentMenu.hidden) return;
  const fragment = document.createDocumentFragment();
  if (!list.length) {
    const empty = document.createElement("div");
    empty.className = "present-empty";
    empty.textContent =
      "No slides yet. Auto-build or capture the current view.";
    fragment.append(empty);
  } else {
    list.forEach((frame, index) => {
      const row = document.createElement("div");
      row.className = "present-row";
      row.setAttribute("role", "listitem");
      if (
        editingSlideId === frame.id ||
        (presentState.active && presentState.frameIndex === index)
      )
        row.classList.add("active");
      const jump = document.createElement("button");
      jump.type = "button";
      jump.className = "present-jump";
      jump.title = "Preview " + (frame.title || "slide " + (index + 1));
      const num = document.createElement("span");
      num.className = "present-num";
      num.textContent = String(index + 1);
      num.title = jump.title;
      num.setAttribute("role", "button");
      num.tabIndex = 0;
      num.onclick = () => previewPresentationFrameCamera(index);
      num.onkeydown = (e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          previewPresentationFrameCamera(index);
        }
      };
      const titleEl = document.createElement("span");
      titleEl.className = "present-title";
      titleEl.textContent = frame.title || `Slide ${index + 1}`;
      jump.append(titleEl);
      const trait = presentationFrameTrait(frame);
      if (trait) {
        const chip = document.createElement("span");
        chip.className = "present-chip " + trait.cls;
        chip.textContent = trait.label;
        jump.append(chip);
      }
      jump.onclick = () => previewPresentationFrameCamera(index);
      const acts = document.createElement("div");
      acts.className = "present-acts";
      const makeAct = (text, titleText, aria, disabled, action) => {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "present-act";
        btn.textContent = text;
        btn.title = titleText;
        btn.setAttribute("aria-label", aria);
        btn.disabled = disabled;
        btn.onclick = action;
        return btn;
      };
      const name = frame.title || `Slide ${index + 1}`;
      acts.append(
        makeAct(
          "↑",
          "Move up",
          "Move " + name + " up",
          editLocked || index === 0,
          () => movePresentationFrame(index, -1),
        ),
        makeAct(
          "↓",
          "Move down",
          "Move " + name + " down",
          editLocked || index === list.length - 1,
          () => movePresentationFrame(index, 1),
        ),
        makeAct("✎", "Edit slide", "Edit " + name, editLocked, () =>
          beginPresentEdit(frame.id),
        ),
        makeAct("×", "Delete slide", "Delete " + name, editLocked, () =>
          deletePresentationFrame(frame.id),
        ),
      );
      row.append(num, jump, acts);
      fragment.append(row);
    });
  }
  presentList.replaceChildren(fragment);
}

function setPresentMenu(open, refocus = false) {
  const supported = graph?.board === "architecture";
  const next = Boolean(open && supported && !saving && !conflict);
  if (!next && !presentOpen) {
    presentMenu.hidden = true;
    presentBtn.setAttribute("aria-expanded", "false");
    return;
  }
  if (next) {
    setHistoryMenu(false);
    if (layoutOpen || layoutPreview || layoutPending) setLayoutMenu(false);
    setPaperMenu(false);
    setStyleMenu(false);
    setViewsMenu(false);
    if (pagesOpen) setPagesMenu(false);
    if (layersState.open) setLayersPanel(false);
    if (portsPopoverOpen) setPortsPopover(false);
    if (linkPagePopoverOpen) setLinkPagePopover(false);
    closeComponentPopover();
    if (componentsOpen) setComponentsMenu(false);
    closeSlash(false);
  }
  presentOpen = next;
  presentMenu.hidden = !presentOpen;
  presentBtn.setAttribute("aria-expanded", String(presentOpen));
  if (presentOpen) {
    renderPresentMenu();
    if (!presentTitleInput.disabled)
      presentTitleInput.focus({ preventScroll: true });
  } else {
    resetPresentForm(false);
    renderPresentMenu();
    if (refocus && graph) canvas.focus({ preventScroll: true });
  }
}

function commitPresentationFrames(next, statusMsg) {
  if (!graph || graph.board !== "architecture" || saving || drag || conflict)
    return false;
  const before = clonePresentationFrames(graph.presentation_frames ?? []);
  const after = clonePresentationFrames(next);
  if (samePresentationFrames(before, after)) {
    renderPresentMenu();
    return false;
  }
  undo.push({ presentationFrames: { before, after } });
  redo.length = 0;
  graph.presentation_frames = after;
  if (editingSlideId && !after.some((frame) => frame.id === editingSlideId))
    resetPresentForm(false);
  renderPresentMenu();
  controls(statusMsg);
  preview();
  return true;
}

function presentationSelectionDraft() {
  const reveal = [];
  const add = (id) => {
    if (typeof id === "string" && id && !reveal.includes(id)) reveal.push(id);
  };
  const nodes = orderedSelectedNodes();
  for (const node of nodes) add(node.id);
  const journey = [];
  if (selectedEdge?.link?.id) {
    const edge = selectedEdge.link;
    if (!journey.includes(edge.id)) journey.push(edge.id);
    add(edge.source);
    add(edge.target);
  }
  return {
    reveal_nodes: reveal.slice(0, 128),
    journey_edges: journey.slice(0, 64),
  };
}

function buildCapturedPresentationFrame() {
  const draft = presentationSelectionDraft();
  const nodes = orderedSelectedNodes();
  const first = nodes[0];
  const fallback =
    (first && firstLine(first.label)) ||
    `Slide ${(graph?.presentation_frames?.length ?? 0) + 1}`;
  const title = (presentTitleInput.value.trim() || fallback).slice(0, 80);
  const notes = presentNotesInput.value.trim().slice(0, 280);
  const progressive =
    presentProgressive.checked &&
    (draft.reveal_nodes.length > 0 || draft.journey_edges.length > 0);
  return serializePresentationFrame({
    id: presentationFrameId(),
    title,
    notes,
    viewport: { x: tx, y: ty, zoom },
    reveal_nodes: draft.reveal_nodes,
    progressive,
    journey_edges: draft.journey_edges,
  });
}

function capturePresentationFrame() {
  if (
    !graph ||
    graph.board !== "architecture" ||
    saving ||
    conflict ||
    drag ||
    presentAutoBusy
  )
    return;
  const list = clonePresentationFrames(graph.presentation_frames ?? []);
  const max = presentationFrameLimit();
  if (list.length >= max) {
    status(`Slide limit reached (${max})`);
    return;
  }
  const frame = buildCapturedPresentationFrame();
  if (
    commitPresentationFrames(
      [...list, frame],
      'Captured slide "' + (frame.title || "Slide") + '"',
    )
  ) {
    resetPresentForm();
  }
}

async function autoBuildPresentation() {
  if (
    !graph ||
    graph.board !== "architecture" ||
    presentAutoBusy ||
    saving ||
    conflict
  )
    return;
  const sourceGraph = graph;
  presentAutoBusy = true;
  renderPresentMenu();
  status("Generating presentation slides…");
  try {
    const result = await request("/api/preview", "POST", {
      ...changes(),
      generate_presentation: true,
    });
    if (graph !== sourceGraph) return;
    const generated = Array.isArray(result?.generatedPresentation)
      ? result.generatedPresentation
      : Array.isArray(result?.generated_presentation)
        ? result.generated_presentation
        : null;
    if (!generated) {
      status("Presentation auto-build unavailable");
      return;
    }
    const next = clonePresentationFrames(generated).slice(
      0,
      presentationFrameLimit(),
    );
    if (!next.length) {
      status("No presentation slides generated");
      return;
    }
    commitPresentationFrames(next, `Built ${next.length} presentation slides`);
  } catch (error) {
    if (graph === sourceGraph)
      status(error.message || "Presentation auto-build failed");
  } finally {
    if (graph === sourceGraph) {
      presentAutoBusy = false;
      renderPresentMenu();
    }
  }
}

function beginPresentEdit(id) {
  if (!graph || saving || conflict || drag || presentAutoBusy) return;
  const frame = (graph.presentation_frames ?? []).find(
    (item) => item.id === id,
  );
  if (!frame) return;
  editingSlideId = id;
  presentTitleInput.value = frame.title ?? "";
  presentNotesInput.value = frame.notes ?? "";
  presentProgressive.checked = Boolean(frame.progressive);
  presentSubmit.textContent = "Save";
  presentCancel.hidden = false;
  presentUseSelection.hidden = false;
  presentUseCamera.hidden = false;
  renderPresentMenu();
  presentTitleInput.focus({ preventScroll: true });
  presentTitleInput.setSelectionRange(
    presentTitleInput.value.length,
    presentTitleInput.value.length,
  );
}

function cancelPresentEdit() {
  resetPresentForm();
}

function submitPresentForm() {
  if (
    !graph ||
    graph.board !== "architecture" ||
    saving ||
    conflict ||
    drag ||
    presentAutoBusy
  )
    return;
  if (editingSlideId) {
    const list = clonePresentationFrames(graph.presentation_frames ?? []);
    const index = list.findIndex((frame) => frame.id === editingSlideId);
    if (index < 0) {
      resetPresentForm();
      return;
    }
    const current = list[index];
    const title = (
      presentTitleInput.value.trim() ||
      current.title ||
      `Slide ${index + 1}`
    ).slice(0, 80);
    const next = clonePresentationFrame({
      ...current,
      title,
      notes: presentNotesInput.value.trim().slice(0, 280),
      progressive:
        presentProgressive.checked &&
        ((current.reveal_nodes?.length ?? 0) > 0 ||
          (current.journey_edges?.length ?? 0) > 0),
    });
    list[index] = next;
    if (commitPresentationFrames(list, 'Updated slide "' + title + '"'))
      resetPresentForm();
    return;
  }
  const list = clonePresentationFrames(graph.presentation_frames ?? []);
  const max = presentationFrameLimit();
  if (list.length >= max) {
    status(`Slide limit reached (${max})`);
    return;
  }
  const frame = buildCapturedPresentationFrame();
  list.push(frame);
  if (
    commitPresentationFrames(
      list,
      'Added slide "' + (frame.title || "Slide") + '"',
    )
  )
    resetPresentForm();
}

function useSelectionForEditingSlide() {
  if (
    !graph ||
    !editingSlideId ||
    saving ||
    conflict ||
    drag ||
    presentAutoBusy
  )
    return;
  const draft = presentationSelectionDraft();
  if (!draft.reveal_nodes.length && !draft.journey_edges.length) {
    status("Select shapes or a connector first");
    return;
  }
  const list = clonePresentationFrames(graph.presentation_frames ?? []);
  const index = list.findIndex((frame) => frame.id === editingSlideId);
  if (index < 0) {
    resetPresentForm();
    return;
  }
  const current = list[index];
  list[index] = clonePresentationFrame({
    ...current,
    reveal_nodes: draft.reveal_nodes,
    journey_edges: draft.journey_edges,
    progressive:
      presentProgressive.checked &&
      (draft.reveal_nodes.length > 0 || draft.journey_edges.length > 0),
  });
  commitPresentationFrames(list, "Updated slide selection");
}

function useCameraForEditingSlide() {
  if (
    !graph ||
    !editingSlideId ||
    saving ||
    conflict ||
    drag ||
    presentAutoBusy
  )
    return;
  const list = clonePresentationFrames(graph.presentation_frames ?? []);
  const index = list.findIndex((frame) => frame.id === editingSlideId);
  if (index < 0) {
    resetPresentForm();
    return;
  }
  const next = clonePresentationFrame({
    ...list[index],
    viewport: { x: tx, y: ty, zoom },
  });
  delete next.target_node;
  list[index] = next;
  commitPresentationFrames(list, "Updated slide camera");
}

function movePresentationFrame(index, delta) {
  if (!graph || saving || conflict || drag || presentAutoBusy) return;
  const list = clonePresentationFrames(graph.presentation_frames ?? []);
  const target = index + delta;
  if (index < 0 || index >= list.length || target < 0 || target >= list.length)
    return;
  [list[index], list[target]] = [list[target], list[index]];
  commitPresentationFrames(list, "Reordered slides");
}

function deletePresentationFrame(id) {
  if (!graph || saving || conflict || drag || presentAutoBusy) return;
  const list = clonePresentationFrames(graph.presentation_frames ?? []);
  const frame = list.find((item) => item.id === id);
  if (!frame) return;
  const next = list.filter((item) => item.id !== id);
  if (editingSlideId === id) resetPresentForm(false);
  commitPresentationFrames(
    next,
    'Deleted slide "' + (frame.title || "Slide") + '"',
  );
}

function computePresentationState(frameIndex) {
  const frames = graph?.presentation_frames ?? [];
  const byId = new Map((graph?.nodes ?? []).map((node) => [node.id, node]));
  const edgesById = new Map(
    (graph?.edges ?? []).map((edge) => [edge.id, edge]),
  );
  const revealedNodes = new Set();
  const addRevealed = (id) => {
    const node = byId.get(id);
    if (!node) return;
    revealedNodes.add(id);
    let parentId = node.parent;
    const seen = new Set([id]);
    while (parentId && !seen.has(parentId)) {
      seen.add(parentId);
      const parent = byId.get(parentId);
      if (!parent) break;
      revealedNodes.add(parent.id);
      parentId = parent.parent;
    }
    const proxy = outermostCollapsedProxy(node, byId);
    if (proxy) revealedNodes.add(proxy);
  };
  const clamped = Math.max(0, Math.min(frames.length - 1, frameIndex));
  for (let i = 0; i <= clamped && i < frames.length; i++) {
    const item = frames[i];
    if (!item?.progressive) continue;
    for (const id of item.reveal_nodes ?? []) addRevealed(id);
  }
  const frame = frames[clamped] ?? null;
  const focusNodes = new Set();
  const addFocus = (id) => {
    const node = byId.get(id);
    if (!node) return;
    const proxy = outermostCollapsedProxy(node, byId);
    if (proxy) focusNodes.add(proxy);
    else focusNodes.add(id);
  };
  if (frame) {
    if (frame.target_node) addFocus(frame.target_node);
    for (const id of frame.reveal_nodes ?? []) addFocus(id);
  }
  const journeyEdges = [];
  const visibleEdge = (id) => {
    const edge = edgesById.get(id);
    return Boolean(edge && !edge.hidden && !edge.temporary);
  };
  if (frame) {
    for (const id of frame.journey_edges ?? []) {
      const edge = edgesById.get(id);
      if (edge) {
        addFocus(edge.source);
        addFocus(edge.target);
      }
      if (visibleEdge(id) && !journeyEdges.includes(id)) journeyEdges.push(id);
    }
  }
  const revealedEdges = new Set(journeyEdges);
  for (const edge of graph?.edges ?? []) {
    if (edge.hidden || edge.temporary) continue;
    if (revealedNodes.has(edge.source) && revealedNodes.has(edge.target))
      revealedEdges.add(edge.id);
  }
  return {
    revealedNodes,
    focusNodes,
    revealedEdges,
    journeyEdges,
    dimUnrevealed: Boolean(frame?.progressive),
  };
}

function presentationNodeViewport(node) {
  const width = canvas.clientWidth || window.innerWidth || 1024;
  const height = canvas.clientHeight || window.innerHeight || 768;
  let z = zoom;
  if (node.width > 260 || node.height > 180) {
    z = Math.min(
      (width - 96) / Math.max(node.width, 1),
      (height - 96) / Math.max(node.height, 1),
    );
    z = Math.max(0.25, Math.min(1.25, z));
  } else if (zoom < 0.6 || zoom > 1.6) {
    z = 1;
  }
  return {
    x: width / 2 - (node.x + node.width / 2) * z,
    y: height / 2 - (node.y + node.height / 2) * z,
    zoom: z,
  };
}

function presentationBoundsViewport(nodes, padding = 96) {
  const list = (nodes ?? []).filter(
    (node) =>
      node &&
      !node.hidden &&
      Number.isFinite(node.x) &&
      Number.isFinite(node.y) &&
      Number.isFinite(node.width) &&
      Number.isFinite(node.height),
  );
  if (!list.length) return null;
  const width = canvas.clientWidth || window.innerWidth || 1024;
  const height = canvas.clientHeight || window.innerHeight || 768;
  const x = Math.min(...list.map((node) => node.x));
  const y = Math.min(...list.map((node) => node.y));
  const right = Math.max(...list.map((node) => node.x + node.width));
  const bottom = Math.max(...list.map((node) => node.y + node.height));
  const w = Math.max(1, right - x);
  const h = Math.max(1, bottom - y);
  const pad = Math.max(40, Math.min(160, padding));
  const availW = Math.max(80, width - 2 * pad);
  const availH = Math.max(80, height - 2 * pad);
  const fitZoom = Math.max(0.02, Math.min(5, 1.5, availW / w, availH / h));
  return {
    x: width / 2 - (x + w / 2) * fitZoom,
    y: height / 2 - (y + h / 2) * fitZoom,
    zoom: fitZoom,
  };
}

function computeFitViewport() {
  if (!graph) return { x: 0, y: 0, zoom: 1 };
  const nodes = (graph.nodes ?? []).filter((node) => !node.hidden);
  if (!nodes.length) return { x: 0, y: 0, zoom: 1 };
  let x = Math.min(...nodes.map((node) => node.x));
  let y = Math.min(...nodes.map((node) => node.y));
  let right = Math.max(...nodes.map((node) => node.x + node.width));
  let bottom = Math.max(...nodes.map((node) => node.y + node.height));
  for (const edge of graph.edges ?? []) {
    if (edge.hidden || edge.temporary) continue;
    for (const point of edge.waypoints ?? []) {
      x = Math.min(x, point.x);
      y = Math.min(y, point.y);
      right = Math.max(right, point.x);
      bottom = Math.max(bottom, point.y);
    }
  }
  const w = Math.max(1, right - x);
  const h = Math.max(1, bottom - y);
  const clearance = graph.shapes ? Math.min(120, canvas.clientHeight / 4) : 0;
  const sides = graph.shapes ? Math.min(44, canvas.clientWidth / 4) : 0;
  const fitZoom = Math.min(
    1.6,
    canvas.clientWidth / (w + 100),
    (canvas.clientWidth - 2 * sides) / w,
    canvas.clientHeight / (h + 100),
    (canvas.clientHeight - 2 * clearance) / h,
  );
  const targetZoom = Math.max(0.02, Math.min(5, fitZoom));
  return {
    x: canvas.clientWidth / 2 - (x + w / 2) * targetZoom,
    y: canvas.clientHeight / 2 - (y + h / 2) * targetZoom,
    zoom: targetZoom,
  };
}

function computePresentationViewport(frame, focusNodes) {
  if (!frame) return null;
  if (frame.viewport) {
    const { x, y, zoom: z } = frame.viewport;
    if (
      Number.isFinite(Number(x)) &&
      Number.isFinite(Number(y)) &&
      Number.isFinite(Number(z)) &&
      Number(z) > 0
    )
      return { x: Number(x), y: Number(y), zoom: Number(z) };
  }
  const byId = new Map((graph?.nodes ?? []).map((node) => [node.id, node]));
  if (frame.target_node) {
    let node = byId.get(frame.target_node);
    if (node?.hidden) {
      const proxy = outermostCollapsedProxy(node, byId);
      if (proxy) node = byId.get(proxy);
    }
    if (node && !node.hidden) return presentationNodeViewport(node);
  }
  if (focusNodes?.size) {
    const nodes = [...focusNodes]
      .map((id) => byId.get(id))
      .filter((node) => node && !node.hidden);
    const viewport = presentationBoundsViewport(nodes, 96);
    if (viewport) return viewport;
  }
  return null;
}

function previewPresentationFrameCamera(index) {
  const frames = graph?.presentation_frames ?? [];
  const frame = frames[index];
  if (!frame) return;
  const state = computePresentationState(index);
  const target =
    computePresentationViewport(frame, state.focusNodes) ??
    computeFitViewport();
  animateViewportTo(target);
  status(
    `Previewing slide ${index + 1}${frame.title ? ": " + frame.title : ""}`,
  );
}

function updatePresenterBar() {
  const frames = graph?.presentation_frames ?? [];
  const index = presentState.frameIndex;
  const frame = frames[index];
  presentCounter.textContent = `${index + 1} / ${Math.max(1, frames.length)}`;
  presentTitle.textContent = frame?.title || `Slide ${index + 1}`;
  const notes = frame?.notes ?? "";
  presentNotes.textContent = notes;
  presentNotes.hidden = !notes;
  const hops = presentState.journeyEdges.length;
  presentJourneyBadge.hidden = hops === 0;
  presentJourneyBadge.textContent = hops
    ? `${hops} hop${hops === 1 ? "" : "s"}`
    : "";
  presentPause.hidden = hops === 0;
  presentPause.textContent = presentState.paused ? "▶" : "⏸";
  presentPause.title = presentState.paused
    ? "Resume journey (Space)"
    : "Pause journey (Space)";
  presentPause.setAttribute(
    "aria-label",
    presentState.paused ? "Resume journey" : "Pause journey",
  );
  presentPrev.disabled = index <= 0;
  presentNext.disabled = index >= frames.length - 1;
  const fragment = document.createDocumentFragment();
  frames.forEach((item, i) => {
    const dot = document.createElement("button");
    dot.type = "button";
    dot.className = "present-dot" + (i === index ? " active" : "");
    dot.setAttribute("role", "tab");
    dot.setAttribute("aria-selected", String(i === index));
    dot.setAttribute("aria-label", `Slide ${i + 1}: ${item.title || "Slide"}`);
    dot.title = item.title || `Slide ${i + 1}`;
    dot.onclick = () => gotoPresentationFrame(i);
    fragment.append(dot);
  });
  presentDots.replaceChildren(fragment);
}

function startPresentation(frameIndex = 0) {
  const frames = graph?.presentation_frames ?? [];
  if (!graph || graph.board !== "architecture" || !frames.length) {
    if (graph?.board === "architecture") setPresentMenu(true);
    status("Add or auto-build slides to start presenting");
    return false;
  }
  if (focus.on) setFocus(false);
  if (presentState.active) {
    gotoPresentationFrame(frameIndex);
    return true;
  }
  if (layoutOpen || layoutPreview || layoutPending) setLayoutMenu(false);
  setHistoryMenu(false);
  setPaperMenu(false);
  setStyleMenu(false);
  setViewsMenu(false);
  if (pagesOpen) setPagesMenu(false);
  if (layersState.open) setLayersPanel(false);
  if (portsPopoverOpen) setPortsPopover(false);
  if (linkPagePopoverOpen) setLinkPagePopover(false);
  closeComponentPopover();
  if (componentsOpen) setComponentsMenu(false);
  closeSlash(false);
  setPresentMenu(false);
  if (searchState.open || searchState.query) {
    closeSearch();
    searchState.query = "";
    searchState.matches = [];
    const searchInputEl = $("search-input");
    if (searchInputEl) searchInputEl.value = "";
    renderSearchResults();
  }
  clearEdge();
  textStyling = false;
  select(null);
  closeDefaultsMenu();
  if (layersState.isolatedId) clearLayerIsolation();
  cancelCamera();
  const topBefore = canvas.getBoundingClientRect().top;
  presentState.active = true;
  presentState.paused = false;
  presentState.frameIndex = 0;
  document.body.classList.add("presenting");
  exitPresent.hidden = false;
  presenterBar.hidden = false;
  const topAfter = canvas.getBoundingClientRect().top;
  ty += topBefore - topAfter;
  view();
  gotoPresentationFrame(frameIndex);
  return true;
}

function gotoPresentationFrame(frameIndex) {
  if (!presentState.active) return;
  const frames = graph?.presentation_frames ?? [];
  if (!frames.length) {
    stopPresentation();
    return;
  }
  const index = Math.max(
    0,
    Math.min(
      frames.length - 1,
      Number.isFinite(Number(frameIndex)) ? Math.floor(Number(frameIndex)) : 0,
    ),
  );
  presentState.frameIndex = index;
  const frame = frames[index];
  const computed = computePresentationState(index);
  presentState.revealedNodes = computed.revealedNodes;
  presentState.focusNodes = computed.focusNodes;
  presentState.revealedEdges = computed.revealedEdges;
  presentState.journeyEdges = computed.journeyEdges;
  presentState.dimUnrevealed = computed.dimUnrevealed;
  presentState.startedAt = performance.now();
  updatePresenterBar();
  applySearchHighlight();
  applySearchLines(true);
  renderJourneyOverlay();
  const target = computePresentationViewport(frame, computed.focusNodes);
  if (target) animateViewportTo(target);
  else fit();
}

function stepPresentation(delta) {
  if (!presentState.active) return;
  const frames = graph?.presentation_frames ?? [];
  if (!frames.length) return;
  const next = Math.max(
    0,
    Math.min(frames.length - 1, presentState.frameIndex + delta),
  );
  if (next === presentState.frameIndex) return;
  gotoPresentationFrame(next);
}

function togglePresentationPause() {
  if (!presentState.active) return;
  presentState.paused = !presentState.paused;
  presentState.startedAt = performance.now();
  updatePresenterBar();
  renderJourneyOverlay();
}

function stopPresentation() {
  if (presentState.raf) cancelAnimationFrame(presentState.raf);
  presentState.raf = 0;
  const wasActive = presentState.active;
  const hadClass = document.body.classList.contains("presenting");
  presentState.active = false;
  presentState.paused = false;
  presentState.frameIndex = 0;
  presentState.startedAt = 0;
  presentState.revealedNodes = new Set();
  presentState.focusNodes = new Set();
  presentState.revealedEdges = new Set();
  presentState.journeyEdges = [];
  presentState.dimUnrevealed = false;
  presentState.pulseEls = [];
  presentState.pulseHops = [];
  presentState.pulseGroup = null;
  if (journeyOverlay) {
    setOverlayHidden(journeyOverlay, true);
    journeyOverlay.replaceChildren();
    journeyOverlay.classList.remove("paused", "reduced-motion");
  }
  if (exitPresent) exitPresent.hidden = true;
  if (presenterBar) presenterBar.hidden = true;
  if (!wasActive && !hadClass) return;
  const topBefore = canvas.getBoundingClientRect().top;
  document.body.classList.remove("presenting");
  const topAfter = canvas.getBoundingClientRect().top;
  ty += topBefore - topAfter;
  for (const button of buttons.values())
    button.classList.remove("present-dim", "present-focus");
  view();
  applySearchHighlight();
  applySearchLines(true);
  controls();
  canvas.focus({ preventScroll: true });
}

function extractJourneyPath(root, edgeId) {
  const groups = [...root.querySelectorAll("g[data-edge-id]")];
  const candidates = groups.filter(
    (group) =>
      group.getAttribute("data-edge-id") === edgeId &&
      group.getAttribute("data-edge-label") !== "1",
  );
  const group =
    candidates[0] ??
    groups.find((item) => item.getAttribute("data-edge-id") === edgeId);
  if (!group) return null;
  let best = null;
  let bestScore = -1;
  for (const path of group.querySelectorAll("path")) {
    const d = path.getAttribute("d") ?? "";
    if (!d) continue;
    if (d.length > bestScore) {
      best = path;
      bestScore = d.length;
    }
  }
  if (!best) return null;
  const strokeWidth =
    parseFloat(best.getAttribute("stroke-width")) ||
    parseFloat(group.getAttribute("stroke-width")) ||
    2;
  const transform =
    best.getAttribute("transform") || group.getAttribute("transform") || "";
  return {
    d: best.getAttribute("d"),
    strokeWidth: Number.isFinite(strokeWidth) ? strokeWidth : 2,
    transform,
  };
}

function setJourneyPulsePoint(x, y) {
  for (const el of presentState.pulseEls) {
    el.setAttribute("cx", String(x));
    el.setAttribute("cy", String(y));
  }
}

function stepJourneyPulse(now) {
  if (!presentState.active || presentState.paused) {
    presentState.raf = 0;
    return;
  }
  const hops = presentState.pulseHops;
  if (!hops.length || presentState.pulseEls.length < 2) {
    presentState.raf = 0;
    return;
  }
  const rawHopMs = Number(graph?.presentationHopDurationMs);
  const hopMs = Number.isFinite(rawHopMs) && rawHopMs > 0 ? rawHopMs : 1150;
  const rawPauseMs = Number(graph?.presentationLoopPauseMs);
  const pauseMs =
    Number.isFinite(rawPauseMs) && rawPauseMs >= 0 ? rawPauseMs : 350;
  const cycle = hopMs + pauseMs;
  const elapsed = Math.max(0, now - presentState.startedAt);
  const total = hops.length * cycle;
  const t = elapsed % total;
  const index = Math.min(hops.length - 1, Math.floor(t / cycle));
  const local = t - index * cycle;
  const hop = hops[index];
  const hopT = Math.max(0, Math.min(1, local / hopMs));
  const eased =
    hopT < 0.5 ? 2 * hopT * hopT : 1 - Math.pow(-2 * hopT + 2, 2) / 2;
  let x = 0;
  let y = 0;
  if (hop.length > 0) {
    try {
      const point = hop.pathEl.getPointAtLength(eased * hop.length);
      x = point.x;
      y = point.y;
    } catch {
      // Leave the pulse at the origin if the path cannot be measured.
    }
  }
  setJourneyPulsePoint(x, y);
  const inPause = pauseMs > 0 && local > hopMs;
  const visibility = inPause ? "hidden" : "visible";
  for (const el of presentState.pulseEls) el.style.visibility = visibility;
  hops.forEach((item, i) => {
    item.badge.classList.toggle("active", i === index);
  });
  presentState.raf = requestAnimationFrame(stepJourneyPulse);
}

function setOverlayHidden(el, hidden) {
  if (!el) return;
  if (hidden) el.setAttribute("hidden", "");
  else el.removeAttribute("hidden");
}

function renderJourneyOverlay() {
  if (presentState.raf) cancelAnimationFrame(presentState.raf);
  presentState.raf = 0;
  presentState.pulseEls = [];
  presentState.pulseHops = [];
  presentState.pulseGroup = null;
  const overlay = journeyOverlay;
  if (!overlay) return;
  overlay.replaceChildren();
  overlay.classList.remove("paused", "reduced-motion");
  if (!presentState.active || !presentState.journeyEdges.length || !linesRaw) {
    setOverlayHidden(overlay, true);
    return;
  }
  const source = linesRaw.full ?? linesRaw.system;
  if (!source) {
    setOverlayHidden(overlay, true);
    return;
  }
  let doc;
  try {
    doc = new DOMParser().parseFromString(source, "image/svg+xml");
  } catch {
    setOverlayHidden(overlay, true);
    return;
  }
  const root = doc?.documentElement;
  if (!root || doc.querySelector("parsererror")) {
    setOverlayHidden(overlay, true);
    return;
  }
  const linesEl = $("lines");
  const viewBox = root.getAttribute("viewBox") ?? "";
  const widthAttr = root.getAttribute("width") ?? linesEl.style.width ?? "0";
  const heightAttr = root.getAttribute("height") ?? linesEl.style.height ?? "0";
  setOverlayHidden(overlay, false);
  overlay.style.left = linesEl.style.left || "0px";
  overlay.style.top = linesEl.style.top || "0px";
  overlay.style.width = linesEl.style.width || widthAttr;
  overlay.style.height = linesEl.style.height || heightAttr;
  if (viewBox) overlay.setAttribute("viewBox", viewBox);
  if (widthAttr) overlay.setAttribute("width", widthAttr);
  if (heightAttr) overlay.setAttribute("height", heightAttr);
  presentState.journeyEdges.forEach((edgeId, idx) => {
    const found = extractJourneyPath(root, edgeId);
    if (!found) return;
    const halo = document.createElementNS(SVG_NS, "path");
    halo.setAttribute("class", "journey-halo");
    halo.setAttribute("d", found.d);
    halo.setAttribute("stroke-width", String(found.strokeWidth + 8));
    if (found.transform) halo.setAttribute("transform", found.transform);
    const dash = document.createElementNS(SVG_NS, "path");
    dash.setAttribute("class", "journey-dash");
    dash.setAttribute("d", found.d);
    dash.setAttribute("stroke-width", String(found.strokeWidth + 1.5));
    if (found.transform) dash.setAttribute("transform", found.transform);
    overlay.append(halo, dash);
    let length = 0;
    try {
      length = dash.getTotalLength();
    } catch {
      length = 0;
    }
    if (!Number.isFinite(length) || length < 0) length = 0;
    const badge = document.createElementNS(SVG_NS, "g");
    badge.setAttribute("class", "journey-badge");
    const bg = document.createElementNS(SVG_NS, "circle");
    bg.setAttribute("class", "journey-badge-bg");
    bg.setAttribute("r", "9");
    const text = document.createElementNS(SVG_NS, "text");
    text.setAttribute("class", "journey-badge-text");
    text.textContent = String(idx + 1);
    let bx = 0;
    let by = 0;
    if (length > 0) {
      try {
        const point = dash.getPointAtLength(length * 0.28);
        bx = point.x;
        by = point.y;
      } catch {
        bx = 0;
        by = 0;
      }
    }
    bg.setAttribute("cx", String(bx));
    bg.setAttribute("cy", String(by));
    text.setAttribute("x", String(bx));
    text.setAttribute("y", String(by));
    badge.append(bg, text);
    overlay.append(badge);
    presentState.pulseHops.push({ pathEl: dash, length, badge: bg });
  });
  if (!presentState.pulseHops.length) {
    setOverlayHidden(overlay, true);
    return;
  }
  const pulse = document.createElementNS(SVG_NS, "g");
  pulse.setAttribute("class", "journey-pulse");
  const pulseHalo = document.createElementNS(SVG_NS, "circle");
  pulseHalo.setAttribute("class", "journey-pulse-halo");
  pulseHalo.setAttribute("r", "10");
  const pulseCore = document.createElementNS(SVG_NS, "circle");
  pulseCore.setAttribute("class", "journey-pulse-core");
  pulseCore.setAttribute("r", "4.2");
  pulse.append(pulseHalo, pulseCore);
  overlay.append(pulse);
  presentState.pulseGroup = pulse;
  presentState.pulseEls = [pulseHalo, pulseCore];
  const reduced = prefersReducedMotion();
  overlay.classList.toggle("paused", presentState.paused);
  overlay.classList.toggle("reduced-motion", reduced);
  if (presentState.paused || reduced) {
    pulse.style.display = "none";
    for (const el of presentState.pulseEls) {
      el.style.visibility = "hidden";
    }
    presentState.pulseHops.forEach((hop) =>
      hop.badge.classList.remove("active"),
    );
    return;
  }
  const first = presentState.pulseHops[0];
  if (first.length > 0) {
    try {
      const point = first.pathEl.getPointAtLength(0);
      setJourneyPulsePoint(point.x, point.y);
    } catch {
      // Ignore unmeasurable paths.
    }
  }
  presentState.startedAt = performance.now();
  presentState.raf = requestAnimationFrame(stepJourneyPulse);
}

function hexColor(value) {
  if (value == null) return null;
  if (typeof value === "number") {
    if (!Number.isFinite(value)) return null;
    const n = Math.round(value);
    return n >= 0 && n <= 0xffffff
      ? "#" + n.toString(16).padStart(6, "0")
      : null;
  }
  if (typeof value !== "string") return null;
  const text = value.trim();
  if (/^#[0-9a-f]{6}$/i.test(text)) return text.toLowerCase();
  if (/^#[0-9a-f]{3}$/i.test(text))
    return (
      "#" +
      text
        .slice(1)
        .split("")
        .map((c) => c + c)
        .join("")
        .toLowerCase()
    );
  if (/^0x[0-9a-f]{6}$/i.test(text)) return "#" + text.slice(2).toLowerCase();
  return null;
}
function contrastText(rgb) {
  const hex = hexColor(rgb);
  if (!hex) return "#ffffff";
  const r = parseInt(hex.slice(1, 3), 16),
    g = parseInt(hex.slice(3, 5), 16),
    b = parseInt(hex.slice(5, 7), 16);
  return r * 0.299 + g * 0.587 + b * 0.114 > 150 ? "#111827" : "#ffffff";
}
function collaboratorInitials(name) {
  const words = String(name ?? "")
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  const letters = words
    .slice(0, 2)
    .map((word) => Array.from(word)[0].toUpperCase())
    .join("");
  return letters || "?";
}
function defaultFrameStyle() {
  return {
    padding: 24,
    gap: 40,
    title: "inline",
    background: "tinted",
    reflow: "none",
    fill: null,
    stroke: null,
  };
}

function cloneFrame(frame) {
  const fallback = defaultFrameStyle();
  const source = frame || {};
  return {
    padding: Number.isFinite(Number(source.padding))
      ? Number(source.padding)
      : fallback.padding,
    gap: Number.isFinite(Number(source.gap))
      ? Number(source.gap)
      : fallback.gap,
    title: source.title ?? fallback.title,
    background: source.background ?? fallback.background,
    reflow: source.reflow ?? fallback.reflow,
    fill: source.fill ?? null,
    stroke: source.stroke ?? null,
  };
}

function sameFrame(a, b) {
  const left = cloneFrame(a);
  const right = cloneFrame(b);
  return (
    left.padding === right.padding &&
    left.gap === right.gap &&
    left.title === right.title &&
    left.background === right.background &&
    left.reflow === right.reflow &&
    left.fill === right.fill &&
    left.stroke === right.stroke
  );
}

function defaultFrameResize() {
  return {
    minWidth: 160,
    minHeight: 96,
    maxWidth: null,
    maxHeight: null,
    ratio: false,
  };
}

function isReflowFrame(node) {
  return Boolean(
    node &&
    node.kind === "Boundary" &&
    !node.collapsed &&
    !node.locked &&
    !node.hidden &&
    !node.userHidden &&
    cloneFrame(node.frame).reflow !== "none",
  );
}

function normalizeNode(n) {
  n.userHidden = Boolean(n.userHidden ?? n.user_hidden);
  n.locked = Boolean(n.locked);
  n.pinned = Boolean(n.pinned);
  n.z = Number.isFinite(Number(n.z)) ? Number(n.z) : 0;
  n.parent = n.parent ?? null;
  const rawSemanticRole = Object.hasOwn(n, "semanticRole")
    ? n.semanticRole
    : n.semantic_role;
  n.semanticRole = normalizeSemanticRole(rawSemanticRole);
  n.linkPage =
    typeof n.linkPage === "string" && n.linkPage.length ? n.linkPage : null;
  n.linkEditable = Boolean(n.linkEditable);
  n.textStyle = normalizeTextStyle(n.textStyle ?? n.text_style);
  if (Object.hasOwn(n, "textEditable"))
    n.textEditable = Boolean(n.textEditable);
  else if (Object.hasOwn(n, "text_editable"))
    n.textEditable = Boolean(n.text_editable);
  else n.textEditable = defaultTextEditable(n);
  const rawComponentId = Object.hasOwn(n, "componentId")
    ? n.componentId
    : n.component_id;
  n.componentId =
    typeof rawComponentId === "string" && rawComponentId.length
      ? rawComponentId
      : null;
  const rawComponentName = Object.hasOwn(n, "componentName")
    ? n.componentName
    : n.component_name;
  n.componentName =
    typeof rawComponentName === "string" && rawComponentName.length
      ? rawComponentName
      : null;
  n.componentOverrides = normalizeComponentOverrides(
    Object.hasOwn(n, "componentOverrides")
      ? n.componentOverrides
      : n.component_overrides,
  );
  if (Object.hasOwn(n, "componentEditable"))
    n.componentEditable = Boolean(n.componentEditable);
  else if (Object.hasOwn(n, "component_editable"))
    n.componentEditable = Boolean(n.component_editable);
  else n.componentEditable = nodeCanBeComponent(n);
  if (n.kind === "Boundary")
    n.frame = { ...defaultFrameStyle(), ...cloneFrame(n.frame) };
  if (Array.isArray(n.stroke_pressures) && n.stroke_pressures.length)
    n.stroke_pressures = n.stroke_pressures.map(clampStrokePressure);
  return n;
}

const SIMPLE_LAYER_KINDS = new Set([
  "rectangle",
  "diamond",
  "ellipse",
  "oval",
  "triangle",
  "cylinder",
  "parallelogram",
  "document",
  "cloud",
  "hexagon",
]);

function ensureUnlockedMetadata(node) {
  if (!node) return;
  if (node.kind === "Boundary" && !node.locked && !node.hidden && !node.resize)
    node.resize = defaultFrameResize();
  if (!node._wasLockedLoad || node.locked || node.hidden || node.asset) return;
  const stroke = Boolean(node.stroke_points?.length);
  const icon = String(node.kind ?? "").startsWith("icon:");
  if (!stroke && !icon && node.draggable !== false && !node.editableLabel)
    node.editableLabel = true;
  if (
    !stroke &&
    node.draggable !== false &&
    SIMPLE_LAYER_KINDS.has(node.kind) &&
    node.kind !== "text"
  ) {
    if (!node.appearance) {
      node.appearance = {
        fill: node.fill ?? null,
        stroke: node.stroke ?? null,
        style: { ...(node.shape_style ?? {}) },
        sketch: Boolean(node.sketch),
      };
    }
    if (!node.resolved) {
      const fill =
        node.appearance.fill ??
        graph?.palette?.defaults?.[node.kind] ??
        0xffffff;
      node.resolved = {
        ...node.appearance,
        fill,
        stroke:
          node.appearance.stroke ??
          graph?.palette?.outlines?.[fill] ??
          0x334155,
      };
    }
  }
  if (
    !node.resize &&
    node.draggable !== false &&
    (node.kind === "text" || SIMPLE_LAYER_KINDS.has(node.kind))
  ) {
    node.resize = {
      minWidth: 64,
      minHeight: 44,
      maxWidth: undefined,
      maxHeight: undefined,
      ratio: undefined,
    };
  }
  node._wasLockedLoad = false;
}

function layersSupported() {
  return Boolean(
    graph && (graph.board === "architecture" || graph.shapes || graph.search),
  );
}

function isLayerDescendant(node, ancestorId, byId) {
  const seen = new Set();
  let cursor = node?.parent ?? null;
  while (cursor && !seen.has(cursor)) {
    if (cursor === ancestorId) return true;
    seen.add(cursor);
    cursor = byId.get(cursor)?.parent ?? null;
  }
  return false;
}

function activeIsolation() {
  const id = layersState.isolatedId;
  if (!graph || !id) return null;
  const root = graph.nodes.find((n) => n.id === id);
  if (!root || root.hidden) return null;
  const byId = new Map(graph.nodes.map((n) => [n.id, n]));
  const ids = new Set([id]);
  for (const node of graph.nodes) {
    if (ids.has(node.id)) continue;
    if (isLayerDescendant(node, id, byId)) ids.add(node.id);
  }
  return { id, root, ids };
}

function syncLayerIsolationUI(isolation = activeIsolation()) {
  if (!layersBtn) return;
  layersBtn.classList.toggle("isolated", Boolean(isolation));
  layersIsolated.hidden = !isolation;
  if (isolation) {
    const title = nodeTitle(isolation.root) || isolation.root.id;
    layersIsolatedName.textContent = `Isolated: ${title}`;
    layersBtn.title = `Layers (⇧L) · Isolating ${title}`;
  } else {
    layersIsolatedName.textContent = "";
    layersBtn.title = "Layers (⇧L)";
  }
}

function snapshotLayers() {
  return new Map(
    (graph?.nodes ?? []).map((n) => [
      n.id,
      {
        userHidden: Boolean(n.userHidden),
        locked: Boolean(n.locked),
        pinned: Boolean(n.pinned),
        z: Number(n.z ?? 0),
        parent: n.parent ?? null,
        x: n.x,
        y: n.y,
        width: n.width,
        height: n.height,
        frame: n.kind === "Boundary" ? cloneFrame(n.frame) : null,
        resize: n.resize ? { ...n.resize } : null,
      },
    ]),
  );
}

function layersChanged(before) {
  for (const n of graph?.nodes ?? []) {
    const prev = before.get(n.id);
    if (!prev) continue;
    if (
      Boolean(n.userHidden) !== prev.userHidden ||
      Boolean(n.locked) !== prev.locked ||
      Boolean(n.pinned) !== prev.pinned ||
      Number(n.z ?? 0) !== prev.z ||
      (n.parent ?? null) !== prev.parent
    )
      return true;
  }
  return false;
}

function syncLayerNodeDom(n) {
  const button = buttons.get(n.id);
  if (!button) return;
  button.style.zIndex = String(Number(n.z ?? 0));
  button.classList.toggle("locked", Boolean(n.locked));
  if (n.kind === "Boundary") {
    ensureUnlockedMetadata(n);
    syncFrameToggle(n, button);
  }
}

function applyLayerMutation(statusMessage, mutateFn, reflowFrames = null) {
  if (!graph || saving || conflict || drag) return false;
  const before = snapshotLayers();
  mutateFn();
  if (!layersChanged(before)) {
    renderLayers();
    return false;
  }
  const entry = { layers: before, layersAfter: null };
  undo.push(entry);
  redo.length = 0;
  for (const n of graph.nodes) syncLayerNodeDom(n);
  renderLayers();
  syncLayerIsolationUI();
  controls();
  const reflow = reflowFrames?.length ? reflowFrames : null;
  const finish = () => {
    entry.layersAfter = snapshotLayers();
  };
  if (statusMessage) {
    collapseStatus = statusMessage;
    status(statusMessage);
    preview(reflow).then(() => {
      finish();
      if (collapseStatus === statusMessage) collapseStatus = null;
    });
  } else {
    preview(reflow).then(finish);
  }
  syncSearchAfterChange();
  return true;
}

function toggleLayerHidden(id) {
  const node = graph?.nodes?.find((n) => n.id === id);
  if (!node) return;
  const next = !node.userHidden;
  const title = nodeTitle(node) || node.id;
  applyLayerMutation(
    next ? `Hid ${title} — toggle the eye to show it` : `Showed ${title}`,
    () => {
      node.userHidden = next;
    },
  );
}

function toggleLayerLocked(id) {
  const node = graph?.nodes?.find((n) => n.id === id);
  if (!node) return;
  const next = !node.locked;
  const title = nodeTitle(node) || node.id;
  applyLayerMutation(next ? `Locked ${title}` : `Unlocked ${title}`, () => {
    node.locked = next;
  });
}

function applyPinChange(statusMessage, mutateFn) {
  if (!graph || editingBlocked()) return false;
  const before = snapshotLayers();
  mutateFn();
  if (!layersChanged(before)) {
    renderLayers();
    renderLayoutMenu();
    return false;
  }
  undo.push({ layers: before });
  redo.length = 0;
  for (const n of graph.nodes) syncLayerNodeDom(n);
  renderLayers();
  renderLayoutMenu();
  if (layoutPreview) {
    layoutPreview.baselineDirty = dirty(changes());
    layoutPreview.pinDirty = true;
    controls(statusMessage);
    previewLayoutPreset(layoutPreview.preset);
    return true;
  }
  controls();
  if (statusMessage) {
    collapseStatus = statusMessage;
    status(statusMessage);
    preview().then(() => {
      if (collapseStatus === statusMessage) collapseStatus = null;
    });
  } else preview();
  syncSearchAfterChange();
  return true;
}

function toggleNodePinned(nodeId) {
  if (!graph || editingBlocked()) return;
  const node = graph.nodes.find((n) => n.id === nodeId);
  if (!node) return;
  if (node.locked) {
    status("Layer is locked — unlock in Layers to edit");
    renderLayers();
    return;
  }
  const next = !node.pinned;
  const title = nodeTitle(node) || node.id;
  applyPinChange(next ? `Pinned ${title}` : `Unpinned ${title}`, () => {
    node.pinned = next;
  });
}

function toggleSelectedPinned() {
  if (!graph || editingBlocked()) return;
  const targets = orderedSelectedNodes().filter((n) => !n.locked);
  if (!targets.length) return;
  const pinAll = targets.some((n) => !n.pinned);
  const title =
    targets.length === 1
      ? nodeTitle(targets[0]) || targets[0].id
      : `${targets.length} nodes`;
  applyPinChange(pinAll ? `Pinned ${title}` : `Unpinned ${title}`, () => {
    for (const n of targets) n.pinned = pinAll;
  });
}

const layerOrderLabels = {
  back: "to back",
  backward: "backward",
  forward: "forward",
  front: "to front",
};

function reorderLayer(id, dir) {
  const node = graph?.nodes?.find((n) => n.id === id);
  if (!node) return;
  if (node.locked) {
    status("Layer is locked — unlock in Layers to edit");
    return;
  }
  const byId = new Map(graph.nodes.map((n) => [n.id, n]));
  const isBg = (n) => n.kind === "Boundary" || Number(n.z ?? 0) < 0;
  const orderIndex = new Map(graph.nodes.map((n, i) => [n.id, i]));
  const compare = (a, b) =>
    Number(a.z ?? 0) - Number(b.z ?? 0) ||
    orderIndex.get(a.id) - orderIndex.get(b.id);
  const bg = graph.nodes.filter(isBg).sort(compare);
  const fg = graph.nodes.filter((n) => !isBg(n)).sort(compare);
  const moveIn = (list, isBackground) => {
    const from = list.findIndex((n) => n.id === id);
    if (from < 0) return false;
    let target =
      dir === "front"
        ? list.length - 1
        : dir === "back"
          ? 0
          : dir === "forward"
            ? from + 1
            : from - 1;
    if (isBackground && node.kind === "Boundary") {
      let minTarget = 0;
      let maxTarget = list.length - 1;
      for (let i = 0; i < list.length; i++) {
        const other = list[i];
        if (other.id === id) continue;
        if (isLayerDescendant(other, id, byId))
          maxTarget = Math.min(maxTarget, i - 1);
        if (isLayerDescendant(node, other.id, byId))
          minTarget = Math.max(minTarget, i + 1);
      }
      target = Math.max(minTarget, Math.min(maxTarget, target));
    }
    target = Math.max(0, Math.min(list.length - 1, target));
    if (target === from) return false;
    const [moved] = list.splice(from, 1);
    list.splice(target, 0, moved);
    return true;
  };
  const background = isBg(node);
  const moved = background ? moveIn(bg, true) : moveIn(fg, false);
  if (!moved) {
    renderLayers();
    return;
  }
  const message = `Moved ${nodeTitle(node) || node.id} ${layerOrderLabels[dir] ?? dir}`;
  applyLayerMutation(message, () => {
    if (background) {
      bg.forEach((n, i) => {
        n.z = i - bg.length;
      });
    } else {
      fg.forEach((n, i) => {
        n.z = i;
      });
    }
  });
}

function reparentLayer(id, nextParent) {
  const node = graph?.nodes?.find((n) => n.id === id);
  if (!node) return;
  if (node.locked) {
    status("Layer is locked — unlock in Layers to edit");
    renderLayers();
    return;
  }
  const byId = new Map(graph.nodes.map((n) => [n.id, n]));
  const parentId = nextParent || null;
  if (parentId === id) {
    status("A boundary can't contain itself");
    renderLayers();
    return;
  }
  if (parentId === (node.parent ?? null)) {
    renderLayers();
    return;
  }
  if (parentId) {
    const target = byId.get(parentId);
    if (!target || target.kind !== "Boundary") {
      status("Parent must be a boundary");
      renderLayers();
      return;
    }
    if (isLayerDescendant(target, id, byId)) {
      status("Can't move a boundary inside its own descendant");
      renderLayers();
      return;
    }
  }
  const oldParentId = node.parent ?? null;
  const reflowFrames = [];
  const oldParent = oldParentId ? byId.get(oldParentId) : null;
  const newParent = parentId ? byId.get(parentId) : null;
  if (isReflowFrame(oldParent)) reflowFrames.push({ id: oldParentId });
  if (isReflowFrame(newParent)) reflowFrames.push({ id: parentId });
  const title = nodeTitle(node) || node.id;
  const message = parentId
    ? `Moved ${title} into ${nodeTitle(byId.get(parentId)) || parentId}`
    : `Moved ${title} to top level`;
  applyLayerMutation(
    message,
    () => {
      node.parent = parentId;
    },
    reflowFrames,
  );
}

function toggleLayerIsolation(id) {
  if (!graph) return;
  const node = graph.nodes.find((n) => n.id === id);
  if (!node) return;
  if (layersState.isolatedId === id) {
    clearLayerIsolation();
    return;
  }
  if (node.hidden) {
    status("Show this layer before isolating it");
    return;
  }
  layersState.isolatedId = id;
  syncLayerIsolationUI();
  applySearchHighlight();
  renderLayers();
  status(`Isolated ${nodeTitle(node) || node.id} · Esc to clear`);
}

function clearLayerIsolation() {
  if (!layersState.isolatedId) return;
  layersState.isolatedId = null;
  syncLayerIsolationUI();
  applySearchHighlight();
  renderLayers();
  status("Isolation cleared");
}

function setLayersPanel(open, refocus = false) {
  const next = Boolean(open) && Boolean(graph);
  if (next) {
    setHistoryMenu(false);
    if (layoutOpen || layoutPreview || layoutPending) cancelLayoutPreview();
    setPaperMenu(false);
    setStyleMenu(false);
    setViewsMenu(false);
    if (presentOpen) setPresentMenu(false);
    if (pagesOpen) setPagesMenu(false);
    if (linkPagePopoverOpen) setLinkPagePopover(false);
    if (portsPopoverOpen) setPortsPopover(false);
    closeComponentPopover();
    if (componentsOpen) setComponentsMenu(false);
    if (slashState) closeSlash(false);
  }
  layersState.open = next;
  layersPanel.hidden = !next;
  layersBtn.setAttribute("aria-expanded", String(next));
  if (next) {
    renderLayers();
    layersFilter.value = layersState.query;
    layersFilter.focus({ preventScroll: true });
  } else {
    if (document.activeElement === layersFilter) layersFilter.blur();
    renderLayers();
    if (refocus && graph) canvas.focus({ preventScroll: true });
  }
}

function closeLayersPanel(refocus = false) {
  setLayersPanel(false, refocus);
}

function toggleLayers() {
  if (!layersSupported()) return;
  setLayersPanel(!layersState.open, true);
}

function escapeLayers() {
  if (layersState.isolatedId) {
    clearLayerIsolation();
    return true;
  }
  if (layersState.open) {
    closeLayersPanel(true);
    return true;
  }
  return false;
}

function centerOnLayer(node) {
  if (!graph || !node || node.hidden) return;
  const width = canvas.clientWidth || window.innerWidth || 1024;
  const height = canvas.clientHeight || window.innerHeight || 768;
  let z = zoom;
  if (node.width > 260 || node.height > 180) {
    z = Math.min(
      (width - 80) / Math.max(node.width, 1),
      (height - 80) / Math.max(node.height, 1),
    );
    z = Math.max(0.25, Math.min(1.25, z));
  } else if (zoom < 0.6 || zoom > 1.6) {
    z = 1;
  }
  animateViewportTo({
    x: width / 2 - (node.x + node.width / 2) * z,
    y: height / 2 - (node.y + node.height / 2) * z,
    zoom: z,
  });
}

function selectLayer(id) {
  const node = graph?.nodes?.find((n) => n.id === id);
  if (!node) return;
  layersState.selectedId = id;
  if (node.hidden) {
    renderLayers();
    status(
      `${nodeTitle(node) || "Layer"} is hidden — show it to select on canvas`,
    );
    return;
  }
  select(node);
  renderLayers();
  centerOnLayer(node);
  status(`Selected ${nodeTitle(node) || node.id}`);
}

const LAYER_EYE_ON = `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M2 12s3.8-7 10-7 10 7 10 7-3.8 7-10 7S2 12 2 12Z"/><circle cx="12" cy="12" r="3"/></svg>`;
const LAYER_EYE_OFF = `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M2 12s3.8-7 10-7c2 0 3.8.6 5.3 1.5M22 12s-3.8 7-10 7c-2 0-3.8-.6-5.3-1.5"/><path d="m3 3 18 18"/></svg>`;
const LAYER_LOCK = `<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/></svg>`;
const LAYER_ISOLATE = `<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="7"/><circle cx="12" cy="12" r="2.5"/></svg>`;
const LAYER_PIN = `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 3h6l-1 6 3 3v2H7v-2l3-3-1-6Z"/><path d="M12 14v7"/></svg>`;

function layerBadgeLetter(badge) {
  const text = String(badge || "?").trim();
  return text ? text[0].toUpperCase() : "?";
}

function layerStateMatch(token, node, isolation) {
  switch (token) {
    case "hidden":
      return Boolean(node.hidden || node.userHidden);
    case "visible":
      return !node.hidden;
    case "locked":
      return Boolean(node.locked);
    case "unlocked":
      return !node.locked;
    case "pinned":
      return Boolean(node.pinned);
    case "unpinned":
      return !node.pinned;
    case "isolated":
      return Boolean(isolation?.ids.has(node.id));
    case "collapsed":
      return node.kind === "Boundary" && Boolean(node.collapsed);
    case "expanded":
      return node.kind === "Boundary" && !node.collapsed;
    case "boundary":
      return node.kind === "Boundary";
    case "userhidden":
      return Boolean(node.userHidden);
    default:
      return null;
  }
}

function layerFilterText(node, isolation) {
  const lines = String(node.label ?? "")
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean);
  const info = searchKindInfo(node.kind || "System");
  const badge = info.badge || node.kind || "Node";
  const title = lines[0] || badge;
  return [
    title,
    lines[1] || "",
    lines.slice(2).join(" "),
    node.kind || "",
    badge,
    ...(info.terms || []),
    node.hidden ? "hidden" : "visible",
    node.userHidden ? "userhidden user-hidden" : "",
    node.locked ? "locked" : "unlocked",
    node.pinned ? "pinned" : "unpinned",
    node.kind === "Boundary" ? "boundary" : "",
    node.kind === "Boundary" ? (node.collapsed ? "collapsed" : "expanded") : "",
    isolation?.ids.has(node.id) ? "isolated" : "",
    String(node.id ?? ""),
  ]
    .join(" ")
    .toLowerCase();
}

function renderLayers() {
  if (!layersBtn) return;
  const supported = layersSupported();
  layersBtn.hidden = !supported;
  if (!supported) {
    layersPanel.hidden = true;
    layersState.open = false;
    layersBtn.setAttribute("aria-expanded", "false");
    if (layersList) layersList.replaceChildren();
    if (layersActions) layersActions.hidden = true;
    return;
  }
  const nodes = graph?.nodes ?? [];
  const isolation = activeIsolation();
  syncLayerIsolationUI(isolation);
  layersCount.textContent = nodes.length ? String(nodes.length) : "";
  if (!layersState.open) {
    layersList.replaceChildren();
    layersActions.hidden = true;
    return;
  }
  const tokens = String(layersState.query ?? "")
    .trim()
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean);
  const byId = new Map(nodes.map((n) => [n.id, n]));
  const matched = new Map();
  if (tokens.length) {
    for (const n of nodes) {
      const text = layerFilterText(n, isolation);
      matched.set(
        n.id,
        tokens.every((token) => {
          const state = layerStateMatch(token, n, isolation);
          return state !== null ? state : text.includes(token);
        }),
      );
    }
  }
  const childrenOf = new Map();
  const roots = [];
  for (const n of nodes) {
    const parentId =
      n.parent && n.parent !== n.id && byId.has(n.parent) ? n.parent : null;
    if (parentId) {
      if (!childrenOf.has(parentId)) childrenOf.set(parentId, []);
      childrenOf.get(parentId).push(n);
    } else roots.push(n);
  }
  const compare = (a, b) =>
    Number(b.z ?? 0) - Number(a.z ?? 0) ||
    String(nodeTitle(a)).localeCompare(String(nodeTitle(b))) ||
    String(a.id).localeCompare(String(b.id));
  const visited = new Set();
  const ordered = [];
  const walk = (node, depth) => {
    if (visited.has(node.id)) return;
    visited.add(node.id);
    if (!tokens.length || matched.get(node.id)) ordered.push({ node, depth });
    const kids = (childrenOf.get(node.id) ?? []).slice().sort(compare);
    for (const kid of kids) walk(kid, depth + 1);
  };
  for (const root of roots.slice().sort(compare)) walk(root, 0);
  for (const node of nodes) if (!visited.has(node.id)) walk(node, 0);
  const matchedCount = tokens.length
    ? nodes.filter((n) => matched.get(n.id)).length
    : nodes.length;
  layersTotal.textContent = tokens.length
    ? `${matchedCount} / ${nodes.length} ${nodes.length === 1 ? "layer" : "layers"}`
    : `${nodes.length} ${nodes.length === 1 ? "layer" : "layers"}`;
  const busy = saving || conflict || Boolean(drag);
  const focusRow = (() => {
    const active = document.activeElement;
    if (!active || !layersList.contains(active)) return null;
    const row = active.closest(".layer-row");
    if (!row) return null;
    const action = active.classList.contains("layer-ctl")
      ? active.dataset.action
      : "pick";
    return { id: row.dataset.id, action };
  })();
  const fragment = document.createDocumentFragment();
  const rowById = new Map();
  for (const { node, depth } of ordered) {
    const row = document.createElement("div");
    row.className = "layer-row";
    row.dataset.id = node.id;
    row.dataset.kind = node.kind || "";
    row.setAttribute("role", "treeitem");
    row.setAttribute("aria-level", String(depth + 1));
    row.setAttribute(
      "aria-selected",
      String(layersState.selectedId === node.id),
    );
    row.style.setProperty("--depth", String(depth));
    const hidden = Boolean(node.hidden) || Boolean(node.userHidden);
    const selected = layersState.selectedId === node.id;
    const isolated = Boolean(isolation?.ids.has(node.id));
    row.classList.toggle("selected", selected);
    row.classList.toggle("is-hidden", hidden);
    row.classList.toggle("is-isolated", isolated);
    const info = searchKindInfo(node.kind || "System");
    const badge = info.badge || node.kind || "Node";
    const title = nodeTitle(node) || node.id;
    const pick = document.createElement("button");
    pick.type = "button";
    pick.className = "layer-pick";
    pick.title = node.label ? String(node.label) : title;
    pick.setAttribute(
      "aria-label",
      `Select layer ${title}${node.locked ? " (locked)" : ""}`,
    );
    const kind = document.createElement("span");
    kind.className = "layer-kind";
    kind.setAttribute("aria-hidden", "true");
    kind.textContent = layerBadgeLetter(badge);
    kind.title = badge;
    const label = document.createElement("span");
    label.className = "layer-title";
    label.textContent = title;
    pick.append(kind, label);
    const tags = [];
    if (hidden) tags.push(["hidden-tag", "Hidden", "Layer is hidden"]);
    if (node.locked) tags.push(["locked-tag", "Locked", "Layer is locked"]);
    if (node.pinned)
      tags.push(["pinned-tag", "Pinned", "Pinned in place during layouts"]);
    if (node.kind === "Boundary" && node.collapsed)
      tags.push(["collapsed-tag", "Collapsed", "Boundary is collapsed"]);
    if (tags.length) {
      const meta = document.createElement("span");
      meta.className = "layer-meta";
      for (const [cls, text, tip] of tags) {
        const tag = document.createElement("span");
        tag.className = `layer-tag ${cls}`;
        tag.textContent = text;
        tag.title = tip;
        meta.append(tag);
      }
      pick.append(meta);
    }
    const vis = document.createElement("button");
    vis.type = "button";
    vis.className = `layer-ctl vis ${node.userHidden ? "off" : "on"}`;
    vis.dataset.action = "vis";
    vis.disabled = busy;
    vis.setAttribute("aria-pressed", String(!node.userHidden));
    vis.title = node.userHidden ? "Show layer" : "Hide layer";
    vis.setAttribute(
      "aria-label",
      `${node.userHidden ? "Show" : "Hide"} layer ${title}`,
    );
    vis.innerHTML = node.userHidden ? LAYER_EYE_OFF : LAYER_EYE_ON;
    vis.onclick = (e) => {
      e.stopPropagation();
      toggleLayerHidden(node.id);
    };
    const lock = document.createElement("button");
    lock.type = "button";
    lock.className = `layer-ctl lock ${node.locked ? "on" : "off"}`;
    lock.dataset.action = "lock";
    lock.disabled = busy;
    lock.setAttribute("aria-pressed", String(Boolean(node.locked)));
    lock.title = node.locked ? "Unlock layer" : "Lock layer";
    lock.setAttribute(
      "aria-label",
      `${node.locked ? "Unlock" : "Lock"} layer ${title}`,
    );
    lock.innerHTML = LAYER_LOCK;
    lock.onclick = (e) => {
      e.stopPropagation();
      toggleLayerLocked(node.id);
    };
    const pin = document.createElement("button");
    pin.type = "button";
    pin.className = `layer-ctl pin ${node.pinned ? "on" : "off"}`;
    pin.dataset.action = "pin";
    pin.disabled = busy || Boolean(node.locked) || editingBlocked();
    pin.setAttribute("aria-pressed", String(Boolean(node.pinned)));
    pin.title = node.locked
      ? "Unlock layer to pin"
      : node.pinned
        ? "Unpin layer"
        : "Pin layer in place during layouts";
    pin.setAttribute(
      "aria-label",
      `${node.pinned ? "Unpin" : "Pin"} layer ${title}`,
    );
    pin.innerHTML = LAYER_PIN;
    pin.onclick = (e) => {
      e.stopPropagation();
      toggleNodePinned(node.id);
    };
    const iso = document.createElement("button");
    iso.type = "button";
    iso.className = `layer-ctl iso ${layersState.isolatedId === node.id ? "on" : "off"}`;
    iso.dataset.action = "iso";
    iso.disabled = Boolean(drag) || Boolean(node.hidden);
    iso.setAttribute(
      "aria-pressed",
      String(layersState.isolatedId === node.id),
    );
    iso.title =
      layersState.isolatedId === node.id
        ? "Clear isolation"
        : node.hidden
          ? "Show layer to isolate"
          : "Isolate layer";
    iso.setAttribute(
      "aria-label",
      `${layersState.isolatedId === node.id ? "Clear isolation for" : "Isolate"} ${title}`,
    );
    iso.innerHTML = LAYER_ISOLATE;
    iso.onclick = (e) => {
      e.stopPropagation();
      toggleLayerIsolation(node.id);
    };
    row.onclick = () => selectLayer(node.id);
    row.append(pick, vis, lock, pin, iso);
    rowById.set(node.id, row);
    fragment.append(row);
  }
  if (!ordered.length) {
    const empty = document.createElement("div");
    empty.className = "layers-empty";
    empty.textContent = tokens.length
      ? `No layers match “${String(layersState.query).trim()}”`
      : "No layers yet.";
    fragment.append(empty);
  }
  layersList.replaceChildren(fragment);
  if (focusRow) {
    const row = rowById.get(focusRow.id);
    const el =
      focusRow.action === "pick"
        ? row?.querySelector(".layer-pick")
        : row?.querySelector(`.layer-ctl[data-action="${focusRow.action}"]`);
    if (el && !el.disabled) el.focus({ preventScroll: true });
  }
  const selected = layersState.selectedId
    ? nodes.find((n) => n.id === layersState.selectedId)
    : null;
  if (!selected) layersState.selectedId = null;
  layersActions.hidden = !selected;
  if (selected) {
    layersSelectedName.textContent = nodeTitle(selected) || selected.id;
    const lockedOut = Boolean(selected.locked) || saving || conflict;
    layerOrderButtons.back.disabled = lockedOut;
    layerOrderButtons.down.disabled = lockedOut;
    layerOrderButtons.up.disabled = lockedOut;
    layerOrderButtons.front.disabled = lockedOut;
    layersParent.replaceChildren();
    const top = document.createElement("option");
    top.value = "";
    top.textContent = "Top level";
    layersParent.append(top);
    const boundaries = nodes
      .filter(
        (n) =>
          n.kind === "Boundary" &&
          n.id !== selected.id &&
          !isLayerDescendant(n, selected.id, byId),
      )
      .sort(
        (a, b) =>
          String(nodeTitle(a)).localeCompare(String(nodeTitle(b))) ||
          String(a.id).localeCompare(String(b.id)),
      );
    for (const boundary of boundaries) {
      const option = document.createElement("option");
      option.value = boundary.id;
      option.textContent = `${nodeTitle(boundary) || boundary.id}${boundary.hidden ? " (hidden)" : ""}`;
      layersParent.append(option);
    }
    layersParent.value = selected.parent ?? "";
    if (layersParent.selectedIndex < 0) layersParent.value = "";
    layersParent.disabled = lockedOut;
  }
}

function isRegionNode(node) {
  return Boolean(
    node &&
    !node.hidden &&
    (node.kind === "Boundary" ||
      graph.nodes.some((child) => !child.hidden && child.parent === node.id)),
  );
}
function resolvedEndpointId(nodeId) {
  const byId = new Map((graph?.nodes ?? []).map((node) => [node.id, node]));
  let current = byId.get(nodeId);
  if (!current) return null;
  const seen = new Set();
  let resolved = null;
  for (let depth = 0; current && depth < 32; depth++) {
    if (seen.has(current.id)) break;
    seen.add(current.id);
    if (!current.hidden && current.collapsed) resolved = current.id;
    const parentId = current.parent;
    if (!parentId) break;
    current = byId.get(parentId);
  }
  if (resolved) return resolved;
  const node = byId.get(nodeId);
  return node && !node.hidden ? nodeId : null;
}
function regionLabel(node) {
  for (const line of String(node?.label ?? "").split(/\r?\n/)) {
    const text = line.trim();
    if (text) return text;
  }
  return "";
}
function bookmarkWorldCenter(vp) {
  const z = Number(vp?.zoom),
    x = Number(vp?.x),
    y = Number(vp?.y);
  if (
    !Number.isFinite(z) ||
    z <= 0 ||
    !Number.isFinite(x) ||
    !Number.isFinite(y)
  )
    return null;
  return {
    x: (-x + canvas.clientWidth * 0.5) / z,
    y: (-y + canvas.clientHeight * 0.5) / z,
  };
}
function viewportMatchesBookmark(bm) {
  const vp = bm?.viewport;
  if (!vp) return false;
  const bz = Number(vp.zoom),
    bx = Number(vp.x),
    by = Number(vp.y);
  if (!Number.isFinite(bz) || !Number.isFinite(bx) || !Number.isFinite(by))
    return false;
  return (
    Math.abs(zoom - bz) / Math.max(bz, 0.01) < 0.06 &&
    Math.abs(tx - bx) < 12 &&
    Math.abs(ty - by) < 12
  );
}
function graphFitsView() {
  const nodes = graph?.nodes?.filter((n) => !n.hidden) ?? [];
  if (!nodes.length) return true;
  const width = canvas.clientWidth,
    height = canvas.clientHeight;
  for (const node of nodes) {
    const left = tx + node.x * zoom,
      top = ty + node.y * zoom,
      right = tx + (node.x + node.width) * zoom,
      bottom = ty + (node.y + node.height) * zoom;
    if (left < 8 || top < 8 || right > width - 8 || bottom > height - 8)
      return false;
  }
  return true;
}
function computeMinimapBounds() {
  let minX = Infinity,
    minY = Infinity,
    maxX = -Infinity,
    maxY = -Infinity,
    hasContent = false;
  const include = (x, y) => {
    if (!Number.isFinite(x) || !Number.isFinite(y)) return;
    minX = Math.min(minX, x);
    minY = Math.min(minY, y);
    maxX = Math.max(maxX, x);
    maxY = Math.max(maxY, y);
    hasContent = true;
  };
  for (const node of graph?.nodes ?? []) {
    if (node.hidden) continue;
    const x = Number(node.x),
      y = Number(node.y),
      w = Number(node.width),
      h = Number(node.height);
    if (![x, y, w, h].every(Number.isFinite)) continue;
    include(x, y);
    include(x + w, y + h);
  }
  for (const bm of graph?.bookmarks ?? []) {
    const center = bookmarkWorldCenter(bm?.viewport);
    if (center) include(center.x, center.y);
  }
  for (const collab of graph?.collaborators ?? []) {
    const cursor = collab?.cursor;
    if (!cursor) continue;
    const x = Number(cursor.x),
      y = Number(cursor.y);
    if (Number.isFinite(x) && Number.isFinite(y)) include(x, y);
  }
  if (!hasContent) return null;
  let x = minX - 50,
    y = minY - 50;
  let w = maxX - minX + 100,
    h = maxY - minY + 100;
  if (w < 100) {
    x -= (100 - w) / 2;
    w = 100;
  }
  if (h < 100) {
    y -= (100 - h) / 2;
    h = 100;
  }
  return { x, y, w, h };
}
function minimapTransform(bounds) {
  const innerW = MINIMAP_W - MINIMAP_PAD * 2,
    innerH = MINIMAP_H - MINIMAP_PAD * 2;
  const scale = Math.min(innerW / bounds.w, innerH / bounds.h);
  const offsetX = (innerW - bounds.w * scale) / 2 + MINIMAP_PAD;
  const offsetY = (innerH - bounds.h * scale) / 2 + MINIMAP_PAD;
  return { scale, offsetX, offsetY };
}
function focusRegion(nodeId) {
  const node = graph?.nodes?.find((n) => n.id === nodeId && !n.hidden);
  if (!node) return;
  const width = canvas.clientWidth,
    height = canvas.clientHeight,
    padding = 44;
  const fitZoom = Math.min(
    (width - padding * 2) / Math.max(1, node.width),
    (height - padding * 2) / Math.max(1, node.height),
  );
  const targetZoom = Math.max(0.25, Math.min(1.5, fitZoom));
  const cx = node.x + node.width / 2,
    cy = node.y + node.height / 2;
  animateViewportTo({
    x: width / 2 - cx * targetZoom,
    y: height / 2 - cy * targetZoom,
    zoom: targetZoom,
  });
  status("Focused " + (regionLabel(node) || "region"));
}
function focusCollaborator(collab) {
  const cursor = collab?.cursor;
  if (!cursor || !Number.isFinite(cursor.x) || !Number.isFinite(cursor.y))
    return;
  const width = canvas.clientWidth,
    height = canvas.clientHeight;
  animateViewportTo({
    x: width / 2 - cursor.x * zoom,
    y: height / 2 - cursor.y * zoom,
    zoom,
  });
  status("Following " + (collab.name ?? "collaborator"));
}
function panToMinimapClient(clientX, clientY) {
  const rect = $("minimap").getBoundingClientRect();
  if (!rect.width || !rect.height) return;
  const bounds = computeMinimapBounds();
  if (!bounds) return;
  const { scale, offsetX, offsetY } = minimapTransform(bounds);
  const mx = (clientX - rect.left) * (MINIMAP_W / rect.width);
  const my = (clientY - rect.top) * (MINIMAP_H / rect.height);
  const flowX = bounds.x + (mx - offsetX) / scale;
  const flowY = bounds.y + (my - offsetY) / scale;
  cancelCamera();
  tx = canvas.clientWidth * 0.5 - flowX * zoom;
  ty = canvas.clientHeight * 0.5 - flowY * zoom;
  view();
}
function toggleMinimap() {
  const effectiveExpanded =
    minimapExpanded !== null
      ? minimapExpanded
      : !graphFitsView() && canvas.clientWidth > 640;
  minimapExpanded = !effectiveExpanded;
  renderMinimap();
}
function nodeFillColor(node) {
  return hexColor(node?.fill ?? node?.resolved?.fill ?? node?.appearance?.fill);
}
function nodeStrokeColor(node) {
  return hexColor(
    node?.stroke ?? node?.resolved?.stroke ?? node?.appearance?.stroke,
  );
}
function collaboratorSelectionIds(collab) {
  const ids = new Set();
  for (const entry of Array.isArray(collab?.selection)
    ? collab.selection
    : []) {
    const id =
      typeof entry === "string"
        ? entry
        : (entry?.id ?? entry?.nodeId ?? entry?.node);
    if (typeof id === "string") ids.add(id);
  }
  return ids;
}
function svgEl(tag, attrs) {
  const el = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [key, value] of Object.entries(attrs))
    if (value != null) el.setAttribute(key, String(value));
  return el;
}
function renderMinimap() {
  if (!graph) {
    minimapWrap.hidden = true;
    return;
  }
  const bounds = computeMinimapBounds();
  if (!bounds || focus.on) {
    minimapWrap.hidden = true;
    return;
  }
  minimapWrap.hidden = false;
  const effectiveExpanded =
    minimapExpanded !== null
      ? minimapExpanded
      : !graphFitsView() && canvas.clientWidth > 640;
  minimapToggle.hidden = effectiveExpanded;
  minimapEl.hidden = !effectiveExpanded;
  const badgeCount =
    (graph.bookmarks?.length || 0) + (graph.collaborators?.length || 0);
  minimapBadge.hidden = badgeCount === 0;
  minimapBadge.textContent = badgeCount > 0 ? String(badgeCount) : "";
  const reserve = effectiveExpanded
    ? canvas.clientWidth <= 480
      ? 188
      : 240
    : 92;
  const canvasRight = canvas.getBoundingClientRect().right;
  let overlaps = false;
  for (const id of ["route", "format"]) {
    const el = $(id);
    if (
      !el.hidden &&
      el.getBoundingClientRect().right + 12 > canvasRight - reserve
    ) {
      overlaps = true;
      break;
    }
  }
  minimapWrap.classList.toggle("lifted", overlaps);
  if (!effectiveExpanded) return;

  minimapSvg.replaceChildren();
  minimapOverlays.replaceChildren();
  const { scale, offsetX, offsetY } = minimapTransform(bounds);
  const project = (x, y) => ({
    x: offsetX + (x - bounds.x) * scale,
    y: offsetY + (y - bounds.y) * scale,
  });
  const nodes = (graph.nodes ?? []).filter(
    (n) => !n.hidden && [n.x, n.y, n.width, n.height].every(Number.isFinite),
  );
  const visibleById = new Map(nodes.map((node) => [node.id, node]));
  const regions = nodes
    .filter(isRegionNode)
    .sort((a, b) => (a.z ?? 0) - (b.z ?? 0));
  const regionSet = new Set(regions);
  const blocks = nodes
    .filter((node) => !regionSet.has(node))
    .sort((a, b) => (a.z ?? 0) - (b.z ?? 0));
  const searching = Boolean(searchHighlight?.active);
  const isolated = searching ? null : activeIsolation();

  // 1. Named regions
  const regionLayouts = [];
  for (const node of regions) {
    const p = project(node.x, node.y);
    const width = Math.max(1, node.width * scale),
      height = Math.max(1, node.height * scale);
    regionLayouts.push({
      node,
      x: p.x,
      y: p.y,
      w: node.width * scale,
      h: node.height * scale,
    });
    const strokeHex = nodeStrokeColor(node);
    const tintHex = nodeFillColor(node) ?? strokeHex;
    const outlineHex = strokeHex ?? tintHex;
    const attrs = {
      x: p.x,
      y: p.y,
      width,
      height,
      rx: 3,
      "stroke-width": 1,
      "stroke-dasharray": "3 2",
    };
    if (tintHex) {
      attrs.fill = tintHex;
      attrs["fill-opacity"] = 0.12;
    } else attrs.fill = "rgba(100,116,139,0.10)";
    if (searching) {
      if (searchHighlight.activeNodeId === node.id) {
        attrs.stroke = "#2563eb";
        attrs["stroke-width"] = 2;
        attrs.opacity = 1;
        if (tintHex) {
          attrs.fill = "#2563eb";
          attrs["fill-opacity"] = 0.16;
        } else attrs.fill = "rgba(37,99,235,0.14)";
      } else if (searchHighlight.matchedNodeIds.has(node.id)) {
        attrs.stroke = "#f59e0b";
        attrs["stroke-width"] = 1.6;
        attrs.opacity = 1;
        if (tintHex) {
          attrs.fill = "#f59e0b";
          attrs["fill-opacity"] = 0.16;
        } else attrs.fill = "rgba(245,158,11,0.14)";
      } else {
        attrs.opacity = 0.22;
      }
    } else if (selection.has(node)) attrs.stroke = "#2563eb";
    else if (outlineHex) {
      attrs.stroke = outlineHex;
      attrs["stroke-opacity"] = 0.65;
    } else attrs.stroke = "rgba(100,116,139,0.45)";
    if (isolated && !isolated.ids.has(node.id)) attrs.opacity = 0.22;
    minimapSvg.append(svgEl("rect", attrs));
  }

  // 2. Edges
  for (const edge of graph.edges ?? []) {
    if (edge.hidden || edge.temporary) continue;
    const srcId = resolvedEndpointId(edge.source);
    const tgtId = resolvedEndpointId(edge.target);
    if (!srcId || !tgtId || srcId === tgtId) continue;
    const source = visibleById.get(srcId),
      target = visibleById.get(tgtId);
    if (!source || !target) continue;
    const a = project(
      source.x + source.width / 2,
      source.y + source.height / 2,
    );
    const b = project(
      target.x + target.width / 2,
      target.y + target.height / 2,
    );
    const active = selection.has(source) || selection.has(target);
    const edgeAttrs = {
      x1: a.x,
      y1: a.y,
      x2: b.x,
      y2: b.y,
      stroke: active ? "rgba(37,99,235,0.55)" : "rgba(100,116,139,0.28)",
      "stroke-width": 1,
      "stroke-linecap": "round",
    };
    if (searching) {
      if (searchHighlight.activeEdgeId === edge.id) {
        edgeAttrs.stroke = "#2563eb";
        edgeAttrs["stroke-width"] = 2;
        edgeAttrs.opacity = 1;
      } else if (searchHighlight.matchedEdgeIds.has(edge.id)) {
        edgeAttrs.stroke = "#d97706";
        edgeAttrs["stroke-width"] = 1.5;
        edgeAttrs.opacity = 1;
      } else {
        edgeAttrs.opacity = 0.22;
      }
    } else if (isolated) {
      const sourceIn = isolated.ids.has(srcId);
      const targetIn = isolated.ids.has(tgtId);
      if (!sourceIn && !targetIn) edgeAttrs.opacity = 0.22;
      else if (sourceIn !== targetIn) edgeAttrs.opacity = 0.55;
    }
    minimapSvg.append(svgEl("line", edgeAttrs));
  }

  // 3. Non-region nodes
  for (const node of blocks) {
    const p = project(node.x, node.y);
    const width = Math.max(3, node.width * scale),
      height = Math.max(2.5, node.height * scale);
    const selected = selection.has(node);
    const attrs = { x: p.x, y: p.y, width, height, rx: 2 };
    if (searching) {
      if (searchHighlight.activeNodeId === node.id) {
        Object.assign(attrs, {
          fill: "#2563eb",
          stroke: "#1d4ed8",
          "stroke-width": 2,
          opacity: 1,
        });
      } else if (searchHighlight.matchedNodeIds.has(node.id)) {
        Object.assign(attrs, {
          fill: "#f59e0b",
          stroke: "#b45309",
          "stroke-width": 1.2,
          opacity: 1,
        });
      } else {
        attrs.fill = nodeFillColor(node) ?? "#94a3b8";
        attrs.opacity = 0.22;
      }
    } else if (selected) {
      Object.assign(attrs, {
        fill: "#2563eb",
        stroke: "#93c5fd",
        "stroke-width": 1.5,
      });
    } else {
      attrs.fill = nodeFillColor(node) ?? "#94a3b8";
      attrs.opacity = 0.72;
    }
    if (isolated && !isolated.ids.has(node.id)) attrs.opacity = 0.22;
    minimapSvg.append(svgEl("rect", attrs));
  }

  // 4. Collaborator selections and viewports
  for (const collab of graph.collaborators ?? []) {
    const color = hexColor(collab?.color) || "#f59e0b";
    for (const id of collaboratorSelectionIds(collab)) {
      const node = visibleById.get(id);
      if (!node) continue;
      const p = project(node.x, node.y);
      minimapSvg.append(
        svgEl("rect", {
          x: p.x - 1,
          y: p.y - 1,
          width: Math.max(3, node.width * scale) + 2,
          height: Math.max(2.5, node.height * scale) + 2,
          rx: 3,
          fill: "none",
          stroke: color,
          "stroke-width": 1.5,
        }),
      );
    }
    const vp = collab?.viewport;
    const vx = Number(vp?.x),
      vy = Number(vp?.y),
      vz = Number(vp?.zoom);
    if (
      Number.isFinite(vx) &&
      Number.isFinite(vy) &&
      Number.isFinite(vz) &&
      vz > 0
    ) {
      const q = project(-vx / vz, -vy / vz);
      minimapSvg.append(
        svgEl("rect", {
          x: q.x,
          y: q.y,
          width: (canvas.clientWidth / vz) * scale,
          height: (canvas.clientHeight / vz) * scale,
          rx: 2,
          fill: color,
          "fill-opacity": 0.08,
          stroke: color,
          "stroke-opacity": 0.4,
          "stroke-width": 1,
        }),
      );
    }
  }

  // 5. Current viewport
  if (zoom > 0) {
    const vp = project(-tx / zoom, -ty / zoom);
    minimapSvg.append(
      svgEl("rect", {
        x: vp.x,
        y: vp.y,
        width: (canvas.clientWidth / zoom) * scale,
        height: (canvas.clientHeight / zoom) * scale,
        rx: 2,
        fill: "rgba(37, 99, 235, 0.11)",
        stroke: "#2563eb",
        "stroke-width": 1.5,
      }),
    );
  }

  // Named region chips
  const placedChips = [];
  const closeBox = { x: MINIMAP_W - 26, y: 0, w: 26, h: 24 };
  const hits = (a, b, gap) =>
    a.x < b.x + b.w + gap &&
    a.x + a.w + gap > b.x &&
    a.y < b.y + b.h + gap &&
    a.y + a.h + gap > b.y;
  for (const [index, { node, x, y, w, h }] of regionLayouts.entries()) {
    if (placedChips.length >= 6) break;
    const label = regionLabel(node);
    if (!label || w < 34 || h < 16) continue;
    const chipW = Math.min(88, Math.max(18, label.length * 5.2 + 10));
    const above = { x: x + 2, y: y - 15, w: chipW, h: 13 };
    const clearAbove =
      y >= 17 &&
      !hits(above, closeBox, 0) &&
      regionLayouts.every((other, otherIndex) =>
        otherIndex === index ? true : !hits(above, other, 0),
      );
    const chip = clearAbove ? above : { x: x + 2, y: y + 2, w: chipW, h: 13 };
    if (
      chip.x < 0 ||
      chip.y < 0 ||
      chip.x + chip.w > MINIMAP_W ||
      chip.y + chip.h > MINIMAP_H
    )
      continue;
    if (hits(chip, closeBox, 0)) continue;
    if (placedChips.some((placed) => hits(chip, placed, 2))) continue;
    placedChips.push(chip);
    const button = document.createElement("button");
    button.type = "button";
    button.className = "minimap-region";
    button.textContent = label;
    button.title = `Focus ${label}`;
    button.setAttribute("aria-label", `Focus region: ${label}`);
    if (searching) {
      const active = searchHighlight.activeNodeId === node.id;
      const matched = searchHighlight.matchedNodeIds.has(node.id);
      if (active || matched) {
        button.style.borderColor = active ? "#2563eb" : "#f59e0b";
        button.style.color = active ? "#1d4ed8" : "#92400e";
      } else button.style.opacity = "0.35";
    } else if (isolated && !isolated.ids.has(node.id))
      button.style.opacity = "0.35";
    button.style.left = `${(chip.x / MINIMAP_W) * 100}%`;
    button.style.top = `${(chip.y / MINIMAP_H) * 100}%`;
    button.onclick = (e) => {
      e.stopPropagation();
      focusRegion(node.id);
    };
    minimapOverlays.append(button);
  }

  // Bookmark pins
  const placedPins = [];
  for (const [index, bm] of (graph.bookmarks ?? []).entries()) {
    const center = bookmarkWorldCenter(bm?.viewport);
    if (!center) continue;
    const p = project(center.x, center.y);
    let x = Math.max(12, Math.min(MINIMAP_W - 12, p.x));
    let y = Math.max(12, Math.min(MINIMAP_H - 12, p.y));
    if (placedPins.some((pin) => Math.hypot(pin.x - x, pin.y - y) < 14)) {
      search: for (let ring = 1; ring <= 3; ring++) {
        for (let step = 0; step < 8; step++) {
          const angle = (step * Math.PI) / 4 + (ring % 2 ? 0 : Math.PI / 4);
          const nx = Math.max(
            12,
            Math.min(MINIMAP_W - 12, p.x + Math.cos(angle) * 14 * ring),
          );
          const ny = Math.max(
            12,
            Math.min(MINIMAP_H - 12, p.y + Math.sin(angle) * 14 * ring),
          );
          if (
            !placedPins.some((pin) => Math.hypot(pin.x - nx, pin.y - ny) < 14)
          ) {
            x = nx;
            y = ny;
            break search;
          }
        }
      }
    }
    placedPins.push({ x, y });
    const name = bm.name ?? "";
    const button = document.createElement("button");
    button.type = "button";
    button.className = "minimap-bookmark";
    button.classList.toggle("active", viewportMatchesBookmark(bm));
    button.textContent = index < 9 ? String(index + 1) : "•";
    button.title = `${index + 1} · ${name} · Click to jump`;
    button.setAttribute("aria-label", `Jump to view ${index + 1}: ${name}`);
    button.style.left = `${(x / MINIMAP_W) * 100}%`;
    button.style.top = `${(y / MINIMAP_H) * 100}%`;
    button.onclick = (e) => {
      e.stopPropagation();
      jumpToBookmark(index);
    };
    minimapOverlays.append(button);
  }

  // Collaborator cursor badges
  for (const collab of graph.collaborators ?? []) {
    const cursor = collab?.cursor;
    if (!cursor || !Number.isFinite(cursor.x) || !Number.isFinite(cursor.y))
      continue;
    const p = project(cursor.x, cursor.y);
    let x = Math.max(12, Math.min(MINIMAP_W - 12, p.x));
    let y = Math.max(12, Math.min(MINIMAP_H - 12, p.y));
    if (placedPins.some((pin) => Math.hypot(pin.x - x, pin.y - y) < 16)) {
      search: for (let ring = 1; ring <= 3; ring++) {
        for (let step = 0; step < 8; step++) {
          const angle = (step * Math.PI) / 4 + (ring % 2 ? 0 : Math.PI / 4);
          const nx = Math.max(
            12,
            Math.min(MINIMAP_W - 12, p.x + Math.cos(angle) * 16 * ring),
          );
          const ny = Math.max(
            12,
            Math.min(MINIMAP_H - 12, p.y + Math.sin(angle) * 16 * ring),
          );
          if (
            !placedPins.some((pin) => Math.hypot(pin.x - nx, pin.y - ny) < 16)
          ) {
            x = nx;
            y = ny;
            break search;
          }
        }
      }
    }
    placedPins.push({ x, y });
    const color = hexColor(collab.color) || "#f59e0b";
    const name = collab.name ?? "Collaborator";
    const button = document.createElement("button");
    button.type = "button";
    button.className = "minimap-collab";
    button.textContent = collaboratorInitials(collab.name);
    button.style.left = `${(x / MINIMAP_W) * 100}%`;
    button.style.top = `${(y / MINIMAP_H) * 100}%`;
    button.style.background = color;
    button.style.color = contrastText(color);
    button.title = `Follow ${name}`;
    button.setAttribute("aria-label", `Follow ${name}`);
    button.onclick = (e) => {
      e.stopPropagation();
      focusCollaborator(collab);
    };
    minimapOverlays.append(button);
  }
}

async function request(path, method = "GET", edits, signal) {
  const options = { method, signal };
  if (edits) {
    options.headers = { "Content-Type": "application/json" };
    options.body = JSON.stringify({ revision: graph.revision, ...edits });
  }
  const response = await fetch(path, options);
  const result = await response.json();
  if (response.status === 409) conflict = true;
  if (!response.ok) throw new Error(result.error);
  return result;
}

function semanticThresholds() {
  const thresholds = graph?.semanticZoom ?? {};
  return {
    systemMax: Number.isFinite(thresholds.systemMax)
      ? thresholds.systemMax
      : 0.55,
    serviceMax: Number.isFinite(thresholds.serviceMax)
      ? thresholds.serviceMax
      : 0.9,
  };
}

function resolveDetailTier() {
  if (semanticZoomMode !== "auto") return semanticZoomMode;
  const { systemMax, serviceMax } = semanticThresholds();
  if (zoom < systemMax) return "system";
  if (zoom < serviceMax) return "service";
  return "detail";
}

function boundaryChildCount(nodeId) {
  if (!graph?.nodes) return 0;
  const self = graph.nodes.find((node) => node.id === nodeId);
  if (typeof self?.childCount === "number") return self.childCount;
  const byId = new Map(graph.nodes.map((node) => [node.id, node]));
  let count = 0;
  for (const node of graph.nodes) {
    if (node.id === nodeId || node.kind === "Boundary") continue;
    const seen = new Set();
    let parent = node.parent;
    while (parent && !seen.has(parent)) {
      if (parent === nodeId) {
        count++;
        break;
      }
      seen.add(parent);
      parent = byId.get(parent)?.parent;
    }
  }
  return count;
}

function stripLinkPageArtifacts(svgText) {
  if (typeof svgText !== "string" || !svgText.includes("data-link-page"))
    return svgText;
  try {
    const doc = new DOMParser().parseFromString(svgText, "image/svg+xml");
    const root = doc?.documentElement;
    if (!root || doc.querySelector("parsererror")) return svgText;
    const artifacts = root.querySelectorAll("[data-link-page]");
    if (!artifacts.length) return svgText;
    for (const el of artifacts) el.remove();
    return new XMLSerializer().serializeToString(root);
  } catch {
    return svgText;
  }
}

function appendSymbolText(el, text) {
  if (!el || !text) return;
  const tspan = document.createElementNS(SVG_NS, "tspan");
  tspan.textContent = text;
  el.append(tspan);
}

function buildSymbolVariants(svgText, node) {
  svgText = stripLinkPageArtifacts(svgText);
  const uri = image(svgText);
  const same = { detail: uri, service: uri, system: uri };
  let doc;
  try {
    doc = new DOMParser().parseFromString(svgText, "image/svg+xml");
  } catch {
    return same;
  }
  if (!doc?.documentElement || doc.querySelector("parsererror")) return same;
  if (!doc.querySelector("[data-detail]") && node.kind !== "Boundary")
    return same;
  const serialize = (root) =>
    image(new XMLSerializer().serializeToString(root));
  const serviceRoot = doc.documentElement.cloneNode(true);
  for (const el of serviceRoot.querySelectorAll('[data-detail="detail"]'))
    el.remove();
  for (const el of serviceRoot.querySelectorAll("[data-y-service]"))
    el.setAttribute("y", el.getAttribute("data-y-service"));
  const service = serialize(serviceRoot);
  const systemRoot = doc.documentElement.cloneNode(true);
  for (const el of systemRoot.querySelectorAll(
    '[data-detail="service"], [data-detail="detail"]',
  ))
    el.remove();
  for (const el of systemRoot.querySelectorAll("[data-y-system]"))
    el.setAttribute("y", el.getAttribute("data-y-system"));
  if (node.kind === "Boundary") {
    const header = systemRoot.querySelector('[data-detail="system"]');
    if (header) {
      const current = parseFloat(header.getAttribute("font-size"));
      header.setAttribute(
        "font-size",
        String(
          Number.isFinite(current)
            ? Math.min(18, Math.max(15, current + 2))
            : 15,
        ),
      );
      const count = boundaryChildCount(node.id);
      if (count > 0) appendSymbolText(header, ` · ${count}`);
    }
  } else if (node.kind === "text") {
    if (doc.querySelector('[data-detail="service"]')) {
      for (const line of systemRoot.querySelectorAll(
        '[data-detail="system"]',
      )) {
        if (!line.textContent.endsWith("…")) appendSymbolText(line, "…");
      }
    }
  } else {
    for (const el of systemRoot.querySelectorAll('[data-detail="system"]')) {
      const size = parseFloat(el.getAttribute("font-size"));
      if (!Number.isFinite(size) || size <= 14) {
        el.setAttribute("font-size", "15");
        el.setAttribute("font-weight", "600");
      }
    }
  }
  return { detail: uri, service, system: serialize(systemRoot) };
}

function setNodeSymbol(button, node, svg) {
  button._symbolRaw = svg;
  button._symbolVariants = buildSymbolVariants(svg, node);
  button._boundaryCount =
    node.kind === "Boundary" ? boundaryChildCount(node.id) : undefined;
  artwork(button, button._symbolVariants[currentDetailTier]);
}

function refreshBoundarySymbols() {
  if (!graph?.nodes) return;
  for (const node of graph.nodes) {
    if (node.hidden || node.kind !== "Boundary") continue;
    const button = buttons.get(node.id);
    if (!button?._symbolRaw) continue;
    const count = boundaryChildCount(node.id);
    if (button._boundaryCount === count && button._symbolVariants) continue;
    setNodeSymbol(button, node, button._symbolRaw);
  }
}

function syncDetailTier(force = false) {
  const button = $("detail-tier");
  button.hidden = !graph?.shapes;
  const tier = resolveDetailTier();
  $("detail-label").textContent = detailTierNames[tier];
  button.classList.toggle("pinned", semanticZoomMode !== "auto");
  button.setAttribute("aria-pressed", String(semanticZoomMode !== "auto"));
  button.title =
    semanticZoomMode === "auto"
      ? `Semantic zoom: Auto (${detailTierNames[tier]}) · Z`
      : `Semantic zoom: ${detailTierNames[tier]} (pinned) · Z`;
  document.body.dataset.detailTier = tier;
  if (force || tier !== currentDetailTier) {
    currentDetailTier = tier;
    for (const nodeButton of buttons.values()) {
      const variants = nodeButton._symbolVariants;
      if (!variants) continue;
      const img = nodeButton.firstChild;
      if (!(img instanceof HTMLImageElement)) continue;
      const next = variants[tier] ?? variants.detail;
      if (img.getAttribute("src") !== next) img.src = next;
    }
    if (linesRaw) applySearchLines();
  }
  renderPorts();
}

function cycleSemanticZoom() {
  const index = detailModes.indexOf(semanticZoomMode);
  semanticZoomMode = detailModes[(index + 1) % detailModes.length];
  syncDetailTier(true);
  status(
    semanticZoomMode === "auto"
      ? `Semantic zoom: Auto (${detailTierNames[currentDetailTier]})`
      : `Semantic zoom: ${detailTierNames[currentDetailTier]} (pinned)`,
  );
}

function connections(svg, highlight) {
  plainLines = svg;
  let keepLabels = false;
  if (selectedEdge && highlight?.id === selectedEdge.link.id) {
    selectedEdge.center = highlight.center;
    selectedEdge.endpoints = highlight.endpoints;
    if (Array.isArray(highlight.labels)) selectedEdge.labels = highlight.labels;
    svg = highlight.svg;
    keepLabels = true;
    showBends();
  }
  drawLines(svg, keepLabels);
  showLabels();
  showTrunks();
}

function drawLines(svg, keepLabels = false) {
  // Images keep the server's SVG separate from the page's active DOM.
  const root = new DOMParser().parseFromString(
    svg,
    "image/svg+xml",
  ).documentElement;
  const staticBadges = root.querySelectorAll("[data-trunk-badge]");
  for (const badge of staticBadges) badge.remove();
  const [x, y, w, h] = root.getAttribute("viewBox").split(" ").map(Number);
  const lines = $("lines");
  Object.assign(lines.style, {
    left: `${x}px`,
    top: `${y}px`,
    width: `${w}px`,
    height: `${h}px`,
  });
  // The exported halo and foreground share an anchor. Centre both on the
  // route and leave enough clearance for the two strokes of a sketch arrow.
  let changed = staticBadges.length > 0;
  const labels = root.querySelectorAll("text");
  if (graph.board === "architecture" && labels.length) {
    for (const label of labels) {
      label.setAttribute("dominant-baseline", "central");
      if (label.hasAttribute("stroke")) {
        label.setAttribute("stroke-linejoin", "round");
        label.setAttribute("stroke-width", "10");
      }
    }
    changed = true;
  }
  const fullSvg = changed ? new XMLSerializer().serializeToString(root) : svg;
  const systemRoot = root.cloneNode(true);
  const serviceLabels = systemRoot.querySelectorAll('[data-detail="service"]');
  if (serviceLabels.length) {
    let keep = null;
    if (keepLabels) {
      const highlighted = [...serviceLabels].filter((label) => {
        const fill = (label.getAttribute("fill") ?? "").trim().toLowerCase();
        return fill === "#00877c" || fill === "rgb(0, 135, 124)";
      });
      if (highlighted.length) keep = new Set(highlighted);
    }
    for (const label of serviceLabels) {
      if (!keep || !keep.has(label)) label.remove();
    }
  }
  const systemSvg = new XMLSerializer().serializeToString(systemRoot);
  linesVariants = { full: image(fullSvg), system: image(systemSvg) };
  linesRaw = { full: fullSvg, system: systemSvg };
  searchLinesCache = null;
  applySearchLines(true);
}

function artwork(button, src) {
  button.classList.remove("card");
  button.style.background = "";
  button.style.color = "";
  let img = button.firstChild;
  if (!(img instanceof HTMLImageElement)) {
    img = new Image();
    img.alt = "";
    img.draggable = false;
    const toggle = button.querySelector(".frame-toggle");
    button.replaceChildren(img);
    if (toggle) button.append(toggle);
  }
  img.src = src;
}

function firstLine(text) {
  return (
    String(text ?? "")
      .split(/\r?\n/)
      .map((line) => line.trim())
      .find(Boolean) ?? ""
  );
}

function syncFrameToggle(node, button) {
  if (!button || node.kind !== "Boundary") return;
  const collapsed = Boolean(node.collapsed);
  button.classList.toggle("collapsed", collapsed);
  const toggle = button.querySelector(".frame-toggle");
  if (!toggle) return;
  toggle.textContent = collapsed ? "▸" : "▾";
  const label = firstLine(node.label) || node.id;
  toggle.setAttribute(
    "aria-label",
    `${collapsed ? "Expand" : "Collapse"} ${label}`,
  );
  toggle.classList.toggle("locked", Boolean(node.locked));
  toggle.setAttribute("aria-disabled", String(Boolean(node.locked)));
  toggle.title = node.locked
    ? "Layer is locked — unlock in Layers to edit"
    : `${collapsed ? "Expand" : "Collapse"} boundary · C`;
}

function mount(node) {
  const button = document.createElement("button");
  button.className = "node";
  button.dataset.id = node.id;
  button.setAttribute(
    "aria-label",
    strokeLabels[node.kind] ?? (node.label || node.id),
  );
  button.title = node.label;
  button.disabled = !node.draggable;
  button.classList.toggle("frame", node.kind === "Boundary");
  button.classList.toggle("note", node.kind === "text");
  button.classList.toggle("locked", Boolean(node.locked));
  Object.assign(button.style, {
    width: `${node.width}px`,
    height: `${node.height}px`,
    zIndex: Number(node.z ?? 0),
  });
  if (node.kind === "text" && node.editableLabel && !node.symbol) {
    button.textContent = node.label;
  } else if (node.asset || node.symbol) {
    if (node.symbol) setNodeSymbol(button, node, node.symbol);
    else artwork(button, graph.assets[node.asset]);
    if (node.asset) {
      button.classList.add("icon");
      const label = document.createElement("span");
      label.textContent = node.label.split("\n")[0];
      button.append(label);
    }
  } else if (node.kind !== "Boundary") {
    button.classList.add("card");
    button.classList.toggle("sketch", node.sketch);
    const category = document.createElement("small");
    category.textContent =
      node.kind === "condition" ? "TRUE →  FALSE ↓" : node.kind || "Node";
    button.append(category, document.createTextNode(node.label || node.id));
    button.dataset.kind = node.kind;
    if (node.fill != null) {
      button.style.background = rgb(node.fill);
      const v = node.fill;
      if ((v >> 16) * 299 + ((v >> 8) & 255) * 587 + (v & 255) * 114 < 140000)
        button.style.color = "white";
    }
    if (node.stroke != null) button.style.borderColor = rgb(node.stroke);
    if (node.panel)
      button.style.background = `url("${image(node.panel)}") center/100% 100% no-repeat`;
  }
  if (isStroke(node.kind) && node.stroke_points?.length) {
    // Leave the empty area inside a loop available to shapes underneath it.
    button.classList.add("ink");
    const hit = strokeLayer();
    hit.setAttribute("viewBox", "0 0 1 1");
    hit.setAttribute("preserveAspectRatio", "none");
    hit.firstChild.setAttribute(
      "points",
      node.stroke_points.map((p) => `${p.x},${p.y}`).join(" "),
    );
    button.append(hit);
  }
  if (node.kind === "Boundary") {
    button.classList.toggle("collapsed", Boolean(node.collapsed));
    if (graph.shapes) {
      const toggle = document.createElement("span");
      toggle.className = "frame-toggle";
      toggle.setAttribute("role", "button");
      toggle.setAttribute("tabindex", "0");
      toggle.addEventListener("pointerdown", (e) => e.stopPropagation());
      toggle.addEventListener("dblclick", (e) => {
        e.stopPropagation();
        e.preventDefault();
      });
      toggle.addEventListener("click", (e) => {
        e.stopPropagation();
        e.preventDefault();
        toggleBoundaryCollapse(node);
      });
      toggle.addEventListener("keydown", (e) => {
        if (e.key !== "Enter" && e.key !== " ") return;
        e.preventDefault();
        e.stopPropagation();
        toggleBoundaryCollapse(node);
      });
      button.append(toggle);
      syncFrameToggle(node, button);
    }
  }
  buttons.set(node.id, button);
  world.append(button);
  place(node);
  refreshBoundarySymbols();
}

function applyVisibility(result) {
  if (!result) return false;
  let changed = false;
  const visibility = result.visibility;
  const nextComponents = Array.isArray(result.components)
    ? result.components
    : Array.isArray(visibility?.components)
      ? visibility.components
      : null;
  if (nextComponents) {
    graph.components = nextComponents.map(cloneComponentDef);
    changed = true;
  }
  if (Number.isFinite(Number(result.maxComponents))) {
    const limit = Number(result.maxComponents);
    if (limit > 0) graph.maxComponents = Math.floor(limit);
  }
  let dsChanged = false;
  const rawDesignSystem =
    visibility && Object.hasOwn(visibility, "designSystem")
      ? visibility.designSystem
      : visibility && Object.hasOwn(visibility, "design_system")
        ? visibility.design_system
        : Object.hasOwn(result, "designSystem")
          ? result.designSystem
          : null;
  if (rawDesignSystem && typeof rawDesignSystem === "object") {
    const nextDesignSystem = normalizeDesignSystem(rawDesignSystem);
    if (!sameDesignSystem(graph.designSystem, nextDesignSystem)) {
      graph.designSystem = nextDesignSystem;
      dsChanged = true;
      changed = true;
    }
  }
  if (!visibility) {
    if (changed) {
      syncAllComponentOverrides();
      renderComponentsMenu();
    }
    if (dsChanged) {
      renderDesignSystemMenu();
      syncStyleControls();
    }
    return changed;
  }
  for (const [id, info] of Object.entries(visibility)) {
    if (id === "components" || id === "designSystem" || id === "design_system")
      continue;
    if (!info || typeof info !== "object" || Array.isArray(info)) continue;
    const node = graph.nodes.find((n) => n.id === id);
    if (!node) continue;
    if (Array.isArray(info)) continue;
    if (Object.hasOwn(info, "hidden")) node.hidden = Boolean(info.hidden);
    if (Object.hasOwn(info, "collapsed"))
      node.collapsed = Boolean(info.collapsed);
    if (Object.hasOwn(info, "label") && typeof info.label === "string")
      node.label = info.label;
    if (Object.hasOwn(info, "userHidden"))
      node.userHidden = Boolean(info.userHidden);
    else if (Object.hasOwn(info, "user_hidden"))
      node.userHidden = Boolean(info.user_hidden);
    if (Object.hasOwn(info, "locked")) node.locked = Boolean(info.locked);
    if (Object.hasOwn(info, "pinned")) node.pinned = Boolean(info.pinned);
    if (Object.hasOwn(info, "z") && Number.isFinite(Number(info.z)))
      node.z = Number(info.z);
    if (Object.hasOwn(info, "parent")) node.parent = info.parent ?? null;
    if (Object.hasOwn(info, "editableLabel"))
      node.editableLabel = Boolean(info.editableLabel);
    if (Object.hasOwn(info, "resize"))
      node.resize =
        info.resize ?? (node.kind === "Boundary" ? null : node.resize);
    if (Object.hasOwn(info, "frame") && info.frame)
      node.frame = cloneFrame(info.frame);
    if (Object.hasOwn(info, "appearance")) {
      if (info.appearance) node.appearance = clonePlain(info.appearance);
      else delete node.appearance;
    }
    if (Object.hasOwn(info, "resolved")) {
      if (info.resolved) node.resolved = clonePlain(info.resolved);
      else delete node.resolved;
    }
    if (Object.hasOwn(info, "handles"))
      node.handles = cloneHandles(info.handles);
    if (Object.hasOwn(info, "textEditable"))
      node.textEditable = Boolean(info.textEditable);
    else if (Object.hasOwn(info, "text_editable"))
      node.textEditable = Boolean(info.text_editable);
    if (Object.hasOwn(info, "textStyle"))
      node.textStyle = normalizeTextStyle(info.textStyle);
    else if (Object.hasOwn(info, "text_style"))
      node.textStyle = normalizeTextStyle(info.text_style);
    if (Object.hasOwn(info, "portsEditable"))
      node.portsEditable = Boolean(info.portsEditable);
    if (Object.hasOwn(info, "linkPage"))
      node.linkPage =
        typeof info.linkPage === "string" && info.linkPage.length
          ? info.linkPage
          : null;
    if (Object.hasOwn(info, "linkEditable"))
      node.linkEditable = Boolean(info.linkEditable);
    if (Object.hasOwn(info, "semanticRole"))
      node.semanticRole = normalizeSemanticRole(info.semanticRole);
    else if (Object.hasOwn(info, "semantic_role"))
      node.semanticRole = normalizeSemanticRole(info.semantic_role);
    if (
      Object.hasOwn(info, "componentId") ||
      Object.hasOwn(info, "component_id")
    )
      node.componentId =
        (Object.hasOwn(info, "componentId")
          ? info.componentId
          : info.component_id) ?? null;
    if (
      Object.hasOwn(info, "componentName") ||
      Object.hasOwn(info, "component_name")
    )
      node.componentName =
        (Object.hasOwn(info, "componentName")
          ? info.componentName
          : info.component_name) ?? null;
    if (
      Object.hasOwn(info, "componentOverrides") ||
      Object.hasOwn(info, "component_overrides")
    )
      node.componentOverrides = normalizeComponentOverrides(
        Object.hasOwn(info, "componentOverrides")
          ? info.componentOverrides
          : info.component_overrides,
      );
    if (
      Object.hasOwn(info, "componentEditable") ||
      Object.hasOwn(info, "component_editable")
    )
      node.componentEditable = Boolean(
        Object.hasOwn(info, "componentEditable")
          ? info.componentEditable
          : info.component_editable,
      );
    if (typeof info.childCount === "number") node.childCount = info.childCount;
    if (typeof info.proxyCount === "number") node.proxyCount = info.proxyCount;
    normalizeNode(node);
    ensureUnlockedMetadata(node);
    if (node.hidden) {
      selection.delete(node);
      if (layersState.isolatedId === id) layersState.isolatedId = null;
      if (buttons.has(id)) unmount(node);
    } else if (!buttons.has(id)) {
      mount(node);
    } else {
      const button = buttons.get(id);
      button.style.zIndex = String(Number(node.z ?? 0));
      button.classList.toggle("locked", Boolean(node.locked));
      if (node.kind === "Boundary") syncFrameToggle(node, button);
    }
  }
  syncAllComponentOverrides();
  syncSelectionOrder();
  prunePresentationFrames();
  if (dsChanged) {
    renderDesignSystemMenu();
    syncStyleControls();
  }
  renderLayers();
  renderComponentsMenu();
  if (layoutOpen) renderLayoutMenu();
  applySearchHighlight();
  renderPorts();
  syncPortsPopover();
  syncLinkPagePopover();
  syncSearchAfterChange();
  return true;
}

function toggleBoundaryCollapse(node) {
  if (
    !graph?.shapes ||
    saving ||
    conflict ||
    drag ||
    !node ||
    node.kind !== "Boundary" ||
    node.hidden
  )
    return;
  if (node.locked) {
    status("Layer is locked — unlock in Layers to edit");
    return;
  }
  const before = Boolean(node.collapsed);
  const after = !before;
  undo.push({ collapse: { id: node.id, before, after } });
  redo.length = 0;
  node.collapsed = after;
  const button = buttons.get(node.id);
  if (button) syncFrameToggle(node, button);
  controls();
  const message = `${after ? "Collapsed " : "Expanded "}${firstLine(node.label) || "boundary"}`;
  collapseStatus = message;
  preview().then(() => {
    if (collapseStatus === message) collapseStatus = null;
  });
  status(message);
}

function place(n) {
  const el = buttons.get(n.id);
  if (el) el.style.transform = `translate(${n.x}px,${n.y}px)`;
  renderPorts();
}

function view() {
  applyGrid();
  showGrips();
  showBends();
  showLabels();
  showTrunks();
  world.style.transform = `translate(${tx}px,${ty}px) scale(${zoom})`;
  $("scale").textContent = `${Math.round(zoom * 100)}%`;
  renderPorts();
  renderMinimap();
  syncDetailTier();
}

function prefersReducedMotion() {
  return (
    reducedMotionOverride ??
    Boolean(window.matchMedia?.("(prefers-reduced-motion: reduce)").matches)
  );
}
function cancelCamera() {
  if (!cameraAnim) return false;
  cancelAnimationFrame(cameraAnim.raf);
  cameraAnim = null;
  return true;
}
function animateViewportTo(
  target,
  duration = graph?.cameraTransitionMs ?? 240,
) {
  cancelCamera();
  const toZoom = Math.max(0.02, Math.min(5, target.zoom));
  if (prefersReducedMotion() || duration <= 0) {
    tx = target.x;
    ty = target.y;
    zoom = toZoom;
    view();
    return;
  }
  const from = { x: tx, y: ty, zoom };
  const to = { x: target.x, y: target.y, zoom: toZoom };
  const start = performance.now();
  const anim = { raf: 0, from, to, start, duration };
  cameraAnim = anim;
  const step = (now) => {
    if (cameraAnim !== anim) return;
    const t = Math.max(0, Math.min(1, (now - start) / duration));
    const eased = 1 - (1 - t) ** 3;
    tx = from.x + (to.x - from.x) * eased;
    ty = from.y + (to.y - from.y) * eased;
    zoom = from.zoom + (to.zoom - from.zoom) * eased;
    if (t >= 1) {
      tx = to.x;
      ty = to.y;
      zoom = to.zoom;
      cameraAnim = null;
    }
    view();
    if (cameraAnim === anim) anim.raf = requestAnimationFrame(step);
  };
  anim.raf = requestAnimationFrame(step);
}
function fit() {
  cancelCamera();
  if (!graph) return;
  const nodes = graph.nodes.filter((n) => !n.hidden);
  if (!nodes.length) {
    zoom = 1;
    tx = ty = 0;
    view();
    return;
  }
  let x = Math.min(...nodes.map((n) => n.x)),
    y = Math.min(...nodes.map((n) => n.y));
  let right = Math.max(...nodes.map((n) => n.x + n.width));
  let bottom = Math.max(...nodes.map((n) => n.y + n.height));
  for (const edge of graph.edges) {
    if (edge.hidden || edge.temporary) continue;
    for (const point of edge.waypoints ?? []) {
      x = Math.min(x, point.x);
      y = Math.min(y, point.y);
      right = Math.max(right, point.x);
      bottom = Math.max(bottom, point.y);
    }
  }
  const w = right - x,
    h = bottom - y;
  const clearance = graph.shapes ? Math.min(120, canvas.clientHeight / 4) : 0;
  const sides = graph.shapes ? Math.min(44, canvas.clientWidth / 4) : 0;
  zoom = Math.min(
    1.6,
    canvas.clientWidth / (w + 100),
    (canvas.clientWidth - 2 * sides) / w,
    canvas.clientHeight / (h + 100),
    (canvas.clientHeight - 2 * clearance) / h,
  );
  tx = canvas.clientWidth / 2 - (x + w / 2) * zoom;
  ty = canvas.clientHeight / 2 - (y + h / 2) * zoom;
  view();
}

function scale(
  factor,
  x = canvas.clientWidth / 2,
  y = canvas.clientHeight / 2,
) {
  cancelCamera();
  const next = Math.max(0.02, Math.min(5, zoom * factor));
  tx = x - ((x - tx) * next) / zoom;
  ty = y - ((y - ty) * next) / zoom;
  zoom = next;
  view();
}

function snapshot(nodes) {
  return nodes.map((n) => ({
    n,
    kind: n.kind,
    x: n.x,
    y: n.y,
    width: n.width,
    height: n.height,
    wrap: n.wrap,
    label: n.label,
    appearance: n.appearance,
    resolved: n.resolved,
    textStyle: cloneTextStyle(n.textStyle),
    textEditable: Boolean(n.textEditable),
    collapsed: Boolean(n.collapsed),
    hidden: Boolean(n.hidden),
    userHidden: Boolean(n.userHidden),
    semanticRole: normalizeSemanticRole(n.semanticRole),
    locked: Boolean(n.locked),
    pinned: Boolean(n.pinned),
    z: Number(n.z ?? 0),
    parent: n.parent ?? null,
    symbol: n.symbol,
    childCount: n.childCount,
    proxyCount: n.proxyCount,
    frame: n.kind === "Boundary" ? cloneFrame(n.frame) : null,
    handles: cloneHandles(n.handles),
    portsEditable: Boolean(n.portsEditable),
    linkPage: n.linkPage ?? null,
    linkEditable: Boolean(n.linkEditable),
    componentId: n.componentId ?? null,
    componentOverrides: normalizeComponentOverrides(n.componentOverrides),
  }));
}

function baselinePreview() {
  const visibility = {};
  const bounds = {};
  const symbols = {};
  let hasVisibility = false;
  let hasSymbols = false;
  for (const item of original) {
    const { n } = item;
    const layerChanged =
      Boolean(n.userHidden) !== Boolean(item.userHidden) ||
      Boolean(n.locked) !== Boolean(item.locked) ||
      Boolean(n.pinned) !== Boolean(item.pinned) ||
      Number(n.z ?? 0) !== Number(item.z ?? 0) ||
      (n.parent ?? null) !== (item.parent ?? null);
    if (
      Boolean(n.hidden) !== Boolean(item.hidden) ||
      Boolean(n.collapsed) !== Boolean(item.collapsed) ||
      layerChanged ||
      n.width !== item.width ||
      n.height !== item.height
    ) {
      hasVisibility = true;
    }
    visibility[n.id] = {
      hidden: Boolean(item.hidden),
      userHidden: Boolean(item.userHidden),
      locked: Boolean(item.locked),
      pinned: Boolean(item.pinned),
      collapsed: Boolean(item.collapsed),
      z: Number(item.z ?? 0),
      parent: item.parent ?? null,
      ...(typeof item.childCount === "number"
        ? { childCount: item.childCount }
        : {}),
      ...(typeof item.proxyCount === "number"
        ? { proxyCount: item.proxyCount }
        : {}),
      ...(item.frame ? { frame: cloneFrame(item.frame) } : {}),
      handles: cloneHandles(item.handles),
      portsEditable: Boolean(item.portsEditable),
      textEditable: Boolean(item.textEditable),
      textStyle: cloneTextStyle(item.textStyle),
      linkPage: item.linkPage ?? null,
      linkEditable: Boolean(item.linkEditable),
    };
    bounds[n.id] = {
      x: n.x,
      y: n.y,
      width: item.width,
      height: item.height,
    };
    if (
      typeof item.symbol === "string" &&
      (n.symbol !== item.symbol ||
        (n.preview != null && n.preview !== item.symbol))
    ) {
      symbols[n.id] = item.symbol;
      hasSymbols = true;
    }
  }
  if (!hasVisibility && !hasSymbols) return graph;
  return {
    ...graph,
    ...(hasVisibility ? { visibility, bounds } : {}),
    ...(hasSymbols ? { symbols } : {}),
  };
}

const CARDINALITY_CYCLE = ["", "1", "0..1", "1..*", "0..*", "*"];
function cardinalityCycle() {
  return Array.isArray(graph?.cardinalities) && graph.cardinalities.length
    ? graph.cardinalities
    : CARDINALITY_CYCLE;
}
function nextCardinality(value) {
  const cycle = cardinalityCycle();
  const current = value ?? "";
  const index = cycle.indexOf(current);
  const next = index < 0 ? "" : cycle[(index + 1) % cycle.length];
  return next || null;
}

const PORT_SIDES = ["Right", "Bottom", "Left", "Top"];
const PORT_SIDE_LABELS = { Right: "R", Bottom: "B", Left: "L", Top: "T" };
const PORT_ROLE_LABELS = { Source: "Out", Target: "In" };
const MAX_NODE_HANDLES = 16;
const MAX_PORT_NAME_LENGTH = 48;

function cloneHandles(list) {
  return (Array.isArray(list) ? list : []).map((handle) => ({
    id: handle?.id ?? null,
    handle_type: handle?.handle_type === "Target" ? "Target" : "Source",
    position: ["Top", "Right", "Bottom", "Left"].includes(handle?.position)
      ? handle.position
      : "Right",
    is_connectable: handle?.is_connectable !== false,
    max_connections: handle?.max_connections ?? null,
    color: handle?.color ?? null,
  }));
}

function sameHandles(a, b) {
  return JSON.stringify(cloneHandles(a)) === JSON.stringify(cloneHandles(b));
}

function namedHandles(node, role = null) {
  return (Array.isArray(node?.handles) ? node.handles : [])
    .map((handle, index) => ({ handle, index }))
    .filter(
      ({ handle }) =>
        handle &&
        handle.id != null &&
        String(handle.id) !== "" &&
        (!role || handle.handle_type === role),
    );
}

function handleSlotFraction(count, slotIdx) {
  return count <= 1 ? 0.5 : 0.14 + 0.72 * (slotIdx / (count - 1));
}

function nodeHandleWorldPos(node, handleIndex) {
  const handles = Array.isArray(node?.handles) ? node.handles : [];
  const handle = handles[handleIndex];
  if (!handle)
    return { x: node.x + node.width / 2, y: node.y + node.height / 2 };
  const side = handles.filter(
    (item) => item && item.position === handle.position,
  );
  const slotIdx =
    handle.id != null
      ? Math.max(
          0,
          side.findIndex((item) => item.id === handle.id),
        )
      : 0;
  const fraction = handleSlotFraction(side.length, slotIdx);
  const { x, y, width, height } = node;
  switch (handle.position) {
    case "Top":
      return { x: x + width * fraction, y };
    case "Bottom":
      return { x: x + width * fraction, y: y + height };
    case "Left":
      return { x, y: y + height * fraction };
    case "Right":
      return { x: x + width, y: y + height * fraction };
    default:
      return { x: x + width / 2, y: y + height / 2 };
  }
}

function nearestNamedPortAt(point, zoomValue, role, ignoreNodeId) {
  if (!point || !graph?.nodes) return null;
  const radius = 22 / Math.max(0.25, zoomValue || 1);
  let best = null;
  for (const node of graph.nodes) {
    if (
      !node ||
      node.hidden ||
      node.userHidden ||
      node.locked ||
      node.kind === "Boundary" ||
      (ignoreNodeId && node.id === ignoreNodeId)
    )
      continue;
    const handles = Array.isArray(node.handles) ? node.handles : [];
    handles.forEach((handle, index) => {
      if (
        !handle ||
        handle.id == null ||
        String(handle.id) === "" ||
        handle.is_connectable === false ||
        handle.handle_type !== role
      )
        return;
      const pos = nodeHandleWorldPos(node, index);
      const distance = Math.hypot(pos.x - point.x, pos.y - point.y);
      if (distance <= radius && (!best || distance < best.distance)) {
        best = {
          distance,
          nodeId: node.id,
          portId: String(handle.id),
          role,
        };
      }
    });
  }
  return best
    ? { nodeId: best.nodeId, portId: best.portId, role: best.role }
    : null;
}

function nodeIsConnecting(nodeId) {
  if (!drag?.probe) return false;
  if (drag.probe.source === nodeId) return true;
  if (snapPortTarget?.nodeId === nodeId) return true;
  if (blockedPortTarget?.nodeId === nodeId) return true;
  if (drag.target?.dataset?.id === nodeId) return true;
  if (drag.probe.reconnect && selectedEdge) {
    if (
      selectedEdge.link.source === nodeId ||
      selectedEdge.link.target === nodeId
    )
      return true;
  }
  return false;
}

function renderPorts() {
  if (!portsLayer) return;
  if (!graph?.nodes) {
    for (const pin of portPins.values()) pin.remove();
    portPins.clear();
    portsLayer.hidden = true;
    renderLinkBadges();
    return;
  }
  const desired = new Map();
  for (const node of graph.nodes) {
    if (!node || node.hidden || node.collapsed) continue;
    const handles = Array.isArray(node.handles) ? node.handles : [];
    handles.forEach((handle, index) => {
      if (!handle || handle.id == null || String(handle.id) === "") return;
      const key = `${node.id}\u0001${handle.handle_type}\u0001${handle.id}`;
      desired.set(key, { node, handle, index });
    });
  }
  for (const [key, pin] of [...portPins]) {
    if (!desired.has(key)) {
      pin.remove();
      portPins.delete(key);
    }
  }
  const searching = Boolean(searchHighlight?.active);
  const isolated = searching ? null : activeIsolation();
  for (const [key, { node, handle, index }] of desired) {
    let pin = portPins.get(key);
    if (!pin) {
      pin = document.createElement("button");
      pin.type = "button";
      pin.className = "port-pin";
      const tag = document.createElement("span");
      tag.className = "port-tag";
      pin.append(tag);
      portPins.set(key, pin);
    }
    if (pin.parentNode !== portsLayer) portsLayer.append(pin);
    const portId = String(handle.id);
    const role = handle.handle_type === "Target" ? "Target" : "Source";
    const side = ["Top", "Right", "Bottom", "Left"].includes(handle.position)
      ? handle.position
      : "Right";
    pin.dataset.nodeId = node.id;
    pin.dataset.portId = portId;
    pin.dataset.role = role;
    pin.dataset.side = side;
    const pos = nodeHandleWorldPos(node, index);
    pin.style.left = `${tx + pos.x * zoom}px`;
    pin.style.top = `${ty + pos.y * zoom}px`;
    if (handle.color != null && Number.isFinite(Number(handle.color)))
      pin.style.setProperty("--port-tint", rgb(Number(handle.color)));
    else pin.style.removeProperty("--port-tint");
    const tag = pin.querySelector(".port-tag");
    if (tag && tag.textContent !== portId) tag.textContent = portId;
    const label = firstLine(node.label) || node.id;
    pin.title =
      role === "Source"
        ? `${portId} · drag to connect from this output`
        : `${portId} · input port`;
    pin.setAttribute(
      "aria-label",
      `${role === "Source" ? "Output" : "Input"} port ${portId} on ${label}`,
    );
    const selected = selection.has(node);
    const connecting = nodeIsConnecting(node.id);
    const snapMatch = Boolean(
      snapPortTarget &&
      snapPortTarget.nodeId === node.id &&
      snapPortTarget.portId === portId &&
      (snapPortTarget.role == null || snapPortTarget.role === role),
    );
    const blockedMatch = Boolean(
      blockedPortTarget &&
      blockedPortTarget.nodeId === node.id &&
      blockedPortTarget.portId === portId &&
      (blockedPortTarget.role == null || blockedPortTarget.role === role),
    );
    pin.classList.toggle("selected", selected);
    pin.classList.toggle("connecting", connecting);
    pin.classList.toggle("target", snapMatch);
    pin.classList.toggle("blocked", blockedMatch && !snapMatch);
    pin.classList.toggle("locked", Boolean(node.locked));
    pin.classList.toggle(
      "search-dim",
      searching &&
        node.id !== searchHighlight.activeNodeId &&
        !searchHighlight.matchedNodeIds.has(node.id),
    );
    pin.classList.toggle(
      "search-match",
      searching &&
        node.id !== searchHighlight.activeNodeId &&
        searchHighlight.matchedNodeIds.has(node.id),
    );
    pin.classList.toggle(
      "search-active",
      searching && node.id === searchHighlight.activeNodeId,
    );
    pin.classList.toggle(
      "iso-dim",
      Boolean(isolated && !isolated.ids.has(node.id)),
    );
  }
  portsLayer.hidden = desired.size === 0;
  renderLinkBadges();
}

function renderLinkBadges() {
  if (!linkBadgesLayer) return;
  if (!graph?.nodes) {
    for (const button of linkBadgeButtons.values()) button.remove();
    linkBadgeButtons.clear();
    linkBadgesLayer.hidden = true;
    return;
  }
  const pagesById = new Map((graph.pages ?? []).map((page) => [page.id, page]));
  const byId = new Map(graph.nodes.map((node) => [node.id, node]));
  const desired = new Map();
  for (const n of graph.nodes) {
    if (!n || n.hidden || n.userHidden || !n.linkPage) continue;
    if (outermostCollapsedProxy(n, byId)) continue;
    const page = pagesById.get(n.linkPage);
    if (!page) continue;
    desired.set(n.id, { node: n, page });
  }
  for (const [id, button] of [...linkBadgeButtons]) {
    if (!desired.has(id)) {
      button.remove();
      linkBadgeButtons.delete(id);
    }
  }
  const searching = Boolean(searchHighlight?.active);
  const isolated = searching ? null : activeIsolation();
  for (const [id, { node, page }] of desired) {
    let button = linkBadgeButtons.get(id);
    if (!button) {
      button = document.createElement("button");
      button.type = "button";
      button.className = "page-link-badge";
      button.dataset.nodeId = id;
      const arrow = document.createElement("span");
      arrow.className = "page-link-arrow";
      arrow.setAttribute("aria-hidden", "true");
      arrow.textContent = "↗";
      const name = document.createElement("span");
      name.className = "page-link-name";
      button.append(arrow, name);
      button.addEventListener("pointerdown", (e) => e.stopPropagation());
      button.addEventListener("click", (e) => {
        e.stopPropagation();
        e.preventDefault();
        const target = button._pageId;
        if (target) drillToPage(target);
      });
      linkBadgeButtons.set(id, button);
    }
    if (button.parentNode !== linkBadgesLayer) linkBadgesLayer.append(button);
    button._pageId = page.id;
    button.dataset.pageId = page.id;
    const nameEl = button.querySelector(".page-link-name");
    if (nameEl && nameEl.textContent !== page.name)
      nameEl.textContent = page.name;
    const label = firstLine(node.label) || node.id;
    button.title = `Open linked page: ${page.name}`;
    button.setAttribute(
      "aria-label",
      `Open linked page ${page.name} from ${label}`,
    );
    button.classList.toggle(
      "search-dim",
      searching &&
        node.id !== searchHighlight.activeNodeId &&
        !searchHighlight.matchedNodeIds.has(node.id),
    );
    button.classList.toggle(
      "search-match",
      searching &&
        node.id !== searchHighlight.activeNodeId &&
        searchHighlight.matchedNodeIds.has(node.id),
    );
    button.classList.toggle(
      "search-active",
      searching && node.id === searchHighlight.activeNodeId,
    );
    button.classList.toggle(
      "iso-dim",
      Boolean(isolated && !isolated.ids.has(node.id)),
    );
    if (node.kind === "Boundary" && !node.collapsed) {
      const rightOffset = 34 + (node.locked ? 22 : 0) + (node.pinned ? 22 : 0);
      button.style.left = `${tx + (node.x + node.width) * zoom - rightOffset}px`;
      button.style.top = `${ty + node.y * zoom + 7}px`;
      button.style.transform = "translate(-100%, 0)";
    } else if (node.kind === "Boundary") {
      button.style.left = `${tx + (node.x + node.width) * zoom - 8}px`;
      button.style.top = `${ty + (node.y + node.height) * zoom - 7}px`;
      button.style.transform = "translate(-100%, -100%)";
    } else {
      button.style.left = `${tx + (node.x + node.width) * zoom - 6}px`;
      button.style.top = `${ty + (node.y + node.height) * zoom - 4}px`;
      button.style.transform = "translate(-100%, -100%)";
    }
  }
  linkBadgesLayer.hidden = desired.size === 0;
}

function selectedPortsNode() {
  if (selection.size !== 1) return null;
  const [node] = selection;
  if (!node || node.hidden || node.locked || node.collapsed) return null;
  if (!node.portsEditable) return null;
  return node;
}

function updatePortsToggle(node = selectedPortsNode()) {
  if (!portsToggle) return;
  const show =
    Boolean(node) &&
    !$("format").hidden &&
    !$("format").classList.contains("text-mode");
  portsToggle.hidden = !show;
  if (!show) {
    portsToggle.setAttribute("aria-expanded", "false");
    return;
  }
  const count = namedHandles(node).length;
  portsToggle.textContent = count ? `Ports · ${count}` : "Ports";
  portsToggle.title = count
    ? `Edit named ports (${count})`
    : "Edit named ports";
  portsToggle.setAttribute("aria-expanded", String(portsPopoverOpen));
  portsToggle.disabled = saving || conflict;
}

function resetPortEdit() {
  portEditState = { editing: null, role: "Source", side: "Right" };
  if (portsInput) {
    portsInput.value = "";
    portsInput.removeAttribute("aria-invalid");
  }
}

function syncPortForm() {
  if (!portsRole) return;
  const editing = portEditState.editing;
  const locked = saving || conflict;
  portsRole.disabled = Boolean(editing) || locked;
  portsSide.disabled = Boolean(editing) || locked;
  portsRole.dataset.role = portEditState.role;
  portsRole.textContent = PORT_ROLE_LABELS[portEditState.role] ?? "Out";
  portsRole.title =
    portEditState.role === "Source"
      ? "Output port (Source) · click for input"
      : "Input port (Target) · click for output";
  portsSide.dataset.side = portEditState.side;
  portsSide.textContent = PORT_SIDE_LABELS[portEditState.side] ?? "R";
  portsSide.title = `Side: ${portEditState.side} · click to cycle`;
  portsSubmit.disabled = locked;
  portsSubmit.textContent = editing ? "Rename" : "Add";
  portsCancelEdit.hidden = !editing;
  portsCancelEdit.disabled = locked;
  portsInput.disabled = locked;
  portsInput.placeholder = editing
    ? `Rename ${editing.oldId}`
    : "Port name (e.g. sql)";
}

function renderPortsPopover(node) {
  if (!portsPopover || !portsList) return;
  if (portsNodeTitle) portsNodeTitle.textContent = "Ports";
  if (portsNodeName)
    portsNodeName.textContent = firstLine(node.label) || node.id;
  const entries = namedHandles(node);
  const editingEntry = portEditState.editing
    ? entries.find(
        ({ handle }) =>
          handle.handle_type === portEditState.editing.role &&
          String(handle.id) === portEditState.editing.oldId,
      )
    : null;
  if (portEditState.editing && !editingEntry) resetPortEdit();
  else if (editingEntry) {
    portEditState.role = editingEntry.handle.handle_type;
    portEditState.side = editingEntry.handle.position;
  }
  if (!entries.length) {
    const empty = document.createElement("div");
    empty.className = "ports-empty";
    empty.textContent = "No named ports yet";
    portsList.replaceChildren(empty);
  } else {
    const rows = [];
    const locked = saving || conflict || Boolean(node.locked);
    for (const { handle } of entries) {
      const role = handle.handle_type === "Target" ? "Target" : "Source";
      const portId = String(handle.id);
      const row = document.createElement("div");
      row.className = "port-row";
      row.dataset.portId = portId;
      row.dataset.role = role;
      const editing =
        portEditState.editing &&
        portEditState.editing.role === role &&
        portEditState.editing.oldId === portId;
      row.classList.toggle("editing", Boolean(editing));
      const badge = document.createElement("span");
      badge.className = `port-role ${role === "Source" ? "out" : "in"}`;
      badge.textContent = role === "Source" ? "Out" : "In";
      const name = document.createElement("span");
      name.className = "port-name";
      name.textContent = portId;
      name.title = portId;
      const side = document.createElement("button");
      side.type = "button";
      side.className = "port-side";
      side.dataset.side = handle.position;
      side.textContent = PORT_SIDE_LABELS[handle.position] ?? "R";
      side.title = `Side: ${handle.position} · click to cycle`;
      side.setAttribute("aria-label", `Cycle side for port ${portId}`);
      side.disabled = locked;
      side.onclick = () => {
        movePort(node, role, portId, nextPortSide(handle.position));
      };
      const rename = document.createElement("button");
      rename.type = "button";
      rename.className = "port-act";
      rename.textContent = "✎";
      rename.title = `Rename ${portId}`;
      rename.setAttribute("aria-label", `Rename port ${portId}`);
      rename.disabled = locked;
      rename.onclick = () => {
        portEditState.editing = { role, oldId: portId };
        portEditState.role = role;
        portEditState.side = handle.position;
        portsInput.value = portId;
        portsInput.removeAttribute("aria-invalid");
        renderPortsPopover(node);
        portsInput.focus({ preventScroll: true });
        portsInput.select();
      };
      const remove = document.createElement("button");
      remove.type = "button";
      remove.className = "port-act";
      remove.textContent = "×";
      remove.title = `Delete ${portId}`;
      remove.setAttribute("aria-label", `Delete port ${portId}`);
      remove.disabled = locked;
      remove.onclick = () => {
        removePort(node, role, portId);
      };
      row.append(badge, name, side, rename, remove);
      rows.push(row);
    }
    portsList.replaceChildren(...rows);
  }
  syncPortForm();
}

function syncPortsPopover() {
  if (!portsPopover) return;
  const node = selectedPortsNode();
  const available =
    Boolean(node) &&
    !$("format").hidden &&
    tool === "select" &&
    !editor &&
    !$("format").classList.contains("text-mode");
  if (!available) {
    if (portsPopoverOpen || !portsPopover.hidden) {
      portsPopoverOpen = false;
      portsPopoverNodeId = null;
      resetPortEdit();
    }
    portsPopover.hidden = true;
    updatePortsToggle(null);
    return;
  }
  if (portsPopoverOpen && portsPopoverNodeId !== node.id) {
    portsPopoverNodeId = node.id;
    resetPortEdit();
  }
  updatePortsToggle(node);
  if (!portsPopoverOpen) {
    portsPopover.hidden = true;
    return;
  }
  portsPopover.hidden = false;
  renderPortsPopover(node);
}

function setPortsPopover(open, refocus = false) {
  const node = selectedPortsNode();
  const next = Boolean(open && node && !saving && !conflict);
  if (!next && !portsPopoverOpen) {
    portsPopover.hidden = true;
    updatePortsToggle();
    return;
  }
  if (next) {
    setHistoryMenu(false);
    setPaperMenu(false);
    setStyleMenu(false);
    setViewsMenu(false);
    if (presentOpen) setPresentMenu(false);
    if (layoutOpen || layoutPreview || layoutPending) setLayoutMenu(false);
    if (pagesOpen) setPagesMenu(false);
    if (linkPagePopoverOpen) setLinkPagePopover(false);
    closeComponentPopover();
    if (componentsOpen) setComponentsMenu(false);
    closeSlash(false);
    portsPopoverOpen = true;
    portsPopoverNodeId = node.id;
    resetPortEdit();
  } else {
    portsPopoverOpen = false;
    portsPopoverNodeId = null;
    resetPortEdit();
  }
  portsPopover.hidden = !portsPopoverOpen;
  updatePortsToggle();
  if (portsPopoverOpen) {
    renderPortsPopover(node);
    portsInput.focus({ preventScroll: true });
    controls();
  } else if (refocus) {
    controls();
    canvas.focus({ preventScroll: true });
  } else {
    controls();
  }
}

function normalizePages(list) {
  if (!Array.isArray(list)) return [];
  return list
    .filter((page) => page && page.id != null)
    .map((page) => ({
      id: String(page.id),
      name: String(page.name ?? "Page"),
      nodeCount: Number.isFinite(Number(page.nodeCount))
        ? Number(page.nodeCount)
        : 0,
    }));
}

function pageById(id) {
  if (!id) return null;
  return (graph?.pages ?? []).find((page) => page.id === id) ?? null;
}

function defaultNameFromNode(node) {
  if (!node) return "New page";
  const line = firstLine(node.label).trim();
  const fallback = (nodeTitle(node) || "").trim();
  return (line || fallback || "New page").slice(0, 64);
}

function normalizePageNav() {
  const pages = graph?.pages ?? [];
  const valid = new Set(pages.map((page) => page.id));
  const cleanEntry = (entry) => {
    const pageId =
      entry && typeof entry === "object" ? entry.pageId : (entry ?? null);
    const crumbs = (
      entry && typeof entry === "object" && Array.isArray(entry.breadcrumbs)
        ? entry.breadcrumbs
        : []
    ).filter((id) => valid.has(id));
    return { pageId, breadcrumbs: crumbs };
  };
  pageNav.back = (pageNav.back ?? [])
    .map(cleanEntry)
    .filter((entry) => valid.has(entry.pageId));
  pageNav.forward = (pageNav.forward ?? [])
    .map(cleanEntry)
    .filter((entry) => valid.has(entry.pageId));
  let crumbs = (pageNav.breadcrumbs ?? []).filter((id) => valid.has(id));
  const active = graph?.activePage;
  if (active && valid.has(active)) {
    const index = crumbs.indexOf(active);
    crumbs = index >= 0 ? crumbs.slice(0, index + 1) : [...crumbs, active];
  } else {
    crumbs = [];
  }
  pageNav.breadcrumbs = crumbs;
  for (const entry of [...pageNav.back, ...pageNav.forward]) {
    if (!valid.has(entry.pageId)) continue;
    const index = entry.breadcrumbs.indexOf(entry.pageId);
    if (index >= 0) entry.breadcrumbs = entry.breadcrumbs.slice(0, index + 1);
    else entry.breadcrumbs = [...entry.breadcrumbs, entry.pageId];
  }
}

function renderBreadcrumbs() {
  if (!breadcrumbsBar) return;
  normalizePageNav();
  const pages = graph?.pages ?? [];
  const active = graph?.activePage ?? null;
  const show =
    graph?.board === "architecture" &&
    !focus.on &&
    (pages.length > 1 || pageNav.breadcrumbs.length > 1);
  breadcrumbsBar.hidden = !show;
  if (!show) {
    if (breadcrumbsList.childElementCount) breadcrumbsList.replaceChildren();
    breadcrumbsSignature = "";
    navBack.disabled = true;
    navForward.disabled = true;
    return;
  }
  const locked =
    saving || conflict || Boolean(drag) || Boolean(editor) || pageBusy;
  navBack.disabled = pageNav.back.length === 0 || locked;
  navForward.disabled = pageNav.forward.length === 0 || locked;
  const crumbs = pageNav.breadcrumbs
    .map((id, index) => ({ id, index, page: pageById(id) }))
    .filter((item) => item.page);
  const signature = JSON.stringify([
    active,
    crumbs.map((item) => [
      item.id,
      item.page.name,
      item.index === pageNav.breadcrumbs.length - 1 && item.id === active,
    ]),
    pageNav.back.length,
    pageNav.forward.length,
    locked,
  ]);
  if (signature === breadcrumbsSignature && breadcrumbsList.childElementCount)
    return;
  breadcrumbsSignature = signature;
  const fragment = document.createDocumentFragment();
  crumbs.forEach(({ id, index, page }) => {
    const li = document.createElement("li");
    li.className = "crumb";
    const current = index === pageNav.breadcrumbs.length - 1 && id === active;
    if (current) {
      li.classList.add("current");
      const span = document.createElement("span");
      span.className = "crumb-label";
      span.textContent = page.name;
      span.setAttribute("aria-current", "page");
      li.append(span);
    } else {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "crumb-link";
      button.textContent = page.name;
      button.title = "Go to " + page.name;
      button.disabled = locked;
      button.onclick = () => switchPageCrumb(index);
      li.append(button);
    }
    fragment.append(li);
  });
  breadcrumbsList.replaceChildren(fragment);
  breadcrumbsList.scrollLeft = breadcrumbsList.scrollWidth;
}

function pageActionMessage(action, result) {
  const name = action?.name ? String(action.name) : "";
  switch (action?.kind) {
    case "switch": {
      const page = pageById(result?.activePage ?? action.page_id);
      return page ? "Opened " + page.name : "Opened page";
    }
    case "add":
      return action.link_node
        ? 'Created linked page "' + name + '"'
        : 'Added page "' + name + '"';
    case "rename":
      return 'Renamed page to "' + name + '"';
    case "reorder":
      return "Reordered pages";
    case "delete":
      return "Deleted page";
    default:
      return "Pages updated";
  }
}

async function runPageAction(action, navUpdate = null) {
  if (!graph || saving || conflict || drag || editor || pageBusy) return null;
  pageBusy = true;
  saving = true;
  pendingReflowFrames.clear();
  pending?.abort();
  generation++;
  const busyMessage =
    action?.kind === "switch"
      ? "Opening page…"
      : action?.kind === "add"
        ? action.link_node
          ? "Creating linked page…"
          : "Adding page…"
        : action?.kind === "rename"
          ? "Renaming page…"
          : action?.kind === "reorder"
            ? "Reordering pages…"
            : action?.kind === "delete"
              ? "Deleting page…"
              : "Updating pages…";
  controls(busyMessage);
  let result = null;
  let message;
  try {
    result = await request("/api/diagram", "PATCH", {
      ...changes(),
      page_action: action,
    });
    graph.revision = result.revision;
    if (Array.isArray(result.pages)) graph.pages = normalizePages(result.pages);
    if (typeof result.activePage === "string")
      graph.activePage = result.activePage;
    if (result.scene) {
      if (typeof navUpdate === "function") navUpdate(result);
      saving = false;
      pageBusy = false;
      mountScene(result.scene, { restoreViewport: true });
      message = pageActionMessage(action, result);
    } else {
      if (result.connections) {
        graph.connections = result.connections;
        connections(result.connections, result.highlight);
      }
      if (Array.isArray(result.presentation_frames))
        graph.presentation_frames = clonePresentationFrames(
          result.presentation_frames,
        );
      if (result.visibility) applyVisibility(result);
      if (action?.kind === "delete") {
        pageViewports.delete(action.page_id);
        if (renamingPageId === action.page_id) renamingPageId = null;
        for (const node of graph.nodes ?? []) {
          if (node.linkPage && !pageById(node.linkPage)) node.linkPage = null;
        }
      }
      normalizePageNav();
      syncSavedBaselines(result);
      renderPagesMenu();
      renderBreadcrumbs();
      renderLinkBadges();
      syncLinkPagePopover();
      message = pageActionMessage(action, result);
    }
  } catch (error) {
    message = error.message;
  } finally {
    saving = false;
    pageBusy = false;
    controls(message);
    syncSearchAfterChange();
  }
  return result;
}

function drillToPage(pageId) {
  if (!graph || !pageId) return false;
  if (pageId === graph.activePage) return false;
  if (!pageById(pageId)) {
    status("Linked page not found");
    return false;
  }
  if (linkPagePopoverOpen) setLinkPagePopover(false, false);
  if (pagesOpen) setPagesMenu(false, false);
  const from = graph.activePage;
  const prevCrumbs = [...pageNav.breadcrumbs];
  const prevVp = { x: tx, y: ty, zoom };
  return runPageAction({ kind: "switch", page_id: pageId }, () => {
    if (from) {
      pageNav.back.push({ pageId: from, breadcrumbs: prevCrumbs });
      pageViewports.set(from, prevVp);
    }
    pageNav.forward = [];
    const existing = pageNav.breadcrumbs.indexOf(pageId);
    pageNav.breadcrumbs =
      existing >= 0
        ? pageNav.breadcrumbs.slice(0, existing + 1)
        : [...pageNav.breadcrumbs, pageId];
  });
}

function switchPageDirect(pageId) {
  if (!graph || !pageId || pageId === graph.activePage) return false;
  if (!pageById(pageId)) return false;
  const from = graph.activePage;
  const prevCrumbs = [...pageNav.breadcrumbs];
  const prevVp = { x: tx, y: ty, zoom };
  return runPageAction({ kind: "switch", page_id: pageId }, () => {
    if (from && from !== pageId) {
      pageNav.back.push({ pageId: from, breadcrumbs: prevCrumbs });
      pageViewports.set(from, prevVp);
    }
    pageNav.forward = [];
    pageNav.breadcrumbs = [pageId];
  });
}

function switchPageCrumb(index) {
  if (!graph) return false;
  normalizePageNav();
  const crumbs = [...pageNav.breadcrumbs];
  if (index < 0 || index >= crumbs.length - 1) return false;
  const pageId = crumbs[index];
  if (!pageId || pageId === graph.activePage || !pageById(pageId)) return false;
  const from = graph.activePage;
  const prevVp = { x: tx, y: ty, zoom };
  return runPageAction({ kind: "switch", page_id: pageId }, () => {
    if (from) {
      pageNav.back.push({ pageId: from, breadcrumbs: crumbs });
      pageViewports.set(from, prevVp);
    }
    pageNav.forward = [];
    pageNav.breadcrumbs = crumbs.slice(0, index + 1);
  });
}

function navigateBack() {
  if (!graph || saving || conflict || drag || editor || pageBusy) return false;
  normalizePageNav();
  while (pageNav.back.length) {
    const entry = pageNav.back[pageNav.back.length - 1];
    if (
      entry?.pageId &&
      entry.pageId !== graph.activePage &&
      pageById(entry.pageId)
    )
      break;
    pageNav.back.pop();
  }
  if (!pageNav.back.length) {
    renderBreadcrumbs();
    return false;
  }
  const entry = pageNav.back[pageNav.back.length - 1];
  const from = graph.activePage;
  const prevCrumbs = [...pageNav.breadcrumbs];
  const prevVp = { x: tx, y: ty, zoom };
  return runPageAction({ kind: "switch", page_id: entry.pageId }, () => {
    pageNav.back.pop();
    if (from) {
      pageNav.forward.push({ pageId: from, breadcrumbs: prevCrumbs });
      pageViewports.set(from, prevVp);
    }
    pageNav.breadcrumbs = [...(entry.breadcrumbs ?? [entry.pageId])];
  });
}

function navigateForward() {
  if (!graph || saving || conflict || drag || editor || pageBusy) return false;
  normalizePageNav();
  while (pageNav.forward.length) {
    const entry = pageNav.forward[pageNav.forward.length - 1];
    if (
      entry?.pageId &&
      entry.pageId !== graph.activePage &&
      pageById(entry.pageId)
    )
      break;
    pageNav.forward.pop();
  }
  if (!pageNav.forward.length) {
    renderBreadcrumbs();
    return false;
  }
  const entry = pageNav.forward[pageNav.forward.length - 1];
  const from = graph.activePage;
  const prevCrumbs = [...pageNav.breadcrumbs];
  const prevVp = { x: tx, y: ty, zoom };
  return runPageAction({ kind: "switch", page_id: entry.pageId }, () => {
    pageNav.forward.pop();
    if (from) {
      pageNav.back.push({ pageId: from, breadcrumbs: prevCrumbs });
      pageViewports.set(from, prevVp);
    }
    pageNav.breadcrumbs = [...(entry.breadcrumbs ?? [entry.pageId])];
  });
}

function navigateUp() {
  if (!graph || saving || conflict || drag || editor || pageBusy) return false;
  normalizePageNav();
  if (pageNav.breadcrumbs.length < 2) return false;
  return switchPageCrumb(pageNav.breadcrumbs.length - 2);
}

function drillSelected() {
  if (!graph || selection.size !== 1) return false;
  const [node] = selection;
  if (!node?.linkPage) return false;
  return drillToPage(node.linkPage);
}

function selectedLinkNode() {
  if (graph?.board !== "architecture" || selection.size !== 1) return null;
  const [node] = selection;
  if (!node || node.hidden || node.userHidden || node.locked) return null;
  if (!node.linkEditable) return null;
  return node;
}

function updateLinkPageToggle(node = selectedLinkNode()) {
  if (!linkPageToggle) return;
  const show =
    Boolean(node) &&
    !$("format").hidden &&
    tool === "select" &&
    !editor &&
    !node.locked &&
    !node.hidden &&
    !$("format").classList.contains("text-mode");
  linkPageToggle.hidden = !show;
  if (!show) {
    linkPageToggle.setAttribute("aria-expanded", "false");
    return;
  }
  const page = node.linkPage ? pageById(node.linkPage) : null;
  if (page) {
    linkPageToggle.textContent = "↗ " + page.name;
    linkPageToggle.setAttribute("aria-pressed", "true");
    linkPageToggle.title = "Linked to " + page.name + " · click to change";
  } else {
    linkPageToggle.textContent = "Link";
    linkPageToggle.setAttribute("aria-pressed", "false");
    linkPageToggle.title = "Link to page";
  }
  linkPageToggle.setAttribute(
    "aria-expanded",
    String(linkPagePopoverOpen && linkPagePopoverNodeId === node.id),
  );
  linkPageToggle.disabled = saving || conflict || pageBusy;
}

function renderLinkPagePopover(node) {
  if (!linkPagePopover || !linkPageList) return;
  if (linkPageTitle) linkPageTitle.textContent = "Link to page";
  const pages = graph?.pages ?? [];
  const locked = saving || conflict || Boolean(drag) || pageBusy;
  const current = node.linkPage ?? null;
  const rows = [];
  const makeOption = (pageId, label, meta) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "link-page-option";
    button.setAttribute("role", "option");
    button.dataset.pageId = pageId ?? "";
    const selected = pageId === current;
    button.setAttribute("aria-selected", String(selected));
    button.disabled = locked;
    const name = document.createElement("span");
    name.className = "link-page-name";
    name.textContent = label;
    button.append(name);
    if (meta) {
      const metaEl = document.createElement("span");
      metaEl.className = "link-page-meta";
      metaEl.textContent = meta;
      button.append(metaEl);
    }
    if (selected) {
      const check = document.createElement("span");
      check.className = "link-page-check";
      check.textContent = "✓";
      check.setAttribute("aria-hidden", "true");
      button.append(check);
    }
    button.onclick = () => setNodeLinkPage(node, pageId);
    return button;
  };
  rows.push(makeOption(null, "None", "Unlinked"));
  for (const page of pages) {
    if (page.id === graph?.activePage) continue;
    const count = Number(page.nodeCount ?? 0);
    rows.push(
      makeOption(
        page.id,
        page.name,
        count + (count === 1 ? " node" : " nodes"),
      ),
    );
  }
  linkPageList.replaceChildren(...rows);
  const targetPage = current ? pageById(current) : null;
  if (linkPageOpen) {
    linkPageOpen.hidden = !targetPage;
    linkPageOpen.disabled = locked;
  }
  if (linkPageCreate) {
    const limit = pages.length >= (graph?.maxPages ?? 32);
    linkPageCreate.disabled = locked || limit;
    linkPageCreate.title = limit
      ? "Page limit reached"
      : "Create a new page linked from " + (firstLine(node.label) || node.id);
  }
}

function syncLinkPagePopover() {
  if (!linkPagePopover) return;
  const node = selectedLinkNode();
  const available =
    Boolean(node) &&
    !$("format").hidden &&
    tool === "select" &&
    !editor &&
    !$("format").classList.contains("text-mode");
  if (!available) {
    if (linkPagePopoverOpen || !linkPagePopover.hidden) {
      linkPagePopoverOpen = false;
      linkPagePopoverNodeId = null;
    }
    linkPagePopover.hidden = true;
    updateLinkPageToggle(null);
    return;
  }
  if (linkPagePopoverOpen && linkPagePopoverNodeId !== node.id)
    linkPagePopoverNodeId = node.id;
  updateLinkPageToggle(node);
  if (!linkPagePopoverOpen) {
    linkPagePopover.hidden = true;
    return;
  }
  linkPagePopover.hidden = false;
  renderLinkPagePopover(node);
}

function setLinkPagePopover(open, refocus = false) {
  const node = selectedLinkNode();
  const next = Boolean(open && node && !saving && !conflict);
  if (!next && !linkPagePopoverOpen) {
    linkPagePopover.hidden = true;
    updateLinkPageToggle(node);
    return;
  }
  if (next) {
    setHistoryMenu(false);
    setPaperMenu(false);
    setStyleMenu(false);
    setViewsMenu(false);
    if (presentOpen) setPresentMenu(false);
    if (pagesOpen) setPagesMenu(false);
    if (layoutOpen || layoutPreview || layoutPending) setLayoutMenu(false);
    if (layersState.open) setLayersPanel(false);
    closeSlash(false);
    if (portsPopoverOpen) setPortsPopover(false);
    closeComponentPopover();
    if (componentsOpen) setComponentsMenu(false);
    linkPagePopoverOpen = true;
    linkPagePopoverNodeId = node.id;
  } else {
    linkPagePopoverOpen = false;
    linkPagePopoverNodeId = null;
  }
  linkPagePopover.hidden = !linkPagePopoverOpen;
  updateLinkPageToggle(node);
  if (linkPagePopoverOpen) {
    renderLinkPagePopover(node);
    controls();
  } else {
    controls();
    if (refocus) canvas.focus({ preventScroll: true });
  }
}

function setNodeLinkPage(node, pageId) {
  if (!node || saving || conflict || drag || editor || pageBusy) return false;
  if (!node.linkEditable || node.locked) return false;
  const before = node.linkPage ?? null;
  const after = pageId ?? null;
  if (after && (after === graph?.activePage || !pageById(after))) return false;
  if (before === after) return true;
  node.linkPage = after;
  undo.push({ linkPageEdit: { nodeId: node.id, before, after } });
  redo.length = 0;
  renderLinkBadges();
  controls();
  syncLinkPagePopover();
  preview();
  return true;
}

function createLinkedPageForNode(node) {
  if (!graph || saving || conflict || drag || editor || pageBusy) return false;
  if (!node || !node.linkEditable || node.locked) return false;
  const pages = graph.pages ?? [];
  if (pages.length >= (graph.maxPages ?? 32)) {
    status("Page limit reached");
    return false;
  }
  const name = defaultNameFromNode(node);
  const from = graph.activePage;
  const prevCrumbs = [...pageNav.breadcrumbs];
  const prevVp = { x: tx, y: ty, zoom };
  setLinkPagePopover(false, false);
  return runPageAction(
    { kind: "add", name, switch: true, link_node: node.id },
    (result) => {
      const newId = result.createdPageId ?? result.activePage;
      if (from && newId) {
        pageNav.back.push({ pageId: from, breadcrumbs: prevCrumbs });
        pageViewports.set(from, prevVp);
      }
      pageNav.forward = [];
      if (!newId) {
        pageNav.breadcrumbs = prevCrumbs;
        return;
      }
      pageNav.breadcrumbs = [...prevCrumbs.filter((id) => id !== newId), newId];
    },
  );
}

function renamePage(page, rawName) {
  if (!graph || saving || conflict || drag || editor || pageBusy) return false;
  if (!page) return false;
  const name = String(rawName ?? "")
    .trim()
    .slice(0, 64);
  if (!name) return false;
  if (name === page.name) {
    renamingPageId = null;
    renderPagesMenu();
    return false;
  }
  renamingPageId = null;
  return runPageAction({ kind: "rename", page_id: page.id, name });
}

function reorderPage(index, delta) {
  if (!graph || saving || conflict || drag || editor || pageBusy) return false;
  const pages = graph.pages ?? [];
  const target = index + delta;
  if (
    index < 0 ||
    index >= pages.length ||
    target < 0 ||
    target >= pages.length
  )
    return false;
  const order = pages.map((page) => page.id);
  [order[index], order[target]] = [order[target], order[index]];
  return runPageAction({ kind: "reorder", order });
}

function deletePage(page) {
  if (!graph || saving || conflict || drag || editor || pageBusy) return false;
  if (!page) return false;
  const pages = graph.pages ?? [];
  if (pages.length <= 1) return false;
  if (!pages.some((item) => item.id === page.id)) return false;
  const from = graph.activePage;
  const prevCrumbs = [...pageNav.breadcrumbs];
  const prevVp = { x: tx, y: ty, zoom };
  const wasActive = page.id === from;
  return runPageAction({ kind: "delete", page_id: page.id }, (result) => {
    const newActive = result.activePage ?? result.scene?.activePage;
    pageViewports.delete(page.id);
    pageNav.back = pageNav.back.filter((entry) => entry.pageId !== page.id);
    pageNav.forward = pageNav.forward.filter(
      (entry) => entry.pageId !== page.id,
    );
    if (wasActive) {
      pageNav.forward = [];
      pageNav.breadcrumbs = newActive ? [newActive] : [];
      if (from && newActive) pageViewports.set(from, prevVp);
    } else {
      pageNav.breadcrumbs = prevCrumbs.filter((id) => id !== page.id);
      if (from) pageViewports.set(from, prevVp);
    }
  });
}

function addPageFromMenu(rawName) {
  if (!graph || saving || conflict || drag || editor || pageBusy) return false;
  const pages = graph.pages ?? [];
  if (pages.length >= (graph.maxPages ?? 32)) {
    status("Page limit reached");
    return false;
  }
  const name = String(rawName ?? "")
    .trim()
    .slice(0, 64);
  if (!name) {
    status("Enter a page name");
    pagesInput?.focus({ preventScroll: true });
    return false;
  }
  const from = graph.activePage;
  const prevCrumbs = [...pageNav.breadcrumbs];
  const prevVp = { x: tx, y: ty, zoom };
  if (pagesInput) pagesInput.value = "";
  setPagesMenu(false, false);
  return runPageAction({ kind: "add", name, switch: true }, (result) => {
    const newId = result.createdPageId ?? result.activePage;
    if (from && newId) {
      pageNav.back.push({ pageId: from, breadcrumbs: prevCrumbs });
      pageViewports.set(from, prevVp);
    }
    pageNav.forward = [];
    pageNav.breadcrumbs = newId ? [newId] : prevCrumbs;
    renamingPageId = null;
  });
}

function renderPagesMenu() {
  if (!pagesWrap) return;
  const supported = Boolean(graph && graph.board === "architecture");
  pagesWrap.hidden = !supported;
  if (!supported) {
    if (pagesOpen) {
      pagesOpen = false;
      pagesMenu.hidden = true;
      pagesBtn.setAttribute("aria-expanded", "false");
    } else {
      pagesMenu.hidden = true;
    }
    pagesList.replaceChildren();
    return;
  }
  const pages = graph.pages ?? [];
  const active = graph.activePage;
  const max = graph.maxPages ?? 32;
  const locked = saving || conflict || Boolean(drag) || pageBusy;
  const limit = pages.length >= max;
  pagesCount.textContent = String(pages.length);
  pagesTotal.textContent = pages.length + " / " + max;
  pagesBtn.disabled = saving || conflict;
  pagesInput.disabled = locked || limit;
  pagesInput.placeholder = limit ? "Page limit reached" : "New page name…";
  pagesSubmit.disabled = locked || limit;
  if (renamingPageId && !pages.some((page) => page.id === renamingPageId))
    renamingPageId = null;
  pagesCancel.hidden = !renamingPageId;
  pagesCancel.disabled = locked;
  if (!pagesOpen) {
    if (pagesList.childElementCount) pagesList.replaceChildren();
    return;
  }
  const focusedRename = document.activeElement?.classList?.contains(
    "page-rename-input",
  )
    ? document.activeElement
    : null;
  const fragment = document.createDocumentFragment();
  pages.forEach((page, index) => {
    const row = document.createElement("div");
    row.className = "page-row" + (page.id === active ? " active" : "");
    row.setAttribute("role", "listitem");
    row.dataset.pageId = page.id;
    if (page.id === active) row.setAttribute("aria-current", "page");
    if (renamingPageId === page.id) {
      const input = document.createElement("input");
      input.className = "page-rename-input";
      input.type = "text";
      input.maxLength = 64;
      input.value = page.name;
      input.disabled = locked;
      input.setAttribute("aria-label", "Rename page " + page.name);
      const commit = () => renamePage(page, input.value);
      input.onkeydown = (event) => {
        event.stopPropagation();
        if (event.key === "Enter") {
          event.preventDefault();
          commit();
        } else if (event.key === "Escape") {
          event.preventDefault();
          renamingPageId = null;
          renderPagesMenu();
        }
      };
      const saveBtn = document.createElement("button");
      saveBtn.type = "button";
      saveBtn.className = "page-act";
      saveBtn.textContent = "Save";
      saveBtn.title = "Save page name";
      saveBtn.disabled = locked;
      saveBtn.onclick = commit;
      const cancelBtn = document.createElement("button");
      cancelBtn.type = "button";
      cancelBtn.className = "page-act";
      cancelBtn.textContent = "Cancel";
      cancelBtn.disabled = locked;
      cancelBtn.onclick = () => {
        renamingPageId = null;
        renderPagesMenu();
      };
      row.append(input, saveBtn, cancelBtn);
    } else {
      const pick = document.createElement("button");
      pick.type = "button";
      pick.className = "page-pick";
      pick.title =
        page.id === active
          ? page.name + " (current page)"
          : "Switch to " + page.name;
      pick.setAttribute(
        "aria-label",
        "Switch to page " +
          page.name +
          (page.id === active ? " (current)" : ""),
      );
      pick.disabled = locked;
      const name = document.createElement("span");
      name.className = "page-name";
      name.textContent = page.name;
      pick.append(name);
      if (page.id === active) {
        const badge = document.createElement("span");
        badge.className = "page-badge";
        badge.textContent = "Current";
        pick.append(badge);
      }
      const count = document.createElement("span");
      count.className = "page-count";
      count.textContent = String(Number(page.nodeCount ?? 0));
      count.title = Number(page.nodeCount ?? 0) + " nodes";
      pick.append(count);
      pick.onclick = () => {
        if (page.id === active) {
          setPagesMenu(false, true);
          return;
        }
        setPagesMenu(false, false);
        switchPageDirect(page.id);
      };
      const act = (label, title, disabled, handler) => {
        const button = document.createElement("button");
        button.type = "button";
        button.className = "page-act";
        button.textContent = label;
        button.title = title;
        button.setAttribute("aria-label", title);
        button.disabled = disabled;
        button.onclick = handler;
        return button;
      };
      const up = act(
        "↑",
        "Move " + page.name + " up",
        locked || index === 0,
        () => reorderPage(index, -1),
      );
      const down = act(
        "↓",
        "Move " + page.name + " down",
        locked || index === pages.length - 1,
        () => reorderPage(index, 1),
      );
      const rename = act("✎", "Rename " + page.name, locked, () => {
        renamingPageId = page.id;
        renderPagesMenu();
        const field = pagesList.querySelector(".page-rename-input");
        if (field) {
          field.focus({ preventScroll: true });
          field.setSelectionRange(field.value.length, field.value.length);
        }
      });
      const del = act(
        "×",
        "Delete " + page.name,
        locked || pages.length <= 1,
        () => deletePage(page),
      );
      row.append(pick, up, down, rename, del);
    }
    fragment.append(row);
  });
  if (!pages.length) {
    const empty = document.createElement("div");
    empty.className = "pages-empty";
    empty.textContent = "No pages yet.";
    fragment.append(empty);
  }
  pagesList.replaceChildren(fragment);
  if (focusedRename) {
    const field = pagesList.querySelector(".page-rename-input");
    if (field) {
      field.focus({ preventScroll: true });
      const end = field.value.length;
      field.setSelectionRange(end, end);
    }
  }
}

function setPagesMenu(open, refocus = false) {
  const supported = Boolean(graph && graph.board === "architecture");
  const next = Boolean(open && supported && !saving && !conflict);
  if (!next && !pagesOpen) {
    pagesMenu.hidden = true;
    pagesBtn.setAttribute("aria-expanded", "false");
    return;
  }
  if (next) {
    setHistoryMenu(false);
    setPaperMenu(false);
    setStyleMenu(false);
    setViewsMenu(false);
    if (presentOpen) setPresentMenu(false);
    if (layoutOpen || layoutPreview || layoutPending) setLayoutMenu(false);
    if (layersState.open) setLayersPanel(false);
    closeSlash(false);
    if (portsPopoverOpen) setPortsPopover(false);
    if (linkPagePopoverOpen) setLinkPagePopover(false);
    closeComponentPopover();
    if (componentsOpen) setComponentsMenu(false);
  }
  pagesOpen = next;
  pagesMenu.hidden = !pagesOpen;
  pagesBtn.setAttribute("aria-expanded", String(pagesOpen));
  if (pagesOpen) {
    renamingPageId = null;
    renderPagesMenu();
    if (!pagesInput.disabled) pagesInput.focus({ preventScroll: true });
  } else {
    renamingPageId = null;
    renderPagesMenu();
    if (document.activeElement && pagesMenu.contains(document.activeElement))
      document.activeElement.blur?.();
    if (refocus && graph) canvas.focus({ preventScroll: true });
  }
}

function nextPortSide(side) {
  const index = PORT_SIDES.indexOf(side);
  return PORT_SIDES[(index < 0 ? 0 : index + 1) % PORT_SIDES.length];
}

function validatePortName(node, rawName, role, editing = null) {
  const name = String(rawName ?? "").trim();
  if (!name) return { error: "Port name is required" };
  if (Array.from(name).length > MAX_PORT_NAME_LENGTH)
    return { error: "Port name is too long" };
  if (/[\u0000-\u001f\u007f-\u009f]/.test(name))
    return { error: "Port name cannot contain control characters" };
  const duplicate = (node.handles ?? []).some(
    (handle) =>
      handle &&
      handle.handle_type === role &&
      String(handle.id ?? "") === name &&
      !(editing && editing.role === role && editing.oldId === name),
  );
  if (duplicate) return { error: `Port "${name}" already exists` };
  return { name };
}

function portError(message) {
  status(message);
  if (portsInput) {
    portsInput.setAttribute("aria-invalid", "true");
    portsInput.focus({ preventScroll: true });
  }
  return false;
}

function capturePortEdgeFields() {
  const map = Object.create(null);
  for (const edge of graph?.edges ?? []) {
    map[edge.id] = {
      source_handle: edge.source_handle ?? null,
      target_handle: edge.target_handle ?? null,
    };
  }
  return map;
}

function applyPortEdgeFields(map) {
  if (!map) return;
  for (const edge of graph?.edges ?? []) {
    const saved = map[edge.id];
    if (!saved) continue;
    edge.source_handle = saved.source_handle ?? null;
    edge.target_handle = saved.target_handle ?? null;
  }
}

function renamePortEdges(node, role, oldId, newId) {
  for (const edge of graph?.edges ?? []) {
    if (
      role === "Source" &&
      edge.source === node.id &&
      (edge.source_handle ?? null) === oldId
    )
      edge.source_handle = newId;
    if (
      role === "Target" &&
      edge.target === node.id &&
      (edge.target_handle ?? null) === oldId
    )
      edge.target_handle = newId;
  }
}

function clearPortEdges(node, role, id) {
  for (const edge of graph?.edges ?? []) {
    if (
      role === "Source" &&
      edge.source === node.id &&
      (edge.source_handle ?? null) === id
    )
      edge.source_handle = null;
    if (
      role === "Target" &&
      edge.target === node.id &&
      (edge.target_handle ?? null) === id
    )
      edge.target_handle = null;
  }
}

function applyPortsEdit(node, mutate) {
  if (!node || node.locked) {
    status("Layer is locked — unlock in Layers to edit");
    return false;
  }
  if (saving || conflict || drag || editor) return false;
  const beforeHandles = cloneHandles(node.handles);
  const edgeBefore = capturePortEdgeFields();
  mutate();
  const afterHandles = cloneHandles(node.handles);
  const edgeAfter = capturePortEdgeFields();
  if (
    sameHandles(beforeHandles, afterHandles) &&
    JSON.stringify(edgeBefore) === JSON.stringify(edgeAfter)
  )
    return false;
  undo.push({
    portsEdit: {
      nodeId: node.id,
      beforeHandles,
      afterHandles,
      edgeBefore,
      edgeAfter,
    },
  });
  redo.length = 0;
  return true;
}

function afterPortsMutation() {
  renderPorts();
  syncPortsPopover();
  controls();
  preview();
}

function addPort(node, rawName, role, side) {
  if (!node) return false;
  if ((node.handles ?? []).length >= MAX_NODE_HANDLES)
    return portError(`A node can have at most ${MAX_NODE_HANDLES} ports`);
  const valid = validatePortName(node, rawName, role);
  if (valid.error) return portError(valid.error);
  const handle = cloneHandles([
    {
      id: valid.name,
      handle_type: role === "Target" ? "Target" : "Source",
      position: PORT_SIDES.includes(side) ? side : "Right",
      is_connectable: true,
      max_connections: null,
      color: null,
    },
  ])[0];
  const changed = applyPortsEdit(node, () => {
    if (!Array.isArray(node.handles)) node.handles = [];
    node.handles.push(handle);
  });
  if (changed) afterPortsMutation();
  return changed;
}

function renamePort(node, role, oldId, rawName) {
  const handle = (node.handles ?? []).find(
    (item) =>
      item && item.handle_type === role && String(item.id ?? "") === oldId,
  );
  if (!handle) return false;
  const valid = validatePortName(node, rawName, role, { role, oldId });
  if (valid.error) return portError(valid.error);
  if (valid.name === oldId) return true;
  const changed = applyPortsEdit(node, () => {
    handle.id = valid.name;
    renamePortEdges(node, role, oldId, valid.name);
  });
  if (changed) afterPortsMutation();
  return changed;
}

function movePort(node, role, id, side) {
  const handle = (node.handles ?? []).find(
    (item) => item && item.handle_type === role && String(item.id ?? "") === id,
  );
  if (!handle || !PORT_SIDES.includes(side)) return false;
  if (handle.position === side) return false;
  const changed = applyPortsEdit(node, () => {
    handle.position = side;
  });
  if (changed) afterPortsMutation();
  return changed;
}

function removePort(node, role, id) {
  const index = (node.handles ?? []).findIndex(
    (item) => item && item.handle_type === role && String(item.id ?? "") === id,
  );
  if (index < 0) return false;
  const changed = applyPortsEdit(node, () => {
    node.handles.splice(index, 1);
    clearPortEdges(node, role, id);
  });
  if (changed) afterPortsMutation();
  return changed;
}

const markerNames = {
  None: "None",
  ArrowClosed: "Arrow",
  ArrowOpen: "Open",
  Diamond: "Diamond",
};
function nextMarker(current) {
  const list = graph.markers ?? ["None", "ArrowClosed", "ArrowOpen", "Diamond"];
  return list[(list.indexOf(current) + 1) % list.length];
}

/* Reusable components */
const COMPONENT_OVERRIDE_KEYS = [
  "label",
  "fill",
  "stroke",
  "style",
  "text",
  "frame",
  "size",
];
const COMPONENT_NAME_LIMIT = 64;

function componentsSupported() {
  return Boolean(graph && graph.board === "architecture");
}

function maxComponents() {
  const limit = Number(graph?.maxComponents);
  return Number.isFinite(limit) && limit > 0 ? Math.floor(limit) : 64;
}

function normalizeComponentOverrides(raw) {
  const value = raw && typeof raw === "object" ? raw : {};
  const out = {};
  for (const key of COMPONENT_OVERRIDE_KEYS)
    if (value[key] === true) out[key] = true;
  return out;
}

function overrideKeys(overrides) {
  const value = normalizeComponentOverrides(overrides);
  return COMPONENT_OVERRIDE_KEYS.filter((key) => value[key]);
}

function sameOverrides(a, b) {
  const left = overrideKeys(a);
  const right = overrideKeys(b);
  return (
    left.length === right.length &&
    left.every((key, index) => key === right[index])
  );
}

function normalizeShapeStyle(raw) {
  const value = raw && typeof raw === "object" ? raw : {};
  const width = value.stroke_width ?? value.strokeWidth;
  const opacity = value.opacity;
  const radius = value.radius;
  return {
    stroke_width:
      width == null || !Number.isFinite(Number(width)) ? null : Number(width),
    opacity:
      opacity == null || !Number.isFinite(Number(opacity))
        ? 100
        : Math.max(0, Math.min(100, Number(opacity))),
    radius:
      radius == null || !Number.isFinite(Number(radius))
        ? null
        : Number(radius),
  };
}

function cloneShapeStyle(raw) {
  return normalizeShapeStyle(raw);
}

function sameShapeStyle(a, b) {
  const left = normalizeShapeStyle(a);
  const right = normalizeShapeStyle(b);
  return (
    left.stroke_width === right.stroke_width &&
    left.opacity === right.opacity &&
    left.radius === right.radius
  );
}

function normalizeFrameStyle(raw) {
  const value = raw && typeof raw === "object" ? raw : {};
  const pad = Number(value.padding);
  const gap = Number(value.gap);
  return {
    padding: Number.isFinite(pad) ? pad : 24,
    gap: Number.isFinite(gap) ? gap : 40,
    title: typeof value.title === "string" ? value.title : "inline",
    background:
      typeof value.background === "string" ? value.background : "tinted",
    reflow: typeof value.reflow === "string" ? value.reflow : "none",
  };
}

function cloneFrameStyle(raw) {
  return normalizeFrameStyle(raw);
}

function sameFrameStyle(a, b) {
  const left = normalizeFrameStyle(a);
  const right = normalizeFrameStyle(b);
  return (
    left.padding === right.padding &&
    left.gap === right.gap &&
    left.title === right.title &&
    left.background === right.background &&
    left.reflow === right.reflow
  );
}

function normalizeComponentDef(raw) {
  const value = raw && typeof raw === "object" ? raw : {};
  return {
    id: String(value.id ?? ""),
    name: String(value.name ?? ""),
    node_type: value.node_type ?? null,
    shape: value.shape ?? null,
    label: String(value.label ?? ""),
    fill_color: value.fill_color == null ? null : Number(value.fill_color),
    stroke_color:
      value.stroke_color == null ? null : Number(value.stroke_color),
    shape_style: normalizeShapeStyle(value.shape_style),
    text_style: normalizeTextStyle(value.text_style),
    frame_style: normalizeFrameStyle(value.frame_style),
    width: Number(value.width ?? 0),
    height: Number(value.height ?? 0),
    handles: cloneHandles(value.handles),
  };
}

function cloneComponentDef(def) {
  return normalizeComponentDef(def);
}

function sameComponentList(a, b) {
  const left = (Array.isArray(a) ? a : []).map(cloneComponentDef);
  const right = (Array.isArray(b) ? b : []).map(cloneComponentDef);
  return JSON.stringify(left) === JSON.stringify(right);
}

function componentById(id) {
  if (!id) return null;
  return (graph?.components ?? []).find((def) => def.id === id) ?? null;
}

function componentInstanceCount(compId) {
  return (graph?.nodes ?? []).filter((node) => node.componentId === compId)
    .length;
}

function nodeCanBeComponent(node) {
  return Boolean(
    node &&
    !node.locked &&
    !node.hidden &&
    !node.userHidden &&
    !node.stroke_points?.length,
  );
}

function rawFillColor(node) {
  if (!node) return null;
  if (
    node.kind === "Boundary" &&
    node.frame &&
    Object.hasOwn(node.frame, "fill")
  )
    return node.frame.fill ?? null;
  if (node.appearance && node.appearance.fill !== undefined)
    return node.appearance.fill ?? null;
  return node.fill ?? null;
}

function rawStrokeColor(node) {
  if (!node) return null;
  if (
    node.kind === "Boundary" &&
    node.frame &&
    Object.hasOwn(node.frame, "stroke")
  )
    return node.frame.stroke ?? null;
  if (node.appearance && node.appearance.stroke !== undefined)
    return node.appearance.stroke ?? null;
  return node.stroke ?? null;
}

function rawShapeStyle(node) {
  if (!node) return normalizeShapeStyle(null);
  return normalizeShapeStyle(
    node.appearance?.style ?? node.shape_style ?? node.shapeStyle,
  );
}

function rawFrameStyle(node) {
  if (!node) return normalizeFrameStyle(null);
  if (node.kind === "Boundary" && node.frame)
    return normalizeFrameStyle(node.frame);
  return normalizeFrameStyle(node.frame_style ?? node.frameStyle);
}

function nodeComponentFields(node) {
  return {
    node_type: node?.kind ?? null,
    shape: node?.shape ?? null,
    label: String(node?.label ?? ""),
    fill_color: rawFillColor(node),
    stroke_color: rawStrokeColor(node),
    shape_style: rawShapeStyle(node),
    text_style: normalizeTextStyle(node?.textStyle ?? node?.text_style),
    frame_style: rawFrameStyle(node),
    width: Number(node?.width ?? 0),
    height: Number(node?.height ?? 0),
    handles: cloneHandles(node?.handles),
  };
}

function componentDefFromNode(id, name, node) {
  return normalizeComponentDef({ id, name, ...nodeComponentFields(node) });
}

function computeOverridesForNode(def, node) {
  if (!def || !node) return {};
  const fields = nodeComponentFields(node);
  const target = normalizeComponentDef(def);
  return normalizeComponentOverrides({
    label: fields.label !== target.label,
    fill: fields.fill_color !== target.fill_color,
    stroke: fields.stroke_color !== target.stroke_color,
    style: !sameShapeStyle(fields.shape_style, target.shape_style),
    text: !sameTextStyle(fields.text_style, target.text_style),
    frame: !sameFrameStyle(fields.frame_style, target.frame_style),
    size:
      Math.abs(fields.width - target.width) > 0.5 ||
      Math.abs(fields.height - target.height) > 0.5,
  });
}

function syncAllComponentOverrides() {
  if (!graph) return;
  if (!Array.isArray(graph.components)) graph.components = [];
  const byId = new Map(graph.components.map((def) => [def.id, def]));
  for (const node of graph.nodes ?? []) {
    if (!node.componentId) {
      node.componentOverrides = {};
      node.componentName = null;
      continue;
    }
    const def = byId.get(node.componentId);
    if (!def) {
      node.componentId = null;
      node.componentOverrides = {};
      node.componentName = null;
      continue;
    }
    node.componentOverrides = computeOverridesForNode(def, node);
    node.componentName = def.name;
  }
}

function syncNodeAppearance(node) {
  if (!node?.appearance) return;
  const defaults = graph?.palette?.defaults ?? {};
  const outlines = graph?.palette?.outlines ?? {};
  const fill = node.appearance.fill ?? defaults[node.kind];
  const stroke = node.appearance.stroke ?? outlines[fill];
  node.resolved = { ...node.appearance, fill, stroke };
}

function syncNodeDom(node) {
  if (!node) return;
  const button = buttons.get(node.id);
  if (!button) return;
  button.style.width = `${node.width}px`;
  button.style.height = `${node.height}px`;
  button.title = node.label;
  if (!isStroke(node.kind))
    button.setAttribute("aria-label", node.label || node.id);
  if (node.kind === "text" && node.editableLabel && !node.symbol) {
    button.textContent = node.label;
  } else if (
    !node.symbol &&
    node.kind !== "Boundary" &&
    !node.asset &&
    !isStroke(node.kind) &&
    button.lastChild?.nodeType === 3
  ) {
    button.lastChild.nodeValue = node.label || node.id;
  }
  if (
    node.kind !== "Boundary" &&
    node.kind !== "text" &&
    !node.asset &&
    !node.panel &&
    !isStroke(node.kind)
  ) {
    const fill = rawFillColor(node);
    if (fill != null) {
      button.style.background = rgb(fill);
      const v = fill;
      if ((v >> 16) * 299 + ((v >> 8) & 255) * 587 + (v & 255) * 114 < 140000)
        button.style.color = "white";
      else button.style.color = "";
    } else {
      button.style.background = "";
      button.style.color = "";
    }
    const stroke = rawStrokeColor(node);
    if (stroke != null) button.style.borderColor = rgb(stroke);
    else button.style.borderColor = "";
  }
  if (node.kind === "Boundary") syncFrameToggle(node, button);
  place(node);
}

function applyDefToNode(def, node, overrides) {
  if (!def || !node) return;
  const target = normalizeComponentDef(def);
  const flags = normalizeComponentOverrides(overrides);
  if (!flags.label) node.label = target.label;
  if (!flags.fill) {
    const fill = target.fill_color;
    node.fill = fill;
    if (node.kind === "Boundary" && node.frame)
      node.frame = { ...cloneFrame(node.frame), fill };
    if (node.appearance) {
      node.appearance = { ...node.appearance, fill };
      syncNodeAppearance(node);
    }
  }
  if (!flags.stroke) {
    const stroke = target.stroke_color;
    node.stroke = stroke;
    if (node.kind === "Boundary" && node.frame)
      node.frame = { ...cloneFrame(node.frame), stroke };
    if (node.appearance) {
      node.appearance = { ...node.appearance, stroke };
      syncNodeAppearance(node);
    }
  }
  if (!flags.style) {
    node.shape_style = cloneShapeStyle(target.shape_style);
    if (node.appearance) {
      node.appearance = {
        ...node.appearance,
        style: cloneShapeStyle(target.shape_style),
      };
      syncNodeAppearance(node);
    }
  }
  if (!flags.text) {
    node.textStyle = cloneTextStyle(target.text_style);
    if (node.appearance) {
      const nextAppearance = { ...node.appearance };
      const serialized = serializeTextStyle(node.textStyle);
      if (Object.keys(serialized).length) nextAppearance.text = serialized;
      else delete nextAppearance.text;
      node.appearance = nextAppearance;
      syncNodeAppearance(node);
    }
  }
  if (!flags.frame) {
    const frameStyle = cloneFrameStyle(target.frame_style);
    node.frame_style = cloneFrameStyle(frameStyle);
    if (node.kind === "Boundary" && node.frame)
      node.frame = { ...cloneFrame(node.frame), ...frameStyle };
  }
  if (!flags.size) {
    node.width = target.width;
    node.height = target.height;
  }
  syncNodeDom(node);
}

function clonePlain(value) {
  return value == null ? null : JSON.parse(JSON.stringify(value));
}

function snapshotComponentNodeState(node) {
  return {
    id: node.id,
    node,
    shape: node.shape ?? null,
    label: node.label ?? "",
    fill: rawFillColor(node),
    stroke: rawStrokeColor(node),
    shape_style: cloneShapeStyle(rawShapeStyle(node)),
    frame_style: cloneFrameStyle(rawFrameStyle(node)),
    textStyle: cloneTextStyle(node.textStyle),
    frame: node.frame ? cloneFrame(node.frame) : null,
    appearance: clonePlain(node.appearance),
    resolved: clonePlain(node.resolved),
    width: node.width,
    height: node.height,
    handles: cloneHandles(node.handles),
    componentId: node.componentId ?? null,
    componentOverrides: normalizeComponentOverrides(node.componentOverrides),
    componentName: node.componentName ?? null,
    componentEditable: Boolean(node.componentEditable),
  };
}

function snapshotComponentNodes(nodeIds) {
  const nodes = [];
  const seen = new Set();
  for (const entry of nodeIds ?? []) {
    const id = typeof entry === "string" ? entry : entry?.id;
    if (!id || seen.has(id)) continue;
    seen.add(id);
    const node =
      typeof entry === "object" && entry?.id
        ? entry
        : graph?.nodes?.find((item) => item.id === id);
    if (node) nodes.push(snapshotComponentNodeState(node));
  }
  return {
    components: (graph?.components ?? []).map(cloneComponentDef),
    componentNodeStates: nodes,
  };
}

function restoreComponentNodeState(node, saved) {
  if (!node || !saved) return;
  node.shape = saved.shape ?? node.shape ?? null;
  node.label = saved.label ?? "";
  node.fill = saved.fill ?? null;
  node.stroke = saved.stroke ?? null;
  node.shape_style = cloneShapeStyle(saved.shape_style);
  node.frame_style = cloneFrameStyle(saved.frame_style);
  node.textStyle = cloneTextStyle(saved.textStyle);
  if (saved.frame) node.frame = cloneFrame(saved.frame);
  if (saved.appearance) node.appearance = clonePlain(saved.appearance);
  else delete node.appearance;
  if (saved.resolved) node.resolved = clonePlain(saved.resolved);
  else delete node.resolved;
  node.width = saved.width;
  node.height = saved.height;
  node.handles = cloneHandles(saved.handles);
  node.componentId = saved.componentId ?? null;
  node.componentOverrides = normalizeComponentOverrides(
    saved.componentOverrides,
  );
  node.componentName = saved.componentName ?? null;
  node.componentEditable = Boolean(saved.componentEditable);
  syncNodeDom(node);
}

function validComponentName(raw) {
  const trimmed = String(raw ?? "").trim();
  if (!trimmed) return null;
  if (Array.from(trimmed).length > COMPONENT_NAME_LIMIT) return null;
  if (/[\u0000-\u001f\u007f]/.test(trimmed)) return null;
  return trimmed;
}

function defaultComponentName(node) {
  const stripped = stripRichMarkup(String(node?.label ?? ""));
  const first = stripped.split(/\r?\n/)[0]?.trim() ?? "";
  const truncated = Array.from(first)
    .slice(0, COMPONENT_NAME_LIMIT)
    .join("")
    .trim();
  return validComponentName(truncated) ?? "Component";
}

function resolvedComponentName(node, customName) {
  return validComponentName(customName) ?? defaultComponentName(node);
}

function nextComponentId() {
  const used = new Set((graph?.components ?? []).map((def) => def.id));
  let suffix = 1;
  let candidate = "comp-1";
  do {
    candidate = `comp-${suffix++}`;
  } while (used.has(candidate));
  return candidate;
}

function componentCanMake(node) {
  if (!componentsSupported() || !node) return false;
  if (node.locked || node.hidden || node.userHidden || node.componentId)
    return false;
  if (!node.componentEditable) return false;
  if (!nodeCanBeComponent(node)) return false;
  return (graph.components?.length ?? 0) < maxComponents();
}

function componentEligibleNode() {
  if (!componentsSupported()) return null;
  if (selection.size !== 1) return null;
  const [node] = selection;
  if (!node || node.locked || node.hidden || node.userHidden) return null;
  if (tool !== "select" || editor) return null;
  if (node.componentId) return componentById(node.componentId) ? node : null;
  return componentCanMake(node) ? node : null;
}

function makeComponentFromNode(node, customName = "") {
  if (!graph || saving || conflict || drag || editor) return null;
  if (!componentsSupported() || !node) return null;
  if (node.componentId || !componentCanMake(node)) return null;
  if ((graph.components?.length ?? 0) >= maxComponents()) {
    status("Component limit reached");
    return null;
  }
  const def = componentDefFromNode(
    nextComponentId(),
    resolvedComponentName(node, customName),
    node,
  );
  if (
    !Number.isFinite(def.width) ||
    def.width < 32 ||
    def.width > 4096 ||
    !Number.isFinite(def.height) ||
    def.height < 24 ||
    def.height > 4096
  )
    return null;
  const entry = snapshotComponentNodes([node.id]);
  undo.push(entry);
  redo.length = 0;
  graph.components = [...(graph.components ?? []), def];
  node.componentId = def.id;
  node.componentOverrides = {};
  node.componentName = def.name;
  syncAllComponentOverrides();
  controls();
  preview();
  return def.id;
}

function instantiateComponent(compId, anchorNode = null) {
  if (!graph || saving || conflict || drag || editor) return null;
  if (!componentsSupported()) return null;
  const def = componentById(compId);
  if (!def) return null;
  const used = new Set((graph.nodes ?? []).map((node) => node.id));
  let suffix = 1;
  let id = `${compId}-inst-1`;
  do {
    id = `${compId}-inst-${suffix++}`;
  } while (used.has(id));
  const kind = def.node_type ?? "rectangle";
  const boundary = kind === "Boundary";
  const width = def.width;
  const height = def.height;
  let x, y;
  if (
    anchorNode &&
    Number.isFinite(anchorNode.x) &&
    Number.isFinite(anchorNode.y)
  ) {
    x = anchorNode.x + 28;
    y = anchorNode.y + 28;
  } else {
    const stagger = (componentInstanceCount(compId) % 8) * 16;
    x = (canvas.clientWidth / 2 - tx) / zoom - width / 2 + stagger;
    y = (canvas.clientHeight / 2 - ty) / zoom - height / 2 + stagger;
  }
  const boundaryZ = (graph.nodes ?? [])
    .filter((node) => node.kind === "Boundary")
    .map((node) => Number(node.z ?? 0))
    .filter(Number.isFinite);
  const foregroundZ = (graph.nodes ?? [])
    .map((node) => Number(node.z ?? 0))
    .filter((z) => Number.isFinite(z) && z >= 0);
  const z = boundary
    ? Math.min(0, ...boundaryZ) - 1
    : Math.max(1, (foregroundZ.length ? Math.max(...foregroundZ) : 0) + 1);
  const shapeStyle = cloneShapeStyle(def.shape_style);
  const frameStyle = cloneFrameStyle(def.frame_style);
  const textStyle = cloneTextStyle(def.text_style);
  const node = {
    id,
    kind,
    shape: def.shape ?? null,
    label: def.label,
    x,
    y,
    width,
    height,
    z,
    fill: def.fill_color,
    stroke: def.stroke_color,
    shape_style: shapeStyle,
    frame_style: frameStyle,
    textStyle,
    handles: cloneHandles(def.handles),
    sketch: false,
    draggable: true,
    editableLabel: true,
    textEditable: !boundary && !isStroke(kind) && !kind.startsWith("icon:"),
    portsEditable: !boundary && !kind.startsWith("icon:"),
    linkEditable: true,
    resize: boundary ? defaultFrameResize() : { minWidth: 64, minHeight: 44 },
    collapsed: false,
    hidden: false,
    userHidden: false,
    locked: false,
    pinned: false,
    parent: null,
    childCount: 0,
    proxyCount: 0,
    componentId: def.id,
    componentOverrides: {},
    componentName: def.name,
    componentEditable: true,
  };
  if (boundary)
    node.frame = {
      ...cloneFrame(defaultFrameStyle()),
      ...frameStyle,
      fill: def.fill_color,
      stroke: def.stroke_color,
    };
  if (!boundary && kind !== "text" && !isStroke(kind) && def.shape) {
    // Keep shape geometry available for nodes created from masters.
    node.shape = def.shape;
  }
  const simple =
    kind !== "text" &&
    !boundary &&
    !isStroke(kind) &&
    !kind.startsWith("icon:") &&
    (SIMPLE_LAYER_KINDS.has(kind) || !def.node_type);
  if (simple) {
    const appearance = {
      fill: def.fill_color,
      stroke: def.stroke_color,
      style: cloneShapeStyle(def.shape_style),
      sketch: false,
    };
    const serialized = serializeTextStyle(def.text_style);
    if (Object.keys(serialized).length) appearance.text = serialized;
    node.appearance = appearance;
    const defaults = graph?.palette?.defaults ?? {};
    const outlines = graph?.palette?.outlines ?? {};
    const fill = appearance.fill ?? defaults[kind];
    node.resolved = {
      ...appearance,
      fill,
      stroke: appearance.stroke ?? outlines[fill],
    };
  }
  const templateNode = (graph.nodes ?? []).find(
    (candidate) =>
      candidate.componentId === def.id &&
      !overrideKeys(candidate.componentOverrides).length &&
      candidate.symbol,
  );
  if (templateNode?.symbol) node.symbol = templateNode.symbol;
  else if (graph.shapes?.[kind]?.symbol)
    node.symbol = graph.shapes[kind].symbol;
  graph.nodes.push(node);
  mount(node);
  undo.push({ created: node });
  redo.length = 0;
  setComponentPopover(false);
  setComponentsMenu(false);
  select(node);
  buttons.get(node.id)?.focus({ preventScroll: true });
  controls();
  preview();
  return node.id;
}

function pushInstanceToMaster(node) {
  if (!graph || !node || saving || conflict || drag || editor) return false;
  if (!componentsSupported()) return false;
  if (!nodeCanBeComponent(node) || !node.componentEditable) return false;
  if (!node.componentId) return false;
  const compIndex = (graph.components ?? []).findIndex(
    (def) => def.id === node.componentId,
  );
  if (compIndex < 0) return false;
  syncAllComponentOverrides();
  const oldDef = graph.components[compIndex];
  if (!overrideKeys(computeOverridesForNode(oldDef, node)).length) return false;
  const updated = componentDefFromNode(oldDef.id, oldDef.name, node);
  const affected = [
    node.id,
    ...(graph.nodes ?? [])
      .filter(
        (item) =>
          item !== node && item.componentId === oldDef.id && !item.locked,
      )
      .map((item) => item.id),
  ];
  const entry = snapshotComponentNodes(affected);
  undo.push(entry);
  redo.length = 0;
  graph.components = graph.components.map((def, index) =>
    index === compIndex ? updated : def,
  );
  node.componentOverrides = {};
  node.componentName = updated.name;
  for (const sibling of graph.nodes ?? []) {
    if (sibling === node) continue;
    if (sibling.componentId !== oldDef.id || sibling.locked) continue;
    applyDefToNode(updated, sibling, sibling.componentOverrides);
    sibling.componentOverrides = computeOverridesForNode(updated, sibling);
    sibling.componentName = updated.name;
  }
  syncAllComponentOverrides();
  syncNodeDom(node);
  controls();
  preview();
  return true;
}

function resetInstanceOverrides(node) {
  if (!graph || !node || saving || conflict || drag || editor) return false;
  if (node.locked || !node.componentId) return false;
  syncAllComponentOverrides();
  const def = componentById(node.componentId);
  if (!def) return false;
  if (
    !overrideKeys(node.componentOverrides).length &&
    !overrideKeys(computeOverridesForNode(def, node)).length
  )
    return false;
  const entry = snapshotComponentNodes([node.id]);
  undo.push(entry);
  redo.length = 0;
  applyDefToNode(def, node, {});
  node.componentOverrides = {};
  node.componentName = def.name;
  syncAllComponentOverrides();
  syncNodeDom(node);
  controls();
  preview();
  return true;
}

function detachComponentInstance(node) {
  if (!graph || !node || saving || conflict || drag || editor) return false;
  if (node.locked || !node.componentId) return false;
  const entry = snapshotComponentNodes([node.id]);
  undo.push(entry);
  redo.length = 0;
  node.componentId = null;
  node.componentOverrides = {};
  node.componentName = null;
  syncAllComponentOverrides();
  controls();
  preview();
  return true;
}

function renameComponent(compId, rawName) {
  if (!graph || saving || conflict || drag || editor) return false;
  const name = validComponentName(rawName);
  if (!name) return false;
  const index = (graph.components ?? []).findIndex((def) => def.id === compId);
  if (index < 0) return false;
  if (graph.components[index].name === name) return false;
  const entry = snapshotComponentNodes([]);
  undo.push(entry);
  redo.length = 0;
  graph.components = graph.components.map((def, item) =>
    item === index ? cloneComponentDef({ ...def, name }) : def,
  );
  renamingComponentId = null;
  syncAllComponentOverrides();
  controls();
  preview();
  return true;
}

function deleteComponent(compId) {
  if (!graph || saving || conflict || drag || editor) return false;
  const index = (graph.components ?? []).findIndex((def) => def.id === compId);
  if (index < 0) return false;
  const instanceIds = (graph.nodes ?? [])
    .filter((node) => node.componentId === compId)
    .map((node) => node.id);
  const entry = snapshotComponentNodes(instanceIds);
  undo.push(entry);
  redo.length = 0;
  graph.components = graph.components.filter((_, item) => item !== index);
  for (const node of graph.nodes ?? []) {
    if (node.componentId !== compId) continue;
    node.componentId = null;
    node.componentOverrides = {};
    node.componentName = null;
  }
  if (renamingComponentId === compId) renamingComponentId = null;
  syncAllComponentOverrides();
  controls();
  preview();
  return true;
}

function updateComponentToggle(node) {
  if (!componentToggle) return;
  const show = Boolean(node) && componentsSupported();
  componentToggle.hidden = !show;
  if (!show) {
    componentToggle.setAttribute("aria-expanded", "false");
    componentToggle.classList.remove("active", "has-overrides");
    return;
  }
  const def = node.componentId ? componentById(node.componentId) : null;
  const isInstance = Boolean(def);
  const keys = isInstance ? overrideKeys(node.componentOverrides) : [];
  componentToggle.classList.toggle("active", isInstance);
  componentToggle.classList.toggle(
    "has-overrides",
    isInstance && keys.length > 0,
  );
  componentToggleLabel.textContent = isInstance
    ? def.name || node.componentName || "Component"
    : "Component";
  componentToggle.title = isInstance
    ? `Component: ${def.name} · ${
        keys.length
          ? `${keys.length} override${keys.length === 1 ? "" : "s"}`
          : "synced"
      } (Shift+K)`
    : "Make reusable component (Shift+K)";
  componentToggle.setAttribute(
    "aria-expanded",
    String(componentPopoverOpen && componentPopoverNodeId === node.id),
  );
  componentToggle.disabled = saving || conflict;
}

function renderComponentPopover(node) {
  if (!componentPopover) return;
  const def = node?.componentId ? componentById(node.componentId) : null;
  const locked = saving || conflict || Boolean(node?.locked);
  if (def) {
    compMakePane.hidden = true;
    compInstPane.hidden = false;
    const keys = overrideKeys(node.componentOverrides);
    compInstName.textContent = def.name;
    compInstName.title = def.name;
    const hasOverrides = keys.length > 0;
    compInstStatus.textContent = hasOverrides
      ? `${keys.length} override${keys.length === 1 ? "" : "s"}`
      : "Synced";
    compInstStatus.classList.toggle("overridden", hasOverrides);
    compInstStatus.classList.toggle("synced", !hasOverrides);
    compInstTags.replaceChildren(
      ...keys.map((key) => {
        const tag = document.createElement("span");
        tag.className = "comp-tag";
        tag.textContent = key;
        tag.title = `Overrides ${key}`;
        return tag;
      }),
    );
    compInstAdd.disabled = locked;
    compInstAdd.title = `Insert another instance of ${def.name}`;
    compInstPush.disabled = locked || !hasOverrides;
    compInstPush.title = hasOverrides
      ? "Push changes to master and update sibling instances"
      : "Synced with master — nothing to push";
    compInstReset.disabled = locked || !hasOverrides;
    compInstReset.title = hasOverrides
      ? "Reset overrides to master"
      : "Already matches master";
    compInstDetach.disabled = locked;
    compInstDetach.title = "Detach from component while keeping current look";
  } else {
    compInstPane.hidden = true;
    compMakePane.hidden = false;
    compMakeInput.disabled = locked;
    compMakeInput.placeholder = "Component name";
    compMakeBtn.disabled = locked;
  }
}

function syncComponentChrome(node, formatVisible, textMode) {
  const show =
    Boolean(node) &&
    formatVisible &&
    !textMode &&
    tool === "select" &&
    !editor &&
    componentsSupported();
  updateComponentToggle(show ? node : null);
  if (!show) {
    if (componentPopoverOpen || !componentPopover.hidden) {
      componentPopoverOpen = false;
      componentPopoverNodeId = null;
    }
    componentPopover.hidden = true;
    return;
  }
  if (componentPopoverOpen && componentPopoverNodeId !== node.id) {
    componentPopoverOpen = false;
    componentPopoverNodeId = null;
  }
  if (!componentPopoverOpen) {
    componentPopover.hidden = true;
    return;
  }
  componentPopover.hidden = false;
  renderComponentPopover(node);
}

function closeComponentPopover() {
  closeRolePopover();
  if (!componentPopoverOpen && componentPopover.hidden) return;
  componentPopoverOpen = false;
  componentPopoverNodeId = null;
  componentPopover.hidden = true;
  if (
    document.activeElement &&
    componentPopover.contains(document.activeElement)
  )
    document.activeElement.blur?.();
}

function setComponentPopover(open, refocus = false) {
  const node = componentEligibleNode();
  const next = Boolean(
    open &&
    node &&
    !saving &&
    !conflict &&
    tool === "select" &&
    !editor &&
    componentsSupported(),
  );
  if (!next && !componentPopoverOpen) {
    componentPopover.hidden = true;
    updateComponentToggle(node);
    return;
  }
  if (next) {
    setHistoryMenu(false);
    setPaperMenu(false);
    setStyleMenu(false);
    setViewsMenu(false);
    if (presentOpen) setPresentMenu(false);
    if (layoutOpen || layoutPreview || layoutPending) setLayoutMenu(false);
    if (pagesOpen) setPagesMenu(false);
    if (layersState.open) setLayersPanel(false);
    if (portsPopoverOpen) setPortsPopover(false);
    if (linkPagePopoverOpen) setLinkPagePopover(false);
    if (componentsOpen) setComponentsMenu(false);
    closeRolePopover();
    closeSlash(false);
    componentPopoverOpen = true;
    componentPopoverNodeId = node.id;
    compMakeInput.value = "";
    compMakeInput.removeAttribute("aria-invalid");
  } else {
    componentPopoverOpen = false;
    componentPopoverNodeId = null;
  }
  componentPopover.hidden = !componentPopoverOpen;
  if (componentPopoverOpen) renderComponentPopover(node);
  else if (
    document.activeElement &&
    componentPopover.contains(document.activeElement)
  )
    document.activeElement.blur?.();
  controls();
  if (!componentPopoverOpen && refocus) canvas.focus({ preventScroll: true });
}
function roleEligibleNode() {
  if (!graph || selection.size !== 1) return null;
  const [node] = selection;
  if (!node || node.locked || node.hidden) return null;
  if (isStroke(node.kind)) return null;
  if (tool !== "select" || editor) return null;
  return node;
}
function selectedSemanticRoleNodes() {
  return [...selection].filter(
    (node) => node && !node.locked && !node.hidden && !isStroke(node.kind),
  );
}
function roleMeta(roleId) {
  return semanticRoles().find((role) => role.id === roleId) ?? null;
}
function updateRoleToggle(node = roleEligibleNode()) {
  if (!roleToggle) return;
  const show = Boolean(node);
  roleToggle.hidden = !show;
  if (!show) {
    roleToggle.setAttribute("aria-expanded", "false");
    roleToggle.classList.remove("active");
    roleToggle.disabled = saving || conflict;
    roleToggleLabel.textContent = "Role";
    roleToggle.title = "Assign semantic role";
    if (roleToggleDot) {
      roleToggleDot.hidden = true;
      roleToggleDot.style.removeProperty("--role-fill");
      roleToggleDot.style.removeProperty("--role-stroke");
    }
    return;
  }
  const roleId = normalizeSemanticRole(node.semanticRole);
  const role = roleId ? roleMeta(roleId) : null;
  roleToggle.classList.toggle("active", Boolean(role));
  if (role) {
    const token = resolvedDesignToken(graph.designSystem, role.id);
    if (roleToggleDot) {
      roleToggleDot.hidden = false;
      roleToggleDot.style.setProperty("--role-fill", rgb(token.fill));
      roleToggleDot.style.setProperty("--role-stroke", rgb(token.stroke));
    }
    roleToggleLabel.textContent = `Role: ${role.label}`;
    roleToggle.title = `Semantic role: ${role.label}`;
  } else {
    if (roleToggleDot) {
      roleToggleDot.hidden = true;
      roleToggleDot.style.removeProperty("--role-fill");
      roleToggleDot.style.removeProperty("--role-stroke");
    }
    roleToggleLabel.textContent = "Role";
    roleToggle.title = "Assign semantic role";
  }
  roleToggle.setAttribute(
    "aria-expanded",
    String(rolePopoverOpen && rolePopoverNodeId === node.id),
  );
  roleToggle.disabled = saving || conflict;
}
function renderRolePopover(node = roleEligibleNode()) {
  if (!roleList || !node) return;
  const current = normalizeSemanticRole(node.semanticRole);
  const locked = saving || conflict || Boolean(drag) || Boolean(node.locked);
  roleList.replaceChildren();
  const none = document.createElement("button");
  none.type = "button";
  none.className = "role-chip role-chip-none";
  none.dataset.role = "";
  none.setAttribute("aria-pressed", String(!current));
  none.disabled = locked;
  none.textContent = "None";
  none.title = "Clear semantic role";
  none.onclick = () => setSelectedSemanticRole(null);
  roleList.append(none);
  for (const role of semanticRoles()) {
    const token = resolvedDesignToken(graph.designSystem, role.id);
    const button = document.createElement("button");
    button.type = "button";
    button.className = "role-chip";
    button.dataset.role = role.id;
    button.setAttribute("aria-pressed", String(current === role.id));
    button.disabled = locked;
    button.title = `${role.label} · ${role.tag}`;
    const dot = document.createElement("span");
    dot.className = "role-dot";
    dot.setAttribute("aria-hidden", "true");
    dot.style.setProperty("--role-fill", rgb(token.fill));
    dot.style.setProperty("--role-stroke", rgb(token.stroke));
    const label = document.createElement("span");
    label.textContent = role.label;
    button.append(dot, label);
    button.onclick = () => setSelectedSemanticRole(role.id);
    roleList.append(button);
  }
}
function positionRolePopover() {
  if (!rolePopover) return;
  const bar = $("format");
  if (!bar || bar.hidden) return;
  const mainBox = canvas.getBoundingClientRect();
  const barBox = bar.getBoundingClientRect();
  if (!mainBox.height || !barBox.height) return;
  const above =
    barBox.top - mainBox.top < 120 &&
    barBox.top - mainBox.top < mainBox.bottom - barBox.bottom;
  if (above) {
    rolePopover.style.top = `${Math.round(barBox.bottom - mainBox.top + 6)}px`;
    rolePopover.style.bottom = "auto";
  } else {
    rolePopover.style.top = "auto";
    rolePopover.style.bottom = `${Math.max(8, Math.round(mainBox.bottom - barBox.top + 6))}px`;
  }
}
function syncRoleChrome(node, formatVisible, textMode) {
  const show =
    Boolean(node) &&
    formatVisible &&
    !textMode &&
    tool === "select" &&
    !editor &&
    !brushing;
  updateRoleToggle(show ? node : null);
  if (!show) {
    if (rolePopoverOpen || !rolePopover.hidden) {
      rolePopoverOpen = false;
      rolePopoverNodeId = null;
    }
    rolePopover.hidden = true;
    return;
  }
  if (rolePopoverOpen && rolePopoverNodeId !== node.id) {
    rolePopoverOpen = false;
    rolePopoverNodeId = null;
  }
  if (!rolePopoverOpen) {
    rolePopover.hidden = true;
    return;
  }
  rolePopover.hidden = false;
  positionRolePopover();
  renderRolePopover(node);
}
function closeRolePopover() {
  if (!rolePopoverOpen && rolePopover.hidden) return;
  rolePopoverOpen = false;
  rolePopoverNodeId = null;
  rolePopover.hidden = true;
  if (document.activeElement && rolePopover.contains(document.activeElement))
    document.activeElement.blur?.();
  updateRoleToggle();
}
function setRolePopover(open, refocus = false) {
  const node = roleEligibleNode();
  const next = Boolean(
    open && node && !saving && !conflict && tool === "select" && !editor,
  );
  if (!next && !rolePopoverOpen) {
    rolePopover.hidden = true;
    updateRoleToggle(node);
    return;
  }
  if (next) {
    setHistoryMenu(false);
    setPaperMenu(false);
    setStyleMenu(false);
    setViewsMenu(false);
    if (presentOpen) setPresentMenu(false);
    if (layoutOpen || layoutPreview || layoutPending) setLayoutMenu(false);
    if (pagesOpen) setPagesMenu(false);
    if (layersState.open) setLayersPanel(false);
    if (portsPopoverOpen) setPortsPopover(false);
    if (linkPagePopoverOpen) setLinkPagePopover(false);
    if (componentPopoverOpen) closeComponentPopover();
    if (componentsOpen) setComponentsMenu(false);
    closeSlash(false);
    rolePopoverOpen = true;
    rolePopoverNodeId = node.id;
  } else {
    rolePopoverOpen = false;
    rolePopoverNodeId = null;
  }
  rolePopover.hidden = !rolePopoverOpen;
  if (rolePopoverOpen) {
    positionRolePopover();
    renderRolePopover(node);
  } else if (
    document.activeElement &&
    rolePopover.contains(document.activeElement)
  )
    document.activeElement.blur?.();
  controls();
  if (!rolePopoverOpen && refocus) canvas.focus({ preventScroll: true });
}
function setSelectedSemanticRole(roleOrNull) {
  if (!graph || saving || conflict || drag || editor) return false;
  const role = roleOrNull == null ? null : String(roleOrNull);
  if (role !== null && !normalizeSemanticRole(role)) return false;
  const targets = selectedSemanticRoleNodes();
  if (!targets.length) return false;
  const states = [];
  for (const node of targets) {
    const current = normalizeSemanticRole(node.semanticRole);
    if (current === role) continue;
    states.push({ node, role: current });
  }
  if (!states.length) {
    updateRoleToggle();
    if (rolePopoverOpen) renderRolePopover();
    controls();
    return false;
  }
  undo.push({ semanticRoleStates: states });
  redo.length = 0;
  for (const node of targets) node.semanticRole = role;
  updateRoleToggle();
  controls();
  preview();
  syncSearchAfterChange();
  return true;
}

function renderComponentsMenu() {
  if (!componentsWrap) return;
  const supported = componentsSupported();
  componentsWrap.hidden = !supported;
  if (!supported) {
    componentsOpen = false;
    componentsMenu.hidden = true;
    componentsBtn.setAttribute("aria-expanded", "false");
    componentsBtn.classList.remove("active");
    componentsList.replaceChildren();
    return;
  }
  const comps = Array.isArray(graph.components) ? graph.components : [];
  const limit = maxComponents();
  const locked = saving || conflict || Boolean(drag);
  componentsCount.textContent = String(comps.length);
  componentsCount.hidden = comps.length === 0;
  componentsMenuBadge.textContent = String(comps.length);
  componentsMenuBadge.title = `${comps.length} / ${limit}`;
  componentsBtn.classList.toggle("active", componentsOpen || comps.length > 0);
  componentsBtn.setAttribute("aria-expanded", String(componentsOpen));
  componentsBtn.disabled = saving || conflict;
  componentsMenu.hidden = !componentsOpen;
  const activeNode = selection.size === 1 ? [...selection][0] : null;
  const canMakeSelected =
    Boolean(activeNode) &&
    componentCanMake(activeNode) &&
    tool === "select" &&
    !editor;
  if (componentsMakeSelected) {
    componentsMakeSelected.hidden = !canMakeSelected || !componentsOpen;
    componentsMakeSelected.disabled = locked || comps.length >= limit;
    componentsMakeSelected.title =
      comps.length >= limit
        ? "Component limit reached"
        : `Make ${firstLine(activeNode?.label) || "selection"} a reusable component`;
  }
  componentsEmpty.hidden = comps.length > 0;
  if (
    renamingComponentId &&
    !comps.some((def) => def.id === renamingComponentId)
  )
    renamingComponentId = null;
  if (!componentsOpen) {
    if (componentsList.childElementCount) componentsList.replaceChildren();
    return;
  }
  const focusedRename = document.activeElement?.classList?.contains(
    "component-rename-input",
  )
    ? document.activeElement
    : null;
  const renameSelection = focusedRename
    ? [focusedRename.selectionStart, focusedRename.selectionEnd]
    : null;
  const fragment = document.createDocumentFragment();
  for (const def of comps) {
    const row = document.createElement("div");
    row.className = "component-row";
    row.setAttribute("role", "listitem");
    row.dataset.componentId = def.id;
    if (activeNode?.componentId === def.id) row.classList.add("active");
    if (renamingComponentId === def.id) {
      const input = document.createElement("input");
      input.className = "component-rename-input";
      input.type = "text";
      input.maxLength = 64;
      input.value = def.name;
      input.disabled = locked;
      input.autocomplete = "off";
      input.spellcheck = false;
      input.setAttribute("aria-label", `Rename component ${def.name}`);
      const commit = () => {
        if (renameComponent(def.id, input.value)) return;
        renamingComponentId = null;
        renderComponentsMenu();
      };
      input.onkeydown = (event) => {
        event.stopPropagation();
        if (event.key === "Enter") {
          event.preventDefault();
          commit();
        } else if (event.key === "Escape") {
          event.preventDefault();
          renamingComponentId = null;
          renderComponentsMenu();
        }
      };
      const saveBtn = document.createElement("button");
      saveBtn.type = "button";
      saveBtn.className = "component-act";
      saveBtn.textContent = "✓";
      saveBtn.title = "Save name";
      saveBtn.setAttribute("aria-label", "Save component name");
      saveBtn.disabled = locked;
      saveBtn.onclick = commit;
      const cancelBtn = document.createElement("button");
      cancelBtn.type = "button";
      cancelBtn.className = "component-act";
      cancelBtn.textContent = "×";
      cancelBtn.title = "Cancel rename";
      cancelBtn.setAttribute("aria-label", "Cancel component rename");
      cancelBtn.disabled = locked;
      cancelBtn.onclick = () => {
        renamingComponentId = null;
        renderComponentsMenu();
      };
      row.append(input, saveBtn, cancelBtn);
    } else {
      const name = document.createElement("span");
      name.className = "component-name";
      name.textContent = def.name;
      name.title = def.name;
      const instances = componentInstanceCount(def.id);
      const count = document.createElement("span");
      count.className = "component-count";
      count.textContent = `${instances}×`;
      count.title = `${instances} instance${instances === 1 ? "" : "s"}`;
      const add = document.createElement("button");
      add.type = "button";
      add.className = "component-add";
      add.textContent = "+ Add";
      add.title = `Insert an instance of ${def.name}`;
      add.setAttribute("aria-label", `Insert instance of ${def.name}`);
      add.disabled = locked;
      add.onclick = () => {
        instantiateComponent(
          def.id,
          selection.size === 1 ? [...selection][0] : null,
        );
      };
      const rename = document.createElement("button");
      rename.type = "button";
      rename.className = "component-act";
      rename.textContent = "✎";
      rename.title = `Rename ${def.name}`;
      rename.setAttribute("aria-label", `Rename component ${def.name}`);
      rename.disabled = locked;
      rename.onclick = () => {
        renamingComponentId = def.id;
        renderComponentsMenu();
        const field = componentsList.querySelector(".component-rename-input");
        if (field) {
          field.focus({ preventScroll: true });
          field.select();
        }
      };
      const remove = document.createElement("button");
      remove.type = "button";
      remove.className = "component-act";
      remove.textContent = "×";
      remove.title = `Delete ${def.name}`;
      remove.setAttribute("aria-label", `Delete component ${def.name}`);
      remove.disabled = locked;
      remove.onclick = () => deleteComponent(def.id);
      row.append(name, count, add, rename, remove);
    }
    fragment.append(row);
  }
  componentsList.replaceChildren(fragment);
  if (focusedRename) {
    const field = componentsList.querySelector(".component-rename-input");
    if (field) {
      field.focus({ preventScroll: true });
      const length = field.value.length;
      if (renameSelection) {
        const start = Math.min(renameSelection[0] ?? length, length);
        const end = Math.min(renameSelection[1] ?? length, length);
        field.setSelectionRange(start, end);
      } else field.setSelectionRange(length, length);
    }
  }
}

function setComponentsMenu(open, refocus = false) {
  const supported = componentsSupported();
  const next = Boolean(open && supported && !saving && !conflict);
  if (!next && !componentsOpen) {
    componentsMenu.hidden = true;
    componentsBtn.setAttribute("aria-expanded", "false");
    return;
  }
  if (next) {
    setHistoryMenu(false);
    if (layoutOpen || layoutPreview || layoutPending) setLayoutMenu(false);
    setPaperMenu(false);
    setStyleMenu(false);
    setViewsMenu(false);
    if (presentOpen) setPresentMenu(false);
    if (pagesOpen) setPagesMenu(false);
    if (layersState.open) setLayersPanel(false);
    if (portsPopoverOpen) setPortsPopover(false);
    if (linkPagePopoverOpen) setLinkPagePopover(false);
    if (componentPopoverOpen) closeComponentPopover();
    closeSlash(false);
  }
  componentsOpen = next;
  componentsMenu.hidden = !componentsOpen;
  componentsBtn.setAttribute("aria-expanded", String(componentsOpen));
  if (componentsOpen) {
    renamingComponentId = null;
    renderComponentsMenu();
  } else {
    renamingComponentId = null;
    renderComponentsMenu();
    if (
      document.activeElement &&
      componentsMenu.contains(document.activeElement)
    )
      document.activeElement.blur?.();
    if (refocus && graph) canvas.focus({ preventScroll: true });
  }
}

function componentDraftAppearance(node) {
  if (node?.appearance) return node.appearance;
  if (!node?.componentId || node.kind === "text") return undefined;
  const text = serializeTextStyle(node.textStyle);
  return {
    fill: rawFillColor(node),
    stroke: rawStrokeColor(node),
    style: rawShapeStyle(node),
    sketch: Boolean(node.sketch),
    ...(Object.keys(text).length ? { text } : {}),
  };
}

function changes() {
  syncAllComponentOverrides();
  const added = new Set(graph.nodes);
  const remove_nodes = [];
  const component_bindings = Object.create(null);
  const positions = Object.create(null),
    kinds = Object.create(null),
    sizes = Object.create(null),
    labels = Object.create(null),
    styles = Object.create(null),
    text_styles = Object.create(null),
    user_hidden = Object.create(null),
    lockedEdits = Object.create(null),
    pinnedEdits = Object.create(null),
    z_indices = Object.create(null),
    parents = Object.create(null),
    frames = Object.create(null),
    ports = Object.create(null),
    link_pages = Object.create(null),
    semantic_roles = Object.create(null);
  const diffNodeBaseline = ({
    n,
    kind,
    x,
    y,
    width,
    height,
    label,
    appearance,
    textStyle,
    userHidden,
    locked,
    pinned,
    z,
    parent,
    frame,
    handles,
    linkPage,
    componentId,
    componentOverrides,
    semanticRole,
  }) => {
    const nextComponentId = n.componentId ?? null;
    const nextOverrides = normalizeComponentOverrides(n.componentOverrides);
    if (
      !n.locked &&
      ((componentId ?? null) !== nextComponentId ||
        !sameOverrides(componentOverrides, nextOverrides))
    ) {
      component_bindings[n.id] = nextComponentId
        ? { component_id: nextComponentId, overrides: nextOverrides }
        : null;
    }
    if (n.x !== x || n.y !== y) positions[n.id] = { x: n.x, y: n.y };
    if (n.kind !== kind) kinds[n.id] = n.kind;
    if (
      (n.resize || (n.kind === "Boundary" && !n.collapsed && !n.locked)) &&
      (n.width !== width || n.height !== height)
    )
      sizes[n.id] = [n.width, n.height];
    if (n.label !== label) {
      labels[n.id] = { text: editableText(n) };
    }
    if (
      appearance !== n.appearance &&
      JSON.stringify(appearance) !== JSON.stringify(n.appearance)
    )
      styles[n.id] = n.appearance;
    if (!sameTextStyle(n.textStyle, textStyle))
      text_styles[n.id] = serializeTextStyle(n.textStyle);
    if (Boolean(n.userHidden) !== Boolean(userHidden))
      user_hidden[n.id] = Boolean(n.userHidden);
    if (Boolean(n.locked) !== Boolean(locked))
      lockedEdits[n.id] = Boolean(n.locked);
    if (Boolean(n.pinned) !== Boolean(pinned))
      pinnedEdits[n.id] = Boolean(n.pinned);
    if (Number(n.z ?? 0) !== Number(z ?? 0)) z_indices[n.id] = Number(n.z ?? 0);
    if ((n.parent ?? null) !== (parent ?? null))
      parents[n.id] = n.parent ?? null;
    if (n.kind === "Boundary" && !sameFrame(n.frame, frame))
      frames[n.id] = cloneFrame(n.frame);
    if (!sameHandles(n.handles, handles)) ports[n.id] = cloneHandles(n.handles);
    if ((n.linkPage ?? null) !== (linkPage ?? null))
      link_pages[n.id] = n.linkPage ?? null;
    const nextSemanticRole = normalizeSemanticRole(n.semanticRole);
    if (nextSemanticRole !== (semanticRole ?? null))
      semantic_roles[n.id] = nextSemanticRole;
  };
  for (const entry of original) {
    if (!added.delete(entry.n)) {
      remove_nodes.push(entry.n.id);
      continue;
    }
    diffNodeBaseline(entry);
  }
  const restore_nodes = Object.create(null);
  const trulyAdded = [];
  const collapsedBefore = new Map(
    original.map((entry) => [entry.n.id, entry.collapsed]),
  );
  for (const n of added) {
    const prev = removedNodes.get(n);
    if (prev) {
      restore_nodes[n.id] = graph.nodes.indexOf(n);
      collapsedBefore.set(n.id, prev.collapsed);
      diffNodeBaseline(prev);
    } else {
      trulyAdded.push(n);
    }
  }
  for (const n of trulyAdded) {
    if ((n.parent ?? null) !== null) parents[n.id] = n.parent ?? null;
    if (n.linkPage) link_pages[n.id] = n.linkPage;
    if (n.componentId && n.kind !== "text") continue;
    if (!sameTextStyle(n.textStyle, defaultTextStyle()))
      text_styles[n.id] = serializeTextStyle(n.textStyle);
  }
  const add_nodes = Array.from(trulyAdded, nodeDraft);
  const removed = new Set(savedEdges.keys());
  const add_edges = [];
  const restore_edges = Object.create(null);
  const collapsed = Object.create(null);
  for (const n of graph.nodes) {
    if (n.kind !== "Boundary") continue;
    const now = Boolean(n.collapsed);
    if (now !== Boolean(collapsedBefore.get(n.id))) collapsed[n.id] = now;
  }
  const edge_labels = Object.create(null),
    edge_label_layouts = Object.create(null),
    endpoints = Object.create(null),
    source_cardinalities = Object.create(null),
    target_cardinalities = Object.create(null),
    end_markers = Object.create(null),
    start_markers = Object.create(null),
    dashes = Object.create(null),
    edge_routes = Object.create(null);
  for (const [index, edge] of graph.edges.entries()) {
    const {
      id,
      source,
      target,
      label,
      source_handle,
      target_handle,
      source_cardinality,
      target_cardinality,
    } = edge;
    const sourceHandle = source_handle ?? null;
    const targetHandle = target_handle ?? null;
    const sourceCard = source_cardinality ?? null;
    const targetCard = target_cardinality ?? null;
    const before = savedEdges.get(edge) ?? removedEdges.get(edge);
    if (!removed.delete(edge)) {
      if (before) restore_edges[id] = index;
      else {
        const payload = { id, source, target, inherit: edge.inherit };
        if (sourceHandle != null) payload.source_handle = sourceHandle;
        if (targetHandle != null) payload.target_handle = targetHandle;
        if (sourceCard != null) payload.source_cardinality = sourceCard;
        if (targetCard != null) payload.target_cardinality = targetCard;
        add_edges.push(payload);
      }
    }
    if (
      before &&
      (before.source !== source ||
        before.target !== target ||
        (before.source_handle ?? null) !== sourceHandle ||
        (before.target_handle ?? null) !== targetHandle)
    )
      endpoints[id] = {
        source,
        target,
        source_handle: sourceHandle,
        target_handle: targetHandle,
      };
    if (before && (before.source_cardinality ?? null) !== sourceCard)
      source_cardinalities[id] = sourceCard;
    if (before && (before.target_cardinality ?? null) !== targetCard)
      target_cardinalities[id] = targetCard;
    const marker = edge.marker_end ?? graph.arrowHead;
    if (marker !== (before?.marker_end ?? graph.arrowHead))
      end_markers[id] = marker;
    const startMarker = edge.marker_start ?? "None";
    if (startMarker !== (before?.marker_start ?? "None"))
      start_markers[id] = startMarker;
    const baseDashed = before
      ? Boolean(before.dashed)
      : Boolean(
          edge.inherit &&
          graph.edges.find((e) => e.id === edge.inherit)?.dashed,
        );
    const dashed = Boolean(edge.dashed);
    if (dashed !== baseDashed) dashes[id] = dashed;
    const currentLabelState = labelStateOf(edge);
    const beforeLabelState = before
      ? labelStateOf(before)
      : { label: null, label_placement: null, extra_labels: [] };
    if (!sameLabelState(currentLabelState, beforeLabelState)) {
      edge_label_layouts[id] = {
        label: currentLabelState.label,
        placement: layoutPlacement(currentLabelState.label_placement),
        extra_labels: currentLabelState.extra_labels.map((item) =>
          layoutExtraLabel(item),
        ),
      };
    } else if ((label ?? "") !== (before?.label ?? "")) {
      edge_labels[id] = label ?? "";
    }
    const previous = before?.route ?? straight;
    const route = routeOf(edge);
    if (
      (route.edge_type !== previous.edge_type ||
        route.waypoints !== previous.waypoints) &&
      JSON.stringify(route) !== JSON.stringify(previous)
    )
      edge_routes[id] = route;
  }
  const remove_edges = Array.from(removed, (e) => e.id);
  const visualStyle =
    normalizeVisualStyle(graph.style) !== normalizeVisualStyle(savedStyle)
      ? { style: normalizeVisualStyle(graph.style) }
      : {};
  const paper =
    graph.paper &&
    (graph.paper.pattern !== savedPaper.pattern ||
      graph.paper.tone !== savedPaper.tone)
      ? { paper: { ...graph.paper } }
      : {};
  const bookmarks =
    JSON.stringify(graph.bookmarks ?? []) !== JSON.stringify(savedBookmarks)
      ? { bookmarks: cloneBookmarks(graph.bookmarks ?? []) }
      : {};
  const presentationFrames = !samePresentationFrames(
    graph.presentation_frames ?? [],
    savedPresentationFrames,
  )
    ? {
        presentation_frames: clonePresentationFrames(
          graph.presentation_frames ?? [],
        ),
      }
    : {};
  const trunkEdits = !trunksEqual(expandedTrunks, savedExpandedTrunks)
    ? { expanded_trunks: [...expandedTrunks] }
    : {};
  const layoutEdits = !constraintsEqual(
    layoutConstraints,
    savedLayoutConstraints,
  )
    ? { layout_constraints: cloneConstraints(layoutConstraints) }
    : {};
  const componentEdits = !sameComponentList(graph.components, savedComponents)
    ? { components: (graph.components ?? []).map(cloneComponentDef) }
    : {};
  const designSystem = !sameDesignSystem(graph.designSystem, savedDesignSystem)
    ? { design_system: serializeDesignSystem(graph.designSystem) }
    : {};
  const toolDefaultsEdits = !sameToolDefaults(
    docToolDefaults,
    savedDocToolDefaults,
  )
    ? { tool_defaults: cloneToolDefaults(docToolDefaults) }
    : {};
  return {
    ...componentEdits,
    ...(Object.keys(component_bindings).length ? { component_bindings } : {}),
    ...designSystem,
    ...toolDefaultsEdits,
    ...(Object.keys(semantic_roles).length ? { semantic_roles } : {}),
    ...visualStyle,
    ...paper,
    ...bookmarks,
    ...presentationFrames,
    ...trunkEdits,
    ...layoutEdits,
    ...(Object.keys(collapsed).length ? { collapsed } : {}),
    ...(Object.keys(user_hidden).length ? { user_hidden } : {}),
    ...(Object.keys(lockedEdits).length ? { locked: lockedEdits } : {}),
    ...(Object.keys(pinnedEdits).length ? { pinned: pinnedEdits } : {}),
    ...(Object.keys(z_indices).length ? { z_indices } : {}),
    ...(Object.keys(parents).length ? { parents } : {}),
    ...(Object.keys(frames).length ? { frames } : {}),
    ...(Object.keys(link_pages).length ? { link_pages } : {}),
    ...(Object.keys(text_styles).length ? { text_styles } : {}),
    positions,
    kinds,
    sizes,
    styles,
    labels,
    add_nodes,
    remove_nodes,
    restore_nodes,
    add_edges,
    edge_labels,
    edge_label_layouts,
    endpoints,
    source_cardinalities,
    target_cardinalities,
    ports,
    end_markers,
    start_markers,
    dashes,
    edge_routes,
    remove_edges,
    restore_edges,
  };
}

const straight = { edge_type: "Straight", waypoints: [] };
function routeOf({
  edge_type = straight.edge_type,
  waypoints = straight.waypoints,
}) {
  return { edge_type, waypoints };
}
function labelStateOf(link) {
  return {
    label: link.label ?? null,
    label_placement: link.label_placement ? { ...link.label_placement } : null,
    extra_labels: (link.extra_labels ?? []).map((l) => ({ ...l })),
  };
}
function cloneLabelState(state) {
  return {
    label: state.label ?? null,
    label_placement: state.label_placement
      ? { ...state.label_placement }
      : null,
    extra_labels: (state.extra_labels ?? []).map((l) => ({ ...l })),
  };
}
function applyLabelState(link, state) {
  const next = cloneLabelState(state);
  link.label = next.label;
  link.label_placement = next.label_placement;
  link.extra_labels = next.extra_labels;
}
function placementKey(placement) {
  if (!placement) return "";
  return `${Number(placement.t ?? 0)}|${Number(placement.offset_x ?? 0)}|${Number(placement.offset_y ?? 0)}`;
}
function sameLabelState(a, b) {
  if ((a.label ?? null) !== (b.label ?? null)) return false;
  if (placementKey(a.label_placement) !== placementKey(b.label_placement))
    return false;
  const left = a.extra_labels ?? [];
  const right = b.extra_labels ?? [];
  if (left.length !== right.length) return false;
  return left.every((item, index) => {
    const other = right[index];
    return (
      item.id === other.id &&
      item.text === other.text &&
      placementKey(item) === placementKey(other)
    );
  });
}
function layoutPlacement(placement) {
  if (!placement) return null;
  return {
    t: placement.t,
    offset_x: placement.offset_x ?? 0,
    offset_y: placement.offset_y ?? 0,
  };
}
function layoutExtraLabel(label) {
  return {
    id: label.id,
    text: label.text,
    t: label.t,
    offset_x: label.offset_x ?? 0,
    offset_y: label.offset_y ?? 0,
  };
}
function rememberEdges() {
  return new Map(
    graph.edges.map((e) => {
      const labels = labelStateOf(e);
      return [
        e,
        {
          source: e.source,
          target: e.target,
          source_handle: e.source_handle ?? null,
          target_handle: e.target_handle ?? null,
          source_cardinality: e.source_cardinality ?? null,
          target_cardinality: e.target_cardinality ?? null,
          label: labels.label,
          label_placement: labels.label_placement,
          extra_labels: labels.extra_labels,
          marker_start: e.marker_start ?? "None",
          marker_end: e.marker_end,
          dashed: Boolean(e.dashed),
          route: routeOf(e),
        },
      ];
    }),
  );
}
function strokeColorValue(node) {
  if (!node) return null;
  const raw = node.strokeColor ?? node.stroke_color ?? node.stroke ?? null;
  if (raw == null || raw === "") return null;
  const value = Number(raw);
  return Number.isFinite(value) && value >= 0 && value <= 0xffffff
    ? Math.round(value)
    : null;
}

function strokeWidthValue(node) {
  if (!node) return null;
  const raw =
    node.strokeWidth ??
    node.stroke_width ??
    node.shape_style?.stroke_width ??
    node.shapeStyle?.stroke_width ??
    null;
  if (raw == null || raw === "") return null;
  const value = Number(raw);
  return Number.isFinite(value)
    ? Math.max(1, Math.min(12, Math.round(value)))
    : null;
}

function nodeDraft(n) {
  const appearance = componentDraftAppearance(n);
  const strokeColor = isStroke(n.kind) ? strokeColorValue(n) : null;
  const strokeWidth = isStroke(n.kind) ? strokeWidthValue(n) : null;
  const strokePressures =
    Array.isArray(n.stroke_pressures) &&
    n.stroke_pressures.length === n.stroke_points?.length &&
    n.stroke_pressures.length > 0
      ? n.stroke_pressures
      : null;
  const samplePressures =
    n.kind === "pencil" &&
    Array.isArray(n.samples) &&
    Array.isArray(n.pressures) &&
    n.pressures.length === n.samples.length &&
    n.pressures.length > 0
      ? n.pressures
      : null;
  return {
    samples: n.samples,
    ...(samplePressures ? { pressures: samplePressures } : {}),
    ink:
      isStroke(n.kind) && !n.samples
        ? {
            points: n.stroke_points,
            ...(strokePressures ? { pressures: strokePressures } : {}),
            stroke: strokeColor,
            z: n.z,
            index: graph.nodes.indexOf(n),
            selected: !!n.selected,
          }
        : undefined,
    ...(strokeColor != null ? { stroke_color: strokeColor } : {}),
    ...(strokeWidth != null ? { stroke_width: strokeWidth } : {}),
    id: n.id,
    kind: n.kind,
    ...(appearance ? { appearance } : {}),
    position: { x: n.x, y: n.y },
    size: [n.width, n.height],
    text: n.label,
    sketch: normalizeVisualStyle(graph.style) !== "clean" ? false : n.sketch,
    wrap: n.wrap,
    ...(n.kind === "Boundary" ? { frame: cloneFrame(n.frame) } : {}),
    component_id: n.componentId ?? null,
    component_overrides: normalizeComponentOverrides(n.componentOverrides),
    semantic_role: normalizeSemanticRole(n.semanticRole),
  };
}

function dirty(edits) {
  return (
    !sameComponentList(graph.components, savedComponents) ||
    !sameDesignSystem(graph.designSystem, savedDesignSystem) ||
    Object.keys(edits.semantic_roles ?? {}).length > 0 ||
    Object.keys(edits.component_bindings ?? {}).length > 0 ||
    Object.values(edits).some((group) =>
      Array.isArray(group)
        ? group.length > 0
        : Boolean(group && Object.keys(group).length),
    ) ||
    Object.prototype.hasOwnProperty.call(edits, "style") ||
    Object.prototype.hasOwnProperty.call(edits, "bookmarks") ||
    Object.prototype.hasOwnProperty.call(edits, "presentation_frames") ||
    Object.keys(edits.source_cardinalities ?? {}).length > 0 ||
    Object.keys(edits.target_cardinalities ?? {}).length > 0 ||
    Object.keys(edits.ports ?? {}).length > 0 ||
    Boolean(edits.text_styles && Object.keys(edits.text_styles).length) ||
    !trunksEqual(expandedTrunks, savedExpandedTrunks) ||
    !constraintsEqual(layoutConstraints, savedLayoutConstraints) ||
    !sameToolDefaults(docToolDefaults, savedDocToolDefaults)
  );
}

function editableText(n) {
  return n.kind === "text" ? n.label : n.label.split("\n", 1)[0];
}

function chooseTool(next) {
  if (saving || drag || conflict || historyScrub || historyPending) return;
  if (defaultsMenuOpen || defaultsMenuStatus) closeDefaultsMenu();
  clearEdge();
  tool = next;
  if (isStroke(next) || next === "eraser") select(null);
  brushing = false;
  canvas.classList.toggle("drawing", tool !== "select");
  for (const b of tools)
    b.setAttribute("aria-pressed", String(b.dataset.tool === tool));
  canvas.focus({ preventScroll: true });
  controls();
  renderTaskTray();
}
for (const b of tools) b.onclick = () => chooseTool(b.dataset.tool);

function slashCatalog() {
  const shapes = graph?.slash?.shapes ?? defaultSlashShapes;
  const layouts = graph?.slash?.layouts ?? [];
  return [
    ...shapes.map((entry) => ({ category: "Shape", ...entry })),
    ...layouts.map((entry) => ({ category: "Layout", ...entry })),
  ];
}

function filterSlash(query) {
  const raw = query.trim().toLowerCase();
  const tokens = raw.split(/\s+/).filter(Boolean);
  const ranked = [];
  for (const [index, entry] of slashCatalog().entries()) {
    const title = (entry.title ?? entry.id ?? "").toLowerCase();
    const haystack = [
      title,
      (entry.subtitle ?? "").toLowerCase(),
      (entry.category ?? "").toLowerCase(),
      (entry.keywords ?? "").toLowerCase(),
    ].join(" ");
    if (!tokens.every((token) => haystack.includes(token))) continue;
    let rank = 0;
    if (raw) {
      const words = title.split(/[^\p{L}\p{N}]+/u).filter(Boolean);
      rank = Math.min(
        ...[raw, ...tokens].map((part) =>
          title.startsWith(part)
            ? 0
            : words.some((word) => word.startsWith(part))
              ? 1
              : title.includes(part)
                ? 2
                : 3,
        ),
      );
    }
    ranked.push({ entry, rank, index });
  }
  ranked.sort((a, b) => a.rank - b.rank || a.index - b.index);
  return ranked.slice(0, 12).map(({ entry }) => entry);
}

function updateSlashHighlight(scroll = false) {
  const options = slashList.querySelectorAll(".slash-item");
  options.forEach((el, index) => {
    const active = index === slashState?.active;
    el.setAttribute("aria-selected", String(active));
    if (active && scroll) el.scrollIntoView({ block: "nearest" });
  });
}

function renderSlash() {
  slashList.replaceChildren();
  slashList.scrollTop = 0;
  if (!slashState?.items.length) {
    const empty = document.createElement("div");
    empty.className = "slash-empty";
    empty.textContent = "No matching shapes or layouts";
    slashList.append(empty);
    return;
  }
  slashState.items.forEach((item, index) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "slash-item";
    button.setAttribute("role", "option");
    button.setAttribute("aria-selected", String(index === slashState.active));
    button.tabIndex = -1;
    const text = document.createElement("span");
    text.className = "slash-item-text";
    const title = document.createElement("span");
    title.className = "slash-item-title";
    title.textContent = item.title ?? item.id;
    const sub = document.createElement("span");
    sub.className = "slash-item-sub";
    sub.textContent = item.subtitle ?? "";
    text.append(title, sub);
    const cat = document.createElement("span");
    cat.className = "slash-cat";
    cat.textContent = item.category;
    button.append(text, cat);
    button.onmouseenter = () => {
      if (!slashState || slashState.active === index) return;
      slashState.active = index;
      updateSlashHighlight();
    };
    button.onclick = () => applySlash(item);
    slashList.append(button);
  });
}

function openSlash() {
  if (!graph?.shapes || saving || conflict || drag || editor || brushing)
    return;
  if (layoutOpen || layoutPreview || layoutPending) cancelLayoutPreview();
  setHistoryMenu(false);
  setPaperMenu(false);
  setStyleMenu(false);
  setViewsMenu(false);
  if (pagesOpen) setPagesMenu(false);
  if (linkPagePopoverOpen) setLinkPagePopover(false);
  closeComponentPopover();
  if (componentsOpen) setComponentsMenu(false);
  if (portsPopoverOpen) setPortsPopover(false);
  if (tool !== "select") chooseTool("select");
  clearEdge();
  controls();
  const box = canvas.getBoundingClientRect();
  const width = canvas.clientWidth;
  const height = canvas.clientHeight;
  let sx = width / 2;
  let sy = height / 2;
  if (lastPointer) {
    sx = Math.max(0, Math.min(width, lastPointer.clientX - box.left));
    sy = Math.max(0, Math.min(height, lastPointer.clientY - box.top));
  }
  const anchor = { x: (sx - tx) / zoom, y: (sy - ty) / zoom };
  slashAnchor.style.left = `${sx}px`;
  slashAnchor.style.top = `${sy}px`;
  slashAnchor.hidden = false;
  slashInput.value = "";
  slashState = { anchor, items: filterSlash(""), active: 0 };
  renderSlash();
  slashPalette.hidden = false;
  const pad = 8;
  const gap = 12;
  const toolsBar = $("tools");
  const topMin = toolsBar.hidden
    ? pad
    : Math.max(pad, toolsBar.offsetTop + toolsBar.offsetHeight + pad);
  const paletteWidth = slashPalette.offsetWidth;
  const paletteHeight = slashPalette.offsetHeight;
  let left = sx + gap;
  let top = sy + gap;
  if (left + paletteWidth > width - pad) left = sx - gap - paletteWidth;
  if (top + paletteHeight > height - pad) top = sy - gap - paletteHeight;
  left = Math.max(pad, Math.min(width - paletteWidth - pad, left));
  top = Math.max(topMin, Math.min(height - paletteHeight - pad, top));
  slashPalette.style.left = `${left}px`;
  slashPalette.style.top = `${top}px`;
  slashInput.focus({ preventScroll: true });
}

function closeSlash(refocus = true) {
  const wasOpen = Boolean(slashState) || !slashPalette.hidden;
  slashState = null;
  slashPalette.hidden = true;
  slashAnchor.hidden = true;
  if (refocus && wasOpen) canvas.focus({ preventScroll: true });
}

function moveSlashActive(delta) {
  if (!slashState?.items.length) return;
  const count = slashState.items.length;
  slashState.active = (slashState.active + delta + count) % count;
  updateSlashHighlight(true);
}

function applySlash(item) {
  if (!slashState) return;
  const anchor = slashState.anchor;
  closeSlash(false);
  if (item.category === "Shape") {
    if (item.kind === "Boundary") createFrame(anchor);
    else if (item.kind === "text") newNote(anchor);
    else {
      const n = shapeDraft(
        {
          x: anchor.x - item.width / 2,
          y: anchor.y - item.height / 2,
          width: item.width,
          height: item.height,
        },
        item.kind,
      );
      createShape(n, false);
      editLabel(n, false, true);
    }
  } else if (item.category === "Layout") {
    createLayout(item, anchor);
  }
}

function nextFrameNodeId() {
  const ids = new Set((graph?.nodes ?? []).map((n) => n.id));
  let id;
  do id = `frame-${nextFrameId++}`;
  while (ids.has(id));
  return id;
}

function createFrame(anchor) {
  const width = 360,
    height = 240;
  const boundaryZ = graph.nodes
    .filter((n) => n.kind === "Boundary")
    .map((n) => Number(n.z ?? 0))
    .filter(Number.isFinite);
  const n = {
    id: nextFrameNodeId(),
    kind: "Boundary",
    label: "Frame",
    x: anchor.x - width / 2,
    y: anchor.y - height / 2,
    width,
    height,
    z: Math.min(0, ...boundaryZ) - 1,
    sketch:
      normalizeVisualStyle(graph.style) !== "clean"
        ? false
        : Boolean(graph.sketch),
    frame: defaultFrameStyle(),
    resize: defaultFrameResize(),
    draggable: true,
    editableLabel: true,
    collapsed: false,
    childCount: 0,
    proxyCount: 0,
    hidden: false,
    userHidden: false,
    locked: false,
    pinned: false,
    parent: null,
  };
  graph.nodes.push(n);
  mount(n);
  select(n);
  undo.push({ created: n });
  redo.length = 0;
  buttons.get(n.id)?.focus({ preventScroll: true });
  preview();
  editLabel(n, false, true);
}

function createLayout(layout, anchor) {
  const byKey = new Map();
  const nodes = [];
  const edges = [];
  for (const spec of layout.nodes ?? []) {
    const n = shapeDraft(
      {
        x: anchor.x + spec.dx,
        y: anchor.y + spec.dy,
        width: spec.width,
        height: spec.height,
      },
      spec.kind,
    );
    n.label = spec.label ?? "";
    nodes.push(n);
    graph.nodes.push(n);
    mount(n);
    byKey.set(spec.key, n.id);
  }
  for (const spec of layout.edges ?? []) {
    const edge = {
      id: `arrow-${crypto.randomUUID()}`,
      source: byKey.get(spec.from),
      target: byKey.get(spec.to),
      ...(spec.label ? { label: spec.label } : {}),
    };
    edges.push(edge);
    graph.edges.push(edge);
  }
  selection.clear();
  selectionOrder = [];
  for (const n of nodes) selection.add(n);
  syncSelectionOrder();
  for (const n of graph.nodes)
    buttons.get(n.id)?.classList.toggle("chosen", selection.has(n));
  if (nodes.length) buttons.get(nodes[0].id)?.focus({ preventScroll: true });
  undo.push({ batch: { nodes, edges } });
  redo.length = 0;
  preview();
  controls();
}

slashInput.oninput = () => {
  if (!slashState) return;
  slashState.items = filterSlash(slashInput.value);
  slashState.active = 0;
  renderSlash();
};

slashInput.onkeydown = (e) => {
  e.stopPropagation();
  if (!slashState) return;
  if (e.key === "Escape") {
    e.preventDefault();
    closeSlash(true);
    return;
  }
  if (e.key === "ArrowDown") {
    e.preventDefault();
    moveSlashActive(1);
    return;
  }
  if (e.key === "ArrowUp") {
    e.preventDefault();
    moveSlashActive(-1);
    return;
  }
  if (e.key === "Enter") {
    e.preventDefault();
    if (slashState.items.length)
      applySlash(slashState.items[slashState.active]);
  }
};

function worldPoint(e) {
  const box = canvas.getBoundingClientRect();
  return {
    x: (e.clientX - box.left - tx) / zoom,
    y: (e.clientY - box.top - ty) / zoom,
  };
}

let stylusActive = false;

function clampStrokePressure(pressure) {
  if (pressure == null) return 0.5;
  const value = Number(pressure);
  if (!Number.isFinite(value)) return 0.5;
  return Math.min(1, Math.max(0.05, value));
}

function strokeRadius(baseWidth, pressure) {
  const width = Math.max(0.5, Number(baseWidth));
  const p = clampStrokePressure(pressure);
  return Math.max(width * (0.28 + 1.12 * p), 0.55) * 0.5;
}

function processStrokeSamples(
  rawSamples,
  { baseWidth = 2.5, taper = true, smoothing = true } = {},
) {
  const input = Array.isArray(rawSamples) ? rawSamples : [];
  const filtered = [];
  for (const sample of input) {
    if (!sample || typeof sample !== "object") continue;
    const x = Number(sample.x);
    const y = Number(sample.y);
    if (!Number.isFinite(x) || !Number.isFinite(y)) continue;
    filtered.push({
      x,
      y,
      t: sample.t,
      pressure: sample.pressure == null ? null : sample.pressure,
    });
  }
  if (filtered.length < 2) {
    return {
      points: filtered.map((sample) => ({ x: sample.x, y: sample.y })),
      pressures: filtered.map(() => 0.5),
    };
  }
  const len = filtered.length;
  const points = filtered.map((sample) => ({ x: sample.x, y: sample.y }));
  const pressures = [];
  let prevPressure = 0.5;
  let prevPoint = null;
  let prevTime = null;
  for (let index = 0; index < len; index++) {
    const sample = filtered[index];
    let pressure;
    if (sample.pressure != null) {
      const target = clampStrokePressure(sample.pressure);
      pressure =
        index === 0 ? target : prevPressure + 0.48 * (target - prevPressure);
    } else if (index === 0) {
      pressure = 0.58;
    } else {
      const time = Number(sample.t);
      let dtMs = 4;
      if (prevTime != null) {
        const delta = time - prevTime;
        if (Number.isFinite(delta)) dtMs = Math.max(delta, 4);
      }
      const dist = prevPoint
        ? Math.hypot(sample.x - prevPoint.x, sample.y - prevPoint.y)
        : 0;
      const velocity = dist / dtMs;
      const target = Math.min(
        0.92,
        Math.max(0.24, 0.9 - Math.min(1, Math.max(0, velocity / 2.2)) * 0.62),
      );
      pressure = prevPressure + 0.3 * (target - prevPressure);
    }
    pressure = clampStrokePressure(pressure);
    pressures.push(pressure);
    prevPressure = pressure;
    prevPoint = { x: sample.x, y: sample.y };
    prevTime = Number(sample.t);
  }
  if (smoothing && len >= 3) {
    for (let pass = 0; pass < 2; pass++) {
      const prev = points.map((point) => ({ x: point.x, y: point.y }));
      for (let index = 1; index < len - 1; index++) {
        points[index] = {
          x:
            0.22 * prev[index - 1].x +
            0.56 * prev[index].x +
            0.22 * prev[index + 1].x,
          y:
            0.22 * prev[index - 1].y +
            0.56 * prev[index].y +
            0.22 * prev[index + 1].y,
        };
      }
    }
    const prevPressures = pressures.slice();
    for (let index = 1; index < len - 1; index++) {
      pressures[index] = clampStrokePressure(
        0.2 * prevPressures[index - 1] +
          0.6 * prevPressures[index] +
          0.2 * prevPressures[index + 1],
      );
    }
  }
  if (taper && len >= 2) {
    const cumulative = new Array(len);
    cumulative[0] = 0;
    for (let index = 1; index < len; index++) {
      const dx = points[index].x - points[index - 1].x;
      const dy = points[index].y - points[index - 1].y;
      cumulative[index] = cumulative[index - 1] + Math.hypot(dx, dy);
    }
    const totalLen = cumulative[len - 1];
    if (Number.isFinite(totalLen) && totalLen >= 4) {
      const taperLen = Math.min(28, Math.max(6, totalLen * 0.16));
      const smoothstep = (t) => t * t * (3 - 2 * t);
      for (let index = 0; index < len; index++) {
        const tStart = Math.min(1, Math.max(0, cumulative[index] / taperLen));
        const tEnd = Math.min(
          1,
          Math.max(0, (totalLen - cumulative[index]) / taperLen),
        );
        const factor = Math.min(
          0.18 + 0.82 * smoothstep(tStart),
          0.18 + 0.82 * smoothstep(tEnd),
        );
        pressures[index] = clampStrokePressure(pressures[index] * factor);
      }
    }
  }
  for (const point of points) {
    if (!Number.isFinite(point.x)) point.x = 0;
    if (!Number.isFinite(point.y)) point.y = 0;
  }
  for (let index = 0; index < pressures.length; index++) {
    pressures[index] = clampStrokePressure(pressures[index]);
  }
  return { points, pressures };
}

function buildVariableInkPath(points, pressures, baseWidth) {
  if (
    !Array.isArray(points) ||
    !Array.isArray(pressures) ||
    points.length < 2 ||
    pressures.length !== points.length ||
    !Number.isFinite(baseWidth) ||
    baseWidth <= 0
  )
    return "";
  const cleaned = [];
  for (let index = 0; index < points.length; index++) {
    const point = points[index];
    if (!point || !Number.isFinite(point.x) || !Number.isFinite(point.y))
      continue;
    cleaned.push({
      x: point.x,
      y: point.y,
      pressure: clampStrokePressure(pressures[index]),
    });
  }
  if (!cleaned.length) return "";
  const firstPoint = { x: cleaned[0].x, y: cleaned[0].y };
  const unique = [];
  for (const entry of cleaned) {
    if (unique.length) {
      const last = unique[unique.length - 1];
      const dist = Math.hypot(entry.x - last.x, entry.y - last.y);
      if (dist < 0.05) {
        last.x = entry.x;
        last.y = entry.y;
        last.pressure = Math.max(last.pressure, entry.pressure);
        continue;
      }
    }
    unique.push({ ...entry });
  }
  const fmt = (value) => value.toFixed(2);
  if (unique.length < 2) {
    let maxPressure = 0.05;
    for (const item of unique)
      maxPressure = Math.max(maxPressure, item.pressure);
    const radius = strokeRadius(baseWidth, maxPressure);
    if (!Number.isFinite(radius) || radius <= 0) return "";
    const rawFirst = points[0];
    const center =
      rawFirst && Number.isFinite(rawFirst.x) && Number.isFinite(rawFirst.y)
        ? { x: rawFirst.x, y: rawFirst.y }
        : firstPoint;
    const leftX = center.x - radius;
    const rightX = center.x + radius;
    return `M ${fmt(leftX)} ${fmt(center.y)} A ${fmt(radius)} ${fmt(radius)} 0 1 0 ${fmt(rightX)} ${fmt(center.y)} A ${fmt(radius)} ${fmt(radius)} 0 1 0 ${fmt(leftX)} ${fmt(center.y)} Z`;
  }
  const count = unique.length;
  const positions = unique.map((item) => ({ x: item.x, y: item.y }));
  const radii = unique.map((item) => strokeRadius(baseWidth, item.pressure));
  if (radii.some((radius) => !Number.isFinite(radius) || radius <= 0))
    return "";
  const segments = [];
  for (let index = 0; index < count - 1; index++) {
    const dx = positions[index + 1].x - positions[index].x;
    const dy = positions[index + 1].y - positions[index].y;
    const length = Math.hypot(dx, dy);
    if (!Number.isFinite(length) || length <= 1.1920929e-7) return "";
    segments.push({ x: dx / length, y: dy / length });
  }
  const tangents = [];
  for (let index = 0; index < count; index++) {
    if (index === 0) tangents.push(segments[0]);
    else if (index === count - 1) tangents.push(segments[count - 2]);
    else {
      const a = segments[index - 1];
      const b = segments[index];
      const sx = a.x + b.x;
      const sy = a.y + b.y;
      const sumLen = Math.hypot(sx, sy);
      tangents.push(
        sumLen > 1e-3 ? { x: sx / sumLen, y: sy / sumLen } : { x: b.x, y: b.y },
      );
    }
  }
  const left = [];
  const right = [];
  for (let index = 0; index < count; index++) {
    const point = positions[index];
    const radius = radii[index];
    const tangent = tangents[index];
    const nx = -tangent.y;
    const ny = tangent.x;
    left.push({
      x: point.x + nx * radius,
      y: point.y + ny * radius,
    });
    right.push({
      x: point.x - nx * radius,
      y: point.y - ny * radius,
    });
  }
  const endPoint = positions[count - 1];
  const endTangent = tangents[count - 1];
  const endRadius = radii[count - 1];
  const endTip = {
    x: endPoint.x + endTangent.x * endRadius,
    y: endPoint.y + endTangent.y * endRadius,
  };
  const endLeftCorner = {
    x: left[count - 1].x + endTangent.x * endRadius,
    y: left[count - 1].y + endTangent.y * endRadius,
  };
  const endRightCorner = {
    x: right[count - 1].x + endTangent.x * endRadius,
    y: right[count - 1].y + endTangent.y * endRadius,
  };
  const startPoint = positions[0];
  const startTangent = tangents[0];
  const startRadius = radii[0];
  const startTip = {
    x: startPoint.x - startTangent.x * startRadius,
    y: startPoint.y - startTangent.y * startRadius,
  };
  const startRightCorner = {
    x: right[0].x - startTangent.x * startRadius,
    y: right[0].y - startTangent.y * startRadius,
  };
  const startLeftCorner = {
    x: left[0].x - startTangent.x * startRadius,
    y: left[0].y - startTangent.y * startRadius,
  };
  const finite = (point) =>
    Number.isFinite(point.x) && Number.isFinite(point.y);
  if (
    !left
      .concat(right)
      .concat([
        endTip,
        endLeftCorner,
        endRightCorner,
        startTip,
        startRightCorner,
        startLeftCorner,
      ])
      .every(finite)
  )
    return "";
  const parts = [];
  parts.push(`M ${fmt(left[0].x)} ${fmt(left[0].y)}`);
  const pushQuadChain = (chain) => {
    const lastIndex = chain.length - 1;
    if (lastIndex <= 0) return;
    for (let index = 1; index < lastIndex; index++) {
      const point = chain[index];
      const next = chain[index + 1];
      parts.push(
        `Q ${fmt(point.x)} ${fmt(point.y)} ${fmt(point.x * 0.5 + next.x * 0.5)} ${fmt(point.y * 0.5 + next.y * 0.5)}`,
      );
    }
    const last = chain[lastIndex];
    parts.push(`Q ${fmt(last.x)} ${fmt(last.y)} ${fmt(last.x)} ${fmt(last.y)}`);
  };
  pushQuadChain(left);
  parts.push(
    `Q ${fmt(endLeftCorner.x)} ${fmt(endLeftCorner.y)} ${fmt(endTip.x)} ${fmt(endTip.y)}`,
  );
  parts.push(
    `Q ${fmt(endRightCorner.x)} ${fmt(endRightCorner.y)} ${fmt(right[count - 1].x)} ${fmt(right[count - 1].y)}`,
  );
  pushQuadChain(right.slice().reverse());
  parts.push(
    `Q ${fmt(startRightCorner.x)} ${fmt(startRightCorner.y)} ${fmt(startTip.x)} ${fmt(startTip.y)}`,
  );
  parts.push(
    `Q ${fmt(startLeftCorner.x)} ${fmt(startLeftCorner.y)} ${fmt(left[0].x)} ${fmt(left[0].y)}`,
  );
  return parts.join(" ") + " Z";
}

function defaultPencilWidth() {
  switch (normalizeVisualStyle(graph?.style)) {
    case "marker":
      return 3.4;
    case "notebook":
      return 2;
    case "blueprint":
      return 2;
    case "architectural":
      return 1.5;
    case "comic":
      return 3;
    default:
      return 2.5;
  }
}

function defaultPencilColor() {
  switch (normalizeVisualStyle(graph?.style)) {
    case "blueprint":
      return 0xe6f4ff;
    case "notebook":
      return 0x24488a;
    case "comic":
      return 0x111827;
    case "architectural":
      return 0x24292f;
    default:
      return 0x273449;
  }
}

function resolvedPencilPaint() {
  const { pencil } = resolveToolDefaults(
    workspaceToolDefaults,
    docToolDefaults,
  );
  return {
    pencil,
    color: pencil.color ?? defaultPencilColor(),
    width: pencil.width ?? defaultPencilWidth(),
  };
}

function updatePencilPreview() {
  const { ink, rawSamples } = drag ?? {};
  if (!ink || !Array.isArray(rawSamples)) return;
  const path = ink.firstChild;
  if (!path) return;
  const paint = resolvedPencilPaint();
  const { points, pressures } = processStrokeSamples(rawSamples, {
    baseWidth: paint.width,
    taper: paint.pencil.taper,
    smoothing: paint.pencil.smoothing,
  });
  const d = buildVariableInkPath(points, pressures, paint.width);
  path.setAttribute("fill", rgb(paint.color));
  path.setAttribute("data-variable-ink", "1");
  if (d) path.setAttribute("d", d);
  else path.removeAttribute("d");
}

function applyPencilPreviewStyle(ink) {
  const line = ink?.firstChild;
  if (!line) return;
  const paint = resolvedPencilPaint();
  if (String(line.tagName ?? "").toLowerCase() === "path") {
    line.setAttribute("fill", rgb(paint.color));
    line.setAttribute("data-variable-ink", "1");
    return;
  }
  const { pencil } = paint;
  if (pencil.color != null) line.setAttribute("stroke", rgb(pencil.color));
  if (pencil.width != null)
    line.setAttribute("stroke-width", String(pencil.width));
}

function strokeLayer(variable = false) {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  if (variable) {
    const path = document.createElementNS(ns, "path");
    path.setAttribute("fill", rgb(resolvedPencilPaint().color));
    path.setAttribute("data-variable-ink", "1");
    svg.append(path);
    return svg;
  }
  const line = document.createElementNS(ns, "polyline");
  line.setAttribute("fill", "none");
  line.setAttribute("stroke", "#273449");
  line.setAttribute("stroke-width", "2.5");
  line.setAttribute("stroke-linecap", "round");
  line.setAttribute("stroke-linejoin", "round");
  svg.append(line);
  return svg;
}

function sampleInk(e, final = false) {
  const { samples, ink } = drag;
  if (!Array.isArray(drag.rawSamples)) drag.rawSamples = [];
  if (samples.length >= graph.pencil.maxPoints - (final ? 0 : 1)) return;
  const last = samples.at(-1),
    p = worldPoint(e);
  const isPen = e.pointerType === "pen";
  if (isPen) {
    stylusActive = true;
    if (canvas) canvas.dataset.stylus = "pen";
  }
  const minStep = final ? 0 : isPen ? 0.6 : 1;
  if (last && Math.hypot(last.x - p.x, last.y - p.y) <= minStep) return;
  let pressure = null;
  if (!drag.eraser) {
    const hasRealPressure =
      isPen ||
      (e.pointerType === "touch" &&
        Number.isFinite(e.pressure) &&
        e.pressure > 0 &&
        e.pressure !== 0.5);
    if (hasRealPressure && Number.isFinite(e.pressure))
      pressure = clampStrokePressure(e.pressure);
  }
  samples.push(p);
  drag.rawSamples.push({
    x: p.x,
    y: p.y,
    t: Number.isFinite(e.timeStamp) ? e.timeStamp : performance.now(),
    pressure,
  });
  if (drag.eraser) {
    const point = ink.createSVGPoint();
    Object.assign(point, p);
    ink.firstChild.points.appendItem(point);
    drag.eraser.setAttribute("cx", p.x);
    drag.eraser.setAttribute("cy", p.y);
  } else {
    updatePencilPreview();
  }
}

function eraserTip(ink) {
  const radius = graph.pencil.eraserRadius / zoom;
  ink.firstChild.setAttribute("stroke", "#dd515d");
  ink.firstChild.setAttribute("stroke-opacity", "0.26");
  ink.firstChild.setAttribute("stroke-width", 2 * radius);
  const tip = document.createElementNS(ink.namespaceURI, "circle");
  tip.setAttribute("r", radius);
  tip.setAttribute("stroke", "#b72740");
  tip.setAttribute("stroke-width", 1.5 / zoom);
  tip.setAttribute("fill", "#ffffffb0");
  ink.append(tip);
  return tip;
}

const hasWholeErasables = () =>
  graph.edges.length ||
  graph.nodes.some((n) => n.kind === "arrow" || n.kind === "line");

function clearErasing() {
  for (const button of document.querySelectorAll(".node.erasing"))
    button.classList.remove("erasing");
}

function applySweep({ nodes, edges }) {
  const keep = new Set(nodes);
  for (const n of graph.nodes) if (!keep.has(n)) unmount(n);
  selection.clear();
  selectionOrder = [];
  graph.nodes = nodes.slice();
  graph.edges = edges.slice();
  prunePresentationFrames();
  refreshBoundarySymbols();
  let next = null;
  for (let i = nodes.length - 1; i >= 0; i--) {
    const n = nodes[i];
    if (n.hidden) continue;
    if (!buttons.has(n.id)) {
      n.preview = undefined;
      mount(n);
      world.insertBefore(buttons.get(n.id), next);
    }
    next = buttons.get(n.id);
    next.classList.remove("chosen");
  }
  controls();
  preview();
}

function showSweep({ cuts, links, highlight }) {
  clearErasing();
  const lockedIds = new Set(
    (graph?.nodes ?? []).filter((n) => n.locked).map((n) => n.id),
  );
  if (lockedIds.size) {
    let filtered = false;
    const allowed = {};
    for (const [id, parts] of Object.entries(cuts ?? {})) {
      if (lockedIds.has(id)) filtered = true;
      else allowed[id] = parts;
    }
    cuts = allowed;
    links = (links ?? []).filter((id) => {
      const edge = (graph?.edges ?? []).find((item) => item.id === id);
      const lockedEdge = Boolean(
        edge && (lockedIds.has(edge.source) || lockedIds.has(edge.target)),
      );
      if (lockedEdge) filtered = true;
      return !lockedEdge;
    });
    if (filtered) highlight = null;
  }
  if (!drag.released) {
    for (const [id, parts] of Object.entries(cuts))
      if (!parts.length) buttons.get(id)?.classList.add("erasing");
    if (highlight) {
      drawLines(highlight);
      drag.highlighted = true;
    } else if (drag.highlighted) {
      drawLines(plainLines);
      drag.highlighted = false;
    }
    const whole = Object.values(cuts).filter((parts) => !parts.length).length;
    if (links.length || whole) {
      const connectors = links.length
        ? links.length === 1
          ? "1 connector"
          : `${links.length} connectors`
        : null;
      const strokes = whole
        ? whole === 1
          ? "1 loose stroke"
          : `${whole} loose strokes`
        : null;
      status(
        `Release to erase ${[connectors, strokes].filter(Boolean).join(" and ")} · Esc cancels`,
      );
    } else controls();
    return;
  }
  const highlighted = drag.highlighted;
  drag.ink.remove();
  drag = null;
  if (highlighted) drawLines(plainLines);
  if (!Object.keys(cuts).length && !links.length) return controls();
  const before = { nodes: graph.nodes, edges: graph.edges };
  const nodes = before.nodes.flatMap((n) =>
    Object.hasOwn(cuts, n.id)
      ? cuts[n.id].map((part, i) => ({
          ...n,
          ...part,
          id: i ? `ink-${crypto.randomUUID()}` : n.id,
          samples: undefined,
          pressures: undefined,
          selected: false,
          preview: undefined,
        }))
      : n,
  );
  const removed = new Set(links);
  const after = {
    nodes,
    edges: before.edges.filter((edge) => !removed.has(edge.id)),
  };
  undo.push({ sweep: { before, after } });
  redo.length = 0;
  applySweep(after);
}

function showRecognition(raw) {
  drag.raw = raw;
  const ghost = drag.pause?.ghost;
  if (!ghost) return;
  ghost.hidden = raw;
  drag.ink.style.visibility = raw ? "" : "hidden";
  controls(
    raw
      ? "Release to keep ink"
      : `Release for ${drag.pause.shape.kind} · Hold Option/Alt for ink`,
  );
}

function clearPause(stroke) {
  const pause = stroke.pause;
  if (!pause) return;
  clearTimeout(pause.timer);
  pause.controller.abort();
  pause.ghost?.remove();
  stroke.ink.style.visibility = "";
  stroke.pause = null;
}

function setDefaultPencilHint() {
  const changed = graph ? dirty(changes()) : false;
  status(
    `${changed ? "Unsaved changes · " : ""}Hold a closed loop for a shape · Esc cancels · V to select`,
  );
}

function clearGestureFeedback() {
  if (gestureOverlay) {
    setOverlayHidden(gestureOverlay, true);
    gestureOverlay.replaceChildren();
  }
  for (const button of world.querySelectorAll(
    ".node.gesture-delete, .node.gesture-target",
  ))
    button.classList.remove("gesture-delete", "gesture-target");
  const previewEl = $("pencil-preview");
  previewEl?.classList.remove("gesture-suppressed");
  for (const element of document.querySelectorAll(
    "#pencil-preview .gesture-scratch-stroke",
  ))
    element.classList.remove("gesture-scratch-stroke");
  gestureFeedbackActive = false;
}

function gestureItemLabel(count, singular) {
  return `${count} ${count === 1 ? singular : `${singular}s`}`;
}

function renderGestureFeedback(gesture, samples) {
  clearGestureFeedback();
  if (!gesture) {
    setDefaultPencilHint();
    return;
  }
  const nodeIds = Array.isArray(gesture.node_ids)
    ? gesture.node_ids.map(String)
    : [];
  const targetButtons = nodeIds.map((id) => buttons.get(id)).filter(Boolean);
  if (gesture.kind === "scratch-delete") {
    for (const button of targetButtons) button.classList.add("gesture-delete");
    for (const path of document.querySelectorAll("#pencil-preview path"))
      path.classList.add("gesture-scratch-stroke");
    const edgeCount = Array.isArray(gesture.edge_ids)
      ? gesture.edge_ids.length
      : 0;
    status(
      `Release to delete ${gestureItemLabel(nodeIds.length + edgeCount, "item")} · Option keeps ink · Esc cancels`,
    );
    gestureFeedbackActive = true;
    return;
  }
  if (gesture.kind === "lasso-select") {
    for (const button of targetButtons) button.classList.add("gesture-target");
    const points = (Array.isArray(samples) ? samples : [])
      .filter((point) => Number.isFinite(point?.x) && Number.isFinite(point?.y))
      .map((point) => `${point.x},${point.y}`)
      .join(" ");
    if (gestureOverlay && points) {
      const polygon = document.createElementNS(SVG_NS, "polygon");
      polygon.setAttribute("class", "gesture-lasso");
      polygon.setAttribute("points", points);
      gestureOverlay.replaceChildren(polygon);
      setOverlayHidden(gestureOverlay, false);
    }
    $("pencil-preview")?.classList.add("gesture-suppressed");
    status(
      `Release to select ${gestureItemLabel(nodeIds.length, "item")} · Option keeps ink · Esc cancels`,
    );
    gestureFeedbackActive = true;
    return;
  }
  if (gesture.kind === "align-line") {
    for (const button of targetButtons) button.classList.add("gesture-target");
    const start = gesture.guide_start;
    const end = gesture.guide_end;
    if (
      gestureOverlay &&
      start &&
      end &&
      [start.x, start.y, end.x, end.y].every((value) =>
        Number.isFinite(Number(value)),
      )
    ) {
      const line = document.createElementNS(SVG_NS, "line");
      line.setAttribute("class", "gesture-align-guide");
      line.setAttribute("x1", String(start.x));
      line.setAttribute("y1", String(start.y));
      line.setAttribute("x2", String(end.x));
      line.setAttribute("y2", String(end.y));
      gestureOverlay.replaceChildren(line);
      setOverlayHidden(gestureOverlay, false);
    }
    $("pencil-preview")?.classList.add("gesture-suppressed");
    status(
      `Release to align ${gestureItemLabel(nodeIds.length, "shape")} · Option keeps ink · Esc cancels`,
    );
    gestureFeedbackActive = true;
    return;
  }
  setDefaultPencilHint();
}

function abortGesturePreview() {
  gesturePreviewSeq++;
  if (gesturePreviewController) {
    gesturePreviewController.abort();
    gesturePreviewController = null;
  }
}

function cancelLiveGesturePreview(stroke) {
  if (stroke?.gesturePreviewTimer) {
    clearTimeout(stroke.gesturePreviewTimer);
    stroke.gesturePreviewTimer = 0;
  }
  abortGesturePreview();
}

function abortPendingGestureProbes() {
  abortGesturePreview();
  gestureReleaseSeq++;
  if (gestureReleaseController) {
    gestureReleaseController.abort();
    gestureReleaseController = null;
  }
}

function requestGesturePreview(stroke, force = false) {
  if (
    !graph?.shapes ||
    !stroke ||
    stroke.eraser ||
    stroke.releaseAlt ||
    stroke.gestureOptionBypass ||
    !Array.isArray(stroke.samples) ||
    stroke.samples.length < 6
  )
    return;
  if (
    !resolveToolDefaults(workspaceToolDefaults, docToolDefaults).pencil.gestures
  )
    return;
  const now = performance.now();
  const last = stroke.gesturePreviewAt ?? 0;
  if (!force && now - last < GESTURE_PREVIEW_THROTTLE_MS) {
    if (!stroke.gesturePreviewTimer) {
      const wait = Math.max(0, GESTURE_PREVIEW_THROTTLE_MS - (now - last));
      stroke.gesturePreviewTimer = setTimeout(() => {
        stroke.gesturePreviewTimer = 0;
        if (drag !== stroke || stroke.releaseAlt || stroke.gestureOptionBypass)
          return;
        requestGesturePreview(stroke, true);
      }, wait);
    }
    return;
  }
  if (stroke.gesturePreviewTimer) {
    clearTimeout(stroke.gesturePreviewTimer);
    stroke.gesturePreviewTimer = 0;
  }
  stroke.gesturePreviewAt = now;
  const seq = ++gesturePreviewSeq;
  gesturePreviewController?.abort();
  const controller = new AbortController();
  gesturePreviewController = controller;
  const sourceGraph = graph;
  const samples = stroke.samples.map((point) => ({
    x: point.x,
    y: point.y,
  }));
  const currentZoom = zoom;
  request(
    "/api/preview",
    "POST",
    {
      ...changes(),
      revision: sourceGraph.revision,
      gesture_preview: { samples, zoom: currentZoom },
    },
    controller.signal,
  )
    .then((result) => {
      if (
        controller.signal.aborted ||
        seq !== gesturePreviewSeq ||
        graph !== sourceGraph ||
        drag !== stroke ||
        stroke.releaseAlt ||
        stroke.gestureOptionBypass
      )
        return;
      stroke.gestureResult = result?.gesturePreview ?? null;
      const gesture = stroke.gestureResult?.gesture ?? null;
      if (gesture && stroke.pause) {
        clearPause(stroke);
        stroke.raw = false;
      }
      renderGestureFeedback(gesture, stroke.samples);
    })
    .catch((error) => {
      if (error?.name === "AbortError") return;
    });
}

function probeReleaseGesture(stroke, sourceGraph) {
  cancelLiveGesturePreview(stroke);
  gestureReleaseSeq++;
  gestureReleaseController?.abort();
  const seq = gestureReleaseSeq;
  const controller = new AbortController();
  gestureReleaseController = controller;
  const samples = stroke.samples.map((point) => ({
    x: point.x,
    y: point.y,
  }));
  const currentZoom = zoom;
  return request(
    "/api/preview",
    "POST",
    {
      ...changes(),
      revision: graph.revision,
      gesture_preview: { samples, zoom: currentZoom },
    },
    controller.signal,
  )
    .then((result) => {
      if (
        controller.signal.aborted ||
        seq !== gestureReleaseSeq ||
        graph !== sourceGraph ||
        drag
      )
        return { cancelled: true, result: null };
      return { cancelled: false, result };
    })
    .catch((error) => {
      if (
        error?.name === "AbortError" ||
        controller.signal.aborted ||
        seq !== gestureReleaseSeq ||
        graph !== sourceGraph
      )
        return { cancelled: true, result: null };
      return { cancelled: false, result: null };
    })
    .finally(() => {
      if (gestureReleaseController === controller)
        gestureReleaseController = null;
    });
}

function gestureSelectableNode(node) {
  if (!graph || !node || node.hidden || node.userHidden) return false;
  return (
    graph.board === "architecture" ||
    node.kind === "Boundary" ||
    Boolean(node.appearance) ||
    Boolean(node.textEditable) ||
    Boolean(node.locked) ||
    Boolean(node.resize)
  );
}

function applyScratchDeleteGesture(gesture) {
  if (!graph?.shapes || saving || conflict || historyScrub || historyPending)
    return "";
  const nodeIds = new Set(
    (Array.isArray(gesture?.node_ids) ? gesture.node_ids : []).map(String),
  );
  const edgeIds = new Set(
    (Array.isArray(gesture?.edge_ids) ? gesture.edge_ids : []).map(String),
  );
  const nodes = graph.nodes.filter(
    (node) =>
      nodeIds.has(node.id) &&
      !node.hidden &&
      !node.userHidden &&
      !node.locked &&
      buttons.has(node.id),
  );
  const removedIds = new Set(nodes.map((node) => node.id));
  const lockedIds = new Set(
    graph.nodes.filter((node) => node.locked).map((node) => node.id),
  );
  const edges = graph.edges.filter(
    (edge) =>
      removedIds.has(edge.source) ||
      removedIds.has(edge.target) ||
      (edgeIds.has(edge.id) &&
        !lockedIds.has(edge.source) &&
        !lockedIds.has(edge.target)),
  );
  if (!nodes.length && !edges.length) return "";
  clearEdge();
  for (const edge of edges) {
    const index = graph.edges.indexOf(edge);
    if (index >= 0) graph.edges.splice(index, 1);
  }
  for (const node of nodes) {
    selection.delete(node);
    const index = graph.nodes.indexOf(node);
    if (index >= 0) graph.nodes.splice(index, 1);
    if (buttons.has(node.id)) unmount(node);
  }
  undo.push({ deleted: { nodes, edges } });
  redo.length = 0;
  prunePresentationFrames();
  showGrips();
  preview();
  const count = nodes.length + edges.length;
  return `Deleted ${gestureItemLabel(count, "item")}`;
}

function applyAlignLineGesture(gesturePreview) {
  if (!graph?.shapes || saving || conflict || historyScrub || historyPending)
    return "";
  const positions =
    gesturePreview?.positions && typeof gesturePreview.positions === "object"
      ? gesturePreview.positions
      : {};
  const changed = [];
  for (const node of graph.nodes) {
    const position = positions[node.id];
    if (!position || node.locked || !buttons.has(node.id)) continue;
    const x = Number(position.x);
    const y = Number(position.y);
    if (!Number.isFinite(x) || !Number.isFinite(y)) continue;
    if (node.x === x && node.y === y) continue;
    changed.push({ node, x, y });
  }
  if (!changed.length) return "Already aligned";
  const before = snapshot(changed.map(({ node }) => node));
  for (const { node, x, y } of changed) {
    node.x = x;
    node.y = y;
    place(node);
  }
  undo.push(before);
  redo.length = 0;
  showGrips();
  renderPorts();
  renderMinimap();
  syncSearchAfterChange();
  preview();
  return `Aligned ${gestureItemLabel(changed.length, "shape")}`;
}

function applyLassoSelectGesture(gesture) {
  if (!graph?.shapes || saving || conflict || historyScrub || historyPending)
    return false;
  const nodeIds = new Set(
    (Array.isArray(gesture?.node_ids) ? gesture.node_ids : []).map(String),
  );
  const targetNodes = graph.nodes.filter(
    (node) => nodeIds.has(node.id) && gestureSelectableNode(node),
  );
  if (!targetNodes.length) return false;
  const before = [...selection].map((node) => node.id);
  const after = targetNodes.map((node) => node.id);
  selection.clear();
  selectionOrder = [];
  for (const node of targetNodes) selection.add(node);
  syncSelectionOrder();
  layersState.selectedId = targetNodes[targetNodes.length - 1]?.id ?? null;
  for (const node of graph.nodes)
    buttons.get(node.id)?.classList.toggle("chosen", selection.has(node));
  const sameSelection =
    before.length === after.length &&
    [...before].sort().join("\u0000") === [...after].sort().join("\u0000");
  if (!sameSelection) {
    undo.push({ lasso: { before, after } });
    redo.length = 0;
  }
  chooseTool("select");
  renderTaskTray();
  return true;
}

function applyGestureRelease(gesturePreview) {
  const gesture = gesturePreview?.gesture;
  if (!gesture || !graph?.shapes) return false;
  if (saving || conflict || historyScrub || historyPending) return true;
  if (gesture.kind === "scratch-delete") {
    const message = applyScratchDeleteGesture(gesture);
    controls(message || undefined);
    return true;
  }
  if (gesture.kind === "align-line") {
    const message = applyAlignLineGesture(gesturePreview);
    controls(message || undefined);
    return true;
  }
  if (gesture.kind === "lasso-select") {
    if (!applyLassoSelectGesture(gesture)) controls();
    return true;
  }
  return false;
}

function checkPause(e, final = false) {
  const resolvedPencil = resolveToolDefaults(
    workspaceToolDefaults,
    docToolDefaults,
  ).pencil;
  if (!resolvedPencil.recognize) return;
  if (resolvedPencil.gestures && drag?.gestureResult?.gesture) return;
  const { samples, pause } = drag;
  const { minSamples, close, slop, holdMs } = graph.pencil;
  const p = worldPoint(e);
  const distance = (a) => Math.hypot(a.x - p.x, a.y - p.y) * zoom;
  if (pause && distance(pause.anchor) < slop) {
    if (drag.raw !== e.altKey) showRecognition(e.altKey);
    return;
  }
  clearPause(drag);
  if (pause?.ghost) controls();
  if (
    final ||
    samples.length < minSamples ||
    distance(samples[0]) > close ||
    distance(samples.at(-1)) >= slop
  )
    return;
  drag.raw = e.altKey;
  const pending = (drag.pause = {
    anchor: p,
    controller: new AbortController(),
  });
  pending.timer = setTimeout(async () => {
    try {
      const { shape } = await request(
        "/api/preview",
        "POST",
        { positions: {}, recognize: { samples, zoom } },
        pending.controller.signal,
      );
      if (!shape || drag?.pause !== pending) return;
      pending.shape = shapeDraft(shape, shape.kind);
      pending.ghost = shapeGhost(shape.kind);
      positionGhost(pending.ghost, shape);
      showRecognition(drag.raw);
    } catch (error) {
      if (drag?.pause === pending) controls(error.message);
    }
  }, holdMs);
}

async function finishInk(stroke, cancel) {
  const { ink, rawSamples, pause, raw } = stroke;
  clearPause(stroke);
  cancelLiveGesturePreview(stroke);
  const sourceGraph = graph;
  const paint = resolvedPencilPaint();
  const { pencil } = paint;
  const gesturesEnabled = Boolean(
    resolveToolDefaults(workspaceToolDefaults, docToolDefaults).pencil.gestures,
  );
  let gesturePreview = null;
  if (
    !cancel &&
    gesturesEnabled &&
    !stroke.releaseAlt &&
    !stroke.eraser &&
    graph?.shapes &&
    stroke.samples.length >= 6
  ) {
    const probe = await probeReleaseGesture(stroke, sourceGraph);
    if (probe.cancelled) {
      ink.remove();
      if (graph === sourceGraph && !drag) {
        clearGestureFeedback();
        controls();
      }
      return;
    }
    gesturePreview = probe.result?.gesturePreview ?? null;
  }
  ink.remove();
  clearGestureFeedback();
  if (cancel) {
    if (graph === sourceGraph) controls();
    return;
  }
  if (gesturePreview?.gesture && applyGestureRelease(gesturePreview)) return;
  const { points, pressures } = processStrokeSamples(rawSamples ?? [], {
    baseWidth: paint.width,
    taper: pencil.taper,
    smoothing: pencil.smoothing,
  });
  if (points.length < 2) {
    controls();
    return;
  }
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const point of points) {
    minX = Math.min(minX, point.x);
    minY = Math.min(minY, point.y);
    maxX = Math.max(maxX, point.x);
    maxY = Math.max(maxY, point.y);
  }
  if (points.length === 2 && Math.hypot(maxX - minX, maxY - minY) < 2) {
    controls();
    return;
  }
  if (pause?.shape && !raw) {
    commitStroke(pause.shape);
    return;
  }
  const pad = Math.max(graph.pencil.padding ?? 4, 8),
    x = minX - pad,
    y = minY - pad,
    width = maxX - minX + 2 * pad,
    height = maxY - minY + 2 * pad;
  const localPoints = points.map((point) => ({
    x: point.x - x,
    y: point.y - y,
  }));
  const d = buildVariableInkPath(localPoints, pressures, paint.width);
  if (!d) {
    controls();
    return;
  }
  const hex = rgb(paint.color);
  const symbol = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}"><path d="${d}" fill="${hex}" data-variable-ink="1"/></svg>`;
  const n = {
    id: `ink-${crypto.randomUUID()}`,
    kind: "pencil",
    label: "",
    samples: points,
    pressures,
    stroke_points: points.map((point) => ({
      x: (point.x - x) / width,
      y: (point.y - y) / height,
    })),
    stroke_pressures: pressures,
    x,
    y,
    width,
    height,
    z: 0,
    draggable: true,
    connectable: false,
    resize: { minWidth: 8, minHeight: 8 },
    sketch:
      normalizeVisualStyle(graph.style) !== "clean"
        ? false
        : graph.shapes.rectangle.appearance.sketch,
    strokeColor: pencil.color,
    strokeWidth: pencil.width,
    symbol,
  };
  commitStroke(n);
}

function commitStroke(n) {
  graph.nodes.push(n);
  mount(n);
  undo.push({ created: n });
  redo.length = 0;
  controls();
  preview();
}

function constrainLink(a, b, shift) {
  const dx = b.x - a.x,
    dy = b.y - a.y;
  const len = Math.hypot(dx, dy);
  if (!shift || len < 5) return b;
  const step = Math.PI / 4;
  const angle = Math.round(Math.atan2(dy, dx) / step) * step;
  return { x: a.x + len * Math.cos(angle), y: a.y + len * Math.sin(angle) };
}

function looseSymbol(kind, x, y, width, height, a, b) {
  const dx = b.x - a.x,
    dy = b.y - a.y;
  const len = Math.hypot(dx, dy) || 1;
  const ux = dx / len,
    uy = dy / len;
  const size = Math.min(12, len / 3);
  const wing = (side) =>
    `${b.x - ux * size - uy * size * side} ${b.y - uy * size + ux * size * side}`;
  const head =
    kind === "arrow"
      ? `<path d="M${wing(1)} L${b.x} ${b.y} L${wing(-1)}" fill="none" stroke="#273449" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"/>`
      : "";
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${x} ${y} ${width} ${height}"><path d="M${a.x} ${a.y} L${b.x} ${b.y}" fill="none" stroke="#273449" stroke-width="2.5" stroke-linecap="round"/>${head}</svg>`;
}

function shapeBox(a, b, square) {
  let dx = b.x - a.x,
    dy = b.y - a.y;
  const span = Math.max(Math.abs(dx), Math.abs(dy));
  if (span < 5) return { x: a.x - 80, y: a.y - 44, width: 160, height: 88 };
  if (square) {
    dx = Math.sign(dx || 1) * Math.max(64, span);
    dy = Math.sign(dy || 1) * Math.max(64, span);
  }
  return {
    x: a.x + Math.min(0, dx),
    y: a.y + Math.min(0, dy),
    width: Math.max(64, Math.abs(dx)),
    height: Math.max(44, Math.abs(dy)),
  };
}

function shapeGhost(kind) {
  const ghost = new Image();
  ghost.id = "ghost";
  ghost.src = image(
    graph.shapes[kind].symbol.replace(
      "<svg ",
      '<svg preserveAspectRatio="none" ',
    ),
  );
  world.append(ghost);
  return ghost;
}

function positionGhost(ghost, box) {
  Object.assign(ghost.style, {
    left: `${box.x}px`,
    top: `${box.y}px`,
    width: `${box.width}px`,
    height: `${box.height}px`,
  });
}

function showGhost(e) {
  const box = shapeBox(drag.start, worldPoint(e), e.shiftKey);
  positionGhost(drag.ghost, box);
  Object.assign(drag.shape, box);
  if (graph.edges.length) {
    drag.candidate = drag.shape;
    drag.insert = e.altKey ? null : drag.candidate;
    preview();
  }
}

function applyShapeToolDefaults(node) {
  if (!node) return node;
  const resolved = resolveToolDefaults(workspaceToolDefaults, docToolDefaults);
  const shapeDefaults = resolved[node.kind] ?? {
    fill: null,
    stroke: null,
    stroke_width: null,
  };
  const templateAppearance = node.appearance ?? {};
  const templateStyle = templateAppearance.style ?? {};
  const appearance = {
    ...templateAppearance,
    fill: shapeDefaults.fill ?? null,
    ...(shapeDefaults.stroke != null ? { stroke: shapeDefaults.stroke } : {}),
    style: {
      ...templateStyle,
      stroke_width: shapeDefaults.stroke_width ?? null,
      opacity: templateStyle.opacity ?? 100,
      radius: templateStyle.radius ?? null,
    },
    sketch: Boolean(node.sketch ?? templateAppearance.sketch),
  };
  const defaults = graph?.palette?.defaults ?? {};
  const outlines = graph?.palette?.outlines ?? {};
  const fill =
    appearance.fill ?? defaults[node.kind] ?? node.resolved?.fill ?? null;
  const stroke =
    appearance.stroke ??
    outlines[fill] ??
    node.resolved?.stroke ??
    templateAppearance.stroke ??
    null;
  node.appearance = appearance;
  node.resolved = { ...appearance, fill, stroke };
  return node;
}

function shapeDraft(box, kind = tool) {
  const template = graph.shapes[kind];
  const draft = {
    ...box,
    ...template,
    resize: { minWidth: 64, minHeight: 44 },
    kind,
    id: `web-${crypto.randomUUID()}`,
    label: "",
    z: 0,
    sketch:
      normalizeVisualStyle(graph.style) !== "clean"
        ? false
        : template.appearance.sketch,
    draggable: true,
    editableLabel: true,
    textEditable: true,
    textStyle: defaultTextStyle(),
  };
  return applyShapeToolDefaults(draft);
}

function createShape(n, label, split) {
  const keepShapeTool =
    resolveToolDefaults(workspaceToolDefaults, docToolDefaults).sticky &&
    ["rectangle", "diamond", "ellipse", "triangle"].includes(tool);
  if (!keepShapeTool) chooseTool("select");
  graph.nodes.push(n);
  mount(n);
  undo.push({ created: n, ...insertStep(n, split) });
  redo.length = 0;
  select(n);
  if (keepShapeTool) canvas.focus({ preventScroll: true });
  else buttons.get(n.id).focus({ preventScroll: true });
  preview();
  if (label) editLabel(n);
}

function insertStep(node, split, origin) {
  if (!split) return;
  const incoming = graph.edges.find((e) => e.id === split.incoming);
  const edge = {
    ...split.outgoing,
    id: `arrow-${crypto.randomUUID()}`,
    inherit: incoming.id,
  };
  const moves = [incoming.source, incoming.target].map((id, i) => {
    const n = graph.nodes.find((n) => n.id === id);
    return { n, before: { x: n.x, y: n.y }, after: split.positions[i] };
  });
  if (origin)
    moves.push({
      n: node,
      before: { x: origin.x, y: origin.y },
      after: { x: node.x, y: node.y },
    });
  const entry = { incoming, edge, moves, node };
  graph.edges.push(edge);
  applyInsertion(entry, true);
  return entry;
}

function applyInsertion({ incoming, edge, moves, node }, forward) {
  incoming.target = forward ? node.id : edge.target;
  for (const { n, before, after } of moves) {
    Object.assign(n, forward ? after : before);
    place(n);
  }
}

function showInsertion(split) {
  for (const n of drag.outlined ?? []) {
    buttons.get(n.id).classList.remove("target");
    place(n);
  }
  drag.outlined = [];
  if (split) {
    const link = graph.edges.find((e) => e.id === split.incoming);
    for (const [i, id] of [link.source, link.target].entries()) {
      drag.outlined.push(graph.nodes.find((n) => n.id === id));
      buttons.get(id).classList.add("target");
      place({ id, ...split.positions[i] });
    }
  }
  controls(
    split ? "Release to insert a step · Hold Option to bypass" : undefined,
  );
}

function keyboardShape() {
  const source = selection.size === 1 ? [...selection][0] : null;
  const box = {
    width: 176,
    height: 88,
    x: source
      ? source.x + source.width + 64
      : (canvas.clientWidth / 2 - tx) / zoom - 88,
    y: source ? source.y : (canvas.clientHeight / 2 - ty) / zoom - 44,
  };
  for (let i = 0; i <= graph.nodes.length; i++) {
    const hit = graph.nodes.find(
      (n) =>
        !n.hidden &&
        n.z >= 0 &&
        box.x < n.x + n.width + 12 &&
        box.x + box.width + 12 > n.x &&
        box.y < n.y + n.height + 12 &&
        box.y + box.height + 12 > n.y,
    );
    if (!hit) break;
    box.y = hit.y + hit.height + 32;
  }
  reveal(box);
  createShape(shapeDraft(box), true);
}

function reveal(box) {
  // Leave space for the next handle and both floating toolbars.
  const margin = 44 + 4 * zoom;
  const bottom = matchMedia("(max-width: 680px)").matches ? 96 : 60;
  const x = tx + box.x * zoom,
    y = ty + box.y * zoom;
  tx +=
    Math.max(
      margin,
      Math.min(x, canvas.clientWidth - box.width * zoom - margin),
    ) - x;
  ty +=
    Math.max(
      72 + margin,
      Math.min(y, canvas.clientHeight - box.height * zoom - bottom - margin),
    ) - y;
  view();
}

function branchSource() {
  const n = selection.size === 1 && [...selection][0];
  return n?.appearance &&
    !n.parent &&
    n.connectable !== false &&
    Object.hasOwn(graph.shapes, n.kind)
    ? n
    : null;
}

const directions = { n: "up", s: "down", e: "right", w: "left" };
const picker = document.createElement("div");
picker.id = "shape-picker";
picker.popover = "auto";
picker.setAttribute("role", "menu");
picker.setAttribute("aria-label", "Next shape");
document.body.append(picker);

canvas.oncontextmenu = (e) => {
  if (historyScrub || historyPending) return;
  const side = e.target.dataset.connect;
  const source = branchSource();
  if (side && source && !drag && !saving && !conflict && !editor) {
    e.preventDefault();
    picker.replaceChildren();
    const heading = document.createElement("strong");
    heading.textContent = {
      n: "Add above",
      s: "Add below",
      w: "Add to the left",
      e: "Add to the right",
    }[side];
    picker.append(heading);
    for (const kind of graph.shapeCycle) {
      const toolButton = tools.find((b) => b.dataset.tool === kind);
      const item = document.createElement("button");
      item.setAttribute("role", "menuitem");
      item.append(
        toolButton.querySelector("svg").cloneNode(true),
        toolButton.getAttribute("aria-label"),
      );
      item.onclick = () => {
        picker.hidePopover();
        branch(directions[side], kind);
      };
      picker.append(item);
    }
    picker.showPopover();
    picker.style.left = `${Math.max(8, Math.min(e.clientX + 8, innerWidth - picker.offsetWidth - 8))}px`;
    picker.style.top = `${Math.max(8, Math.min(e.clientY - 26, innerHeight - picker.offsetHeight - 8))}px`;
    picker.querySelector("button").focus({ preventScroll: true });
    return;
  }
  if (side) return;
  if (
    !graph?.shapes ||
    saving ||
    conflict ||
    editor ||
    drag ||
    presentState.active
  )
    return;
  e.preventDefault();
  if (radialState || performance.now() - radialPointerAt < 600) return;
  if (
    e.target.closest?.(
      "#radial-menu, #format, #tools, #task-tray, #tray-defaults-popover, #route, #slash-palette, #minimap-wrap, #search-bar, #layers-panel, #ports-popover, #link-page-popover, #component-popover, #role-popover, #breadcrumbs-bar, #pages-menu, #link-badges, .page-link-badge, #grips, #bends, #edge-labels, #trunks",
    )
  )
    return;
  openRadialFromSelection();
};
picker.onkeydown = (e) => {
  e.stopPropagation();
  const items = [...picker.querySelectorAll("button")];
  if (e.key === "Escape" || e.key === "Tab") {
    picker.hidePopover();
    buttons.get(branchSource()?.id)?.focus({ preventScroll: true });
  } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    const step = e.key === "ArrowDown" ? 1 : -1;
    items[
      (items.indexOf(e.target) + step + items.length) % items.length
    ].focus();
  } else return;
  e.preventDefault();
};
const RADIAL_DIRS = [
  "north",
  "north-east",
  "east",
  "south-east",
  "south",
  "south-west",
  "west",
  "north-west",
];
const RADIAL_ANGLES = {
  north: -Math.PI / 2,
  "north-east": -Math.PI / 4,
  east: 0,
  "south-east": Math.PI / 4,
  south: Math.PI / 2,
  "south-west": (3 * Math.PI) / 4,
  west: Math.PI,
  "north-west": (-3 * Math.PI) / 4,
};
const RADIAL_COS_67_5 = 0.38268343;
const C4_CARD_KINDS = new Set([
  "Person",
  "Person_Ext",
  "System",
  "System_Ext",
  "SystemDb",
  "SystemQueue",
  "Container",
  "ContainerDb",
  "ContainerQueue",
  "Component",
  "ComponentDb",
  "ComponentQueue",
]);

function radialCatalog() {
  const raw =
    graph?.radial && typeof graph.radial === "object" ? graph.radial : null;
  if (!raw) return DEFAULT_RADIAL_CATALOG;
  const deadZonePx = Number(raw.deadZonePx);
  const radiusPx = Number(raw.radiusPx);
  return {
    deadZonePx: Number.isFinite(deadZonePx)
      ? deadZonePx
      : DEFAULT_RADIAL_CATALOG.deadZonePx,
    radiusPx: Number.isFinite(radiusPx)
      ? radiusPx
      : DEFAULT_RADIAL_CATALOG.radiusPx,
    shortcut:
      typeof raw.shortcut === "string"
        ? raw.shortcut
        : DEFAULT_RADIAL_CATALOG.shortcut,
    contexts:
      raw.contexts && typeof raw.contexts === "object"
        ? raw.contexts
        : DEFAULT_RADIAL_CATALOG.contexts,
  };
}

function narrowRadialViewport(width = null) {
  const w =
    Number.isFinite(width) && width > 0
      ? width
      : (canvas?.clientWidth ?? window.innerWidth);
  return (
    Boolean(window.matchMedia?.("(max-width: 420px)")?.matches) || w <= 420
  );
}

function radialRadius() {
  if (narrowRadialViewport()) return 72;
  const radius = Number(radialCatalog().radiusPx);
  return Number.isFinite(radius) && radius > 0 ? radius : 88;
}

function radialDeadZone() {
  const zone = Number(radialCatalog().deadZonePx);
  return Number.isFinite(zone) ? Math.max(0, zone) : 24;
}

function radialUnit(dir) {
  const angle = RADIAL_ANGLES[dir] ?? 0;
  return { x: Math.cos(angle), y: Math.sin(angle) };
}

function radialItemsFor(context) {
  const catalog = radialCatalog();
  const source =
    catalog.contexts?.[context] ??
    DEFAULT_RADIAL_CATALOG.contexts[context] ??
    [];
  if (!Array.isArray(source)) return [];
  return source
    .filter((item) => item && RADIAL_DIRS.includes(item.dir))
    .map((item) => ({
      dir: item.dir,
      digit:
        item.digit != null
          ? String(item.digit)
          : String(RADIAL_DIRS.indexOf(item.dir) + 1),
      id: String(item.id ?? ""),
      label: String(item.label ?? item.id ?? ""),
      danger: Boolean(item.danger),
    }));
}

function radialRadii(width = canvas.clientWidth) {
  const ry = radialRadius();
  const rx = narrowRadialViewport(width) ? ry : Math.round(ry * 1.18);
  return { rx, ry };
}

function clampRadialCenter(x, y, width, height) {
  const w = Number.isFinite(Number(width)) ? Math.max(0, Number(width)) : 0;
  const h = Number.isFinite(Number(height)) ? Math.max(0, Number(height)) : 0;
  const { rx, ry } = radialRadii(w);
  const halfW = narrowRadialViewport(w) ? 140 : rx + 56;
  const halfH = ry + 44;
  const margin = 8;
  const axis = (value, extent, half) => {
    if (extent <= 2 * (half + margin)) return extent / 2;
    const v = Number.isFinite(Number(value)) ? Number(value) : extent / 2;
    return Math.max(half + margin, Math.min(extent - half - margin, v));
  };
  return { x: axis(x, w, halfW), y: axis(y, h, halfH) };
}

function screenToWorld(x, y) {
  return { x: (x - tx) / zoom, y: (y - ty) / zoom };
}

function isC4CardKind(kind) {
  if (C4_CARD_KINDS.has(kind)) return true;
  const text = String(kind ?? "");
  return /^(Person|System|Container|Component|SoftwareSystem|Database|Queue|C4)/i.test(
    text,
  );
}

function nearestRadialDir(dx, dy, deadZone, enabledDirs) {
  const available = (enabledDirs ?? []).filter((dir) =>
    RADIAL_DIRS.includes(dir),
  );
  if (
    !available.length ||
    !Number.isFinite(dx) ||
    !Number.isFinite(dy) ||
    !Number.isFinite(deadZone)
  )
    return null;
  const dist = Math.hypot(dx, dy);
  if (dist < Math.max(0, deadZone)) return null;
  if (dist <= 0) return null;
  const ux = dx / dist;
  const uy = dy / dist;
  let best = null;
  let bestDot = -Infinity;
  for (const dir of available) {
    const unit = radialUnit(dir);
    const dot = ux * unit.x + uy * unit.y;
    if (dot > bestDot) {
      bestDot = dot;
      best = dir;
    }
  }
  return best && bestDot >= RADIAL_COS_67_5 ? best : null;
}

function radialNearestEnabledInDirection(direction, enabledDirs) {
  const target = radialUnit(direction);
  let best = null;
  let bestDot = -Infinity;
  for (const dir of RADIAL_DIRS) {
    if (!enabledDirs.includes(dir)) continue;
    const unit = radialUnit(dir);
    const dot = unit.x * target.x + unit.y * target.y;
    if (dot > bestDot + 1e-9) {
      bestDot = dot;
      best = dir;
    }
  }
  return best;
}

function radialTargetTitle(state) {
  if (state.context === "node" && state.targetNode) {
    return nodeTitle(state.targetNode) || "Node";
  }
  if (state.context === "multi") {
    const count = orderedSelectedNodes().length || selection.size;
    return `${count} selected`;
  }
  if (state.context === "edge") {
    const link = state.targetEdge ?? selectedEdge?.link;
    const label = firstLine(stripRichMarkup(link?.label ?? ""));
    return label || "Connector";
  }
  return "Canvas";
}

function radialItemLabel(item, state) {
  if (item.id === "cycle-shape" && state.context === "node") {
    const node = state.targetNode;
    if (node?.kind === "Boundary")
      return node.collapsed ? "Expand" : "Collapse";
    if (isC4CardKind(node?.kind)) return "Role";
  }
  return item.label;
}

function radialItemEnabled(item, state) {
  if (
    !graph?.shapes ||
    saving ||
    conflict ||
    editor ||
    drag ||
    historyScrub ||
    historyPending ||
    presentState.active
  )
    return false;
  if (state.context === "canvas") return true;
  if (state.context === "node") {
    const node = state.targetNode;
    if (!node) return false;
    switch (item.id) {
      case "edit-label":
        return Boolean(node.editableLabel) && !node.locked;
      case "duplicate":
        return !node.locked && !isStroke(node.kind);
      case "branch-right":
        return (
          !node.locked &&
          Boolean(node.appearance) &&
          !node.parent &&
          node.connectable !== false &&
          Object.hasOwn(graph.shapes ?? {}, node.kind)
        );
      case "cycle-shape":
        return (
          !node.locked &&
          (node.kind === "Boundary" ||
            isC4CardKind(node.kind) ||
            Boolean(graph.shapeCycle?.includes(node.kind)))
        );
      case "delete":
        return !node.locked;
      case "toggle-lock":
        return true;
      case "toggle-pin":
        return !node.locked && !isStroke(node.kind);
      case "copy-style":
        return Boolean(node.appearance) && !node.locked;
      default:
        return true;
    }
  }
  if (state.context === "multi") {
    const targets = orderedSelectedNodes();
    const unlocked = targets.filter((n) => !n.locked);
    switch (item.id) {
      case "align-row":
      case "align-left":
      case "duplicate":
      case "delete":
        return unlocked.length > 0;
      case "toggle-lock":
        return targets.length > 0;
      case "toggle-pin":
        return targets.some((n) => !n.locked);
      default:
        return true;
    }
  }
  if (state.context === "edge") {
    const link = state.targetEdge ?? selectedEdge?.link;
    if (!link) return false;
    if (item.id === "add-label") {
      const extras = link.extra_labels ?? [];
      const limit = graph.maxExtraLabels ?? 5;
      return link.label ? extras.length < limit : true;
    }
    return true;
  }
  return false;
}

function radialEnabledDirs(state) {
  if (!state) return [];
  return RADIAL_DIRS.filter((dir) => {
    const item = state.items.find((entry) => entry.dir === dir);
    return item && radialItemEnabled(item, state);
  });
}

function detachRadialDragListeners() {
  if (!radialDragListeners) return;
  const { move, up, cancel } = radialDragListeners;
  window.removeEventListener("pointermove", move);
  window.removeEventListener("pointerup", up);
  window.removeEventListener("pointercancel", cancel);
  radialDragListeners = null;
}

function closeRadial(refocus = false) {
  detachRadialDragListeners();
  radialState = null;
  if (radialMenu) radialMenu.hidden = true;
  document.body?.classList.remove("radial-open");
  if (radialItemsEl) radialItemsEl.replaceChildren();
  if (radialSpokes) radialSpokes.replaceChildren();
  if (radialRay) radialRay.hidden = true;
  if (radialTip) radialTip.hidden = true;
  renderTaskTray();
  if (refocus && graph) canvas.focus({ preventScroll: true });
}

function updateRadialRay() {
  if (!radialRay || !radialTip) return;
  const state = radialState;
  if (!state || !state.activeDir) {
    radialRay.hidden = true;
    radialTip.hidden = true;
    return;
  }
  const { rx, ry } = radialRadii();
  const unit = radialUnit(state.activeDir);
  let tx = unit.x * rx * 0.78;
  let ty = unit.y * ry * 0.78;
  if (state.dragging && state.pointerClientX != null) {
    const box = canvas.getBoundingClientRect();
    const px = state.pointerClientX - (box.left + state.centerX);
    const py = state.pointerClientY - (box.top + state.centerY);
    const dist = Math.hypot(px, py);
    if (dist > 0) {
      const len = Math.min(dist, 136);
      tx = (px / dist) * len;
      ty = (py / dist) * len;
    }
  }
  radialRay.setAttribute("x1", "0");
  radialRay.setAttribute("y1", "0");
  radialRay.setAttribute("x2", String(tx));
  radialRay.setAttribute("y2", String(ty));
  radialRay.hidden = false;
  radialTip.setAttribute("cx", String(tx));
  radialTip.setAttribute("cy", String(ty));
  radialTip.hidden = false;
}

function updateRadialHighlight() {
  const state = radialState;
  if (!state) return;
  const active = state.activeDir;
  if (radialItemsEl) {
    for (const button of radialItemsEl.children) {
      const isActive = button.dataset.dir === active && !button.disabled;
      button.classList.toggle("active", isActive);
      if (isActive) button.setAttribute("aria-current", "true");
      else button.removeAttribute("aria-current");
    }
  }
  const activeItem = state.items.find(
    (item) =>
      item.dir === active && radialEnabledDirs(state).includes(item.dir),
  );
  if (radialHubTitle) {
    radialHubTitle.textContent = activeItem
      ? radialItemLabel(activeItem, state)
      : radialTargetTitle(state);
    radialHub?.setAttribute("title", radialHubTitle.textContent);
  }
  if (radialHubHint) {
    radialHubHint.textContent = state.dragging ? "Flick" : "Esc";
  }
  updateRadialRay();
}

function renderRadialMenu() {
  const state = radialState;
  if (!state) return;
  if (!radialMenu) return;
  const { rx, ry } = radialRadii();
  radialMenu.hidden = false;
  radialMenu.style.left = `${state.centerX}px`;
  radialMenu.style.top = `${state.centerY}px`;
  document.body.classList.add("radial-open");
  if (radialRing) {
    radialRing.setAttribute("rx", String(rx));
    radialRing.setAttribute("ry", String(ry));
  }
  if (radialSpokes) {
    radialSpokes.replaceChildren();
    const enabled = new Set(radialEnabledDirs(state));
    for (const dir of RADIAL_DIRS) {
      if (!enabled.has(dir)) continue;
      const unit = radialUnit(dir);
      const line = document.createElementNS(SVG_NS, "line");
      line.setAttribute("x1", "0");
      line.setAttribute("y1", "0");
      line.setAttribute("x2", String(unit.x * rx));
      line.setAttribute("y2", String(unit.y * ry));
      line.setAttribute("data-dir", dir);
      radialSpokes.append(line);
    }
  }
  if (radialItemsEl) {
    radialItemsEl.replaceChildren();
    for (const item of state.items) {
      const enabled = radialItemEnabled(item, state);
      const unit = radialUnit(item.dir);
      const displayLabel = radialItemLabel(item, state);
      const button = document.createElement("button");
      button.type = "button";
      button.className = "radial-item" + (item.danger ? " danger" : "");
      button.dataset.id = item.id;
      button.dataset.dir = item.dir;
      button.dataset.digit = item.digit;
      button.setAttribute("role", "menuitem");
      button.setAttribute("aria-label", displayLabel);
      button.setAttribute(
        "title",
        `${displayLabel}${item.digit ? ` · ${item.digit}` : ""}`,
      );
      button.style.setProperty("--rx", `${unit.x * rx}px`);
      button.style.setProperty("--ry", `${unit.y * ry}px`);
      button.disabled = !enabled;
      const digit = document.createElement("span");
      digit.className = "radial-digit";
      digit.setAttribute("aria-hidden", "true");
      digit.textContent = item.digit;
      const label = document.createElement("span");
      label.className = "radial-label";
      label.textContent = displayLabel;
      button.append(digit, label);
      if (enabled) {
        button.addEventListener("click", () => {
          if (!radialState) return;
          const current = radialState.items.find(
            (entry) => entry.dir === item.dir && entry.id === item.id,
          );
          if (current) executeRadialItem(current, radialState);
        });
      }
      radialItemsEl.append(button);
    }
  }
  updateRadialHighlight();
}

function showRadialState(state) {
  detachRadialDragListeners();
  radialState = state;
  resetDefaultsMenuState();
  renderRadialMenu();
  renderTaskTray();
}

function onRadialDragMove(e) {
  const state = radialState;
  if (!state || !state.dragging) return;
  const box = canvas.getBoundingClientRect();
  const curX = e.clientX - box.left;
  const curY = e.clientY - box.top;
  const dx = curX - state.pressX;
  const dy = curY - state.pressY;
  state.dragX = curX;
  state.dragY = curY;
  state.pointerClientX = e.clientX;
  state.pointerClientY = e.clientY;
  const dist = Math.hypot(dx, dy);
  if (dist >= radialDeadZone()) state.leftDeadZone = true;
  const dir = nearestRadialDir(
    dx,
    dy,
    radialDeadZone(),
    radialEnabledDirs(state),
  );
  if (dir) {
    state.leftDeadZone = true;
    state.activeDir = dir;
  } else {
    state.activeDir = null;
  }
  updateRadialHighlight();
}

function onRadialDragUp(e) {
  if (e.type === "pointerup" && e.button !== 2) return;
  const state = radialState;
  if (!state || !state.dragging) return;
  radialPointerAt = performance.now();
  detachRadialDragListeners();
  state.dragging = false;
  state.pointerClientX = null;
  state.pointerClientY = null;
  if (radialTip) radialTip.hidden = true;
  if (state.leftDeadZone) {
    if (state.activeDir) {
      const item = state.items.find(
        (entry) =>
          entry.dir === state.activeDir &&
          radialEnabledDirs(state).includes(entry.dir),
      );
      if (item) {
        executeRadialItem(item, state);
        return;
      }
    }
    closeRadial(true);
    return;
  }
  state.activeDir = null;
  updateRadialHighlight();
}

function onRadialDragCancel() {
  if (!radialState?.dragging) return;
  radialPointerAt = performance.now();
  closeRadial(true);
}

function attachRadialDragListeners() {
  detachRadialDragListeners();
  const move = (e) => onRadialDragMove(e);
  const up = (e) => onRadialDragUp(e);
  const cancel = () => onRadialDragCancel();
  radialDragListeners = { move, up, cancel };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", up);
  window.addEventListener("pointercancel", cancel);
}

function closePopoversForRadial() {
  setStyleMenu(false);
  setPaperMenu(false);
  setViewsMenu(false);
  setPagesMenu(false);
  setPresentMenu(false);
  setLayersPanel(false);
  if (layoutOpen || layoutPreview || layoutPending) setLayoutMenu(false);
  setComponentsMenu(false);
  setHistoryMenu(false);
  closeSlash(false);
  closeRolePopover();
  closeComponentPopover();
  setPortsPopover(false);
  setLinkPagePopover(false);
}

function edgePolyline(link) {
  if (!graph || !link) return null;
  const byId = new Map((graph.nodes ?? []).map((node) => [node.id, node]));
  const sourceId = resolvedEndpointId(link.source) ?? link.source;
  const targetId = resolvedEndpointId(link.target) ?? link.target;
  const source = byId.get(sourceId) ?? byId.get(link.source);
  const target = byId.get(targetId) ?? byId.get(link.target);
  if (!source || !target) return null;
  const portPoint = (node, handleId, role) => {
    if (handleId == null) return null;
    const handles = Array.isArray(node.handles) ? node.handles : [];
    const index = handles.findIndex(
      (handle) =>
        handle &&
        String(handle.id ?? "") === String(handleId) &&
        (handle.handle_type === role || !handle.handle_type),
    );
    if (index < 0) return null;
    return nodeHandleWorldPos(node, index);
  };
  const start = portPoint(source, link.source_handle, "Source") ?? {
    x: source.x + source.width / 2,
    y: source.y + source.height / 2,
  };
  const end = portPoint(target, link.target_handle, "Target") ?? {
    x: target.x + target.width / 2,
    y: target.y + target.height / 2,
  };
  const waypoints = (Array.isArray(link.waypoints) ? link.waypoints : [])
    .filter(
      (point) =>
        point &&
        Number.isFinite(Number(point.x)) &&
        Number.isFinite(Number(point.y)),
    )
    .map((point) => ({ x: Number(point.x), y: Number(point.y) }));
  if (!waypoints.length) {
    const mode =
      typeof link.edge_type === "string"
        ? link.edge_type
        : (Object.keys(link.edge_type ?? {})[0] ?? "");
    if (String(mode).endsWith("Step")) {
      const midX = (start.x + end.x) / 2;
      return [start, { x: midX, y: start.y }, { x: midX, y: end.y }, end];
    }
  }
  return [start, ...waypoints, end];
}

function pointToSegmentDistance(point, a, b) {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const len2 = dx * dx + dy * dy;
  if (!len2) return Math.hypot(point.x - a.x, point.y - a.y);
  let t = ((point.x - a.x) * dx + (point.y - a.y) * dy) / len2;
  t = Math.max(0, Math.min(1, t));
  return Math.hypot(point.x - (a.x + dx * t), point.y - (a.y + dy * t));
}

function polylineDistance(point, points) {
  if (!points || points.length < 2) return Infinity;
  let best = Infinity;
  for (let i = 1; i < points.length; i++) {
    best = Math.min(
      best,
      pointToSegmentDistance(point, points[i - 1], points[i]),
    );
  }
  return best;
}

function pointAlongPolyline(points, rawT) {
  if (!points?.length) return { x: 0, y: 0 };
  if (points.length === 1) return { ...points[0] };
  const t = Math.max(0, Math.min(1, Number.isFinite(rawT) ? rawT : 0.5));
  const segments = [];
  let total = 0;
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1];
    const b = points[i];
    const length = Math.hypot(b.x - a.x, b.y - a.y);
    if (length <= 0) continue;
    segments.push({ a, b, length });
    total += length;
  }
  if (!total) return { ...points[0] };
  let remaining = total * t;
  for (const segment of segments) {
    if (remaining <= segment.length) {
      const f = remaining / segment.length;
      return {
        x: segment.a.x + (segment.b.x - segment.a.x) * f,
        y: segment.a.y + (segment.b.y - segment.a.y) * f,
      };
    }
    remaining -= segment.length;
  }
  const last = segments[segments.length - 1];
  return { x: last.b.x, y: last.b.y };
}

function hitTestRadialEdge(x, y) {
  if (!graph?.edges?.length) return null;
  const point = screenToWorld(x, y);
  const threshold = 12 / Math.max(0.02, zoom);
  let best = null;
  for (let i = graph.edges.length - 1; i >= 0; i--) {
    const link = graph.edges[i];
    if (!link || link.hidden || link.temporary || link.selectable === false)
      continue;
    const points = edgePolyline(link);
    if (!points || points.length < 2) continue;
    const distance = polylineDistance(point, points);
    if (distance <= threshold && (!best || distance < best.distance)) {
      best = { link, points, distance };
    }
  }
  return best;
}

function selectRadialEdge(link, points = null) {
  select(null);
  const poly = points && points.length >= 2 ? points : edgePolyline(link);
  const endpoints =
    poly && poly.length >= 2
      ? { source: { ...poly[0] }, target: { ...poly[poly.length - 1] } }
      : null;
  const center =
    poly && poly.length >= 2 ? pointAlongPolyline(poly, 0.5) : { x: 0, y: 0 };
  const labels = [];
  if (link.label) {
    const t = Number(link.label_placement?.t ?? 0.5);
    const p = poly ? pointAlongPolyline(poly, t) : center;
    const ox = Number(link.label_placement?.offset_x ?? 0);
    const oy = Number(link.label_placement?.offset_y ?? 0);
    labels.push({
      id: "primary",
      text: link.label,
      x: p.x + ox,
      y: p.y + oy,
      t,
      offset_x: ox,
      offset_y: oy,
    });
  }
  for (const extra of link.extra_labels ?? []) {
    const t = Number(extra.t ?? 0.5);
    const p = poly ? pointAlongPolyline(poly, t) : center;
    const ox = Number(extra.offset_x ?? 0);
    const oy = Number(extra.offset_y ?? 0);
    labels.push({
      id: extra.id,
      text: extra.text ?? "",
      x: p.x + ox,
      y: p.y + oy,
      t,
      offset_x: ox,
      offset_y: oy,
    });
  }
  selectedEdge = { link, center, endpoints, labels };
  controls();
  preview();
}

function nodeAtClient(clientX, clientY) {
  if (!graph?.nodes?.length) return null;
  const box = canvas.getBoundingClientRect();
  const point = screenToWorld(clientX - box.left, clientY - box.top);
  const border = 10 / Math.max(0.02, zoom);
  const candidates = graph.nodes
    .filter((node) => node && !node.hidden && Number.isFinite(node.x))
    .filter((node) => {
      const width = Number(node.width ?? 0);
      const height = Number(node.height ?? 0);
      const lx = point.x - node.x;
      const ly = point.y - node.y;
      if (lx < 0 || ly < 0 || lx > width || ly > height) return false;
      if (node.kind === "Boundary" && !node.collapsed) {
        const onHeader = ly <= 36;
        const onBorder =
          lx <= border ||
          ly <= border ||
          lx >= width - border ||
          ly >= height - border;
        return onHeader || onBorder;
      }
      return true;
    })
    .sort((a, b) => Number(b.z ?? 0) - Number(a.z ?? 0));
  return candidates[0] ?? null;
}

function visibleSelectionBounds() {
  const nodes = [...selection].filter((node) => node && !node.hidden);
  const list = nodes.length ? nodes : orderedSelectedNodes();
  if (!list.length) return null;
  const minX = Math.min(...list.map((node) => node.x));
  const minY = Math.min(...list.map((node) => node.y));
  const maxX = Math.max(...list.map((node) => node.x + node.width));
  const maxY = Math.max(...list.map((node) => node.y + node.height));
  return {
    x: (minX + maxX) / 2,
    y: (minY + maxY) / 2,
  };
}

function edgeMidpoint(link) {
  if (selectedEdge?.link === link && selectedEdge.center)
    return { ...selectedEdge.center };
  const poly = edgePolyline(link);
  if (poly?.length >= 2) return pointAlongPolyline(poly, 0.5);
  return {
    x: (canvas.clientWidth / 2 - tx) / zoom,
    y: (canvas.clientHeight / 2 - ty) / zoom,
  };
}

function openRadialFromSelection() {
  if (
    !graph?.shapes ||
    saving ||
    conflict ||
    editor ||
    drag ||
    historyScrub ||
    historyPending ||
    presentState.active
  )
    return false;
  closePopoversForRadial();
  const width = canvas.clientWidth;
  const height = canvas.clientHeight;
  const box = canvas.getBoundingClientRect();
  let context = "canvas";
  let targetNode = null;
  let targetEdge = null;
  let anchorX = width / 2;
  let anchorY = height / 2;
  if (selection.size >= 2) {
    context = "multi";
    const center = visibleSelectionBounds();
    if (center) {
      anchorX = tx + center.x * zoom;
      anchorY = ty + center.y * zoom;
    }
  } else if (selection.size === 1) {
    const node = [...selection][0];
    context = "node";
    targetNode = node;
    anchorX = tx + (node.x + node.width / 2) * zoom;
    anchorY = ty + (node.y + node.height / 2) * zoom;
  } else if (selectedEdge) {
    context = "edge";
    targetEdge = selectedEdge.link;
    const center = edgeMidpoint(selectedEdge.link);
    anchorX = tx + center.x * zoom;
    anchorY = ty + center.y * zoom;
  } else if (lastPointer) {
    anchorX = lastPointer.clientX - box.left;
    anchorY = lastPointer.clientY - box.top;
  }
  const flowPos = screenToWorld(anchorX, anchorY);
  const clamped = clampRadialCenter(anchorX, anchorY, width, height);
  const items = radialItemsFor(context);
  const state = {
    centerX: clamped.x,
    centerY: clamped.y,
    pressX: anchorX,
    pressY: anchorY,
    flowPos,
    context,
    targetNode,
    targetEdge,
    items,
    activeDir: null,
    dragging: false,
    leftDeadZone: false,
    dragX: anchorX,
    dragY: anchorY,
    pointerClientX: null,
    pointerClientY: null,
  };
  const enabled = radialEnabledDirs(state);
  state.activeDir = enabled[0] ?? null;
  showRadialState(state);
  return true;
}

function toggleRadialForSelection() {
  if (radialState) {
    closeRadial(true);
    return;
  }
  openRadialFromSelection();
}

function openRadialFromPointer(e) {
  if (
    !graph?.shapes ||
    saving ||
    conflict ||
    editor ||
    drag ||
    historyScrub ||
    historyPending ||
    presentState.active
  )
    return;
  closePopoversForRadial();
  const box = canvas.getBoundingClientRect();
  const x = e.clientX - box.left;
  const y = e.clientY - box.top;
  const flowPos = screenToWorld(x, y);
  const nodeEl = e.target.closest?.(".node");
  let node = nodeEl
    ? graph.nodes.find((n) => n.id === nodeEl.dataset.id)
    : null;
  if (!node) node = nodeAtClient(e.clientX, e.clientY);
  let context = "canvas";
  let targetNode = null;
  let targetEdge = null;
  if (node) {
    if (selection.size >= 2 && selection.has(node)) {
      context = "multi";
    } else {
      select(node, false);
      context = "node";
      targetNode = node;
    }
  } else {
    const edgeEl = e.target.closest?.("[data-edge-id]");
    let hit = null;
    if (edgeEl?.dataset?.edgeId != null) {
      const link = graph.edges.find(
        (edge) => edge.id === edgeEl.dataset.edgeId,
      );
      if (link) hit = { link, points: edgePolyline(link) };
    }
    if (!hit) hit = hitTestRadialEdge(x, y);
    if (hit) {
      context = "edge";
      targetEdge = hit.link;
      selectRadialEdge(hit.link, hit.points);
    } else {
      clearEdge();
      select(null);
      context = "canvas";
    }
  }
  const clamped = clampRadialCenter(
    x,
    y,
    canvas.clientWidth,
    canvas.clientHeight,
  );
  const state = {
    centerX: clamped.x,
    centerY: clamped.y,
    pressX: x,
    pressY: y,
    flowPos,
    context,
    targetNode,
    targetEdge,
    items: radialItemsFor(context),
    activeDir: null,
    dragging: true,
    leftDeadZone: false,
    dragX: x,
    dragY: y,
    pointerClientX: e.clientX,
    pointerClientY: e.clientY,
  };
  showRadialState(state);
  attachRadialDragListeners();
}

function onRadialPointerDown(e) {
  if (e.button !== 2) return;
  if (e.target.closest?.("#radial-menu")) return;
  if (e.target.closest?.("[data-connect]")) return;
  if (
    e.target.closest?.(
      "#format, #tools, #task-tray, #tray-defaults-popover, #route, #slash-palette, #minimap-wrap, #search-bar, #layers-panel, #ports-popover, #link-page-popover, #component-popover, #role-popover, #breadcrumbs-bar, #pages-menu, #link-badges, .page-link-badge, #grips, #bends, #edge-labels, #trunks",
    )
  )
    return;
  if (
    !graph?.shapes ||
    saving ||
    conflict ||
    editor ||
    drag ||
    historyScrub ||
    historyPending ||
    presentState.active
  )
    return;
  radialPointerAt = performance.now();
  openRadialFromPointer(e);
}

canvas.addEventListener("pointerdown", onRadialPointerDown, true);
if (radialHub) {
  radialHub.addEventListener("click", () => {
    if (radialState) closeRadial(true);
  });
}

function nextUniqueDupId(prefix, taken) {
  let index = 1;
  let id = `${prefix}-dup-${index}`;
  while (taken.has(id)) {
    index++;
    id = `${prefix}-dup-${index}`;
  }
  taken.add(id);
  return id;
}

function duplicateSelectedNodes() {
  if (
    !graph?.shapes ||
    saving ||
    conflict ||
    drag ||
    editor ||
    historyScrub ||
    historyPending
  )
    return false;
  const sources = orderedSelectedNodes().filter((node) => !node.locked);
  if (!sources.length) return false;
  const taken = new Set([
    ...graph.nodes.map((node) => node.id),
    ...graph.edges.map((edge) => edge.id),
  ]);
  const sourceToClone = new Map();
  const clonedNodes = [];
  for (const source of sources) {
    const prefix =
      source.kind === "text"
        ? "note"
        : source.kind === "Boundary"
          ? "frame"
          : "web";
    const clone = clonePlain(source) ?? {};
    delete clone.preview;
    delete clone.selected;
    delete clone.editing;
    delete clone._wasLockedLoad;
    const label = source.label ?? source.text ?? "";
    Object.assign(clone, {
      id: nextUniqueDupId(prefix, taken),
      kind: source.kind,
      x: source.x + 36,
      y: source.y + 36,
      width: source.width,
      height: source.height,
      label,
      text: label,
      sketch: Boolean(source.sketch),
      textStyle: cloneTextStyle(source.textStyle),
      semanticRole: normalizeSemanticRole(source.semanticRole),
      locked: false,
      hidden: Boolean(source.hidden),
      userHidden: Boolean(source.userHidden),
    });
    if (source.appearance != null)
      clone.appearance = clonePlain(source.appearance);
    else delete clone.appearance;
    if (source.resolved != null) clone.resolved = clonePlain(source.resolved);
    else delete clone.resolved;
    if (source.kind === "Boundary") {
      clone.frame = cloneFrame(source.frame ?? defaultFrameStyle());
    } else if (source.frame != null) {
      clone.frame = cloneFrame(source.frame);
    } else {
      delete clone.frame;
    }
    sourceToClone.set(source, clone);
    clonedNodes.push(clone);
  }
  const idBySourceId = new Map(
    [...sourceToClone.entries()].map(([source, clone]) => [
      source.id,
      clone.id,
    ]),
  );
  for (const [source, clone] of sourceToClone) {
    const parentRef = source.parent ?? source.parentId ?? null;
    const parentId = parentRef
      ? (idBySourceId.get(parentRef) ?? parentRef)
      : null;
    clone.parent = parentId;
    if (Object.hasOwn(source, "parentId") || source.parentId !== undefined)
      clone.parentId = parentId;
    delete clone.preview;
    delete clone.selected;
    delete clone.editing;
    graph.nodes.push(clone);
    mount(clone);
  }
  const clonedEdges = [];
  const sourceEdges = [...graph.edges];
  for (const edge of sourceEdges) {
    const sourceId = idBySourceId.get(edge.source) ?? null;
    const targetId = idBySourceId.get(edge.target) ?? null;
    if (!sourceId || !targetId) continue;
    const clone = clonePlain(edge) ?? {};
    delete clone.preview;
    clone.id = nextUniqueDupId("arrow", taken);
    clone.source = sourceId;
    clone.target = targetId;
    if (Array.isArray(edge.waypoints)) {
      clone.waypoints = edge.waypoints.map((point) => ({
        ...point,
        x: Number(point.x ?? 0) + 36,
        y: Number(point.y ?? 0) + 36,
      }));
    }
    clonedEdges.push(clone);
    graph.edges.push(clone);
  }
  selection.clear();
  selectionOrder = [];
  for (const node of clonedNodes) selection.add(node);
  syncSelectionOrder();
  layersState.selectedId = clonedNodes[0]?.id ?? layersState.selectedId;
  for (const node of graph.nodes)
    buttons.get(node.id)?.classList.toggle("chosen", selection.has(node));
  undo.push({ batch: { nodes: clonedNodes, edges: clonedEdges } });
  redo.length = 0;
  preview();
  controls();
  if (clonedNodes.length)
    buttons.get(clonedNodes[0].id)?.focus({ preventScroll: true });
  return true;
}

function deleteSelectedNodes() {
  if (
    !graph?.shapes ||
    saving ||
    conflict ||
    drag ||
    editor ||
    historyScrub ||
    historyPending ||
    !selection.size
  )
    return false;
  const selected = [...selection].filter((n) => n && !n.hidden);
  const removable = selected.filter((n) => !n.locked);
  if (selected.length && !removable.length) {
    status("Layer is locked — unlock in Layers to edit");
    return false;
  }
  const idSet = new Set(removable.map((n) => n.id));
  let grew = true;
  while (grew) {
    grew = false;
    for (const n of graph.nodes) {
      if (n.parentId && idSet.has(n.parentId) && !idSet.has(n.id)) {
        if (n.locked) {
          status("Cannot delete frame containing locked layers");
          return false;
        }
        idSet.add(n.id);
        removable.push(n);
        grew = true;
      }
    }
  }
  if (!removable.length) return false;
  clearEdge();
  const incidentEdges = graph.edges.filter(
    (edge) => idSet.has(edge.source) || idSet.has(edge.target),
  );
  for (const edge of incidentEdges) {
    const i = graph.edges.indexOf(edge);
    if (i >= 0) graph.edges.splice(i, 1);
  }
  for (const n of removable) {
    selection.delete(n);
    const i = graph.nodes.indexOf(n);
    if (i >= 0) graph.nodes.splice(i, 1);
    unmount(n);
  }
  undo.push({ deleted: { nodes: removable, edges: incidentEdges } });
  redo.length = 0;
  prunePresentationFrames();
  preview();
  controls();
  return true;
}

function alignSelectedNodes(row) {
  if (
    !graph ||
    saving ||
    conflict ||
    drag ||
    editor ||
    historyScrub ||
    historyPending
  )
    return false;
  const targets = orderedSelectedNodes().filter((node) => !node.locked);
  if (!targets.length) return false;
  const group = snapshot(targets);
  if (row) {
    const avgCenterY =
      targets.reduce((sum, node) => sum + node.y + node.height / 2, 0) /
      targets.length;
    for (const node of targets) node.y = avgCenterY - node.height / 2;
  } else {
    const minX = Math.min(...targets.map((node) => node.x));
    for (const node of targets) node.x = minX;
  }
  if (!group.some(({ n, x, y }) => n.x !== x || n.y !== y)) return false;
  undo.push(group);
  redo.length = 0;
  for (const { n } of group) place(n);
  showGrips();
  preview();
  controls();
  return true;
}

function deleteSelectedEdge() {
  if (
    !selectedEdge ||
    !graph ||
    saving ||
    conflict ||
    drag ||
    editor ||
    historyScrub ||
    historyPending
  )
    return false;
  const { link } = selectedEdge;
  const index = graph.edges.indexOf(link);
  if (index < 0) return false;
  graph.edges.splice(index, 1);
  clearEdge();
  undo.push({ deleted: { nodes: [], edges: [link] } });
  redo.length = 0;
  prunePresentationFrames();
  preview();
  controls();
  return true;
}

function cycleSelectedEdgeRoute() {
  if (!selectedEdge || editingBlocked()) return false;
  const { link } = selectedEdge;
  const route = routeOf(link);
  const mode =
    typeof route.edge_type === "string"
      ? route.edge_type
      : Object.keys(route.edge_type ?? {})[0];
  const current =
    mode === "Straight"
      ? "Straight"
      : String(mode ?? "").endsWith("Step")
        ? "Elbow"
        : "Curve";
  const order = ["Straight", "Elbow", "Curve"];
  const next = order[(order.indexOf(current) + 1) % order.length];
  const nextType = graph.routes?.[next] ?? next;
  if (
    !route.waypoints?.length &&
    JSON.stringify(route.edge_type) === JSON.stringify(nextType)
  )
    return false;
  applyRoute(link, { edge_type: nextType, waypoints: [] });
  return true;
}

function toggleSelectedEdgeDashed() {
  if (!selectedEdge || editingBlocked()) return false;
  const { link } = selectedEdge;
  undo.push({ link, previous: { dashed: Boolean(link.dashed) } });
  redo.length = 0;
  link.dashed = !link.dashed;
  controls();
  preview();
  return true;
}

function toggleSelectedEdgeBend() {
  if (!selectedEdge || editingBlocked()) return false;
  const { link, center } = selectedEdge;
  if (!center) return false;
  const waypoints = link.waypoints?.length
    ? []
    : [{ x: center.x, y: center.y - graph.bendOffset / zoom }];
  applyRoute(link, { waypoints });
  return true;
}

function handleIdCompatible(node, role, handleId) {
  if (!node || handleId == null) return false;
  return namedHandles(node, role).some(
    ({ handle }) => String(handle.id) === String(handleId),
  );
}

function reverseSelectedEdge() {
  if (!selectedEdge || editingBlocked()) return false;
  const { link } = selectedEdge;
  const sourceNode =
    graph.nodes.find((node) => node.id === link.source) ?? null;
  const targetNode =
    graph.nodes.find((node) => node.id === link.target) ?? null;
  const previous = {
    source: link.source,
    target: link.target,
    source_handle: link.source_handle ?? null,
    target_handle: link.target_handle ?? null,
    source_cardinality: link.source_cardinality ?? null,
    target_cardinality: link.target_cardinality ?? null,
    waypoints: Array.isArray(link.waypoints)
      ? link.waypoints.map((point) => ({ ...point }))
      : link.waypoints,
    label_placement: link.label_placement ? { ...link.label_placement } : null,
    extra_labels: Array.isArray(link.extra_labels)
      ? link.extra_labels.map((label) => ({ ...label }))
      : [],
  };
  const oldSourceHandle = link.source_handle ?? null;
  const oldTargetHandle = link.target_handle ?? null;
  link.source = previous.target;
  link.target = previous.source;
  link.source_handle = handleIdCompatible(targetNode, "Source", oldTargetHandle)
    ? oldTargetHandle
    : null;
  link.target_handle = handleIdCompatible(sourceNode, "Target", oldSourceHandle)
    ? oldSourceHandle
    : null;
  link.source_cardinality = previous.target_cardinality ?? null;
  link.target_cardinality = previous.source_cardinality ?? null;
  if (Array.isArray(link.waypoints) && link.waypoints.length) {
    link.waypoints = link.waypoints
      .slice()
      .reverse()
      .map((point) => ({ ...point }));
  }
  if (link.label_placement) {
    const t = Number(link.label_placement.t ?? 0.5);
    link.label_placement = {
      ...link.label_placement,
      t: 1 - (Number.isFinite(t) ? t : 0.5),
    };
  }
  if (Array.isArray(link.extra_labels)) {
    link.extra_labels = link.extra_labels.map((label) => {
      const t = Number(label.t ?? 0.5);
      return {
        ...label,
        t: 1 - (Number.isFinite(t) ? t : 0.5),
      };
    });
  }
  undo.push({ link, previous });
  redo.length = 0;
  controls();
  preview();
  return true;
}

function stepRadialActive(delta) {
  if (!radialState) return;
  const dirs = radialEnabledDirs(radialState);
  if (!dirs.length) return;
  const current = dirs.indexOf(radialState.activeDir);
  const nextIndex =
    current < 0
      ? delta > 0
        ? 0
        : dirs.length - 1
      : (current + delta + dirs.length) % dirs.length;
  radialState.activeDir = dirs[nextIndex];
  updateRadialHighlight();
}

function executeRadialDigit(digit) {
  if (!radialState) return false;
  const enabled = radialEnabledDirs(radialState);
  const item = radialState.items.find(
    (entry) => entry.digit === digit && enabled.includes(entry.dir),
  );
  if (!item) return false;
  executeRadialItem(item, radialState);
  return true;
}

function runRadialAction(id, state) {
  if (!graph || saving || conflict) return;
  const targetNode =
    state?.targetNode ?? (selection.size === 1 ? [...selection][0] : null);
  const context = state?.context ?? "canvas";
  switch (id) {
    case "add-rectangle":
    case "add-diamond": {
      const kind = id === "add-diamond" ? "diamond" : "rectangle";
      if (!graph.shapes?.[kind] || !state?.flowPos) break;
      const width = 160;
      const height = 88;
      const n = shapeDraft(
        {
          x: state.flowPos.x - width / 2,
          y: state.flowPos.y - height / 2,
          width,
          height,
        },
        kind,
      );
      createShape(n, false);
      editLabel(n, false, true);
      break;
    }
    case "add-note":
      if (state?.flowPos) newNote(state.flowPos);
      break;
    case "add-frame":
      if (state?.flowPos) createFrame(state.flowPos);
      break;
    case "fit-view":
      fit();
      break;
    case "open-layout":
      setLayoutMenu(true);
      break;
    case "edit-label":
      if (context === "edge") editConnector("primary");
      else if (targetNode) editLabel(targetNode, false);
      break;
    case "duplicate":
      duplicateSelectedNodes();
      break;
    case "branch-right":
      if (targetNode) {
        if (!(selection.size === 1 && selection.has(targetNode)))
          select(targetNode, false);
        branch(directions.e, targetNode.kind);
      }
      break;
    case "cycle-shape":
      if (targetNode) {
        if (targetNode.kind === "Boundary") {
          toggleBoundaryCollapse(targetNode);
        } else if (isC4CardKind(targetNode.kind)) {
          if (targetNode.locked) {
            status("Layer is locked — unlock in Layers to edit");
          } else {
            if (!(selection.size === 1 && selection.has(targetNode)))
              select(targetNode, false);
            setRolePopover(true);
          }
        } else {
          if (!(selection.size === 1 && selection.has(targetNode)))
            select(targetNode, false);
          cycleShape(false);
        }
      }
      break;
    case "delete":
      if (context === "edge") deleteSelectedEdge();
      else deleteSelectedNodes();
      break;
    case "toggle-lock": {
      if (context === "edge") break;
      const targets =
        context === "node" && targetNode
          ? [targetNode]
          : orderedSelectedNodes();
      if (!targets.length) break;
      const lockAll = targets.some((node) => !node.locked);
      const title =
        targets.length === 1
          ? nodeTitle(targets[0]) || targets[0].id
          : `${targets.length} selected nodes`;
      applyLayerMutation(
        lockAll ? `Locked ${title}` : `Unlocked ${title}`,
        () => {
          for (const node of targets) node.locked = lockAll;
        },
      );
      break;
    }
    case "toggle-pin":
      toggleSelectedPinned();
      break;
    case "copy-style":
      copyStyle(false);
      break;
    case "align-row":
      alignSelectedNodes(true);
      break;
    case "align-left":
      alignSelectedNodes(false);
      break;
    case "add-label":
      addConnectorLabel();
      break;
    case "cycle-route":
      cycleSelectedEdgeRoute();
      break;
    case "toggle-dashed":
      toggleSelectedEdgeDashed();
      break;
    case "toggle-bend":
      toggleSelectedEdgeBend();
      break;
    case "reverse-edge":
      reverseSelectedEdge();
      break;
  }
}

function executeRadialItem(item, state = radialState) {
  if (!item || !state) return;
  if (!radialEnabledDirs(state).includes(item.dir)) return;
  const snapshotState = state;
  closeRadial(false);
  runRadialAction(item.id, snapshotState);
}

function cycleShape(backwards) {
  if (
    selection.size !== 1 ||
    tool !== "select" ||
    brushing ||
    conflict ||
    editor
  )
    return;
  const [n] = selection;
  if (n.locked) {
    status("Layer is locked — unlock in Layers to edit");
    return;
  }
  const cycle = graph.shapeCycle;
  const i = cycle?.indexOf(n.kind) ?? -1;
  if (i < 0 || !n.appearance) return;
  const group = snapshot([n]);
  n.kind = cycle[(i + (backwards ? -1 : 1) + cycle.length) % cycle.length];
  if (n.appearance.fill == null)
    n.appearance = { ...n.appearance, fill: n.resolved.fill };
  record(group);
  preview();
}

async function branch(direction, kind) {
  const source = branchSource();
  if (
    !source ||
    conflict ||
    saving ||
    drag ||
    editor ||
    brushing ||
    tool !== "select"
  )
    return;
  if (source.locked) {
    status("Layer is locked — unlock in Layers to edit");
    return;
  }
  const n = {
    ...source,
    kind: kind ?? source.kind,
    id: `web-${crypto.randomUUID()}`,
    label: "",
    preview: undefined,
  };
  if (kind && source.appearance.fill == null) {
    const defaults = graph.shapes[kind].resolved;
    n.resolved = {
      ...source.resolved,
      fill: defaults.fill,
      stroke: source.appearance.stroke ?? defaults.stroke,
    };
  }
  const edge = {
    id: `arrow-${crypto.randomUUID()}`,
    source: source.id,
    target: n.id,
  };
  const edits = changes();
  edits.add_nodes.push(nodeDraft(n));
  edits.add_edges.push({ ...edge, direction });
  const controller = new AbortController();
  pending?.abort();
  drag = { request: controller };
  controls("Adding step…");
  try {
    const result = await request(
      "/api/preview",
      "POST",
      edits,
      controller.signal,
    );
    if (drag?.request !== controller) return;
    drag = null;
    Object.assign(n, result.bounds[n.id]);
    n.symbol = result.symbols[n.id];
    graph.nodes.push(n);
    graph.edges.push(edge);
    mount(n);
    applyTrunksResult(result);
    connections(result.connections);
    renderNodes(result);
    undo.push({ created: n, edge });
    redo.length = 0;
    reveal(n);
    select(n);
    editLabel(n, false, true);
  } catch (e) {
    if (drag?.request === controller) {
      drag = null;
      controls(e.message);
    }
  }
}

function clearEdge() {
  picking?.abort();
  picking = null;
  if (!selectedEdge) return;
  selectedEdge = null;
  connections(plainLines);
}

async function pickAt(e, edit = false) {
  clearEdge();
  const point = worldPoint(e);
  if (!graph.edges.length) return edit && newNote(point);
  const controller = new AbortController();
  picking = controller;
  try {
    const result = await request(
      "/api/preview",
      "POST",
      { ...changes(), pick_edge: { point, zoom } },
      controller.signal,
    );
    if (picking !== controller) return;
    picking = null;
    applyTrunksResult(result);
    const { edge, labelTarget } = result;
    if (!edge) return edit && newNote(point);
    const link = graph.edges.find((item) => item.id === edge.id);
    selectedEdge = {
      link,
      center: edge.center,
      endpoints: edge.endpoints,
      labels: Array.isArray(edge.labels) ? edge.labels : [],
    };
    if (previewing) generation++;
    connections(plainLines, edge);
    controls();
    if (edit) editConnector(labelTarget || "primary");
  } catch (error) {
    if (picking === controller) {
      picking = null;
      controls(error.message);
    }
  }
}

function editConnector(target = "primary", anchor = null) {
  if (!selectedEdge || editingBlocked()) return;
  const { link, center } = selectedEdge;
  const item = selectedEdge.labels?.find((label) => label.id === target);
  const extra =
    target === "primary"
      ? null
      : (link.extra_labels ?? []).find((label) => label.id === target);
  if (target !== "primary" && !extra) return;
  const point = anchor ?? (item ? { x: item.x, y: item.y } : center);
  const box = canvas.getBoundingClientRect();
  openEditor({
    value:
      target === "primary"
        ? (link.label ?? item?.text ?? "")
        : (extra?.text ?? item?.text ?? ""),
    name: "Connector label",
    placeholder: "Label this connector",
    box: {
      x: box.x + tx + point.x * zoom,
      y: box.y + ty + point.y * zoom,
      width: 0,
      height: 0,
    },
    finish(text, focus) {
      if (focus) canvas.focus({ preventScroll: true });
      if (text !== null) {
        const trimmed = text.trim();
        const previous = labelStateOf(link);
        let changed = false;
        if (target === "primary") {
          const nextLabel = trimmed || null;
          if (
            nextLabel !== (link.label ?? null) ||
            (!nextLabel && link.label_placement)
          ) {
            link.label = nextLabel;
            if (!nextLabel) link.label_placement = null;
            changed = true;
          }
        } else {
          const extras = (link.extra_labels ?? []).map((label) => ({
            ...label,
          }));
          const index = extras.findIndex((label) => label.id === target);
          if (index >= 0) {
            if (trimmed) {
              if (extras[index].text !== trimmed) {
                extras[index].text = trimmed;
                link.extra_labels = extras;
                changed = true;
              }
            } else {
              extras.splice(index, 1);
              link.extra_labels = extras;
              changed = true;
            }
          }
        }
        if (changed) {
          undo.push({ link, previous });
          redo.length = 0;
          preview();
        }
      }
      controls();
    },
  });
}

function nextEdgeLabelT(link) {
  const slots = [0.22, 0.78, 0.36, 0.64, 0.5];
  const used = [];
  if (link.label) used.push(Number(link.label_placement?.t ?? 0.5));
  for (const label of link.extra_labels ?? [])
    used.push(Number(label.t ?? 0.5));
  for (const slot of slots) {
    if (used.every((t) => Math.abs(slot - t) >= 0.1)) return slot;
  }
  let best = slots[0];
  let bestGap = -1;
  for (const slot of slots) {
    const gap = used.length
      ? Math.min(...used.map((t) => Math.abs(slot - t)))
      : Infinity;
    if (gap > bestGap) {
      best = slot;
      bestGap = gap;
    }
  }
  return best;
}

function routePointAt(link, t) {
  const ends = selectedEdge?.endpoints;
  if (!ends?.source || !ends?.target)
    return selectedEdge?.center ? { ...selectedEdge.center } : { x: 0, y: 0 };
  const points = [ends.source, ...(link.waypoints ?? []), ends.target];
  const segments = [];
  let total = 0;
  for (let index = 1; index < points.length; index++) {
    const a = points[index - 1];
    const b = points[index];
    if (!a || !b) continue;
    const length = Math.hypot(b.x - a.x, b.y - a.y);
    if (length <= 0) continue;
    segments.push({ a, b, length });
    total += length;
  }
  if (!total) return { x: points[0].x, y: points[0].y };
  let remaining = total * Math.max(0, Math.min(1, t));
  for (const segment of segments) {
    if (remaining <= segment.length) {
      const f = remaining / segment.length;
      return {
        x: segment.a.x + (segment.b.x - segment.a.x) * f,
        y: segment.a.y + (segment.b.y - segment.a.y) * f,
      };
    }
    remaining -= segment.length;
  }
  const last = segments[segments.length - 1];
  return { x: last.b.x, y: last.b.y };
}

function addConnectorLabel() {
  if (!selectedEdge || editingBlocked()) return;
  const { link } = selectedEdge;
  if (!link.label) return editConnector("primary");
  const extras = link.extra_labels ?? [];
  const maxExtra = graph.maxExtraLabels ?? 5;
  if (extras.length >= maxExtra) return;
  const t = nextEdgeLabelT(link);
  const used = new Set(extras.map((label) => label.id));
  let index = 1;
  while (used.has(`lbl-${index}`)) index++;
  const id = `lbl-${index}`;
  const previous = labelStateOf(link);
  const point = routePointAt(link, t);
  const box = canvas.getBoundingClientRect();
  openEditor({
    value: "",
    name: "Connector label",
    placeholder: "Label this connector",
    box: {
      x: box.x + tx + point.x * zoom,
      y: box.y + ty + point.y * zoom,
      width: 0,
      height: 0,
    },
    finish(text, focus) {
      if (focus) canvas.focus({ preventScroll: true });
      const trimmed = text === null ? "" : text.trim();
      if (trimmed) {
        link.extra_labels = [
          ...(link.extra_labels ?? []).map((label) => ({ ...label })),
          { id, text: trimmed, t, offset_x: 0, offset_y: 0 },
        ];
        undo.push({ link, previous });
        redo.length = 0;
        preview();
      }
      controls();
    },
  });
}

function editingBlocked() {
  return editor || saving || drag || conflict || historyScrub || historyPending;
}
$("edge-label").onclick = () => editConnector("primary");
$("add-edge-label").onclick = addConnectorLabel;
$("edge-labels").ondblclick = (e) => {
  const button = e.target.closest?.("button[data-edge-label]");
  if (!button) return;
  e.stopPropagation();
  editConnector(button.dataset.edgeLabel);
};
$("dashed").onclick = () => {
  if (!selectedEdge || editingBlocked()) return;
  const { link } = selectedEdge;
  undo.push({ link, previous: { dashed: Boolean(link.dashed) } });
  redo.length = 0;
  link.dashed = !link.dashed;
  controls();
  preview();
};
$("marker-start").onclick = () => {
  if (!selectedEdge || editingBlocked()) return;
  const { link } = selectedEdge;
  const current = link.marker_start ?? "None";
  undo.push({ link, previous: { marker_start: current } });
  redo.length = 0;
  link.marker_start = nextMarker(current);
  controls();
  preview();
};
$("arrowhead").onclick = () => {
  if (!selectedEdge || editingBlocked()) return;
  const { link } = selectedEdge;
  const current = link.marker_end ?? graph.arrowHead;
  undo.push({ link, previous: { marker_end: current } });
  redo.length = 0;
  link.marker_end = nextMarker(current);
  controls();
  preview();
};
$("source-cardinality").onclick = () =>
  cycleEdgeCardinality("source_cardinality");
$("target-cardinality").onclick = () =>
  cycleEdgeCardinality("target_cardinality");
$("source-port").onclick = () => cycleEdgePort("source_handle", "Source");
$("target-port").onclick = () => cycleEdgePort("target_handle", "Target");
const routes = [...$("route").querySelectorAll("[data-route]")];
function applyRoute(link, next) {
  if (next.waypoints.some((p) => Math.abs(p.x) > 1e6 || Math.abs(p.y) > 1e6))
    return;
  undo.push({ link, previous: routeOf(link) });
  redo.length = 0;
  Object.assign(link, next);
  controls();
  preview();
}
for (const button of routes)
  button.onclick = () => {
    if (!selectedEdge || editingBlocked()) return;
    const { link } = selectedEdge;
    const previous = routeOf(link);
    const edge_type = graph.routes[button.dataset.route];
    if (
      !previous.waypoints.length &&
      JSON.stringify(previous.edge_type) === JSON.stringify(edge_type)
    )
      return;
    applyRoute(link, { edge_type, waypoints: [] });
    if (!button.matches(":focus-visible"))
      canvas.focus({ preventScroll: true });
  };

$("bend").onclick = () => {
  if (!selectedEdge || editingBlocked()) return;
  const { link, center } = selectedEdge;
  const waypoints = link.waypoints?.length
    ? []
    : [{ x: center.x, y: center.y - graph.bendOffset / zoom }];
  applyRoute(link, { waypoints });
};

function showLabels() {
  const container = $("edge-labels");
  const labels = selectedEdge?.labels ?? [];
  const hidden =
    !selectedEdge ||
    !labels.length ||
    !!editor ||
    saving ||
    conflict ||
    !!drag?.probe;
  container.hidden = hidden;
  if (hidden) {
    if (container.childElementCount) container.replaceChildren();
    return;
  }
  const ids = new Set(labels.map((label) => label.id));
  const scale = Math.min(1.25, Math.max(0.75, zoom));
  for (const child of [...container.children]) {
    if (!ids.has(child.dataset.edgeLabel)) child.remove();
  }
  for (const label of labels) {
    let button = [...container.children].find(
      (child) => child.dataset.edgeLabel === label.id,
    );
    if (!button) {
      button = document.createElement("button");
      button.type = "button";
      button.dataset.edgeLabel = label.id;
      container.append(button);
    }
    const text = label.text ?? "";
    button.setAttribute(
      "aria-label",
      `Move or double-click to edit label: ${text}`,
    );
    button.title =
      "Drag to move label · Double-click to edit · Arrow keys to nudge";
    button.style.width = `${Math.max(36, text.length * 7.6 + 22) * scale}px`;
    const dragging = drag?.edgeLabel === label.id && drag.moved;
    button.classList.toggle("dragging", Boolean(dragging));
    if (!dragging) {
      button.style.left = `${tx + label.x * zoom}px`;
      button.style.top = `${ty + label.y * zoom}px`;
    }
  }
}

function showBends() {
  showLabels();
  const ends = selectedEdge?.endpoints;
  $("endpoints").hidden = !ends || !!editor || saving || conflict || !!drag;
  if (ends)
    for (const grip of $("endpoints").children) {
      const p = ends[grip.dataset.endpoint];
      grip.style.left = `${tx + p.x * zoom}px`;
      grip.style.top = `${ty + p.y * zoom}px`;
    }
  const container = $("bends");
  const points = selectedEdge?.link.waypoints ?? [];
  container.hidden = !!editor || saving || conflict || !!drag?.probe;
  if (container.childElementCount !== points.length) {
    container.replaceChildren();
    points.forEach((_, index) => {
      const grip = document.createElement("button");
      grip.dataset.bend = index;
      grip.setAttribute("aria-label", `Bend ${index + 1}`);
      grip.title = "Drag to move bend · Arrow keys to nudge";
      container.append(grip);
    });
  }
  points.forEach((p, i) => {
    const { center, link } = selectedEdge;
    const nearLabel =
      link.label &&
      Math.abs(p.y - center.y) * zoom < 12 + 9 * zoom &&
      Math.abs(p.x - center.x) * zoom < 12 + link.label.length * 4 * zoom;
    // Keep the handle clear of the label. Freeze its offset during a drag
    // so that a moving label cannot pull the handle away from the pointer.
    const lift =
      drag?.bend === i
        ? drag.lift
        : nearLabel
          ? Math.max(0, 14 + (p.y - center.y + 8) * zoom)
          : 0;
    const grip = container.children[i];
    grip.style.setProperty("--lift", `${lift}px`);
    grip.style.left = `${tx + p.x * zoom}px`;
    grip.style.top = `${ty + p.y * zoom - lift}px`;
  });
}

function moveBend(e) {
  const { link, previous, bend, x, y } = drag;
  const origin = previous.waypoints[bend];
  const point = {
    x: origin.x + (e.clientX - x) / zoom,
    y: origin.y + (e.clientY - y) / zoom,
  };
  if (Math.abs(point.x) > 1e6 || Math.abs(point.y) > 1e6) return;
  link.waypoints = previous.waypoints.with(bend, point);
  showBends();
  preview();
}

function previewWithLabelDrag(edge, target, point) {
  if (!drag?.edgeLabel) return;
  drag.labelDrag = { edge, target, point };
  preview();
}

function moveEdgeLabel(e) {
  if (!drag?.edgeLabel) return;
  const dx = e.clientX - drag.x;
  const dy = e.clientY - drag.y;
  if (!drag.moved) {
    if (Math.hypot(dx, dy) <= 3) return;
    drag.moved = true;
    drag.capture?.classList.add("dragging");
  }
  const point = {
    x: drag.origin.x + dx / zoom,
    y: drag.origin.y + dy / zoom,
  };
  if (drag.capture) {
    drag.capture.style.left = `${tx + point.x * zoom}px`;
    drag.capture.style.top = `${ty + point.y * zoom}px`;
  }
  previewWithLabelDrag(drag.link.id, drag.edgeLabel, point);
}

function applyLabelPlacement(link, target, placement) {
  const next = layoutPlacement(placement);
  if (!next) return false;
  if (target === "primary") {
    link.label_placement = next;
    return true;
  }
  let found = false;
  link.extra_labels = (link.extra_labels ?? []).map((label) => {
    if (label.id !== target) return { ...label };
    found = true;
    return { ...label, ...next };
  });
  return found;
}

function normalizeTrunks(list) {
  if (!Array.isArray(list)) return [];
  return [
    ...new Set(list.filter((id) => typeof id === "string" && id.length > 0)),
  ].sort();
}

function trunksEqual(a, b) {
  const left = normalizeTrunks(a);
  const right = normalizeTrunks(b);
  return (
    left.length === right.length &&
    left.every((id, index) => id === right[index])
  );
}

function trunkForEdge(edgeId) {
  if (!edgeId) return null;
  return (
    trunks.find(
      (trunk) =>
        trunk && Array.isArray(trunk.edgeIds) && trunk.edgeIds.includes(edgeId),
    ) ?? null
  );
}

function cloneTrunks(list) {
  if (!Array.isArray(list)) return [];
  return list
    .filter((trunk) => trunk && trunk.id != null)
    .map((trunk) => ({
      ...trunk,
      edgeIds: Array.isArray(trunk.edgeIds) ? [...trunk.edgeIds] : [],
      badge: trunk.badge
        ? { x: trunk.badge.x, y: trunk.badge.y }
        : { x: 0, y: 0 },
    }));
}

function applyExpandedTrunks(next) {
  expandedTrunks = normalizeTrunks(next);
  for (const trunk of trunks) {
    if (!trunk || trunk.id == null) continue;
    trunk.expanded = expandedTrunks.includes(String(trunk.id));
  }
  if (selectedEdge) {
    const trunk = trunkForEdge(selectedEdge.link.id);
    if (trunk && !trunk.expanded) clearEdge();
  }
}

function showTrunks() {
  if (!trunks.length) {
    trunksLayer.hidden = true;
    if (trunksLayer.childElementCount) trunksLayer.replaceChildren();
    return;
  }
  trunksLayer.hidden = false;
  const editing = Boolean(editingBlocked());
  const searching = Boolean(
    searchState.open && searchState.query.trim() && searchHighlight.active,
  );
  const existing = new Map();
  for (const child of trunksLayer.children)
    existing.set(child.dataset.trunkId, child);
  const wanted = new Set();
  for (const trunk of trunks) {
    if (!trunk || trunk.id == null) continue;
    const id = String(trunk.id);
    wanted.add(id);
    let button = existing.get(id);
    if (!button) {
      button = document.createElement("button");
      button.type = "button";
      button.className = "trunk-pill";
      button.dataset.trunkId = id;
      button.addEventListener("pointerdown", (e) => e.stopPropagation());
      button.addEventListener("click", (e) => {
        e.stopPropagation();
        toggleTrunk(id);
      });
      trunksLayer.append(button);
    }
    const expanded = Boolean(trunk.expanded);
    const badge = trunk.badge ?? { x: 0, y: 0 };
    button.style.left = `${tx + badge.x * zoom}px`;
    button.style.top = `${ty + badge.y * zoom}px`;
    button.textContent = `${trunk.count} links ${expanded ? "▾" : "▸"}`;
    button.classList.toggle("expanded", expanded);
    button.classList.remove("search-dim", "search-match", "search-active");
    if (searching && !expanded) {
      const edgeIds = Array.isArray(trunk.edgeIds) ? trunk.edgeIds : [];
      const activeEdgeId = searchHighlight.activeEdgeId;
      const matched = searchHighlight.matchedEdgeIds;
      if (activeEdgeId && edgeIds.includes(activeEdgeId))
        button.classList.add("search-active");
      else if (edgeIds.some((edgeId) => matched.has(edgeId)))
        button.classList.add("search-match");
      else button.classList.add("search-dim");
    }
    button.setAttribute("aria-expanded", expanded ? "true" : "false");
    button.setAttribute(
      "aria-label",
      `${expanded ? "Collapse" : "Expand"} ${trunk.count} shared links`,
    );
    button.title = expanded ? "Collapse shared trunk" : "Expand shared trunk";
    button.disabled = editing;
  }
  for (const [id, child] of existing) if (!wanted.has(id)) child.remove();
}

function toggleTrunk(trunkId) {
  if (editingBlocked()) return;
  const id = String(trunkId);
  const previous = [...expandedTrunks];
  const next = normalizeTrunks(
    previous.includes(id)
      ? previous.filter((value) => value !== id)
      : [...previous, id],
  );
  if (trunksEqual(previous, next)) return;
  undo.push({ trunks: previous });
  redo.length = 0;
  applyExpandedTrunks(next);
  showTrunks();
  showRoute();
  controls();
  preview();
}

function applyTrunksResult(result) {
  if (!Array.isArray(result?.trunks)) return false;
  trunks = cloneTrunks(result.trunks);
  showTrunks();
  showRoute();
  return true;
}

function layoutPresets() {
  return graph &&
    Array.isArray(graph.layoutPresets) &&
    graph.layoutPresets.length
    ? graph.layoutPresets
    : DEFAULT_LAYOUT_PRESETS;
}

function captureLayoutSnapshot() {
  return (graph?.nodes ?? []).map((n) => ({
    n,
    x: n.x,
    y: n.y,
    width: n.width,
    height: n.height,
    symbol: n.symbol,
    preview: n.preview,
  }));
}

function restoreLayoutSnapshot(snap) {
  if (!Array.isArray(snap)) return;
  for (const item of snap) {
    const n = item.n;
    if (!n) continue;
    n.x = item.x;
    n.y = item.y;
    n.width = item.width;
    n.height = item.height;
    n.symbol = item.symbol;
    n.preview = item.preview;
    const button = buttons.get(n.id);
    if (!button) continue;
    button.style.width = `${n.width}px`;
    button.style.height = `${n.height}px`;
    place(n);
    if (typeof item.symbol === "string" && button._symbolRaw !== item.symbol) {
      setNodeSymbol(button, n, item.symbol);
    }
  }
  refreshBoundarySymbols();
  showGrips();
  renderMinimap();
}

function layoutBaselinePos(node) {
  const item = layoutPreview?.baseline?.find((entry) => entry.n === node);
  return item ? { x: item.x, y: item.y } : { x: node.x, y: node.y };
}

const OPPOSITE_CONSTRAINT_KINDS = {
  left_of: "right_of",
  right_of: "left_of",
  above: "below",
  below: "above",
};

function nextConstraintId() {
  const ids = new Set(layoutConstraints.map((c) => c.id));
  let n = 1;
  while (ids.has(`lc-${n}`)) n++;
  return `lc-${n}`;
}

function addConstraint(kind) {
  if (!graph || editingBlocked()) return;
  const ordered = orderedSelectedNodes();
  if (ordered.length !== 2) return;
  const [subject, anchor] = ordered;
  let offset;
  if (kind === "relative_offset") {
    const subjectPos = layoutBaselinePos(subject);
    const anchorPos = layoutBaselinePos(anchor);
    offset = {
      x: subjectPos.x - anchorPos.x,
      y: subjectPos.y - anchorPos.y,
    };
  }
  const previous = cloneConstraints(layoutConstraints);
  const exactIndex = layoutConstraints.findIndex(
    (c) =>
      c.subject === subject.id && c.anchor === anchor.id && c.kind === kind,
  );
  if (exactIndex >= 0) {
    if (!offset) {
      renderLayoutMenu();
      return;
    }
    const existing = layoutConstraints[exactIndex];
    if (
      existing.offset &&
      existing.offset.x === offset.x &&
      existing.offset.y === offset.y
    ) {
      renderLayoutMenu();
      return;
    }
    layoutConstraints[exactIndex] = { ...existing, offset };
  } else {
    const opposite = OPPOSITE_CONSTRAINT_KINDS[kind];
    if (opposite) {
      layoutConstraints = layoutConstraints.filter((c) => {
        const samePair =
          (c.subject === subject.id && c.anchor === anchor.id) ||
          (c.subject === anchor.id && c.anchor === subject.id);
        return !(samePair && (c.kind === kind || c.kind === opposite));
      });
    }
    layoutConstraints.push({
      id: nextConstraintId(),
      subject: subject.id,
      anchor: anchor.id,
      kind,
      ...(offset ? { offset } : {}),
    });
  }
  if (constraintsEqual(previous, layoutConstraints)) return;
  undo.push({ constraints: previous });
  redo.length = 0;
  if (layoutPreview) layoutPreview.baselineDirty = dirty(changes());
  renderLayoutMenu();
  controls();
  if (layoutPreview) previewLayoutPreset(layoutPreview.preset);
}

function removeConstraint(id) {
  if (!graph || editingBlocked()) return;
  const index = layoutConstraints.findIndex((c) => c.id === id);
  if (index < 0) return;
  const previous = cloneConstraints(layoutConstraints);
  layoutConstraints.splice(index, 1);
  undo.push({ constraints: previous });
  redo.length = 0;
  if (layoutPreview) layoutPreview.baselineDirty = dirty(changes());
  renderLayoutMenu();
  controls();
  if (layoutPreview) previewLayoutPreset(layoutPreview.preset);
}

function renderLayoutMenu() {
  if (!layoutList) return;
  const active = layoutPreview?.preset ?? null;
  layoutList.replaceChildren();
  for (const preset of layoutPresets()) {
    const button = document.createElement("button");
    button.type = "button";
    button.dataset.layoutPreset = preset.id;
    button.setAttribute("aria-pressed", String(preset.id === active));
    const title = document.createElement("span");
    title.className = "layout-title";
    title.textContent = preset.label ?? preset.id;
    const summary = document.createElement("span");
    summary.className = "layout-summary";
    summary.textContent = preset.summary ?? "";
    button.append(title, summary);
    button.onclick = () => previewLayoutPreset(preset.id);
    layoutList.append(button);
  }
  const ordered = orderedSelectedNodes();
  const pinTargets = ordered.filter((n) => !n.locked);
  if (layoutPinBtn) {
    layoutPinBtn.hidden = pinTargets.length === 0;
    if (pinTargets.length) {
      const allPinned = pinTargets.every((n) => Boolean(n.pinned));
      const action = allPinned ? "Unpin" : "Pin";
      layoutPinBtn.textContent =
        pinTargets.length === 1 ? action : `${action} (${pinTargets.length})`;
      layoutPinBtn.setAttribute("aria-pressed", String(allPinned));
      layoutPinBtn.title =
        pinTargets.length === 1
          ? `${action} ${firstLine(pinTargets[0].label) || pinTargets[0].id} (Shift+P)`
          : `${action} ${pinTargets.length} selected nodes (Shift+P)`;
    } else {
      layoutPinBtn.textContent = "Pin";
      layoutPinBtn.setAttribute("aria-pressed", "false");
      layoutPinBtn.removeAttribute("title");
    }
  }
  const canConstrain = selection.size === 2 && ordered.length === 2;
  if (layoutRuleActions) {
    layoutRuleActions.hidden = !canConstrain;
    if (canConstrain) {
      const [subject, anchor] = ordered;
      const subjectTitle = firstLine(subject.label) || subject.id;
      const anchorTitle = firstLine(anchor.label) || anchor.id;
      for (const button of layoutRuleActions.querySelectorAll(
        "button[data-constraint-kind]",
      )) {
        const kind = button.dataset.constraintKind;
        const label = CONSTRAINT_SHORT_LABELS[kind] ?? kind;
        button.title = `${subjectTitle} ${label.toLowerCase()} ${anchorTitle}`;
        button.onclick = () => addConstraint(kind);
      }
    }
  }
  if (layoutConstraintsList) {
    layoutConstraintsList.replaceChildren();
    const nodes = new Map((graph?.nodes ?? []).map((n) => [n.id, n]));
    const titleFor = (id) => {
      const node = nodes.get(id);
      return firstLine(node?.label) || node?.id || id;
    };
    for (const constraint of layoutConstraints) {
      const row = document.createElement("div");
      row.className = "constraint-row";
      row.dataset.id = constraint.id;
      const text = document.createElement("span");
      text.className = "constraint-text";
      text.textContent = `${titleFor(constraint.subject)} ${CONSTRAINT_SHORT_LABELS[constraint.kind] ?? constraint.kind} ${titleFor(constraint.anchor)}`;
      text.title = text.textContent;
      const remove = document.createElement("button");
      remove.type = "button";
      remove.className = "constraint-remove";
      remove.setAttribute("aria-label", `Remove rule: ${text.textContent}`);
      remove.title = "Remove rule";
      remove.textContent = "×";
      remove.onclick = (e) => {
        e.stopPropagation();
        removeConstraint(constraint.id);
      };
      row.append(text, remove);
      layoutConstraintsList.append(row);
    }
  }
  if (layoutPreview) {
    const moved = layoutPreview.movedCount ?? 0;
    const pinned = layoutPreview.pinnedCount ?? 0;
    const constraintsApplied = layoutPreview.constraintsApplied ?? 0;
    layoutBadge.hidden = false;
    layoutBadge.textContent = `${moved} moved`;
    const parts = [`Previewing ${layoutPreview.label} · ${moved} moved`];
    if (pinned > 0) parts.push(`${pinned} pinned`);
    if (constraintsApplied > 0)
      parts.push(
        `${constraintsApplied} rule${constraintsApplied === 1 ? "" : "s"}`,
      );
    layoutNote.textContent = parts.join(" · ");
  } else {
    layoutBadge.hidden = true;
    layoutBadge.textContent = "";
    layoutNote.textContent = layoutPending
      ? "Calculating layout…"
      : "Choose a layout to preview live";
  }
  layoutApply.disabled = !layoutPreview || layoutPending || editingBlocked();
}

function setLayoutMenu(open) {
  if (!open) {
    if (layoutPreview || layoutPending) {
      cancelLayoutPreview();
      return;
    }
    layoutOpen = false;
    layoutMenu.hidden = true;
    layoutBtn.setAttribute("aria-expanded", "false");
    return;
  }
  if (graph?.board !== "architecture") return;
  setHistoryMenu(false);
  setPaperMenu(false);
  setStyleMenu(false);
  setViewsMenu(false);
  if (presentOpen) setPresentMenu(false);
  if (pagesOpen) setPagesMenu(false);
  if (linkPagePopoverOpen) setLinkPagePopover(false);
  if (layersState.open) setLayersPanel(false);
  if (portsPopoverOpen) setPortsPopover(false);
  closeComponentPopover();
  if (componentsOpen) setComponentsMenu(false);
  closeSlash(false);
  layoutOpen = true;
  layoutMenu.hidden = false;
  layoutBtn.setAttribute("aria-expanded", "true");
  renderLayoutMenu();
}

async function previewLayoutPreset(presetId) {
  if (editingBlocked() || saving || drag || conflict) return;
  if (graph?.board !== "architecture") return;
  const presetInfo = layoutPresets().find((p) => p.id === presetId) ?? {
    id: presetId,
    label: presetId,
  };
  clearEdge();
  let baseline, baselineLines, baselineTrunks, baselineViewport, baselineDirty;
  let baselinePinDirty = false;
  if (!layoutPreview) {
    baseline = captureLayoutSnapshot();
    baselineDirty = dirty(changes());
    baselineLines = plainLines;
    baselineTrunks = cloneTrunks(trunks);
    baselineViewport = { x: tx, y: ty, zoom };
    baselinePinDirty = false;
  } else {
    baseline = layoutPreview.baseline;
    baselineLines = layoutPreview.baselineLines;
    baselineTrunks = layoutPreview.baselineTrunks;
    baselineViewport = layoutPreview.baselineViewport;
    baselineDirty = layoutPreview.baselineDirty;
    baselinePinDirty = Boolean(layoutPreview.pinDirty);
    restoreLayoutSnapshot(baseline);
  }
  layoutPreviewAbort?.abort();
  const controller = new AbortController();
  layoutPreviewAbort = controller;
  layoutPending = true;
  layoutBtn.setAttribute("aria-busy", "true");
  renderLayoutMenu();
  status(`Previewing ${presetInfo.label ?? presetId}…`);
  try {
    const result = await request(
      "/api/preview",
      "POST",
      { ...changes(), layout_preview: { preset: presetId } },
      controller.signal,
    );
    if (controller.signal.aborted) return;
    const layout = result?.layoutPreview;
    if (!layout) {
      layoutPreviewAbort = null;
      layoutPending = false;
      layoutBtn.removeAttribute("aria-busy");
      if (layoutPreview) cancelLayoutPreview();
      else {
        renderLayoutMenu();
        controls("Layout preview unavailable");
      }
      return;
    }
    const positions = layout.positions ?? {};
    const sizes = layout.sizes ?? {};
    for (const n of graph.nodes) {
      const pos = positions[n.id];
      if (pos && Number.isFinite(pos.x) && Number.isFinite(pos.y)) {
        n.x = pos.x;
        n.y = pos.y;
      }
      const size = sizes[n.id];
      if (Array.isArray(size) && size.length >= 2) {
        n.width = size[0];
        n.height = size[1];
      }
      const button = buttons.get(n.id);
      if (button) {
        button.style.width = `${n.width}px`;
        button.style.height = `${n.height}px`;
        place(n);
      }
    }
    layoutPreview = {
      preset: presetId,
      label: presetInfo.label ?? presetId,
      baseline,
      baselineLines,
      baselineTrunks,
      baselineViewport,
      baselineDirty,
      movedCount: layout.movedCount ?? 0,
      pinnedCount: layout.pinnedCount ?? 0,
      constraintsApplied: Number(layout.constraintsApplied ?? 0) || 0,
      pinDirty: baselinePinDirty,
    };
    layoutPreviewAbort = null;
    layoutPending = false;
    layoutBtn.removeAttribute("aria-busy");
    renderNodes(result, true);
    if (layoutPreview.pinDirty) {
      let stale = false;
      for (const item of layoutPreview.baseline ?? []) {
        const n = item.n;
        const svg = result.symbols?.[n.id];
        if (
          typeof svg === "string" &&
          Object.hasOwn(result.symbols, n.id) &&
          n.width === item.width &&
          n.height === item.height
        ) {
          item.symbol = svg;
          item.preview = n.preview;
        } else if (n.pinned) {
          stale = true;
        }
      }
      layoutPreview.pinDirty = stale;
    }
    if (result.connections) connections(result.connections, null);
    applyTrunksResult(result);
    renderLayoutMenu();
    renderMinimap();
    showGrips();
    fit();
    controls();
  } catch (e) {
    if (controller.signal.aborted || e.name === "AbortError") return;
    if (layoutPreviewAbort !== controller) return;
    layoutPreviewAbort = null;
    layoutPending = false;
    layoutBtn.removeAttribute("aria-busy");
    if (layoutPreview) cancelLayoutPreview();
    else renderLayoutMenu();
    controls(e.message);
  }
}

function cancelLayoutPreview() {
  layoutPreviewAbort?.abort();
  layoutPreviewAbort = null;
  layoutPending = false;
  if (layoutBtn) layoutBtn.removeAttribute("aria-busy");
  let refreshPreview = false;
  if (layoutPreview) {
    const prev = layoutPreview;
    refreshPreview = Boolean(prev.pinDirty);
    layoutPreview = null;
    restoreLayoutSnapshot(prev.baseline);
    connections(prev.baselineLines, null);
    trunks = cloneTrunks(prev.baselineTrunks);
    showTrunks();
    showRoute();
    animateViewportTo(prev.baselineViewport);
    showGrips();
    renderMinimap();
  }
  layoutOpen = false;
  layoutMenu.hidden = true;
  layoutBtn.setAttribute("aria-expanded", "false");
  renderLayoutMenu();
  controls();
  if (refreshPreview) preview();
}

function applyLayoutPreview() {
  if (!layoutPreview || layoutPending || editingBlocked()) return;
  const prev = layoutPreview;
  layoutPreview = null;
  layoutPreviewAbort?.abort();
  layoutPreviewAbort = null;
  undo.push({ layout: prev.baseline });
  redo.length = 0;
  layoutOpen = false;
  layoutMenu.hidden = true;
  layoutBtn.setAttribute("aria-expanded", "false");
  renderLayoutMenu();
  showGrips();
  renderMinimap();
  controls();
  preview();
  syncSearchAfterChange();
}

function showRoute() {
  showBends();
  const trunk = selectedEdge ? trunkForEdge(selectedEdge.link.id) : null;
  if (trunk) {
    trunkToggleButton.hidden = false;
    trunkToggleButton.textContent = trunk.expanded
      ? "Collapse trunk"
      : `Expand (${trunk.count})`;
    trunkToggleButton.setAttribute(
      "aria-expanded",
      trunk.expanded ? "true" : "false",
    );
    trunkToggleButton.onclick = () => toggleTrunk(trunk.id);
    trunkToggleButton.disabled = saving || conflict;
  } else {
    trunkToggleButton.hidden = true;
    trunkToggleButton.onclick = null;
    trunkToggleButton.disabled = false;
  }
  $("route").hidden = !selectedEdge || !!editor;
  if ($("route").hidden) return;
  const { edge_type, waypoints } = routeOf(selectedEdge.link);
  const mode =
    typeof edge_type === "string" ? edge_type : Object.keys(edge_type)[0];
  const current =
    mode === "Straight"
      ? "Straight"
      : mode.endsWith("Step")
        ? "Elbow"
        : "Curve";
  $("edge-label").disabled = saving || conflict;
  const maxExtra = graph.maxExtraLabels ?? 5;
  const extraCount = (selectedEdge.link.extra_labels ?? []).length;
  $("add-edge-label").disabled = saving || conflict || extraCount >= maxExtra;
  const dashedButton = $("dashed");
  const isDashed = Boolean(selectedEdge.link.dashed);
  dashedButton.disabled = saving || conflict;
  dashedButton.setAttribute("aria-pressed", String(isDashed));
  dashedButton.title = isDashed ? "Use solid line" : "Use dashed line";
  const startButton = $("marker-start");
  const start = selectedEdge.link.marker_start ?? "None";
  const nextStart = nextMarker(start);
  startButton.disabled = saving || conflict;
  startButton.setAttribute("aria-pressed", String(start !== "None"));
  startButton.textContent = "Start: " + (markerNames[start] ?? start);
  startButton.title =
    "Cycle source marker (next: " + (markerNames[nextStart] ?? nextStart) + ")";
  const arrow = $("arrowhead");
  const end = selectedEdge.link.marker_end ?? graph.arrowHead;
  const nextEnd = nextMarker(end);
  arrow.disabled = saving || conflict;
  arrow.setAttribute("aria-pressed", String(end !== "None"));
  arrow.textContent = "End: " + (markerNames[end] ?? end);
  arrow.title =
    "Cycle target marker (next: " + (markerNames[nextEnd] ?? nextEnd) + ")";
  $("bend").disabled = saving || conflict;
  $("bend").textContent =
    waypoints.length > 1
      ? "Clear bends"
      : waypoints.length
        ? "Clear bend"
        : "+ Bend";
  $("bend").title = waypoints.length
    ? "Clear manual bends and restore automatic obstacle-aware routing"
    : "Add a manual bend point";
  for (const button of routes) {
    button.disabled = saving || conflict;
    button.setAttribute(
      "aria-pressed",
      String(!waypoints.length && current === button.dataset.route),
    );
    button.title = waypoints.length
      ? "Replace manual bends"
      : button.dataset.route === "Elbow"
        ? "Use obstacle-aware Elbow routing"
        : `Use ${button.dataset.route} routing`;
  }
  const link = selectedEdge.link;
  const sourceCard = link.source_cardinality ?? "";
  const targetCard = link.target_cardinality ?? "";
  const sourceCardButton = $("source-cardinality");
  const targetCardButton = $("target-cardinality");
  sourceCardButton.disabled = saving || conflict;
  targetCardButton.disabled = saving || conflict;
  sourceCardButton.textContent = `Src: ${sourceCard || "—"}`;
  targetCardButton.textContent = `Tgt: ${targetCard || "—"}`;
  sourceCardButton.setAttribute("aria-pressed", String(Boolean(sourceCard)));
  targetCardButton.setAttribute("aria-pressed", String(Boolean(targetCard)));
  sourceCardButton.title = `Cycle source cardinality (next: ${nextCardinality(link.source_cardinality) ?? "—"})`;
  targetCardButton.title = `Cycle target cardinality (next: ${nextCardinality(link.target_cardinality) ?? "—"})`;
  const sourceNode = graph.nodes.find((n) => n.id === link.source);
  const targetNode = graph.nodes.find((n) => n.id === link.target);
  const sourcePorts = namedHandles(sourceNode, "Source");
  const targetPorts = namedHandles(targetNode, "Target");
  const sourceHandle = link.source_handle || null;
  const targetHandle = link.target_handle || null;
  const sourcePortButton = $("source-port");
  const targetPortButton = $("target-port");
  sourcePortButton.hidden = !(sourcePorts.length || sourceHandle);
  targetPortButton.hidden = !(targetPorts.length || targetHandle);
  sourcePortButton.disabled = saving || conflict;
  targetPortButton.disabled = saving || conflict;
  sourcePortButton.textContent = `From: ${sourceHandle ?? "Auto"}`;
  targetPortButton.textContent = `To: ${targetHandle ?? "Auto"}`;
  sourcePortButton.setAttribute("aria-pressed", String(sourceHandle != null));
  targetPortButton.setAttribute("aria-pressed", String(targetHandle != null));
  sourcePortButton.title = sourcePorts.length
    ? "Cycle source port"
    : "Cycle source port (no named outputs)";
  targetPortButton.title = targetPorts.length
    ? "Cycle target port"
    : "Cycle target port (no named inputs)";
}

function cycleEdgeCardinality(key) {
  if (!selectedEdge || editingBlocked()) return;
  const { link } = selectedEdge;
  const next = nextCardinality(link[key]);
  if ((link[key] ?? null) === next) return;
  undo.push({ link, previous: { [key]: link[key] ?? null } });
  redo.length = 0;
  link[key] = next;
  controls();
  preview();
}

function cycleEdgePort(handleKey, role) {
  if (!selectedEdge || editingBlocked()) return;
  const { link } = selectedEdge;
  const current = link[handleKey] ?? null;
  const nodeId = handleKey === "source_handle" ? link.source : link.target;
  const node = graph.nodes.find((n) => n.id === nodeId);
  const ids = namedHandles(node, role).map(({ handle }) => String(handle.id));
  if (!ids.length && current == null) return;
  const options = [null, ...ids];
  const index = options.indexOf(current);
  const next = options[(index + 1) % options.length];
  if (next === current) return;
  undo.push({ link, previous: { [handleKey]: current } });
  redo.length = 0;
  link[handleKey] = next;
  controls();
  preview();
}

function newNote(point) {
  const width = 160,
    height = 44;
  const n = {
    id: `note-${crypto.randomUUID()}`,
    kind: "text",
    resize: { minWidth: 64, minHeight: 44 },
    label: "",
    x: point.x - width / 2,
    y: point.y - height / 2,
    width,
    height,
    z: 0,
    sketch:
      normalizeVisualStyle(graph.style) !== "clean"
        ? false
        : (graph.nodes[0]?.sketch ?? true),
    draggable: true,
    editableLabel: true,
    textEditable: true,
    textStyle: defaultTextStyle(),
  };
  mount(n);
  editLabel(n, true);
}

function unmount(n) {
  buttons.get(n.id).remove();
  buttons.delete(n.id);
  refreshBoundarySymbols();
}

function editLabel(n, draft = false, initialStep = false) {
  if (!n) return;
  if (n.locked) {
    status("Layer is locked — unlock in Layers to edit");
    return;
  }
  if (!n.editableLabel || editor || saving || drag || brushing || conflict)
    return;
  const button = buttons.get(n.id);
  const note = n.kind === "text";
  const value = editableText(n);
  button.classList.add("editing");
  openEditor({
    note,
    value,
    box: button.getBoundingClientRect(),
    name: note ? "Note text" : "Shape label",
    placeholder: draft ? "Type a note" : initialStep ? "Name this step" : "",
    textStyle: n.textStyle ?? defaultTextStyle(),
    finish(text, focus) {
      button.classList.remove("editing");
      if (draft && !text?.trim()) {
        unmount(n);
        if (focus) canvas.focus({ preventScroll: true });
        controls();
        return;
      }
      if (focus) button.focus({ preventScroll: true });
      if (text !== null && text !== value) {
        const group = snapshot([n]);
        n.label = text + n.label.slice(value.length);
        if (draft) {
          graph.nodes.push(n);
          button.textContent = n.label;
          button.setAttribute("aria-label", n.label);
          refreshBoundarySymbols();
          undo.push({ created: n });
          redo.length = 0;
          controls();
        } else if (!initialStep) record(group);
        else controls();
        preview();
      } else controls();
    },
  });
}

function openEditor({
  note = false,
  value,
  box,
  name,
  placeholder,
  textStyle = null,
  finish,
}) {
  const field = document.createElement(note ? "textarea" : "input");
  field.id = "label-editor";
  field.placeholder = placeholder;
  field.setAttribute("aria-label", name);
  field.value = value;
  if (textStyle != null) {
    const style = normalizeTextStyle(textStyle);
    field.classList.add("editor");
    if (note) field.classList.add("note");
    field.style.fontFamily = textFontFamily(style.font);
    field.style.fontSize = `${textFontSize(style.size)}px`;
    field.style.textAlign = style.align;
    field.style.fontWeight = style.bold ? "700" : "500";
    field.style.fontStyle = style.italic ? "italic" : "normal";
    const hint = "Supports **bold**, *italic*, `code`";
    field.title = hint;
    if (!field.placeholder) field.placeholder = hint;
  }
  const width = Math.min(
    canvas.clientWidth - 16,
    Math.max(210, Math.min(box.width, 480)),
  );
  field.style.width = `${width}px`;
  field.style.left = `${Math.max(8, Math.min(canvas.clientWidth - width - 8, box.x + box.width / 2 - width / 2))}px`;
  const center = box.y - canvas.getBoundingClientRect().top + box.height / 2;
  function position() {
    if (note) {
      field.style.height = "auto";
      field.style.height = `${Math.min(canvas.clientHeight - 16, Math.max(90, field.scrollHeight + 4))}px`;
    }
    field.style.top = `${Math.max(8, Math.min(canvas.clientHeight - field.offsetHeight - 8, center - field.offsetHeight / 2))}px`;
  }
  function finishEdit(commit, focus) {
    if (editor !== field) return;
    editor = null;
    field.remove();
    finish(commit ? field.value : null, focus);
  }
  field.onblur = () => finishEdit(true, false);
  field.oninput = () => {
    position();
    $("save").disabled =
      conflict || (field.value === value && !dirty(changes()));
  };
  field.onkeydown = (e) => {
    e.stopPropagation();
    if (e.isComposing) return;
    const saveNow = (e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "s";
    if (
      e.key === "Escape" ||
      saveNow ||
      (e.key === "Enter" && !(note && e.shiftKey))
    ) {
      e.preventDefault();
      finishEdit(e.key !== "Escape", true);
      if (saveNow) save();
    }
  };
  editor = field;
  canvas.append(field);
  position();
  field.focus({ preventScroll: true });
  field.select();
  controls(
    note
      ? "Shift+Enter for a new line · Enter to apply · Esc to cancel"
      : "Enter to apply · Esc to cancel",
  );
}

function syncSelectionOrder() {
  const present = new Set();
  for (const n of selection) present.add(n.id);
  selectionOrder = selectionOrder.filter((id) => present.has(id));
  for (const n of selection)
    if (!selectionOrder.includes(n.id)) selectionOrder.push(n.id);
}

function orderedSelectedNodes() {
  syncSelectionOrder();
  const byId = new Map([...selection].map((n) => [n.id, n]));
  return selectionOrder
    .map((id) => byId.get(id))
    .filter((n) => n && !n.hidden && !isStroke(n.kind));
}

function selectionKey() {
  return [...selection]
    .map((n) => n.id)
    .sort()
    .join("\u0000");
}

function select(node, toggle = false) {
  clearEdge();
  const previousSelection = selectionKey();
  if (!toggle) {
    selection.clear();
    selectionOrder = [];
  }
  if (
    node &&
    !node.hidden &&
    (graph?.board === "architecture" ||
      node.kind === "Boundary" ||
      node.appearance ||
      node.textEditable ||
      node.locked ||
      (node.resize && !toggle))
  ) {
    if (toggle && graph?.board !== "architecture")
      for (const n of selection)
        if (
          !n.appearance &&
          !n.textEditable &&
          n.kind !== "Boundary" &&
          !n.locked
        )
          selection.delete(n);
    if (selection.has(node)) selection.delete(node);
    else selection.add(node);
  }
  if (previousSelection !== selectionKey()) textStyling = false;
  if (node) {
    layersState.selectedId = selection.has(node)
      ? node.id
      : selection.size
        ? [...selection][selection.size - 1].id
        : node.id;
  } else if (!toggle) {
    layersState.selectedId = null;
  }
  syncSelectionOrder();
  for (const n of graph.nodes)
    buttons.get(n.id)?.classList.toggle("chosen", selection.has(n));
  if (layoutOpen) renderLayoutMenu();
  controls();
  renderTaskTray();
  renderMinimap();
}

function copyStyle(sticky) {
  if (saving || drag || selection.size !== 1 || ![...selection][0].appearance)
    return;
  const [source] = [...selection];
  if (source.locked) {
    status("Layer is locked — unlock in Layers to edit");
    return;
  }
  copiedTextStyle =
    source.textEditable || source.textStyle || source.appearance?.text
      ? normalizeTextStyle(source.textStyle ?? source.appearance?.text)
      : null;
  const base = { ...source.resolved };
  delete base.text;
  copied = copiedTextStyle
    ? { ...base, text: serializeTextStyle(copiedTextStyle) }
    : base;
  brushing = sticky;
  controls(sticky ? "" : "Style copied. Select shapes to paste.");
}

function paint(nodes) {
  if (saving || drag || !copied || conflict) return;
  const list = [...nodes];
  const hasCopiedText = copiedTextStyle != null;
  const group = snapshot(
    list.filter((n) => {
      if (n.locked) return false;
      const appearanceChanged =
        Boolean(n.appearance) &&
        JSON.stringify(n.resolved) !== JSON.stringify(copied);
      const textChanged =
        hasCopiedText &&
        Boolean(n.textEditable) &&
        !sameTextStyle(n.textStyle, copiedTextStyle);
      return appearanceChanged || textChanged;
    }),
  );
  if (!group.length) {
    if (list.some((n) => n.locked))
      status("Layer is locked — unlock in Layers to edit");
    return;
  }
  for (const { n } of group) {
    const applyText = hasCopiedText && Boolean(n.textEditable);
    if (n.appearance) {
      const target = { ...copied };
      if (applyText) target.text = serializeTextStyle(copiedTextStyle);
      else delete target.text;
      n.appearance = n.resolved = target;
    }
    if (applyText) n.textStyle = cloneTextStyle(copiedTextStyle);
  }
  record(group);
  preview();
}

let channel = "fill";
function updateAppearance(change) {
  const [n] = selection;
  if (
    selection.size !== 1 ||
    !n?.appearance ||
    conflict ||
    saving ||
    drag ||
    brushing ||
    editor
  )
    return;
  if (n.locked) {
    status("Layer is locked — unlock in Layers to edit");
    return;
  }
  const updated = change(n);
  if (!updated) return;
  const group = snapshot([n]);
  n.appearance = { ...n.appearance, ...updated };
  const fill = n.appearance.fill ?? graph.palette.defaults[n.kind];
  n.resolved = {
    ...n.appearance,
    fill,
    stroke: n.appearance.stroke ?? graph.palette.outlines[fill],
  };
  record(group);
  preview();
}

function setColour(value) {
  updateAppearance((n) => {
    if (n.appearance[channel] === value || n.resolved[channel] === value)
      return;
    return { [channel]: value };
  });
}

function captureFrameRects() {
  const snap = new Map();
  for (const n of graph?.nodes ?? []) {
    snap.set(n.id, {
      x: n.x,
      y: n.y,
      width: n.width,
      height: n.height,
      frame: n.kind === "Boundary" ? cloneFrame(n.frame) : null,
    });
  }
  return snap;
}

function applyFrameRects(snap) {
  if (!snap) return;
  for (const n of graph?.nodes ?? []) {
    const saved = snap.get(n.id);
    if (!saved) continue;
    n.x = saved.x;
    n.y = saved.y;
    n.width = saved.width;
    n.height = saved.height;
    if (n.kind === "Boundary" && saved.frame) n.frame = cloneFrame(saved.frame);
    const button = buttons.get(n.id);
    if (button) {
      button.style.width = `${n.width}px`;
      button.style.height = `${n.height}px`;
      place(n);
    }
  }
  showGrips();
  renderMinimap();
}

function framePalette(channel) {
  if (channel === "fill")
    return graph?.palette?.fills ?? graph?.palette?.fill ?? [];
  return (
    graph?.palette?.strokes ??
    graph?.palette?.stroke ??
    graph?.palette?.fills ??
    graph?.palette?.fill ??
    []
  );
}

function syncFrameControls() {
  const frameControls = $("frame-controls");
  if (!frameControls) return;
  const [n] = selection;
  const active =
    !frameControls.hidden &&
    selection.size === 1 &&
    n?.kind === "Boundary" &&
    !n.locked;
  if (!active) {
    frameStyling = false;
    frameChannel = "fill";
    frameControlsId = null;
    $("frame-mode-toggle").setAttribute("aria-pressed", "false");
    $("frame-mode-toggle").textContent = "Colours";
    return;
  }
  if (frameControlsId !== n.id) {
    frameControlsId = n.id;
    frameStyling = false;
    frameChannel = "fill";
  }
  const frame = cloneFrame(n.frame);
  const locked = saving || conflict || Boolean(n.locked);
  $("frame-style-pane").hidden = frameStyling;
  $("frame-color-pane").hidden = !frameStyling;
  const mode = $("frame-mode-toggle");
  mode.textContent = frameStyling ? "Style" : "Colours";
  mode.title = frameStyling
    ? "Edit frame layout, title and background"
    : "Edit frame fill and stroke";
  mode.setAttribute("aria-pressed", String(frameStyling));
  mode.disabled = locked;
  const collapse = $("frame-collapse-btn");
  const collapsed = Boolean(n.collapsed);
  $("frame-collapse-icon").textContent = collapsed ? "▸" : "▾";
  collapse.querySelector(".frame-collapse-label").textContent = collapsed
    ? "Expand"
    : "Collapse";
  collapse.setAttribute(
    "aria-label",
    `${collapsed ? "Expand" : "Collapse"} frame`,
  );
  collapse.title = collapsed ? "Expand frame · C" : "Collapse frame · C";
  collapse.disabled = locked || !graph?.shapes || Boolean(drag);
  const groups = [
    ["data-frame-bg", String(frame.background)],
    ["data-frame-title", String(frame.title)],
    ["data-frame-pad", String(frame.padding)],
    ["data-frame-reflow", String(frame.reflow)],
  ];
  for (const [selector, current] of groups) {
    for (const button of frameControls.querySelectorAll(
      `[${selector}] button`,
    )) {
      button.setAttribute(
        "aria-pressed",
        String(button.dataset.value === current),
      );
      button.disabled = locked;
    }
  }
  $("frame-target-fill").setAttribute(
    "aria-pressed",
    String(frameChannel === "fill"),
  );
  $("frame-target-stroke").setAttribute(
    "aria-pressed",
    String(frameChannel === "stroke"),
  );
  $("frame-target-fill").disabled = $("frame-target-stroke").disabled = locked;
  const swatches = $("frame-swatches");
  const label = frameChannel === "fill" ? "Fill" : "Stroke";
  const palette = framePalette(frameChannel);
  const paletteKey = `${frameChannel}:${palette.map(([name, colour]) => `${name}=${colour}`).join(",")}`;
  if (swatches.dataset.paletteKey !== paletteKey) {
    swatches.dataset.paletteKey = paletteKey;
    swatches.dataset.channel = frameChannel;
    swatches.setAttribute("aria-label", `${label} colours`);
    swatches.replaceChildren();
    for (const [name, colour] of palette) {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "swatch";
      button.value = colour;
      button.setAttribute("aria-label", `${label}: ${name}`);
      button.title = `${label}: ${name} · ${rgb(colour).toUpperCase()}`;
      button.style.setProperty("--colour", rgb(colour));
      button.onclick = () => setFrameColour(colour);
      swatches.append(button);
    }
  } else {
    swatches.dataset.channel = frameChannel;
    swatches.setAttribute("aria-label", `${label} colours`);
  }
  for (const button of swatches.children) {
    button.disabled = locked;
    button.setAttribute(
      "aria-pressed",
      String(Number(button.value) === frame[frameChannel]),
    );
  }
  const reset = $("frame-color-reset");
  reset.textContent = "Reset";
  reset.title = `Reset frame ${frameChannel}`;
  reset.setAttribute("aria-label", reset.title);
  reset.disabled = locked || frame[frameChannel] == null;
}

function setFrameProperty(patch, options = {}) {
  const [n] = selection;
  if (
    selection.size !== 1 ||
    n?.kind !== "Boundary" ||
    n.locked ||
    conflict ||
    saving ||
    drag ||
    editor ||
    previewing
  )
    return false;
  const nextFrame = { ...cloneFrame(n.frame), ...patch };
  if (sameFrame(n.frame, nextFrame)) {
    syncFrameControls();
    return false;
  }
  const before = captureFrameRects();
  const entry = { frameEdit: { before, after: null } };
  undo.push(entry);
  redo.length = 0;
  n.frame = nextFrame;
  syncFrameControls();
  const reflowFrames = options.reflow && !n.collapsed ? [{ id: n.id }] : null;
  const done = preview(reflowFrames);
  controls(options.message || undefined);
  Promise.resolve(done).then((ok) => {
    if (ok === false) return;
    if (!entry.frameEdit.after) {
      const current = graph.nodes.find((item) => item.id === n.id);
      if (current && sameFrame(current.frame, nextFrame))
        entry.frameEdit.after = captureFrameRects();
    }
    showGrips();
    syncFrameControls();
    controls();
  });
  return true;
}

function setFrameColour(value) {
  const [n] = selection;
  if (selection.size !== 1 || n?.kind !== "Boundary" || n.locked) return;
  const frame = cloneFrame(n.frame);
  const patch = { [frameChannel]: value };
  if (frameChannel === "fill" && value != null && frame.background === "none")
    patch.background = "tinted";
  setFrameProperty(patch, { reflow: false });
}

const styleToggle = $("style-toggle");
const textToggle = $("text-toggle");
let styling = false;
styleToggle.onclick = () => {
  styling = !styling;
  if (styling) {
    textStyling = false;
    frameStyling = false;
  }
  showStyle();
};
textToggle.onclick = () => {
  textStyling = !textStyling;
  if (textStyling) {
    styling = false;
    frameStyling = false;
  }
  showStyle();
  showGrips();
};

function syncTextControls() {
  const controlsEl = $("text-controls");
  if (!controlsEl) return;
  const [n] = selection;
  const active =
    selection.size === 1 &&
    Boolean(n) &&
    !n.locked &&
    !n.hidden &&
    Boolean(n.textEditable);
  const style = normalizeTextStyle(active ? n.textStyle : defaultTextStyle());
  const locked = saving || conflict || !active;
  for (const [attr, key] of [
    ["data-text-font", "font"],
    ["data-text-size", "size"],
    ["data-text-align", "align"],
  ]) {
    for (const button of controlsEl.querySelectorAll(`[${attr}] button`)) {
      button.setAttribute(
        "aria-pressed",
        String(button.dataset.value === style[key]),
      );
      button.disabled = locked;
    }
  }
  for (const [id, key] of [
    ["text-bold", "bold"],
    ["text-italic", "italic"],
  ]) {
    const button = $(id);
    if (!button) continue;
    button.setAttribute("aria-pressed", String(style[key]));
    button.disabled = locked;
  }
}

function applyTextStylePatch(node, patch, options = {}) {
  if (
    !node ||
    node.locked ||
    node.hidden ||
    !node.textEditable ||
    conflict ||
    saving ||
    drag ||
    editor
  )
    return false;
  const before = normalizeTextStyle(node.textStyle);
  const after = normalizeTextStyle({ ...before, ...patch });
  if (sameTextStyle(before, after)) {
    syncTextControls();
    return false;
  }
  undo.push({
    textStyles: [
      {
        node,
        before: cloneTextStyle(before),
        after: cloneTextStyle(after),
      },
    ],
  });
  redo.length = 0;
  node.textStyle = cloneTextStyle(after);
  controls(options.message || undefined);
  syncTextControls();
  preview();
  return true;
}

function selectedTextEditableNodes() {
  return [...selection].filter(
    (n) =>
      n &&
      !n.locked &&
      !n.hidden &&
      Boolean(n.textEditable) &&
      !isStroke(n.kind),
  );
}

function toggleTextEmphasis(key) {
  if (saving || conflict || drag || editor) return false;
  const nodes = selectedTextEditableNodes();
  if (!nodes.length) return false;
  const next = !nodes.every((n) => normalizeTextStyle(n.textStyle)[key]);
  const edits = [];
  for (const node of nodes) {
    const before = normalizeTextStyle(node.textStyle);
    if (before[key] === next) continue;
    edits.push({
      node,
      before: cloneTextStyle(before),
      after: cloneTextStyle({ ...before, [key]: next }),
    });
  }
  if (!edits.length) return false;
  for (const edit of edits) edit.node.textStyle = cloneTextStyle(edit.after);
  undo.push({ textStyles: edits });
  redo.length = 0;
  controls();
  syncTextControls();
  preview();
  return true;
}

for (const [attr, key] of [
  ["data-text-font", "font"],
  ["data-text-size", "size"],
  ["data-text-align", "align"],
]) {
  for (const button of document.querySelectorAll(
    `#text-controls [${attr}] button`,
  )) {
    button.onclick = () => {
      const [n] = selection;
      if (selection.size !== 1 || !n) return;
      applyTextStylePatch(n, { [key]: button.dataset.value });
    };
  }
}
$("text-bold").onclick = () => {
  const [n] = selection;
  if (selection.size !== 1 || !n) return;
  applyTextStylePatch(n, {
    bold: !normalizeTextStyle(n.textStyle).bold,
  });
};
$("text-italic").onclick = () => {
  const [n] = selection;
  if (selection.size !== 1 || !n) return;
  applyTextStylePatch(n, {
    italic: !normalizeTextStyle(n.textStyle).italic,
  });
};

const presetLabels = {
  stroke_width: (v) => (v == null ? "Width Auto" : `Width ${v} px`),
  opacity: (v) => `Opacity ${v}%`,
  radius: (v) => `Radius ${v ?? 0} px`,
};
function showStyle() {
  const [n] = selection;
  const format = $("format");
  const row = $("colours");
  const presets = $("presets");
  const frameControls = $("frame-controls");
  const copy = $("copy");
  const paste = $("paste");
  const brush = $("brush");
  const formatVisible = !format.hidden;
  const single = formatVisible && selection.size === 1 ? n : null;
  const frameMode = Boolean(single && single.kind === "Boundary");
  const shapeMode = Boolean(single && !frameMode && single.appearance);
  const textEligible =
    formatVisible &&
    Boolean(single) &&
    !single.locked &&
    !single.hidden &&
    Boolean(single.textEditable);
  if (!textEligible || brushing) textStyling = false;
  if (textStyling) {
    styling = false;
    frameStyling = false;
  }
  const textMode = Boolean(textStyling && textEligible);
  const portsEligible =
    formatVisible &&
    Boolean(single) &&
    !single.locked &&
    !single.hidden &&
    Boolean(single.portsEditable) &&
    !textMode;
  const portsOnly =
    formatVisible && !frameMode && !shapeMode && portsEligible && !textMode;
  const linkEligible =
    graph?.board === "architecture" &&
    formatVisible &&
    Boolean(single) &&
    !single.locked &&
    !single.hidden &&
    Boolean(single.linkEditable) &&
    !textMode;
  const linkOnly =
    formatVisible &&
    !frameMode &&
    !shapeMode &&
    !portsEligible &&
    linkEligible &&
    !textMode;
  const componentSelected =
    formatVisible &&
    Boolean(single) &&
    !single.locked &&
    !single.hidden &&
    !single.userHidden &&
    (Boolean(single.componentEditable) ||
      Boolean(single.componentId && componentById(single.componentId)));
  const componentOnly =
    componentSelected &&
    !frameMode &&
    !shapeMode &&
    !textEligible &&
    !portsEligible &&
    !linkEligible &&
    !textMode;
  format.classList.toggle("frame-mode", frameMode);
  format.classList.toggle("text-mode", textMode);
  format.classList.toggle("ports-only", portsOnly);
  format.classList.toggle("link-only", linkOnly);
  format.classList.toggle("component-only", componentOnly);
  syncComponentChrome(
    componentSelected && selection.size === 1 ? componentEligibleNode() : null,
    formatVisible,
    textMode,
  );
  syncRoleChrome(
    formatVisible && selection.size === 1 ? roleEligibleNode() : null,
    formatVisible,
    textMode,
  );

  textToggle.hidden = !textEligible || brushing;
  textToggle.setAttribute("aria-expanded", String(textMode));
  textToggle.disabled = saving || conflict;
  $("text-controls").hidden = !textMode;
  if (textMode) syncTextControls();

  if (frameMode) {
    portsToggle.hidden = true;
    portsToggle.setAttribute("aria-expanded", "false");
    styleToggle.hidden = true;
    row.hidden = true;
    presets.hidden = true;
    copy.hidden = true;
    paste.hidden = true;
    brush.hidden = true;
    frameControls.hidden = textMode;
    syncFrameControls();
    return;
  }
  if (portsOnly) {
    styleToggle.hidden = true;
    row.hidden = true;
    presets.hidden = true;
    copy.hidden = true;
    paste.hidden = true;
    brush.hidden = true;
    frameControls.hidden = true;
    syncFrameControls();
    updatePortsToggle(single);
    return;
  }
  if (linkOnly) {
    styleToggle.hidden = true;
    row.hidden = true;
    presets.hidden = true;
    copy.hidden = true;
    paste.hidden = true;
    brush.hidden = true;
    frameControls.hidden = true;
    syncFrameControls();
    updatePortsToggle(null);
    return;
  }
  const copyEligible =
    formatVisible &&
    !textMode &&
    [...selection].some((item) => Boolean(item?.appearance));
  copy.hidden = !copyEligible;
  paste.hidden = !copyEligible;
  brush.hidden = !copyEligible;
  frameControls.hidden = true;
  syncFrameControls();
  updatePortsToggle(textMode ? null : portsEligible ? single : null);
  styleToggle.hidden =
    !shapeMode || format.hidden || selection.size !== 1 || brushing || textMode;
  row.hidden = styleToggle.hidden || styling || textMode;
  presets.hidden = styleToggle.hidden || !styling || textMode;
  if (textMode) return;
  if (styleToggle.hidden) return;
  styleToggle.textContent = styling ? "Colours" : "Style";
  styleToggle.title = styling
    ? "Edit fill and stroke"
    : "Edit outline width, opacity and corners";
  styleToggle.setAttribute("aria-expanded", String(styling));
  if (styling) {
    const style = n.appearance.style;
    for (const [key, values] of Object.entries(graph.palette.presets)) {
      const button = $(key);
      button.hidden = key === "radius" && n.kind !== "rectangle";
      const current = key === "radius" && style[key] === 0 ? null : style[key];
      const next = values[(values.indexOf(current) + 1) % values.length];
      button.textContent = presetLabels[key](current);
      button.title = `Next: ${presetLabels[key](next)}`;
      button.disabled = saving || conflict;
      button.onclick = () =>
        updateAppearance(() => ({ style: { ...style, [key]: next } }));
    }
    return;
  }
  for (const key of ["fill", "stroke"]) {
    const button = $(key);
    const hex = rgb(n.resolved[key]).toUpperCase();
    row.style.setProperty(`--${key}`, hex);
    button.title = `${button.textContent} · ${hex}`;
    button.setAttribute("aria-pressed", String(channel === key));
  }
  const swatches = $("swatches");
  const label = $(channel).textContent;
  if (swatches.dataset.channel !== channel) {
    swatches.dataset.channel = channel;
    swatches.setAttribute("aria-label", `${label} colours`);
    swatches.replaceChildren();
    for (const [name, colour] of graph.palette[channel]) {
      const button = document.createElement("button");
      button.className = "swatch";
      button.value = colour;
      button.setAttribute("aria-label", `${label}: ${name}`);
      button.title = `${label}: ${name} · ${rgb(colour).toUpperCase()}`;
      button.style.setProperty("--colour", rgb(colour));
      button.onclick = () => setColour(colour);
      swatches.append(button);
    }
  }
  for (const button of swatches.children) {
    button.disabled = saving || conflict;
    button.setAttribute(
      "aria-pressed",
      String(Number(button.value) === n.resolved[channel]),
    );
  }
  const reset = $("reset-colour");
  reset.title = `Reset ${channel}`;
  reset.setAttribute("aria-label", reset.title);
  reset.disabled = saving || conflict || n.appearance[channel] == null;
}
for (const key of ["fill", "stroke"])
  $(key).onclick = () => {
    channel = key;
    showStyle();
  };
$("reset-colour").onclick = () => setColour(null);

$("frame-mode-toggle").onclick = () => {
  if ($("frame-controls").hidden) return;
  frameStyling = !frameStyling;
  if (frameStyling) {
    textStyling = false;
    styling = false;
  }
  syncFrameControls();
  showGrips();
  renderMinimap();
};
$("frame-collapse-btn").onclick = () => {
  const [n] = selection;
  if (selection.size === 1 && n?.kind === "Boundary") toggleBoundaryCollapse(n);
};
for (const [attr, property] of [
  ["frame-bg", "background"],
  ["frame-title", "title"],
  ["frame-pad", "padding"],
  ["frame-reflow", "reflow"],
]) {
  for (const button of document.querySelectorAll(
    `#frame-controls [data-${attr}] button`,
  )) {
    button.onclick = () => {
      const raw = button.dataset.value;
      const value = property === "padding" ? Number(raw) : raw;
      const reflow =
        property === "padding" || property === "title" || property === "reflow";
      setFrameProperty({ [property]: value }, { reflow });
    };
  }
}
for (const key of ["fill", "stroke"]) {
  $(`frame-target-${key}`).onclick = () => {
    frameChannel = key;
    syncFrameControls();
    showGrips();
    renderMinimap();
  };
}
$("frame-color-reset").onclick = () => setFrameColour(null);

// Meaning-based find: matches visible nodes and connectors by title, subtitle,
// kind, technology, role, boundary context and connector traits, entirely client-side.
const defaultSearchKinds = {
  Person: {
    badge: "Person",
    terms: ["person", "user", "actor", "customer", "human", "role"],
  },
  Person_Ext: {
    badge: "External person",
    terms: [
      "external person",
      "person",
      "user",
      "actor",
      "customer",
      "human",
      "external",
    ],
  },
  System: {
    badge: "System",
    terms: ["system", "software system", "application", "app", "service"],
  },
  SystemDb: {
    badge: "Database",
    terms: [
      "system database",
      "database",
      "db",
      "datastore",
      "data store",
      "storage",
      "store",
      "sql",
      "persistence",
    ],
  },
  SystemQueue: {
    badge: "Queue",
    terms: [
      "system queue",
      "queue",
      "message queue",
      "broker",
      "events",
      "stream",
    ],
  },
  System_Ext: {
    badge: "External",
    terms: [
      "external system",
      "external",
      "third-party",
      "vendor",
      "integration",
      "service",
    ],
  },
  Container: {
    badge: "Container",
    terms: ["container", "service", "application", "app", "component"],
  },
  ContainerDb: {
    badge: "Database",
    terms: [
      "database",
      "db",
      "datastore",
      "data store",
      "storage",
      "store",
      "sql",
      "persistence",
      "container",
    ],
  },
  ContainerQueue: {
    badge: "Queue",
    terms: [
      "message queue",
      "queue",
      "broker",
      "events",
      "stream",
      "container",
    ],
  },
  Container_Ext: {
    badge: "External",
    terms: [
      "external container",
      "external",
      "third-party",
      "vendor",
      "integration",
      "container",
    ],
  },
  ContainerDb_Ext: {
    badge: "External database",
    terms: [
      "external database",
      "database",
      "db",
      "storage",
      "external",
      "vendor",
    ],
  },
  ContainerQueue_Ext: {
    badge: "External queue",
    terms: ["external queue", "queue", "message queue", "external", "broker"],
  },
  Component: {
    badge: "Component",
    terms: ["component", "module", "service", "part"],
  },
  ComponentDb: {
    badge: "Component database",
    terms: ["component database", "database", "db", "datastore", "storage"],
  },
  ComponentQueue: {
    badge: "Component queue",
    terms: ["component queue", "queue", "message queue", "broker"],
  },
  Component_Ext: {
    badge: "External component",
    terms: ["external component", "external", "third-party", "component"],
  },
  Boundary: {
    badge: "Boundary",
    terms: ["boundary", "group", "region", "zone", "frame", "scope", "cluster"],
  },
  rectangle: {
    badge: "Process",
    terms: ["rectangle", "box", "process", "step", "shape"],
  },
  diamond: {
    badge: "Decision",
    terms: ["diamond", "decision", "condition", "branch", "shape"],
  },
  ellipse: {
    badge: "Ellipse",
    terms: ["ellipse", "oval", "start", "end", "terminator", "shape"],
  },
  oval: {
    badge: "Start / end",
    terms: ["oval", "ellipse", "start", "end", "terminator", "shape"],
  },
  triangle: {
    badge: "Triangle",
    terms: ["triangle", "warning", "alert", "shape"],
  },
  cylinder: {
    badge: "Data store",
    terms: ["cylinder", "data store", "database", "db", "storage", "shape"],
  },
  parallelogram: {
    badge: "Input / output",
    terms: ["parallelogram", "input", "output", "data", "shape"],
  },
  document: {
    badge: "Document",
    terms: ["document", "file", "report", "shape"],
  },
  cloud: {
    badge: "Cloud",
    terms: ["cloud", "hosting", "internet", "shape"],
  },
  hexagon: {
    badge: "Preparation",
    terms: ["hexagon", "preparation", "setup", "shape"],
  },
  text: {
    badge: "Note",
    terms: ["note", "text", "annotation", "comment", "label"],
  },
  pencil: {
    badge: "Ink",
    terms: ["ink", "pencil", "stroke", "drawing"],
  },
  arrow: {
    badge: "Loose arrow",
    terms: ["arrow", "ink", "stroke", "connector"],
  },
  line: {
    badge: "Loose line",
    terms: ["line", "ink", "stroke", "connector"],
  },
};
const defaultSearchEdgeTerms = [
  "connector",
  "edge",
  "link",
  "relationship",
  "flow",
  "connection",
];

function searchKindInfo(kind) {
  const info = graph?.search?.kinds?.[kind] ?? defaultSearchKinds[kind];
  if (info) {
    return {
      badge: info.badge || kind || "Node",
      terms: Array.isArray(info.terms) ? info.terms : [],
    };
  }
  return {
    badge: kind || "Node",
    terms: kind ? [String(kind).toLowerCase()] : [],
  };
}

function nodeTitle(node) {
  if (!node) return "";
  const lines = stripRichMarkup(String(node.label ?? ""))
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean);
  if (lines.length) return lines[0];
  const kind = node.kind || "System";
  return searchKindInfo(kind)?.badge || kind || String(node.id ?? "");
}

function ancestorBoundaries(node, byId) {
  const index =
    byId ?? new Map((graph?.nodes ?? []).map((item) => [item.id, item]));
  const chain = [];
  const seen = new Set();
  if (node?.id != null) seen.add(node.id);
  let parentId = node?.parent;
  while (parentId && !seen.has(parentId)) {
    seen.add(parentId);
    const parent = index.get(parentId);
    if (!parent) break;
    chain.push({
      id: parent.id,
      title: nodeTitle(parent),
      collapsed: Boolean(parent.collapsed),
    });
    parentId = parent.parent;
  }
  return chain.reverse();
}

function outermostCollapsedProxy(node, byId) {
  return (
    ancestorBoundaries(node, byId).find((item) => item.collapsed)?.id ?? null
  );
}

function wordPrefix(text, token) {
  return text
    .split(/[^a-z0-9]+/)
    .filter(Boolean)
    .some((word) => word.startsWith(token));
}

function scoreNodeToken(token, fields) {
  if (fields.title === token) return 120;
  if (fields.title.startsWith(token)) return 95;
  if (wordPrefix(fields.title, token)) return 80;
  if (fields.title.includes(token)) return 65;
  if (fields.tech && fields.tech.startsWith(token)) return 60;
  if (fields.body && fields.body.startsWith(token)) return 60;
  if (fields.component) {
    if (fields.component === token) return 70;
    if (fields.component.startsWith(token)) return 58;
    if (wordPrefix(fields.component, token)) return 52;
    if (fields.component.includes(token)) return 44;
  }
  if (fields.tech && fields.tech.includes(token)) return 50;
  if (fields.body && fields.body.includes(token)) return 50;
  if (fields.role && fields.role.includes(token)) return 46;
  if (fields.terms.includes(token)) return 48;
  if (fields.kindAll.includes(token)) return 40;
  if (fields.parents.includes(token)) return 32;
  if (fields.id.includes(token)) return 24;
  return 0;
}

function scoreEdgeToken(token, fields) {
  if (fields.label === token) return 115;
  if (fields.label.startsWith(token)) return 90;
  if (wordPrefix(fields.label, token)) return 75;
  if (fields.label.includes(token)) return 62;
  if (fields.endpoints.some((item) => item.includes(token))) return 42;
  if (fields.traits.some((item) => item.includes(token))) return 36;
  if (fields.id.includes(token)) return 22;
  return 0;
}

function edgeRouteTrait(edge) {
  const route = edge?.edge_type;
  const name =
    typeof route === "string"
      ? route
      : route && typeof route === "object"
        ? (Object.keys(route)[0] ?? "")
        : "";
  if (name === "Straight" || name === "straight") return "straight";
  if (
    name === "SmoothStep" ||
    name === "Step" ||
    name === "Elbow" ||
    name === "elbow"
  )
    return "elbow";
  if (name === "SimpleBezier" || name === "Bezier" || name === "Curve")
    return "curve";
  return "";
}

function nodeCenter(node) {
  if (!node) return null;
  return {
    x:
      (Number.isFinite(node.x) ? node.x : 0) +
      (Number.isFinite(node.width) ? node.width : 0) / 2,
    y:
      (Number.isFinite(node.y) ? node.y : 0) +
      (Number.isFinite(node.height) ? node.height : 0) / 2,
  };
}

function runSearchQuery(raw) {
  const trimmed = String(raw ?? "").trim();
  if (!trimmed) return [];
  const tokens = trimmed.toLowerCase().split(/\s+/).filter(Boolean);
  if (!tokens.length) return [];
  const byId = new Map((graph?.nodes ?? []).map((node) => [node.id, node]));
  const matches = [];

  for (const node of graph?.nodes ?? []) {
    const ancestors = ancestorBoundaries(node, byId);
    const collapsedAncestor = ancestors.find((item) => item.collapsed) ?? null;
    const collapsedProxy = collapsedAncestor?.id ?? null;
    if (node.hidden && !collapsedProxy) continue;
    const kind = node.kind || "System";
    const info = searchKindInfo(kind);
    const badge = info.badge || kind;
    const lines = stripRichMarkup(String(node.label ?? ""))
      .split(/\r?\n/)
      .map((line) => line.trim())
      .filter(Boolean);
    const title = lines[0] || badge || String(node.id ?? "");
    const tech = lines[1] || "";
    const body = lines.slice(2).join(" ");
    const nearestParent = ancestors[ancestors.length - 1] ?? null;
    const parentPart = collapsedAncestor
      ? `in ${collapsedAncestor.title} (collapsed)`
      : nearestParent
        ? `in ${nearestParent.title}`
        : "";
    const extraTerms = [];
    if (node.collapsed) extraTerms.push("collapsed");
    else if (kind === "Boundary") extraTerms.push("expanded");
    const componentDef = node.componentId
      ? componentById(node.componentId)
      : null;
    const componentName = node.componentName || componentDef?.name || "";
    if (node.componentId || componentDef) {
      extraTerms.push("component", "instance");
      if (componentName) extraTerms.push(componentName);
    }
    if (overrideKeys(node.componentOverrides).length)
      extraTerms.push("override");
    const roleId = normalizeSemanticRole(node.semanticRole);
    const role = roleId ? roleMeta(roleId) : null;
    if (role) extraTerms.push(role.id, role.label, role.tag);
    const terms = [...info.terms, kind, badge, ...extraTerms]
      .map((term) => String(term).toLowerCase())
      .filter(Boolean);
    const uniqueTerms = [...new Set(terms)];
    const fields = {
      title: title.toLowerCase(),
      tech: tech.toLowerCase(),
      body: body.toLowerCase(),
      kindRaw: kind.toLowerCase(),
      badge: badge.toLowerCase(),
      terms: uniqueTerms,
      kindAll: uniqueTerms.join(" "),
      parents: ancestors.map((item) => item.title.toLowerCase()).join(" "),
      component: String(componentName).toLowerCase(),
      role: role ? `${role.id} ${role.label} ${role.tag}`.toLowerCase() : "",
      id: String(node.id ?? "").toLowerCase(),
    };
    let score = 0;
    let matched = true;
    for (const token of tokens) {
      const value = scoreNodeToken(token, fields);
      if (!value) {
        matched = false;
        break;
      }
      score += value;
    }
    if (!matched) continue;
    const subtitle =
      [tech, parentPart].filter(Boolean).join(" · ") ||
      info.badge ||
      kind ||
      "Node";
    matches.push({
      kind: "node",
      id: node.id,
      title,
      badge,
      subtitle,
      collapsedProxy,
      score,
      sortY: Number.isFinite(node.y) ? node.y : 0,
      sortX: Number.isFinite(node.x) ? node.x : 0,
    });
  }

  const configuredEdgeTerms = graph?.search?.edgeTerms;
  const edgeTerms = (
    Array.isArray(configuredEdgeTerms) && configuredEdgeTerms.length
      ? configuredEdgeTerms
      : defaultSearchEdgeTerms
  ).map((term) => String(term).toLowerCase());

  for (const edge of graph?.edges ?? []) {
    if (edge.temporary) continue;
    const sourceNode = byId.get(edge.source) ?? null;
    const targetNode = byId.get(edge.target) ?? null;
    const sourceProxy = sourceNode
      ? outermostCollapsedProxy(sourceNode, byId)
      : null;
    const targetProxy = targetNode
      ? outermostCollapsedProxy(targetNode, byId)
      : null;
    const collapsedProxy = sourceProxy || targetProxy || null;
    if (edge.hidden && !collapsedProxy) continue;
    const sourceResolvedId = resolvedEndpointId(edge.source);
    const targetResolvedId = resolvedEndpointId(edge.target);
    const isProxied =
      !edge.hidden &&
      Boolean(sourceResolvedId && targetResolvedId) &&
      (sourceResolvedId !== edge.source || targetResolvedId !== edge.target);
    const sourceTitle = sourceNode
      ? nodeTitle(sourceNode)
      : String(edge.source ?? "");
    const targetTitle = targetNode
      ? nodeTitle(targetNode)
      : String(edge.target ?? "");
    const label = stripRichMarkup(String(edge.label ?? "")).trim();
    const extraLabels = (edge.extra_labels ?? [])
      .map((item) => ({
        id: item.id,
        text: stripRichMarkup(String(item.text ?? "")).trim(),
        extra: true,
      }))
      .filter((item) => item.text);
    const labelCandidates = label
      ? [{ text: label, extra: false }, ...extraLabels]
      : extraLabels;
    const startMarker = edge.marker_start ?? "None";
    const endMarker = edge.marker_end ?? graph?.arrowHead ?? "ArrowClosed";
    const traits = [...edgeTerms];
    const route = edgeRouteTrait(edge);
    if (route) traits.push(route);
    if (edge.dashed) traits.push("dashed", "async", "asynchronous", "event");
    if (startMarker !== "None" && endMarker !== "None")
      traits.push("bidirectional", "two-way");
    if (startMarker === "Diamond" || endMarker === "Diamond")
      traits.push("diamond");
    else if (startMarker === "None" && endMarker === "None")
      traits.push("line");
    else traits.push("arrow");
    if (isProxied) traits.push("proxied");
    const traitList = traits
      .map((term) => String(term).toLowerCase())
      .filter(Boolean);
    const sourceLower = sourceTitle.toLowerCase();
    const targetLower = targetTitle.toLowerCase();
    const fields = {
      label: "",
      endpoints: [
        sourceLower,
        targetLower,
        `${sourceLower} -> ${targetLower}`,
        `${sourceLower} → ${targetLower}`,
      ],
      traits: traitList,
      id: String(edge.id ?? "").toLowerCase(),
    };
    let score = 0;
    let matched = true;
    let matchedExtra = null;
    let matchedExtraScore = 0;
    for (const token of tokens) {
      let value = scoreEdgeToken(token, fields);
      let winner = null;
      let winnerScore = 0;
      for (const candidate of labelCandidates) {
        const candidateFields = {
          ...fields,
          label: candidate.text.toLowerCase(),
        };
        const candidateScore = scoreEdgeToken(token, candidateFields);
        if (candidateScore > value) {
          value = candidateScore;
          winner = candidate;
          winnerScore = candidateScore;
        }
      }
      if (!value) {
        matched = false;
        break;
      }
      score += value;
      if (winner?.extra && winnerScore > matchedExtraScore) {
        matchedExtra = winner;
        matchedExtraScore = winnerScore;
      }
    }
    if (!matched) continue;
    const badge = edge.dashed ? "Async link" : "Link";
    const subtitleBase = matchedExtra
      ? `${sourceTitle} → ${targetTitle} · ${matchedExtra.text}`
      : label
        ? `${sourceTitle} → ${targetTitle}`
        : edge.dashed
          ? "Dashed connector"
          : "Connector";
    const subtitle = `${subtitleBase}${collapsedProxy ? " · collapsed" : ""}`;
    const sourceCenter = nodeCenter(
      byId.get(sourceResolvedId ?? edge.source) ?? sourceNode,
    );
    const targetCenter = nodeCenter(
      byId.get(targetResolvedId ?? edge.target) ?? targetNode,
    );
    const sortX =
      sourceCenter && targetCenter
        ? (sourceCenter.x + targetCenter.x) / 2
        : (sourceCenter?.x ?? targetCenter?.x ?? 0);
    const sortY =
      sourceCenter && targetCenter
        ? (sourceCenter.y + targetCenter.y) / 2
        : (sourceCenter?.y ?? targetCenter?.y ?? 0);
    matches.push({
      kind: "edge",
      id: edge.id,
      title: label || `${sourceTitle} → ${targetTitle}`,
      badge,
      subtitle,
      collapsedProxy,
      score,
      sortY,
      sortX,
    });
  }

  matches.sort(
    (a, b) =>
      b.score - a.score ||
      a.sortY - b.sortY ||
      a.sortX - b.sortX ||
      String(a.id).localeCompare(String(b.id)),
  );
  return matches;
}

function applySearchLines(force = false) {
  const linesEl = $("lines");
  if (historyScrub?.diff) {
    applyHistoryDiffLines(force);
    return;
  }
  if (!linesRaw) return;
  const tierKey = currentDetailTier === "system" ? "system" : "full";
  const base = linesRaw[tierKey];
  if (!base) return;
  const searching = Boolean(searchHighlight?.active);
  const isolated = searching ? null : activeIsolation();
  const presenting = !searching && !isolated && presentState.active;
  if (!searching && !isolated && !presenting) {
    searchLinesCache = null;
    const next = linesVariants?.[tierKey];
    if (next && linesEl.getAttribute("src") !== next) linesEl.src = next;
    return;
  }
  const activeEdgeId = searching
    ? (searchHighlight.activeEdgeId ?? null)
    : null;
  const matchedKey = searching ? (searchHighlight.matchedKey ?? "") : "";
  const isolatedKey = isolated
    ? `${isolated.id}\u0001${[...isolated.ids].sort().join("\u0001")}`
    : "";
  const mode = searching ? "search" : isolated ? "isolated" : "present";
  const presentKey = presenting
    ? `${presentState.frameIndex}|${presentState.dimUnrevealed ? "1" : "0"}|${[...presentState.revealedEdges].sort().join("\u0001")}`
    : "";
  const cache = searchLinesCache;
  if (
    !force &&
    cache &&
    cache.base === base &&
    cache.tier === tierKey &&
    cache.mode === mode &&
    cache.activeEdgeId === activeEdgeId &&
    cache.matchedKey === matchedKey &&
    cache.isolatedKey === isolatedKey &&
    cache.presentKey === presentKey &&
    cache.uri
  ) {
    if (linesEl.getAttribute("src") !== cache.uri) linesEl.src = cache.uri;
    return;
  }
  const svg =
    mode === "present" && !presentState.dimUnrevealed
      ? base
      : transformSearchLines(
          base,
          tierKey,
          activeEdgeId,
          searching ? searchHighlight.matchedEdgeIds : null,
          isolated,
          mode === "present"
            ? {
                dimUnrevealed: presentState.dimUnrevealed,
                revealedEdges: presentState.revealedEdges,
              }
            : null,
        );
  const uri = image(svg);
  searchLinesCache = {
    base,
    tier: tierKey,
    mode,
    activeEdgeId,
    matchedKey,
    isolatedKey,
    presentKey,
    uri,
  };
  if (linesEl.getAttribute("src") !== uri) linesEl.src = uri;
}

function transformSearchLines(
  base,
  tierKey,
  activeEdgeId,
  matchedEdgeIds,
  isolation = null,
  presentation = null,
) {
  let doc;
  try {
    doc = new DOMParser().parseFromString(base, "image/svg+xml");
  } catch {
    return base;
  }
  const root = doc?.documentElement;
  if (!root || doc.querySelector("parsererror")) return base;
  let groups = [...root.querySelectorAll("g[data-edge-id]")];
  if (!groups.length) return base;
  if (isolation) {
    const edgesById = new Map(
      (graph?.edges ?? []).map((edge) => [edge.id, edge]),
    );
    for (const group of groups) {
      const id = group.getAttribute("data-edge-id");
      const edge = edgesById.get(id);
      if (!edge) {
        group.setAttribute("opacity", "0.18");
        continue;
      }
      const source = resolvedEndpointId(edge.source);
      const target = resolvedEndpointId(edge.target);
      const sourceIn = Boolean(source && isolation.ids.has(source));
      const targetIn = Boolean(target && isolation.ids.has(target));
      group.setAttribute(
        "opacity",
        sourceIn && targetIn ? "1" : sourceIn || targetIn ? "0.6" : "0.18",
      );
    }
    return new XMLSerializer().serializeToString(doc);
  }
  if (presentation) {
    for (const group of groups) {
      const id = group.getAttribute("data-edge-id");
      group.setAttribute(
        "opacity",
        presentation.revealedEdges.has(id) ? "1" : "0.14",
      );
    }
    return new XMLSerializer().serializeToString(doc);
  }
  if (tierKey === "system" && activeEdgeId && linesRaw?.full) {
    const activeLabels = groups.filter(
      (group) =>
        group.getAttribute("data-edge-id") === activeEdgeId &&
        group.getAttribute("data-edge-label") === "1",
    );
    try {
      const fullDoc = new DOMParser().parseFromString(
        linesRaw.full,
        "image/svg+xml",
      );
      const fullLabels = [
        ...fullDoc.querySelectorAll('g[data-edge-label="1"]'),
      ].filter((group) => group.getAttribute("data-edge-id") === activeEdgeId);
      if (fullLabels.length) {
        const clones = fullLabels.map((group) => doc.importNode(group, true));
        if (activeLabels.length) {
          const parent = activeLabels[0].parentNode;
          if (parent) {
            for (const clone of clones)
              parent.insertBefore(clone, activeLabels[0]);
            for (const old of activeLabels) old.remove();
          }
        } else {
          for (const clone of clones) root.appendChild(clone);
        }
        groups = [...root.querySelectorAll("g[data-edge-id]")];
      }
    } catch {
      // Fall back to unlabeled highlighting if the full SVG cannot be parsed.
    }
  }
  for (const group of groups) {
    const id = group.getAttribute("data-edge-id");
    const isLabel = group.getAttribute("data-edge-label") === "1";
    const active = id === activeEdgeId;
    const matched = !active && Boolean(matchedEdgeIds?.has(id));
    if (!active && !matched) {
      group.setAttribute("opacity", "0.22");
      continue;
    }
    const color = active ? "#2563eb" : "#d97706";
    const haloColor = active ? "#2563eb" : "#f59e0b";
    const haloOpacity = active ? "0.28" : "0.24";
    const boost = active ? 1.5 : 1;
    const haloBoost = active ? 8 : 6;
    group.setAttribute("opacity", "1");
    if (isLabel && active) {
      group.removeAttribute("display");
      group.setAttribute("display", "inline");
    }
    for (const el of [group, ...group.querySelectorAll("*")]) {
      const tag = el.tagName.toLowerCase();
      const fill = el.getAttribute("fill");
      if (fill && fill !== "none") el.setAttribute("fill", color);
      if (tag === "text" || tag === "tspan") continue;
      const stroke = el.getAttribute("stroke");
      if (stroke && stroke !== "none") el.setAttribute("stroke", color);
    }
    if (isLabel) continue;
    for (const pathEl of [...group.querySelectorAll("path")]) {
      const width = parseFloat(pathEl.getAttribute("stroke-width"));
      const baseWidth = Number.isFinite(width) ? width : 2;
      if (!pathEl.hasAttribute("transform")) {
        const halo = pathEl.cloneNode(true);
        halo.setAttribute("fill", "none");
        halo.setAttribute("stroke", haloColor);
        halo.setAttribute("stroke-opacity", haloOpacity);
        halo.setAttribute("stroke-width", String(baseWidth + haloBoost));
        halo.removeAttribute("marker-start");
        halo.removeAttribute("marker-end");
        halo.setAttribute("data-search-halo", "1");
        pathEl.parentNode?.insertBefore(halo, pathEl);
      }
      pathEl.setAttribute("stroke", color);
      pathEl.setAttribute("stroke-opacity", "1");
      pathEl.setAttribute("stroke-width", String(baseWidth + boost));
    }
  }
  return new XMLSerializer().serializeToString(doc);
}

function applySearchHighlight() {
  const activeSearch = Boolean(
    searchState.open && searchState.query.trim().length > 0,
  );
  const matchedNodeIds = new Set();
  const matchedEdgeIds = new Set();
  let activeNodeId = null;
  let activeEdgeId = null;
  if (activeSearch) {
    searchState.matches.forEach((match, index) => {
      const isActive = index === searchState.active;
      if (match.kind === "node") {
        const id = match.collapsedProxy || match.id;
        matchedNodeIds.add(id);
        if (isActive) activeNodeId = id;
      } else {
        matchedEdgeIds.add(match.id);
        if (isActive) activeEdgeId = match.id;
        if (match.collapsedProxy) {
          matchedNodeIds.add(match.collapsedProxy);
          if (isActive) activeNodeId = match.collapsedProxy;
        }
      }
    });
  }
  searchHighlight = {
    active: activeSearch,
    matchedNodeIds,
    matchedEdgeIds,
    activeNodeId,
    activeEdgeId,
    matchedKey: [...matchedEdgeIds].sort().join("\u0001"),
  };
  const isolated = activeIsolation();
  for (const [id, button] of buttons.entries()) {
    button.classList.remove(
      "search-dim",
      "search-match",
      "search-active",
      "iso-dim",
      "present-dim",
      "present-focus",
    );
    if (activeSearch) {
      if (id === activeNodeId) button.classList.add("search-active");
      else if (matchedNodeIds.has(id)) button.classList.add("search-match");
      else button.classList.add("search-dim");
    } else if (isolated && !isolated.ids.has(id)) {
      button.classList.add("iso-dim");
    } else if (!activeSearch && presentState.active) {
      if (presentState.focusNodes.has(id))
        button.classList.add("present-focus");
      else if (
        presentState.dimUnrevealed &&
        !presentState.revealedNodes.has(id)
      )
        button.classList.add("present-dim");
    }
  }
  applySearchLines();
  showTrunks();
  renderPorts();
  renderMinimap();
}

function scrollActiveSearchResult() {
  const results = $("search-results");
  if (!results || results.hidden) return;
  const active = results.querySelector('.search-item[aria-selected="true"]');
  active?.scrollIntoView?.({ block: "nearest" });
}

function renderSearchResults() {
  const results = $("search-results");
  const count = $("search-count");
  const prev = $("search-prev");
  const next = $("search-next");
  if (!results || !count || !prev || !next) return;
  const hasQuery = Boolean(searchState.open && searchState.query.trim());
  const matches = searchState.matches;
  if (!hasQuery) {
    count.textContent = "";
    count.classList.remove("empty");
    prev.disabled = true;
    next.disabled = true;
    results.hidden = true;
    results.replaceChildren();
    return;
  }
  if (!matches.length) {
    count.textContent = "No matches";
    count.classList.add("empty");
    prev.disabled = true;
    next.disabled = true;
    results.hidden = true;
    results.replaceChildren();
    return;
  }
  const active = Math.max(0, Math.min(searchState.active, matches.length - 1));
  count.textContent = `${active + 1}/${matches.length}`;
  count.classList.remove("empty");
  prev.disabled = false;
  next.disabled = false;
  const locked = saving || conflict;
  const fragment = document.createDocumentFragment();
  matches.forEach((match, index) => {
    const item = document.createElement("div");
    item.className = "search-item";
    item.setAttribute("role", "option");
    item.setAttribute("aria-selected", String(index === active));
    item.dataset.index = String(index);
    item.addEventListener("pointerdown", (e) => e.preventDefault());
    const badge = document.createElement("span");
    badge.className = "search-badge";
    badge.textContent = match.badge;
    const main = document.createElement("span");
    main.className = "search-main";
    const title = document.createElement("span");
    title.className = "search-title";
    title.textContent = match.title;
    const sub = document.createElement("span");
    sub.className = "search-sub";
    sub.textContent = match.subtitle;
    main.append(title, sub);
    item.append(badge, main);
    if (match.collapsedProxy) {
      const reveal = document.createElement("button");
      reveal.type = "button";
      reveal.className = "search-reveal";
      reveal.textContent = "Reveal";
      reveal.title = "Expand the collapsed boundary and reveal this match";
      reveal.setAttribute("aria-label", `Reveal ${match.title}`);
      reveal.disabled = locked;
      reveal.addEventListener("pointerdown", (e) => {
        e.preventDefault();
        e.stopPropagation();
      });
      reveal.onclick = (e) => {
        e.stopPropagation();
        revealSearchMatch(match);
      };
      item.append(reveal);
    }
    item.onclick = () => focusSearchMatch(index);
    fragment.append(item);
  });
  results.replaceChildren(fragment);
  results.hidden = false;
}

function edgeSearchGeometry(edge) {
  const byId = new Map((graph?.nodes ?? []).map((node) => [node.id, node]));
  const sourceId = resolvedEndpointId(edge.source) ?? edge.source;
  const targetId = resolvedEndpointId(edge.target) ?? edge.target;
  const points = [];
  const source = byId.get(sourceId) ?? byId.get(edge.source);
  const target = byId.get(targetId) ?? byId.get(edge.target);
  const sourceCenter = nodeCenter(source);
  const targetCenter = nodeCenter(target);
  if (sourceCenter) points.push(sourceCenter);
  if (targetCenter) points.push(targetCenter);
  for (const waypoint of edge.waypoints ?? []) {
    if (Number.isFinite(waypoint?.x) && Number.isFinite(waypoint?.y))
      points.push({ x: waypoint.x, y: waypoint.y });
  }
  if (!points.length) return null;
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const point of points) {
    minX = Math.min(minX, point.x);
    maxX = Math.max(maxX, point.x);
    minY = Math.min(minY, point.y);
    maxY = Math.max(maxY, point.y);
  }
  return {
    cx: (minX + maxX) / 2,
    cy: (minY + maxY) / 2,
    w: maxX - minX,
    h: maxY - minY,
  };
}

function focusSearchMatch(index) {
  const matches = searchState.matches;
  if (!matches.length) {
    searchState.active = -1;
    renderSearchResults();
    applySearchHighlight();
    return;
  }
  const next = ((index % matches.length) + matches.length) % matches.length;
  searchState.active = next;
  renderSearchResults();
  scrollActiveSearchResult();
  applySearchHighlight();
  const match = matches[next];
  if (!match || !graph) return;
  const width = canvas.clientWidth;
  const height = canvas.clientHeight;
  if (match.kind === "node" || match.collapsedProxy) {
    const targetId = match.collapsedProxy || match.id;
    const node = graph.nodes?.find((item) => item.id === targetId);
    if (!node) return;
    let z;
    if (node.width > 260 || node.height > 180) {
      z = Math.min(
        (width - 56 * 2) / Math.max(node.width, 1),
        (height - 56 * 2) / Math.max(node.height, 1),
      );
      z = Math.max(0.25, Math.min(1.25, z));
    } else {
      z = zoom >= 0.85 && zoom <= 1.35 ? zoom : 1;
    }
    animateViewportTo({
      x: width / 2 - (node.x + node.width / 2) * z,
      y: height / 2 - (node.y + node.height / 2) * z,
      zoom: z,
    });
    return;
  }
  const edge = (graph.edges ?? []).find((item) => item.id === match.id);
  if (!edge) return;
  const box = edgeSearchGeometry(edge);
  if (!box) return;
  const margin = 120;
  const padding = 128;
  const keep =
    zoom >= 0.8 &&
    zoom <= 1.35 &&
    box.w * zoom <= width - margin &&
    box.h * zoom <= height - margin;
  let z = zoom;
  if (!keep) {
    z = Math.min(
      (width - padding * 2) / Math.max(box.w, 1),
      (height - padding * 2) / Math.max(box.h, 1),
    );
    z = Math.max(0.25, Math.min(1.25, z));
  }
  animateViewportTo({
    x: width / 2 - box.cx * z,
    y: height / 2 - box.cy * z,
    zoom: z,
  });
}

function stepSearch(delta) {
  const count = searchState.matches.length;
  if (!count) return;
  const current =
    searchState.active < 0 ? (delta > 0 ? -1 : 0) : searchState.active;
  const next = (((current + delta) % count) + count) % count;
  focusSearchMatch(next);
}

function collapsedAncestorsForMatch(match) {
  const byId = new Map((graph?.nodes ?? []).map((node) => [node.id, node]));
  const roots = [];
  if (match.kind === "node") {
    const node = byId.get(match.id);
    if (node) roots.push(node);
  } else {
    const edge = (graph?.edges ?? []).find((item) => item.id === match.id);
    if (edge) {
      const source = byId.get(edge.source);
      const target = byId.get(edge.target);
      if (source) roots.push(source);
      if (target) roots.push(target);
    }
  }
  const boundaries = new Map();
  const depthOf = (node) => {
    const seen = new Set();
    let depth = 0;
    let cursor = node?.parent;
    while (cursor && !seen.has(cursor)) {
      seen.add(cursor);
      depth++;
      cursor = byId.get(cursor)?.parent;
    }
    return depth;
  };
  for (const root of roots) {
    const seen = new Set([root.id]);
    let cursor = byId.get(root.parent);
    while (cursor && !seen.has(cursor.id)) {
      seen.add(cursor.id);
      if (cursor.collapsed) boundaries.set(cursor.id, cursor);
      cursor = byId.get(cursor.parent);
    }
  }
  return [...boundaries.values()].sort((a, b) => depthOf(a) - depthOf(b));
}

function revealSearchMatch(match) {
  if (!match?.collapsedProxy || saving || conflict || !graph) return;
  const allBoundaries = collapsedAncestorsForMatch(match);
  const boundaries = allBoundaries.filter((node) => !node.locked);
  if (!boundaries.length) {
    if (allBoundaries.length)
      status("Layer is locked — unlock in Layers to edit");
    return;
  }
  for (const boundary of boundaries) {
    boundary.collapsed = false;
    const button = buttons.get(boundary.id);
    if (button) syncFrameToggle(boundary, button);
  }
  undo.push({
    collapse: {
      ids: boundaries.map((node) => node.id),
      before: true,
      after: false,
    },
  });
  redo.length = 0;
  searchRevealTarget = { kind: match.kind, id: match.id };
  const label =
    boundaries.length === 1
      ? firstLine(boundaries[0].label) || "boundary"
      : `${boundaries.length} boundaries`;
  const message = `Revealed ${label}`;
  collapseStatus = message;
  status(message);
  controls();
  preview().then(() => {
    if (collapseStatus === message) collapseStatus = null;
  });
}

function refreshSearch(focusFirst = false) {
  if (!searchState.open) return;
  const current = searchState.matches[searchState.active];
  const matches = runSearchQuery(searchState.query);
  searchState.matches = matches;
  if (!matches.length) {
    searchState.active = -1;
    renderSearchResults();
    applySearchHighlight();
    return;
  }
  if (focusFirst) {
    searchState.active = 0;
    focusSearchMatch(0);
    return;
  }
  let next = -1;
  if (current) {
    next = matches.findIndex(
      (item) => item.kind === current.kind && item.id === current.id,
    );
  }
  if (next < 0) {
    next = Math.min(Math.max(searchState.active, 0), matches.length - 1);
  }
  searchState.active = next;
  renderSearchResults();
  applySearchHighlight();
  scrollActiveSearchResult();
}

function syncSearchAfterChange() {
  if (!searchState.open || !searchState.query.trim()) return;
  const target = searchRevealTarget;
  refreshSearch(false);
  if (!target) return;
  searchRevealTarget = null;
  const index = searchState.matches.findIndex(
    (item) => item.kind === target.kind && item.id === target.id,
  );
  if (index >= 0) focusSearchMatch(index);
}

function openSearch() {
  if (!graph) return;
  setHistoryMenu(false);
  if (layoutOpen || layoutPreview || layoutPending) cancelLayoutPreview();
  setPaperMenu(false);
  setStyleMenu(false);
  setViewsMenu(false);
  if (pagesOpen) setPagesMenu(false);
  if (linkPagePopoverOpen) setLinkPagePopover(false);
  closeComponentPopover();
  if (componentsOpen) setComponentsMenu(false);
  if (portsPopoverOpen) setPortsPopover(false);
  if (slashState) closeSlash(false);
  searchState.open = true;
  const bar = $("search-bar");
  const input = $("search-input");
  if (bar) bar.hidden = false;
  $("find")?.setAttribute("aria-expanded", "true");
  if (input) input.value = searchState.query;
  if (searchState.query.trim()) {
    refreshSearch(false);
  } else {
    renderSearchResults();
    applySearchHighlight();
  }
  if (input) {
    input.focus({ preventScroll: true });
    input.select();
  }
}

function closeSearch() {
  const wasOpen = searchState.open;
  searchState.open = false;
  searchState.active = -1;
  searchRevealTarget = null;
  const bar = $("search-bar");
  if (bar) bar.hidden = true;
  $("find")?.setAttribute("aria-expanded", "false");
  applySearchHighlight();
  renderSearchResults();
  if (wasOpen) canvas.focus({ preventScroll: true });
}

function taskTraySelectedNodes() {
  return orderedSelectedNodes().filter(
    (node) => !node.locked && !node.userHidden && !node.hidden,
  );
}

function multiGroupInfo(selected) {
  const commonParent = selected[0]?.parent ?? null;
  if (selected.length < 2) return { commonParent, canGroup: false };
  const sameParent = selected.every(
    (node) => (node.parent ?? null) === commonParent,
  );
  if (!sameParent) return { commonParent, canGroup: false };
  const byId = new Map((graph?.nodes ?? []).map((node) => [node.id, node]));
  const selectedIds = new Set(selected.map((node) => node.id));
  const hasAncestor = selected.some((node) => {
    const seen = new Set();
    let cursor = node.parent ?? null;
    while (cursor && !seen.has(cursor)) {
      if (selectedIds.has(cursor)) return true;
      seen.add(cursor);
      cursor = byId.get(cursor)?.parent ?? null;
    }
    return false;
  });
  return { commonParent, canGroup: !hasAncestor };
}

function resolveTaskTray() {
  const hasTools = Boolean(graph?.shapes);
  if (
    !graph?.shapes ||
    !hasTools ||
    saving ||
    conflict ||
    !!editor ||
    historyScrub ||
    historyPending ||
    presentState.active ||
    !!radialState ||
    (focus.on && !focus.revealed)
  )
    return null;
  if (["rectangle", "diamond", "ellipse", "triangle"].includes(tool))
    return { kind: "shape", shape: tool };
  if (tool === "arrow" || tool === "line") return { kind: "connect", tool };
  if (tool === "pencil") return { kind: "pencil" };
  if (tool === "eraser") return { kind: "eraser" };
  if (tool === "select") {
    const selected = taskTraySelectedNodes();
    if (selected.length < 2) return null;
    const info = multiGroupInfo(selected);
    const anyPinned = selected.some(
      (node) => !isStroke(node.kind) && Boolean(node.pinned),
    );
    return {
      kind: "multi",
      count: selected.length,
      alignable: selected.length,
      canGroup: info.canGroup,
      anyPinned,
    };
  }
  return null;
}

function trayPalette(entries) {
  if (!Array.isArray(entries)) return [];
  const out = [];
  for (const entry of entries) {
    if (Array.isArray(entry) && entry.length >= 2) {
      const colour = Number(entry[1]);
      if (Number.isFinite(colour))
        out.push({ name: String(entry[0] ?? ""), colour: Math.round(colour) });
    } else if (entry && typeof entry === "object") {
      const colour = Number(entry.colour ?? entry.color ?? entry.value);
      if (Number.isFinite(colour))
        out.push({
          name: String(entry.name ?? entry.label ?? ""),
          colour: Math.round(colour),
        });
    }
  }
  return out;
}

function trayBadge(text) {
  const badge = document.createElement("span");
  badge.className = "tray-badge";
  badge.textContent = text;
  return badge;
}

function traySep() {
  const sep = document.createElement("span");
  sep.className = "tray-sep";
  sep.setAttribute("aria-hidden", "true");
  return sep;
}

function traySeg(label, buttons) {
  const seg = document.createElement("div");
  seg.className = "tray-seg";
  seg.setAttribute("role", "group");
  seg.setAttribute("aria-label", label);
  for (const button of buttons) seg.append(button);
  return seg;
}

function trayButton({
  text,
  id,
  action,
  attrs,
  pressed,
  disabled,
  title,
  label,
  className,
  onClick,
}) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "tray-btn" + (className ? ` ${className}` : "");
  if (id) button.id = id;
  if (action) button.dataset.trayAction = action;
  if (attrs)
    for (const [key, value] of Object.entries(attrs))
      if (value != null) button.setAttribute(key, String(value));
  button.textContent = text ?? "";
  if (title) button.title = title;
  button.setAttribute("aria-label", label ?? title ?? text ?? "");
  if (pressed != null)
    button.setAttribute("aria-pressed", String(Boolean(pressed)));
  button.disabled = Boolean(disabled);
  if (onClick) button.onclick = onClick;
  return button;
}

function traySwatch({
  colour,
  text,
  label,
  title,
  pressed,
  disabled,
  action,
  attrs,
  className,
  onClick,
}) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "tray-swatch" + (className ? ` ${className}` : "");
  if (action) button.dataset.trayAction = action;
  if (attrs)
    for (const [key, value] of Object.entries(attrs))
      if (value != null) button.setAttribute(key, String(value));
  if (colour != null && Number.isFinite(Number(colour))) {
    const n = Number(colour);
    button.style.setProperty("--colour", rgb(n));
    const r = (n >> 16) & 0xff,
      g = (n >> 8) & 0xff,
      b = n & 0xff;
    const lum = 0.299 * r + 0.587 * g + 0.114 * b;
    button.style.setProperty("--ink", lum > 160 ? "#172c47" : "#ffffff");
  }
  button.textContent = text ?? "";
  if (label) button.setAttribute("aria-label", label);
  if (title) button.title = title;
  if (pressed != null)
    button.setAttribute("aria-pressed", String(Boolean(pressed)));
  button.disabled = Boolean(disabled);
  if (onClick) button.onclick = onClick;
  return button;
}

function traySwatches({
  label,
  current,
  palette,
  dataAttr,
  autoAction,
  colourAction,
  setValue,
}) {
  const wrap = document.createElement("div");
  wrap.className = "tray-swatches";
  wrap.setAttribute("role", "group");
  wrap.setAttribute("aria-label", `${label} colours`);
  wrap.append(
    traySwatch({
      className: "auto",
      text: "A",
      label: `${label}: Auto`,
      title: `${label}: Auto`,
      action: autoAction,
      attrs: { [dataAttr]: "auto" },
      pressed: current == null,
      onClick: () => {
        setValue(null);
      },
    }),
  );
  for (const { name, colour } of palette) {
    const hex = rgb(colour);
    wrap.append(
      traySwatch({
        label: `${label}: ${name}`,
        title: `${label}: ${name} · ${hex.toUpperCase()}`,
        action: colourAction,
        attrs: { [dataAttr]: hex },
        colour,
        pressed: current === colour,
        onClick: () => {
          setValue(colour);
        },
      }),
    );
  }
  return wrap;
}

function trayWidths({ label, entries, current, dataAttr, action, setValue }) {
  const buttons = (Array.isArray(entries) ? entries : []).map((entry) => {
    const value = entry && Object.hasOwn(entry, "value") ? entry.value : null;
    const text = String(entry?.label ?? value ?? "Auto");
    return trayButton({
      text,
      action,
      attrs: { [dataAttr]: value == null ? "auto" : String(value) },
      pressed: current === value,
      title: `${label}: ${text}`,
      onClick: () => {
        setValue(value);
      },
    });
  });
  return traySeg(label, buttons);
}

function trayKeepButton(label) {
  const sticky = resolveToolDefaults(
    workspaceToolDefaults,
    docToolDefaults,
  ).sticky;
  return trayButton({
    text: "Keep",
    id: "tray-keep",
    action: "keep",
    pressed: sticky,
    title: sticky
      ? "Keep drawing · Esc returns to Select"
      : "Keep drawing after each shape or connector",
    label,
    onClick: () => {
      toggleStickyDefault();
    },
  });
}

const shapeTrayLabels = {
  rectangle: "Rectangle",
  diamond: "Diamond",
  ellipse: "Ellipse",
  triangle: "Triangle",
};

function setDefaultsStatus(text, clearAfter = 0) {
  if (defaultsStatusTimer) {
    clearTimeout(defaultsStatusTimer);
    defaultsStatusTimer = 0;
  }
  defaultsMenuStatus = text ?? "";
  const statusEl = trayDefaultsPopover?.querySelector(".tray-pop-status");
  if (statusEl) statusEl.textContent = defaultsMenuStatus;
  if (defaultsMenuStatus && clearAfter > 0) {
    defaultsStatusTimer = setTimeout(() => {
      defaultsStatusTimer = 0;
      if (!defaultsMenuOpen) return;
      defaultsMenuStatus = "";
      const el = trayDefaultsPopover?.querySelector(".tray-pop-status");
      if (el) el.textContent = "";
    }, clearAfter);
  }
}

function setDefaultsMenu(open) {
  const next = Boolean(open) && Boolean(activeDefaultsTool(resolveTaskTray()));
  if (!next && defaultsStatusTimer) {
    clearTimeout(defaultsStatusTimer);
    defaultsStatusTimer = 0;
  }
  defaultsMenuOpen = next;
  if (!next) defaultsMenuStatus = "";
  renderTaskTray();
  renderDefaultsPopover();
}

function closeDefaultsMenu() {
  if (!defaultsMenuOpen && !defaultsMenuStatus && !defaultsStatusTimer) return;
  if (defaultsStatusTimer) {
    clearTimeout(defaultsStatusTimer);
    defaultsStatusTimer = 0;
  }
  defaultsMenuOpen = false;
  defaultsMenuStatus = "";
  if (taskTray?.childElementCount) renderTaskTray();
  else renderDefaultsPopover();
}

function toggleDefaultsMenu() {
  if (defaultsMenuOpen) {
    setDefaultsMenu(false);
    return;
  }
  const task = resolveTaskTray();
  if (!activeDefaultsTool(task)) return;
  if (defaultsStatusTimer) {
    clearTimeout(defaultsStatusTimer);
    defaultsStatusTimer = 0;
  }
  defaultsMenuOpen = true;
  defaultsMenuStatus = "";
  renderTaskTray();
  renderDefaultsPopover();
}

async function putWorkspaceDefaults(nextWs) {
  const response = await fetch("/api/workspace-defaults", {
    method: "PUT",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(nextWs),
  });
  let result = null;
  try {
    result = await response.json();
  } catch {
    result = null;
  }
  if (!response.ok)
    throw new Error(result?.error || "Could not save workspace defaults");
  return result ?? {};
}

async function saveActiveToolToWorkspace() {
  if (saving || conflict || defaultsBusy) return;
  const toolKey = activeDefaultsTool(resolveTaskTray());
  if (!toolKey) return;
  const resolved = resolveToolDefaults(workspaceToolDefaults, docToolDefaults);
  const nextWs = copyToolToDefaults(workspaceToolDefaults, toolKey, resolved);
  defaultsBusy = true;
  renderDefaultsPopover();
  setDefaultsStatus("Saving…");
  try {
    const reply = await putWorkspaceDefaults(nextWs);
    workspaceToolDefaults = normalizeToolDefaults(
      reply?.workspaceDefaults ?? nextWs,
    );
    if (graph) {
      graph.workspaceDefaults = cloneToolDefaults(workspaceToolDefaults);
      graph.resolvedDefaults =
        reply?.resolvedDefaults ??
        resolveToolDefaults(workspaceToolDefaults, docToolDefaults);
    }
    const copiesSticky =
      SHAPE_TOOL_KEYS.includes(toolKey) || CONNECT_TOOL_KEYS.includes(toolKey);
    let nextDoc = cloneToolDefaults(docToolDefaults);
    let docChanged = false;
    if (toolHasDefaults(nextDoc, toolKey)) {
      nextDoc = clearToolInDefaults(nextDoc, toolKey);
      docChanged = true;
    }
    if (copiesSticky && nextDoc.sticky === resolved.sticky) {
      delete nextDoc.sticky;
      docChanged = true;
    }
    defaultsBusy = false;
    if (docChanged) setDocToolDefaults(nextDoc);
    else {
      renderTaskTray();
      renderDefaultsPopover();
      controls();
    }
    setDefaultsStatus("Saved to workspace", 2200);
  } catch (e) {
    defaultsBusy = false;
    setDefaultsStatus(e?.message || "Could not save workspace default");
    renderTaskTray();
    renderDefaultsPopover();
  }
}

function resetActiveToolDocDefaults() {
  if (saving || conflict || defaultsBusy) return;
  const toolKey = activeDefaultsTool(resolveTaskTray());
  if (!toolKey || !toolHasDefaults(docToolDefaults, toolKey)) return;
  const changed = setDocToolDefaults(
    clearToolInDefaults(docToolDefaults, toolKey),
  );
  if (changed) setDefaultsStatus("Reset to workspace", 2200);
  renderDefaultsPopover();
}

async function resetActiveToolWorkspaceDefaults() {
  if (saving || conflict || defaultsBusy) return;
  const toolKey = activeDefaultsTool(resolveTaskTray());
  if (!toolKey || !toolHasDefaults(workspaceToolDefaults, toolKey)) return;
  const nextWs = clearToolInDefaults(workspaceToolDefaults, toolKey);
  defaultsBusy = true;
  renderDefaultsPopover();
  setDefaultsStatus("Saving…");
  try {
    const reply = await putWorkspaceDefaults(nextWs);
    workspaceToolDefaults = normalizeToolDefaults(
      reply?.workspaceDefaults ?? nextWs,
    );
    if (graph) {
      graph.workspaceDefaults = cloneToolDefaults(workspaceToolDefaults);
      graph.resolvedDefaults =
        reply?.resolvedDefaults ??
        resolveToolDefaults(workspaceToolDefaults, docToolDefaults);
    }
    defaultsBusy = false;
    renderTaskTray();
    renderDefaultsPopover();
    controls();
    setDefaultsStatus("Workspace default reset", 2200);
  } catch (e) {
    defaultsBusy = false;
    setDefaultsStatus(e?.message || "Could not reset workspace default");
    renderTaskTray();
    renderDefaultsPopover();
  }
}

function trayScopeButton(tool) {
  const scope = toolScope(tool, workspaceToolDefaults, docToolDefaults);
  return trayButton({
    text: SCOPE_LABELS[scope] ?? "Default",
    id: "tray-defaults-scope",
    action: "defaults-scope",
    className: "tray-scope-btn",
    attrs: {
      "data-scope": scope,
      "aria-haspopup": "dialog",
      "aria-expanded": String(defaultsMenuOpen),
    },
    title: `Tool default scope: ${SCOPE_LABELS[scope] ?? "Default"}`,
    label: "Tool default scope",
    onClick: () => toggleDefaultsMenu(),
  });
}

function renderDefaultsPopover() {
  if (!trayDefaultsPopover) return;
  const task = resolveTaskTray();
  const toolKey = defaultsMenuOpen ? activeDefaultsTool(task) : null;
  if (!toolKey) {
    if (!trayDefaultsPopover.hidden) trayDefaultsPopover.hidden = true;
    if (trayDefaultsPopover.childElementCount)
      trayDefaultsPopover.replaceChildren();
    trayDefaultsPopover.dataset.signature = "";
    return;
  }
  const scope = toolScope(toolKey, workspaceToolDefaults, docToolDefaults);
  const docHas = toolHasDefaults(docToolDefaults, toolKey);
  const wsHas = toolHasDefaults(workspaceToolDefaults, toolKey);
  const busy = Boolean(defaultsBusy || saving || conflict);
  const signature = JSON.stringify([toolKey, scope, docHas, wsHas, busy]);
  trayDefaultsPopover.hidden = false;
  if (
    trayDefaultsPopover.dataset.signature === signature &&
    trayDefaultsPopover.childElementCount
  ) {
    const statusEl = trayDefaultsPopover.querySelector(".tray-pop-status");
    if (statusEl) statusEl.textContent = defaultsMenuStatus;
    return;
  }
  const active = document.activeElement;
  const focusId =
    active && trayDefaultsPopover.contains(active) ? active.id : null;
  trayDefaultsPopover.dataset.signature = signature;
  const fragment = document.createDocumentFragment();
  const head = document.createElement("div");
  head.className = "tray-pop-head";
  const title = document.createElement("span");
  title.className = "tray-pop-title";
  title.textContent = `${toolDefaultsLabel(toolKey)} defaults`;
  const badge = document.createElement("span");
  badge.className = "tray-pop-badge";
  badge.dataset.scope = scope;
  badge.textContent = SCOPE_LABELS[scope] ?? "Default";
  head.append(title, badge);
  const actions = document.createElement("div");
  actions.className = "tray-pop-actions";
  const makeAction = ({
    id,
    text,
    title: hint,
    primary,
    disabled,
    onClick,
  }) => {
    const button = document.createElement("button");
    button.type = "button";
    button.id = id;
    button.className = "tray-pop-btn" + (primary ? " primary" : "");
    button.textContent = text;
    if (hint) button.title = hint;
    button.disabled = Boolean(disabled);
    button.onclick = onClick;
    return button;
  };
  actions.append(
    makeAction({
      id: "tray-save-workspace",
      text: "Save as workspace default",
      hint: "Use this tool's current settings across documents in this workspace",
      primary: true,
      disabled: busy,
      onClick: () => {
        void saveActiveToolToWorkspace();
      },
    }),
    makeAction({
      id: "tray-reset-doc",
      text: "Reset to workspace",
      hint: "Drop this document's override for this tool",
      disabled: busy || !docHas,
      onClick: () => resetActiveToolDocDefaults(),
    }),
    makeAction({
      id: "tray-reset-workspace",
      text: "Reset workspace default",
      hint: "Remove this tool from workspace defaults",
      disabled: busy || !wsHas,
      onClick: () => {
        void resetActiveToolWorkspaceDefaults();
      },
    }),
  );
  const statusEl = document.createElement("div");
  statusEl.className = "tray-pop-status";
  statusEl.setAttribute("role", "status");
  statusEl.setAttribute("aria-live", "polite");
  statusEl.textContent = defaultsMenuStatus;
  fragment.append(head, actions, statusEl);
  trayDefaultsPopover.replaceChildren(fragment);
  if (focusId) {
    const target = document.getElementById(focusId);
    if (target && trayDefaultsPopover.contains(target) && !target.disabled)
      target.focus({ preventScroll: true });
  }
}

function captureTrayFocus() {
  const active = document.activeElement;
  if (!active || !taskTray.contains(active) || active.tagName !== "BUTTON")
    return null;
  return { id: active.id || null, dataset: { ...active.dataset } };
}

function restoreTrayFocus(saved) {
  if (!saved) return;
  let target = saved.id ? document.getElementById(saved.id) : null;
  if (target && !taskTray.contains(target)) target = null;
  if (!target) {
    const keys = Object.keys(saved.dataset);
    if (keys.length)
      target =
        Array.from(taskTray.querySelectorAll("button")).find((button) =>
          keys.every((key) => button.dataset[key] === saved.dataset[key]),
        ) ?? null;
  }
  if (target && !target.disabled) target.focus({ preventScroll: true });
}

function syncTaskTrayMetrics() {
  if (!taskTray) return;
  const bottom = taskTray.hidden
    ? 0
    : taskTray.offsetTop + taskTray.offsetHeight;
  document.body.style.setProperty("--task-tray-bottom", `${bottom}px`);
}

function renderTaskTray() {
  if (!taskTray) return;
  const task = resolveTaskTray();
  document.body.classList.toggle("task-tray-open", Boolean(task));
  if (!task) {
    resetDefaultsMenuState();
    if (!taskTray.hidden) taskTray.hidden = true;
    if (taskTray.childElementCount) taskTray.replaceChildren();
    taskTray.dataset.signature = "";
    syncTaskTrayMetrics();
    renderDefaultsPopover();
    return;
  }
  taskTray.hidden = false;
  const catalog = taskTrayCatalog();
  const resolved = resolveToolDefaults(workspaceToolDefaults, docToolDefaults);
  const fillPalette = trayPalette(
    graph?.palette?.fill ?? graph?.palette?.fills,
  );
  const inkPalette = trayPalette(
    graph?.palette?.stroke ?? graph?.palette?.strokes,
  );
  const signature = JSON.stringify([
    task,
    docToolDefaults,
    workspaceToolDefaults,
    resolved,
    defaultsMenuOpen,
    arrangePending,
    catalog,
    fillPalette,
    inkPalette,
    graph?.markers ?? null,
    graph?.routes ?? null,
  ]);
  if (taskTray.dataset.signature === signature && taskTray.childElementCount) {
    syncTaskTrayMetrics();
    renderDefaultsPopover();
    return;
  }
  taskTray.dataset.signature = signature;
  const restore = captureTrayFocus();
  const fragment = document.createDocumentFragment();
  if (task.kind === "shape") {
    const shape = task.shape;
    const current = resolved[shape] ?? {
      fill: null,
      stroke: null,
      stroke_width: null,
    };
    fragment.append(
      trayBadge(shapeTrayLabels[shape] ?? shape),
      traySep(),
      traySwatches({
        label: "Fill",
        current: current.fill,
        palette: fillPalette,
        dataAttr: "data-tray-fill",
        autoAction: "fill-auto",
        colourAction: "fill",
        setValue: (value) => {
          if (value === current.fill) return;
          patchDocToolDefaults(shape, { fill: value });
        },
      }),
      traySep(),
      trayWidths({
        label: "Stroke width",
        entries: catalog.shapeWidths ?? DEFAULT_TASK_TRAY.shapeWidths,
        current: current.stroke_width,
        dataAttr: "data-tray-width",
        action: "width",
        setValue: (value) => {
          if (value === current.stroke_width) return;
          patchDocToolDefaults(shape, { stroke_width: value });
        },
      }),
      traySep(),
      trayKeepButton("Keep shape tool active after drawing"),
      traySep(),
      trayButton({
        text: "/ Insert",
        id: "tray-slash",
        action: "slash",
        title: "Insert shape or layout · /",
        onClick: () => openSlash(),
      }),
      traySep(),
      trayScopeButton(shape),
    );
  } else if (task.kind === "connect") {
    const isArrow = task.tool === "arrow";
    const activeTool = task.tool;
    const current = resolved[activeTool] ?? resolved.arrow;
    const routes =
      Array.isArray(catalog.routes) && catalog.routes.length
        ? catalog.routes
        : DEFAULT_TASK_TRAY.routes;
    const startCurrent = current.start_marker ?? "None";
    const endCurrent = current.end_marker ?? (isArrow ? "ArrowClosed" : "None");
    const startNext = nextMarker(startCurrent);
    const endNext = nextMarker(endCurrent);
    const activeRouteUi = routeToUi(current.route);
    fragment.append(
      trayBadge(isArrow ? "Arrow" : "Line"),
      traySep(),
      traySeg(
        "Route",
        routes.map((route) =>
          trayButton({
            text: String(route),
            action: "route",
            attrs: { "data-tray-route": route },
            pressed:
              routeToUi(route) === activeRouteUi ||
              String(route) === activeRouteUi,
            title: `${route} routing`,
            onClick: () => {
              const nextRoute = routeFromUi(route);
              if (nextRoute === current.route) return;
              patchDocToolDefaults(activeTool, { route: nextRoute });
            },
          }),
        ),
      ),
      traySep(),
      trayButton({
        text: "Dashed",
        id: "tray-dashed",
        action: "dashed",
        pressed: current.dashed,
        title: "Use dashed connectors",
        onClick: () => {
          const next = !current.dashed;
          if (next === current.dashed) return;
          patchDocToolDefaults(activeTool, { dashed: next });
        },
      }),
      traySep(),
      trayButton({
        text: `Start: ${markerNames[startCurrent] ?? startCurrent}`,
        id: "tray-marker-start",
        action: "marker-start",
        title: `Cycle start marker (next: ${markerNames[startNext] ?? startNext})`,
        onClick: () => {
          if (startNext === startCurrent) return;
          patchDocToolDefaults(activeTool, { start_marker: startNext });
        },
      }),
      trayButton({
        text: `End: ${markerNames[endCurrent] ?? endCurrent}`,
        id: "tray-marker-end",
        action: "marker-end",
        title: `Cycle end marker (next: ${markerNames[endNext] ?? endNext})`,
        onClick: () => {
          if (endNext === endCurrent) return;
          patchDocToolDefaults(activeTool, { end_marker: endNext });
        },
      }),
      traySep(),
      trayKeepButton("Keep connector tool active after drawing"),
      traySep(),
      trayScopeButton(activeTool),
    );
  } else if (task.kind === "pencil") {
    const current = resolved.pencil;
    fragment.append(
      trayBadge("Pencil"),
      traySep(),
      traySwatches({
        label: "Ink",
        current: current.color,
        palette: inkPalette,
        dataAttr: "data-tray-ink",
        autoAction: "ink-auto",
        colourAction: "ink",
        setValue: (value) => {
          if (value === current.color) return;
          patchDocToolDefaults("pencil", { color: value });
        },
      }),
      traySep(),
      trayWidths({
        label: "Pencil width",
        entries: catalog.pencilWidths ?? DEFAULT_TASK_TRAY.pencilWidths,
        current: current.width,
        dataAttr: "data-tray-ink-width",
        action: "ink-width",
        setValue: (value) => {
          if (value === current.width) return;
          patchDocToolDefaults("pencil", { width: value });
        },
      }),
      traySep(),
      trayButton({
        text: "Hold to shape",
        id: "tray-recognize",
        action: "recognize",
        pressed: current.recognize,
        title: current.recognize
          ? "Hold a closed loop to recognise a shape"
          : "Recognition off · draw freehand ink only",
        onClick: () => {
          const next = !current.recognize;
          if (next === current.recognize) return;
          patchDocToolDefaults("pencil", { recognize: next });
        },
      }),
      traySep(),
      trayButton({
        text: "Taper",
        id: "tray-taper",
        action: "taper",
        pressed: current.taper,
        title: "Taper stroke ends with velocity and pressure",
        onClick: () => {
          const next = !current.taper;
          if (next === current.taper) return;
          patchDocToolDefaults("pencil", { taper: next });
        },
      }),
      trayButton({
        text: "Smooth",
        id: "tray-smooth",
        action: "smooth",
        pressed: current.smoothing,
        title: "Smooth hand tremor along pencil strokes",
        onClick: () => {
          const next = !current.smoothing;
          if (next === current.smoothing) return;
          patchDocToolDefaults("pencil", { smoothing: next });
        },
      }),
      trayButton({
        text: "Gestures",
        id: "tray-gestures",
        action: "gestures",
        pressed: current.gestures,
        title: "Enable optional lasso, scratch-delete, and alignment gestures",
        onClick: () => {
          const next = !current.gestures;
          if (next === current.gestures) return;
          patchDocToolDefaults("pencil", { gestures: next });
        },
      }),
      traySep(),
      trayScopeButton("pencil"),
    );
  } else if (task.kind === "eraser") {
    const current = resolved.eraser;
    const hint = document.createElement("span");
    hint.className = "tray-hint";
    hint.textContent = "Drag across ink or links";
    fragment.append(
      trayBadge("Eraser"),
      traySep(),
      traySeg("Eraser mode", [
        trayButton({
          text: "Partial",
          action: "eraser",
          attrs: { "data-tray-eraser": "partial" },
          pressed: !current.whole,
          title: "Erase parts of strokes",
          onClick: () => {
            if (!current.whole) return;
            patchDocToolDefaults("eraser", { whole: false });
          },
        }),
        trayButton({
          text: "Whole",
          action: "eraser",
          attrs: { "data-tray-eraser": "whole" },
          pressed: current.whole,
          title: "Erase whole strokes and links",
          onClick: () => {
            if (current.whole) return;
            patchDocToolDefaults("eraser", { whole: true });
          },
        }),
      ]),
      traySep(),
      hint,
      traySep(),
      trayScopeButton("eraser"),
    );
  } else if (task.kind === "multi") {
    const actions =
      Array.isArray(catalog.alignActions) && catalog.alignActions.length
        ? catalog.alignActions
        : DEFAULT_TASK_TRAY.alignActions;
    const busy = arrangePending;
    fragment.append(trayBadge(`${task.count} selected`), traySep());
    let separatedDistribute = false;
    for (const entry of actions) {
      const id = String(entry?.id ?? "");
      const label = String(entry?.label ?? id);
      const minNodes = Number.isFinite(Number(entry?.minNodes))
        ? Number(entry.minNodes)
        : 2;
      if (id.startsWith("distribute") && !separatedDistribute) {
        fragment.append(traySep());
        separatedDistribute = true;
      }
      fragment.append(
        trayButton({
          text: label,
          action: "align",
          attrs: { "data-tray-align": id },
          disabled: busy || task.alignable < minNodes,
          title:
            minNodes > 2
              ? `${label} · needs ${minNodes}+ nodes`
              : `Align ${label}`,
          onClick: () => arrangeSelectedViaEngine(id),
        }),
      );
    }
    fragment.append(
      traySep(),
      trayButton({
        text: "Frame",
        id: "tray-group",
        action: "group",
        disabled: busy || !task.canGroup,
        title: task.canGroup
          ? "Group selection into a frame"
          : "Select sibling shapes to frame",
        onClick: () => groupSelectedInFrame(),
      }),
      trayButton({
        text: task.anyPinned ? "Unpin" : "Pin",
        id: "tray-pin",
        action: "pin",
        pressed: task.anyPinned,
        disabled: busy,
        title: task.anyPinned
          ? "Unpin selection from layout"
          : "Pin selection out of layout",
        onClick: () => toggleSelectedPinned(),
      }),
      trayButton({
        text: "Dup",
        id: "tray-dup",
        action: "dup",
        disabled: busy,
        title: "Duplicate selection",
        onClick: () => duplicateSelectedNodes(),
      }),
      trayButton({
        text: "Del",
        id: "tray-del",
        action: "del",
        className: "danger",
        disabled: busy,
        title: "Delete selection",
        onClick: () => deleteSelectedNodes(),
      }),
    );
  }
  taskTray.replaceChildren(fragment);
  restoreTrayFocus(restore);
  syncTaskTrayMetrics();
  renderDefaultsPopover();
}

function groupSelectedInFrame() {
  if (
    !graph?.shapes ||
    saving ||
    conflict ||
    drag ||
    editor ||
    historyScrub ||
    historyPending ||
    presentState.active ||
    radialState ||
    arrangePending ||
    tool !== "select"
  )
    return false;
  const selected = taskTraySelectedNodes();
  if (selected.length < 2) return false;
  const info = multiGroupInfo(selected);
  if (!info.canGroup) return false;
  const padding = 24;
  const topInset = 48;
  const minX = Math.min(...selected.map((node) => node.x));
  const minY = Math.min(...selected.map((node) => node.y));
  const maxX = Math.max(...selected.map((node) => node.x + node.width));
  const maxY = Math.max(...selected.map((node) => node.y + node.height));
  const boundaryZ = graph.nodes
    .filter((node) => node.kind === "Boundary")
    .map((node) => Number(node.z ?? 0))
    .filter(Number.isFinite);
  const childZ = selected
    .map((node) => Number(node.z ?? 0))
    .filter(Number.isFinite);
  const frame = {
    id: `frame-${crypto.randomUUID()}`,
    kind: "Boundary",
    label: "Frame",
    x: minX - padding,
    y: minY - topInset,
    width: Math.max(160, maxX - minX + padding * 2),
    height: Math.max(96, maxY - minY + topInset + padding),
    z: Math.min(0, ...boundaryZ, ...childZ) - 1,
    sketch:
      normalizeVisualStyle(graph.style) !== "clean"
        ? false
        : Boolean(graph.sketch),
    frame: { ...defaultFrameStyle(), padding },
    resize: defaultFrameResize(),
    draggable: true,
    editableLabel: true,
    collapsed: false,
    childCount: selected.length,
    proxyCount: 0,
    hidden: false,
    userHidden: false,
    locked: false,
    pinned: false,
    parent: info.commonParent,
  };
  graph.nodes.push(frame);
  mount(frame);
  const children = selected.map((node) => ({
    node,
    parent: node.parent ?? null,
  }));
  for (const child of children) child.node.parent = frame.id;
  selection.clear();
  selectionOrder = [];
  selection.add(frame);
  syncSelectionOrder();
  layersState.selectedId = frame.id;
  for (const node of graph.nodes)
    buttons.get(node.id)?.classList.toggle("chosen", selection.has(node));
  undo.push({ groupFrame: { frame, children } });
  redo.length = 0;
  refreshBoundarySymbols();
  preview();
  controls("Grouped in frame");
  buttons.get(frame.id)?.focus({ preventScroll: true });
  return true;
}

async function arrangeSelectedViaEngine(action) {
  if (
    !graph?.shapes ||
    saving ||
    conflict ||
    drag ||
    editor ||
    historyScrub ||
    historyPending ||
    presentState.active ||
    radialState ||
    arrangePending
  )
    return false;
  const catalog = taskTrayCatalog();
  const actionInfo = (catalog.alignActions ?? []).find(
    (entry) => entry?.id === action,
  );
  if (!actionInfo) return false;
  const nodes = taskTraySelectedNodes();
  const minNodes = Number.isFinite(Number(actionInfo.minNodes))
    ? Number(actionInfo.minNodes)
    : 2;
  if (nodes.length < minNodes) return false;
  const sourceGraph = graph;
  arrangePending = true;
  renderTaskTray();
  let message = "";
  try {
    const result = await request("/api/preview", "POST", {
      ...changes(),
      arrange_preview: { node_ids: nodes.map((node) => node.id), action },
    });
    if (graph !== sourceGraph) return false;
    const arrange =
      result?.arrangePreview && typeof result.arrangePreview === "object"
        ? result.arrangePreview
        : result;
    const positions =
      arrange?.positions && typeof arrange.positions === "object"
        ? arrange.positions
        : {};
    const changed = [];
    for (const node of graph.nodes) {
      const pos = positions[node.id];
      if (!pos) continue;
      const x = Number(pos.x);
      const y = Number(pos.y);
      if (!Number.isFinite(x) || !Number.isFinite(y)) continue;
      if (node.x === x && node.y === y) continue;
      changed.push({ node, x, y });
    }
    if (!changed.length) {
      message = "Already arranged";
      return false;
    }
    const before = snapshot(changed.map(({ node }) => node));
    for (const { node, x, y } of changed) {
      node.x = x;
      node.y = y;
      if (buttons.has(node.id)) place(node);
    }
    undo.push(before);
    redo.length = 0;
    const moved = Number(arrange?.moved ?? 0);
    const count = Number.isFinite(moved) && moved > 0 ? moved : changed.length;
    showGrips();
    renderPorts();
    renderMinimap();
    syncSearchAfterChange();
    preview();
    message = `Arranged ${count} node${count === 1 ? "" : "s"}`;
    return true;
  } catch (error) {
    if (graph === sourceGraph)
      message = error.message || "Arrange preview unavailable";
    return false;
  } finally {
    arrangePending = false;
    if (graph === sourceGraph) controls(message || undefined);
  }
}

window.addEventListener("resize", syncTaskTrayMetrics);

function controls(message) {
  if ((saving || conflict) && slashState) closeSlash(false);
  if (layoutWrap) {
    layoutWrap.hidden = graph?.board !== "architecture";
    if (layoutWrap.hidden && (layoutOpen || layoutPreview || layoutPending)) {
      layoutPreviewAbort?.abort();
      layoutPreviewAbort = null;
      layoutPending = false;
      layoutPreview = null;
      layoutOpen = false;
      layoutMenu.hidden = true;
      layoutBtn.setAttribute("aria-expanded", "false");
    }
  }
  const historyPreviewActive = Boolean(historyScrub);
  const historyLocked = historyPreviewActive || historyPending;
  const [selectedShape] = selection;
  const lockedSelected = Boolean(selectedShape?.locked);
  if (lockedSelected && brushing) brushing = false;
  const changed = historyPreviewActive
    ? Boolean(historyScrub.baselineDirty)
    : dirty(changes());
  const dirtyNow = layoutPreview ? layoutPreview.baselineDirty : changed;
  if (layoutApply)
    layoutApply.disabled = !layoutPreview || layoutPending || editingBlocked();
  showTrunks();
  showRoute();
  const frameSelected =
    selection.size === 1 && selectedShape?.kind === "Boundary";
  const portsSelected =
    selection.size === 1 &&
    Boolean(selectedShape) &&
    !selectedShape.locked &&
    !selectedShape.hidden &&
    Boolean(selectedShape.portsEditable);
  const linkSelected =
    graph?.board === "architecture" &&
    selection.size === 1 &&
    Boolean(selectedShape) &&
    !selectedShape.locked &&
    !selectedShape.hidden &&
    Boolean(selectedShape.linkEditable);
  const textSelected =
    selection.size === 1 &&
    Boolean(selectedShape) &&
    !selectedShape.locked &&
    !selectedShape.hidden &&
    Boolean(selectedShape.textEditable);
  const componentSelected =
    componentsSupported() &&
    selection.size === 1 &&
    Boolean(selectedShape) &&
    !selectedShape.locked &&
    !selectedShape.hidden &&
    !selectedShape.userHidden &&
    (Boolean(selectedShape.componentEditable) ||
      (Boolean(selectedShape.componentId) &&
        Boolean(componentById(selectedShape.componentId))));
  const roleSelected = Boolean(roleEligibleNode());
  $("format").hidden =
    !!editor ||
    !!drag?.probe ||
    historyLocked ||
    (!selectedShape?.appearance &&
      !frameSelected &&
      !portsSelected &&
      !linkSelected &&
      !textSelected &&
      !componentSelected &&
      !roleSelected) ||
    lockedSelected ||
    tool !== "select";
  showStyle();
  showGrips();
  syncPortsPopover();
  syncLinkPagePopover();
  syncPaperControls();
  syncStyleControls();
  renderViews();
  renderPresentMenu();
  renderPagesMenu();
  renderComponentsMenu();
  renderBreadcrumbs();
  renderMinimap();
  renderLayers();
  syncHistoryChrome();
  for (const button of document.querySelectorAll(
    "#search-results .search-reveal",
  ))
    button.disabled = saving || conflict || historyLocked;
  $("copy").disabled = $("brush").disabled =
    saving ||
    historyLocked ||
    selection.size !== 1 ||
    lockedSelected ||
    !selectedShape?.appearance;
  $("paste").disabled =
    saving ||
    historyLocked ||
    !copied ||
    conflict ||
    lockedSelected ||
    !selectedShape?.appearance;
  $("brush").setAttribute("aria-pressed", String(brushing));
  $("brush").textContent = brushing ? "Done" : "Brush";
  canvas.classList.toggle("painting", brushing);
  $("save").disabled =
    Boolean(layoutPreview) ||
    saving ||
    conflict ||
    historyLocked ||
    !changed ||
    Boolean(drag);
  $("exit-focus").classList.toggle("dirty", dirtyNow && !conflict);
  $("exit-focus").classList.toggle("conflict", conflict);
  $("exit-focus-label").textContent = conflict
    ? "Reload file · Exit focus"
    : "Exit focus";
  $("undo").disabled = saving || historyLocked || Boolean(drag) || !undo.length;
  $("redo").disabled = saving || historyLocked || Boolean(drag) || !redo.length;
  status(
    message ||
      (historyPending
        ? "Loading version…"
        : historyPreviewActive
          ? `Previewing ${historyScrub.label || "version"} · Restore, recover an object, or Esc to return`
          : layoutPreview
            ? `Previewing ${layoutPreview.label} · Apply or Esc to cancel`
            : conflict
              ? "File changed. Reload before saving."
              : tool === "eraser"
                ? `${changed ? "Unsaved changes · " : ""}Erase ink and connectors · Shift for whole strokes · Esc cancels`
                : isLinkTool(tool)
                  ? `${changed ? "Unsaved changes · " : ""}Drag to connect shapes or draw a loose ${tool} · Shift for 45° steps · Esc to cancel`
                  : tool === "pencil"
                    ? `${changed ? "Unsaved changes · " : ""}Hold a closed loop for a shape · Esc cancels · V to select`
                    : tool !== "select"
                      ? "Click or drag to draw · Shift for equal sides · Enter to place and label · Esc to cancel"
                      : brushing
                        ? "Click shapes to paint · Esc to finish"
                        : selectedEdge && !editor
                          ? selectedEdge.link.waypoints?.length
                            ? "Drag an end to reconnect · Orange moves the bend · Changing route clears bends"
                            : `${changed ? "Unsaved changes · " : ""}Enter to edit label · Esc to deselect`
                          : selection.size === 1 &&
                              isStroke([...selection][0].kind)
                            ? `${changed ? "Unsaved changes · " : ""}Drag the stroke to move it · Drag a handle to resize`
                            : branchSource() && !editor
                              ? `${changed ? "Unsaved changes · " : ""}[ ] to change shape · Right-click an arrow to choose the next shape`
                              : changed
                                ? "Unsaved changes"
                                : graph.board === "architecture"
                                  ? "Double-click a shape or connector to label it · Double-click blank space for a note"
                                  : "Drag a box or use the arrow keys to move it."),
  );
  renderTaskTray();
}

function queueReflowFrames(list) {
  for (const item of list ?? []) {
    if (!item?.id) continue;
    const directive = { id: item.id };
    if (Number.isFinite(item.constrain_width))
      directive.constrain_width = item.constrain_width;
    pendingReflowFrames.set(item.id, directive);
  }
}

function takeReflowFrames() {
  if (!pendingReflowFrames.size) return null;
  const list = Array.from(pendingReflowFrames.values());
  pendingReflowFrames.clear();
  return list;
}

function frameRemovalSplit(layout) {
  const remove = layout?.remove_nodes;
  const parents = layout?.parents;
  if (
    !Array.isArray(remove) ||
    !remove.length ||
    !parents ||
    typeof parents !== "object" ||
    !Object.keys(parents).length
  )
    return null;
  const removed = new Set(remove);
  const baselineById = new Map(
    (original ?? []).map((entry) => [entry.n.id, entry]),
  );
  const split = [];
  for (const id of removed) {
    const entry = baselineById.get(id);
    if (!entry || entry.kind !== "Boundary") continue;
    const surviving = (original ?? []).filter(
      (child) => (child.parent ?? null) === id && !removed.has(child.n.id),
    );
    if (
      surviving.length &&
      surviving.every(
        (child) =>
          Object.hasOwn(parents, child.n.id) && parents[child.n.id] !== id,
      )
    )
      split.push(id);
  }
  return split.length ? { removeIds: split } : null;
}

function previewLayoutForSplit(layout, split) {
  if (!split?.removeIds.length) return layout;
  const skip = new Set(split.removeIds);
  return {
    ...layout,
    remove_nodes: (layout.remove_nodes ?? []).filter((id) => !skip.has(id)),
  };
}

// Keep one request in flight. Render its result even if the pointer is moving.
async function preview(reflowFrames = null) {
  if (historyScrub || historyPending) {
    pendingReflowFrames.clear();
    return false;
  }
  if (reflowFrames?.length) queueReflowFrames(reflowFrames);
  generation++;
  const target = generation;
  if (previewing)
    return new Promise((resolve) => previewWaiters.push({ target, resolve }));
  if (saving || conflict) {
    pendingReflowFrames.clear();
    return false;
  }
  previewing = true;
  pending = new AbortController();
  let lastVersion = 0;
  let applied = false;
  try {
    let version;
    do {
      version = generation;
      const edits = changes();
      const resultStyle = normalizeVisualStyle(graph?.style);
      if (graph?.shapes && resultStyle !== previewedStyle)
        edits.style = resultStyle;
      const reflow = takeReflowFrames();
      if (reflow) edits.reflow_frames = reflow;
      if (drag?.eraser)
        edits.erase = { samples: drag.samples, zoom, whole: !!drag.whole };
      if (selectedEdge) edits.focus_edge = selectedEdge.link.id;
      if (drag?.probe?.point) edits.probe = drag.probe;
      if (drag?.labelDrag) edits.drag_label = drag.labelDrag;
      if (drag?.insert) {
        edits.insert = { node: drag.insert.id, zoom };
        if (drag.ghost) edits.add_nodes.push(nodeDraft(drag.insert));
      }
      const result = dirty(edits)
        ? await request(
            "/api/preview",
            "POST",
            previewLayoutForSplit(edits, frameRemovalSplit(edits)),
            pending.signal,
          )
        : baselinePreview();
      lastVersion = version;
      if (edits.erase) {
        if (drag?.eraser && version === generation) showSweep(result);
        continue;
      }
      if (result.labelDrag && drag?.edgeLabel != null) {
        drag.latestPlacement = result.labelDrag.placement;
      }
      applyTrunksResult(result);
      applyResultShapes(result);
      if (
        !saving &&
        (!(edits.probe || edits.insert) || version === generation)
      ) {
        if (!selectedEdge || version === generation || drag?.bend != null)
          connections(result.connections, result.highlight);
        if (result.arrow) showTarget(result.arrow);
        if (version === generation || drag?.direction) {
          const visibility = applyVisibility(result);
          if (result.symbols) applyResultSymbols(result.symbols);
          if (edits.style !== undefined && result.symbols)
            previewedStyle = resultStyle;
          renderNodes(result, version === generation);
          if (visibility) {
            refreshBoundarySymbols();
            showGrips();
            renderMinimap();
            const note = collapseStatus;
            collapseStatus = null;
            controls(note || undefined);
          }
        }
        if (version === generation && (drag?.insert || drag?.outlined)) {
          if (drag.released) finish(false, result.split);
          else showInsertion(result.split);
        }
      }
    } while (version !== generation && !saving);
    applied = !saving && lastVersion === generation;
  } catch (e) {
    if (e.name !== "AbortError") {
      searchRevealTarget = null;
      if (drag?.probe) endArrow();
      if (drag?.insert || drag?.eraser) finish(true);
      controls(e.message);
    }
  } finally {
    previewing = false;
    pending = null;
    const waiters = previewWaiters;
    previewWaiters = [];
    for (const waiter of waiters)
      waiter.resolve(applied && waiter.target <= lastVersion);
  }
}

function applyResultShapes(result) {
  if (
    result?.shapes &&
    typeof result.shapes === "object" &&
    !Array.isArray(result.shapes)
  ) {
    graph.shapes = result.shapes;
  }
}
function applyResultSymbols(symbols) {
  if (!symbols || typeof symbols !== "object") return;
  let changed = false;
  for (const n of graph.nodes) {
    if (!Object.hasOwn(symbols, n.id)) continue;
    const svg = symbols[n.id];
    if (typeof svg !== "string") continue;
    n.symbol = svg;
    n.preview = svg;
    const button = buttons.get(n.id);
    if (button) setNodeSymbol(button, n, svg);
    changed = true;
  }
  if (!changed) return;
  showGrips();
  renderPorts();
  renderMinimap();
  refreshBoundarySymbols();
  renderLayers();
  syncSearchAfterChange();
}
function renderNodes(result, applyBounds = true) {
  for (const n of graph.nodes) {
    if (n.kind === "Boundary") syncFrameToggle(n, buttons.get(n.id));
    const hasSymbol = Boolean(
      result.symbols && Object.hasOwn(result.symbols, n.id),
    );
    const hasBounds = Boolean(
      applyBounds && result.bounds && Object.hasOwn(result.bounds, n.id),
    );
    const button = buttons.get(n.id);
    if (!button && !hasSymbol && !hasBounds && n.preview == null) continue;
    if (hasBounds) {
      const start = drag?.group?.find((item) => item.n === n);
      if (start && !drag.direction) start.x += result.bounds[n.id].x - n.x;
      Object.assign(n, result.bounds[n.id]);
    }
    if (button) {
      button.style.width = `${n.width}px`;
      button.style.height = `${n.height}px`;
      button.title = n.label;
      if (!isStroke(n.kind)) button.setAttribute("aria-label", n.label || n.id);
      place(n);
    }
    const svg = hasSymbol ? result.symbols[n.id] : n.symbol;
    if (svg !== (n.preview ?? n.symbol)) {
      if (button) {
        if (typeof svg === "string") setNodeSymbol(button, n, svg);
        else if (svg) artwork(button, image(svg));
      }
      n.preview = svg;
    }
    if (hasSymbol && typeof svg === "string") n.symbol = svg;
  }
  showGrips();
  renderPorts();
  renderMinimap();
  refreshBoundarySymbols();
  renderLayers();
  syncSearchAfterChange();
}

function move(group, dx, dy) {
  for (const { n, x, y } of group) {
    if (n.locked) continue;
    n.x = x + dx;
    n.y = y + dy;
    place(n);
  }
  showGrips();
  preview();
}

function groupFor(id) {
  const root = graph.nodes.find((n) => n.id === id);
  if (root?.locked) return [];
  const ids = new Set([id]);
  const byId = new Map(graph.nodes.map((n) => [n.id, n]));
  const children = new Map();
  for (const n of graph.nodes) {
    if (!children.has(n.parent)) children.set(n.parent, []);
    children.get(n.parent).push(n.id);
  }
  const queue = [id];
  while (queue.length) {
    const key = queue.shift();
    for (const childId of children.get(key) || []) {
      if (ids.has(childId)) continue;
      const child = byId.get(childId);
      if (!child || child.locked) continue;
      ids.add(childId);
      queue.push(childId);
    }
  }
  return snapshot(
    graph.nodes.filter((n) => ids.has(n.id) && n.draggable && !n.locked),
  );
}

function record(group) {
  if (
    group.some(
      ({ n, kind, x, y, width, height, appearance, label, frame, textStyle }) =>
        n.kind !== kind ||
        n.width !== width ||
        n.height !== height ||
        n.x !== x ||
        n.y !== y ||
        n.appearance !== appearance ||
        n.label !== label ||
        !sameTextStyle(n.textStyle, textStyle) ||
        (frame != null && !sameFrame(n.frame, frame)),
    )
  ) {
    undo.push(group);
    redo.length = 0;
  }
  controls();
}

function cloneConstraints(list) {
  return (Array.isArray(list) ? list : []).map((c) => ({
    id: c.id,
    subject: c.subject,
    anchor: c.anchor,
    kind: c.kind,
    ...(c.offset ? { offset: { x: c.offset.x, y: c.offset.y } } : {}),
  }));
}

function constraintsEqual(a, b) {
  return JSON.stringify(a ?? []) === JSON.stringify(b ?? []);
}

function cloneUndoValue(value) {
  if (Array.isArray(value))
    return value.map((item) =>
      item && typeof item === "object" ? { ...item } : item,
    );
  return value && typeof value === "object" ? { ...value } : value;
}

function restore(from, to) {
  if (saving || drag || !from.length || historyScrub || historyPending) return;
  pendingReflowFrames.clear();
  if (layoutOpen || layoutPreview || layoutPending) cancelLayoutPreview();
  closeSlash(false);
  picking?.abort();
  picking = null;
  const group = from.pop();
  if (group.lasso) {
    clearEdge();
    const goingBack = from === undo;
    const ids = goingBack ? group.lasso.before : group.lasso.after;
    to.push(group);
    selection.clear();
    selectionOrder = [];
    for (const id of ids) {
      const node = graph.nodes.find((item) => item.id === id);
      if (node) selection.add(node);
    }
    syncSelectionOrder();
    layersState.selectedId = selection.size
      ? [...selection][selection.size - 1].id
      : null;
    for (const node of graph.nodes)
      buttons.get(node.id)?.classList.toggle("chosen", selection.has(node));
    showGrips();
    controls();
    renderTaskTray();
    return;
  }
  if (group.toolDefaults) {
    const goingBack = from === undo;
    to.push(group);
    docToolDefaults = cloneToolDefaults(
      goingBack ? group.toolDefaults.before : group.toolDefaults.after,
    );
    if (graph) {
      graph.toolDefaults = cloneToolDefaults(docToolDefaults);
      graph.workspaceDefaults = cloneToolDefaults(workspaceToolDefaults);
      graph.resolvedDefaults = resolveToolDefaults(
        workspaceToolDefaults,
        docToolDefaults,
      );
    }
    controls();
    renderDefaultsPopover();
    return;
  }
  if (group.historySnapshot) {
    const entry = group.historySnapshot;
    const undoing = from === undo;
    saving = true;
    controls("Applying history…");
    (async () => {
      try {
        const result = await request("/api/diagram", "PATCH", {
          positions: {},
          history_action: {
            action: "apply-snapshot",
            snapshot: entry.snapshot,
          },
        });
        if (!result?.scene) throw new Error("History scene unavailable");
        if (result.previousSnapshot)
          to.push({
            historySnapshot: {
              snapshot: result.previousSnapshot,
              label: entry.label,
            },
          });
        mountScene(result.scene, {
          preserveUndo: true,
          keepHistory: historyOpen,
        });
        applyHistoryResultMeta(result);
        saving = false;
        const message = undoing
          ? "Undid history change"
          : "Redid history change";
        historyNoteText = message;
        controls(message);
        if (historyOpen) renderHistoryMenu();
        else syncHistoryChrome();
      } catch (e) {
        from.push(group);
        saving = false;
        controls(e.message);
        if (historyOpen) renderHistoryMenu();
      }
    })();
    return;
  }
  if (
    Array.isArray(group.components) &&
    Array.isArray(group.componentNodeStates)
  ) {
    clearEdge();
    const ids = group.componentNodeStates
      .map((state) => state.id)
      .filter((id) => graph.nodes.some((node) => node.id === id));
    to.push(snapshotComponentNodes(ids));
    graph.components = group.components.map(cloneComponentDef);
    for (const saved of group.componentNodeStates) {
      const node = graph.nodes.find((item) => item.id === saved.id);
      if (!node) continue;
      restoreComponentNodeState(node, saved);
    }
    syncAllComponentOverrides();
    showGrips();
    renderMinimap();
    controls();
    preview();
    syncSearchAfterChange();
    return;
  }
  if (group.designSystem) {
    to.push({ designSystem: cloneDesignSystem(graph.designSystem) });
    graph.designSystem = normalizeDesignSystem(group.designSystem);
    renderDesignSystemMenu();
    syncStyleControls();
    controls();
    preview();
    syncSearchAfterChange();
    return;
  }
  if (Array.isArray(group.semanticRoleStates)) {
    const states = group.semanticRoleStates
      .map((state) => {
        const node =
          graph.nodes.find((item) => item.id === state.node?.id) ?? state.node;
        return node ? { node, role: state.role ?? null } : null;
      })
      .filter(Boolean);
    if (states.length) {
      to.push({
        semanticRoleStates: states.map(({ node }) => ({
          node,
          role: normalizeSemanticRole(node.semanticRole),
        })),
      });
      for (const { node, role } of states)
        node.semanticRole = normalizeSemanticRole(role);
    }
    updateRoleToggle();
    controls();
    preview();
    syncSearchAfterChange();
    return;
  }
  if (group.portsEdit) {
    clearEdge();
    const edit = group.portsEdit;
    const goingBack = from === undo;
    const node = graph.nodes.find((n) => n.id === edit.nodeId);
    if (node)
      node.handles = cloneHandles(
        goingBack ? edit.beforeHandles : edit.afterHandles,
      );
    applyPortEdgeFields(goingBack ? edit.edgeBefore : edit.edgeAfter);
    to.push(group);
    renderPorts();
    syncPortsPopover();
    controls();
    preview();
    syncSearchAfterChange();
    return;
  }
  if (group.collapse) {
    clearEdge();
    to.push(group);
    const { collapse } = group;
    const ids = collapse.ids ?? [collapse.id];
    const targets = ids
      .map((id) => graph.nodes.find((n) => n.id === id))
      .filter(Boolean);
    const nextCollapsed = from === undo ? collapse.before : collapse.after;
    for (const node of targets) {
      node.collapsed = Boolean(nextCollapsed);
      const button = buttons.get(node.id);
      if (button) syncFrameToggle(node, button);
    }
    controls();
    if (targets.length) {
      const node = targets[0];
      const message = `${node.collapsed ? "Collapsed " : "Expanded "}${firstLine(node.label) || "boundary"}`;
      collapseStatus = message;
      status(message);
      preview().then(() => {
        if (collapseStatus === message) collapseStatus = null;
      });
    } else preview();
    syncSearchAfterChange();
    return;
  }
  if (Array.isArray(group.textStyles)) {
    clearEdge();
    const goingBack = from === undo;
    for (const edit of group.textStyles) {
      const node =
        graph.nodes.find((item) => item.id === edit.node?.id) ?? edit.node;
      if (node)
        node.textStyle = cloneTextStyle(goingBack ? edit.before : edit.after);
    }
    to.push(group);
    controls();
    syncTextControls();
    showGrips();
    renderMinimap();
    preview();
    syncSearchAfterChange();
    return;
  }
  if (group.frameEdit) {
    clearEdge();
    const edit = group.frameEdit;
    const goingBack = from === undo;
    if (goingBack) {
      if (!edit.after) edit.after = captureFrameRects();
      applyFrameRects(edit.before);
    } else {
      if (!edit.after) edit.after = captureFrameRects();
      applyFrameRects(edit.after);
    }
    to.push(group);
    syncFrameControls();
    refreshBoundarySymbols();
    showGrips();
    renderMinimap();
    controls();
    preview();
    syncSearchAfterChange();
    return;
  }
  if (group.linkPageEdit) {
    clearEdge();
    const edit = group.linkPageEdit;
    const goingBack = from === undo;
    const node = graph.nodes.find((item) => item.id === edit.nodeId);
    if (node)
      node.linkPage = goingBack ? (edit.before ?? null) : (edit.after ?? null);
    to.push(group);
    renderLinkBadges();
    syncLinkPagePopover();
    controls();
    preview();
    syncSearchAfterChange();
    return;
  }
  if (group.layers) {
    clearEdge();
    const goingBack = from === undo;
    if (goingBack && !group.layersAfter) group.layersAfter = snapshotLayers();
    const target = goingBack
      ? group.layers
      : (group.layersAfter ?? group.layers);
    to.push(group);
    for (const node of graph.nodes) {
      const saved = target.get(node.id);
      if (!saved) continue;
      node.userHidden = Boolean(saved.userHidden);
      node.locked = Boolean(saved.locked);
      node.pinned = Boolean(saved.pinned);
      node.z = Number(saved.z ?? 0);
      node.parent = saved.parent ?? null;
      if (saved.width != null) {
        node.x = saved.x;
        node.y = saved.y;
        node.width = saved.width;
        node.height = saved.height;
        if (node.kind === "Boundary" && saved.frame)
          node.frame = cloneFrame(saved.frame);
        if (Object.hasOwn(saved, "resize"))
          node.resize = saved.resize ? { ...saved.resize } : null;
        const button = buttons.get(node.id);
        if (button) {
          button.style.width = `${node.width}px`;
          button.style.height = `${node.height}px`;
          place(node);
        }
      }
      syncLayerNodeDom(node);
    }
    refreshBoundarySymbols();
    showGrips();
    renderMinimap();
    renderLayers();
    syncLayerIsolationUI();
    controls();
    preview();
    syncSearchAfterChange();
    return;
  }
  if (Array.isArray(group.constraints)) {
    to.push({ constraints: cloneConstraints(layoutConstraints) });
    layoutConstraints = cloneConstraints(group.constraints);
    renderLayoutMenu();
    controls();
    preview();
    syncSearchAfterChange();
    return;
  }
  if (Array.isArray(group.trunks)) {
    const previous = [...expandedTrunks];
    to.push({ trunks: previous });
    applyExpandedTrunks(group.trunks);
    showTrunks();
    showRoute();
    preview();
    controls();
    return;
  }
  if (Array.isArray(group.layout)) {
    clearEdge();
    to.push({ layout: captureLayoutSnapshot() });
    restoreLayoutSnapshot(group.layout);
    showGrips();
    controls();
    preview();
    renderMinimap();
    syncSearchAfterChange();
    return;
  }
  if (group.bookmarks) {
    to.push({ bookmarks: cloneBookmarks(graph.bookmarks) });
    graph.bookmarks = cloneBookmarks(group.bookmarks);
    renamingBookmarkId = null;
    renderViews();
    preview();
    controls();
    return;
  }
  if (group.presentationFrames) {
    const edit = group.presentationFrames;
    const goingBack = from === undo;
    to.push(group);
    graph.presentation_frames = clonePresentationFrames(
      goingBack ? edit.before : edit.after,
    );
    if (
      editingSlideId &&
      !graph.presentation_frames.some((frame) => frame.id === editingSlideId)
    )
      resetPresentForm(false);
    renderPresentMenu();
    controls();
    preview();
    return;
  }
  if (group.paper) {
    to.push({ paper: { ...graph.paper } });
    graph.paper = { ...group.paper };
    applyGrid();
    preview();
    controls();
    return;
  }
  if (group.style) {
    to.push({ style: normalizeVisualStyle(graph.style) });
    graph.style = normalizeVisualStyle(group.style);
    applyGrid();
    syncStyleControls();
    controls();
    preview();
    return;
  }
  if (group.sweep) {
    clearEdge();
    to.push(group);
    applySweep(from === undo ? group.sweep.before : group.sweep.after);
    return;
  }
  if (group.link) {
    const { link, previous } = group;
    to.push({
      link,
      previous: Object.fromEntries(
        Object.keys(previous).map((key) => [key, cloneUndoValue(link[key])]),
      ),
    });
    for (const [key, value] of Object.entries(previous)) {
      link[key] = cloneUndoValue(value);
    }
    preview();
    controls();
    return;
  }
  if (group.deleted) {
    clearEdge();
    const { nodes, edges } = group.deleted;
    if (from === undo) {
      for (const n of nodes) {
        if (!graph.nodes.includes(n)) {
          graph.nodes.push(n);
          mount(n);
          n.preview = undefined;
        }
      }
      for (const edge of edges) {
        if (!graph.edges.includes(edge)) graph.edges.push(edge);
      }
    } else {
      for (const edge of edges) {
        const i = graph.edges.indexOf(edge);
        if (i >= 0) graph.edges.splice(i, 1);
      }
      for (const n of nodes) {
        selection.delete(n);
        const i = graph.nodes.indexOf(n);
        if (i >= 0) graph.nodes.splice(i, 1);
        unmount(n);
      }
    }
    prunePresentationFrames();
    to.push(group);
    preview();
    controls();
    return;
  }
  if (group.groupFrame) {
    clearEdge();
    const edit = group.groupFrame;
    const goingBack = from === undo;
    if (goingBack) {
      for (const child of edit.children)
        child.node.parent = child.parent ?? null;
      selection.delete(edit.frame);
      const index = graph.nodes.indexOf(edit.frame);
      if (index >= 0) graph.nodes.splice(index, 1);
      unmount(edit.frame);
      selection.clear();
      selectionOrder = [];
      for (const child of edit.children)
        if (!child.node.hidden && !child.node.locked) selection.add(child.node);
      syncSelectionOrder();
      for (const node of graph.nodes)
        buttons.get(node.id)?.classList.toggle("chosen", selection.has(node));
      layersState.selectedId = edit.children[0]?.node?.id ?? null;
    } else {
      if (!graph.nodes.includes(edit.frame)) {
        graph.nodes.push(edit.frame);
        mount(edit.frame);
      }
      for (const child of edit.children) child.node.parent = edit.frame.id;
      selection.clear();
      selectionOrder = [];
      selection.add(edit.frame);
      syncSelectionOrder();
      for (const node of graph.nodes)
        buttons.get(node.id)?.classList.toggle("chosen", selection.has(node));
      layersState.selectedId = edit.frame.id;
    }
    to.push(group);
    prunePresentationFrames();
    refreshBoundarySymbols();
    showGrips();
    renderMinimap();
    preview();
    controls();
    syncSearchAfterChange();
    return;
  }
  if (group.batch) {
    clearEdge();
    const { nodes, edges } = group.batch;
    if (from === undo) {
      for (const edge of edges) {
        const i = graph.edges.indexOf(edge);
        if (i >= 0) graph.edges.splice(i, 1);
      }
      for (const n of nodes) {
        selection.delete(n);
        const i = graph.nodes.indexOf(n);
        if (i >= 0) graph.nodes.splice(i, 1);
        unmount(n);
      }
    } else {
      for (const n of nodes) {
        graph.nodes.push(n);
        mount(n);
        n.preview = undefined;
      }
      for (const edge of edges) graph.edges.push(edge);
    }
    prunePresentationFrames();
    to.push(group);
    preview();
    controls();
    return;
  }
  clearEdge();
  if (group.incoming) applyInsertion(group, from === redo);
  if (group.edge) {
    if (from === undo) graph.edges.splice(graph.edges.indexOf(group.edge), 1);
    else graph.edges.push(group.edge);
  }
  if (group.created) {
    const n = group.created;
    if (from === undo) {
      selection.delete(n);
      graph.nodes.splice(graph.nodes.indexOf(n), 1);
      unmount(n);
    } else {
      graph.nodes.push(n);
      mount(n);
      n.preview = undefined;
    }
  }
  if (group.created || group.edge) {
    prunePresentationFrames();
    to.push(group);
    preview();
  } else {
    to.push(snapshot(group.map((item) => item.n)));
    for (const {
      n,
      kind,
      appearance,
      resolved,
      label,
      width,
      height,
      wrap,
      frame,
      textStyle,
    } of group)
      Object.assign(n, {
        kind,
        appearance,
        resolved,
        label,
        width,
        height,
        wrap,
        ...(textStyle ? { textStyle: cloneTextStyle(textStyle) } : {}),
        ...(frame ? { frame: cloneFrame(frame) } : {}),
      });
    for (const { n } of group) syncNodeDom(n);
    move(group, 0, 0);
  }
  controls();
  syncSearchAfterChange();
}

function syncSavedBaselines(result) {
  syncAllComponentOverrides();
  const currentNodes = new Set(graph.nodes);
  for (const entry of original)
    if (!currentNodes.has(entry.n)) removedNodes.set(entry.n, entry);
  original = snapshot(graph.nodes);
  savedComponents = (graph.components ?? []).map(cloneComponentDef);
  savedLayoutConstraints = cloneConstraints(layoutConstraints);
  graph.layout_constraints = cloneConstraints(layoutConstraints);
  const current = rememberEdges();
  for (const [edge, baseline] of savedEdges)
    if (!current.has(edge)) removedEdges.set(edge, baseline);
  savedEdges = current;
  savedPaper = { ...graph.paper };
  savedStyle = normalizeVisualStyle(graph.style);
  graph.style = savedStyle;
  previewedStyle = savedStyle;
  graph.designSystem = normalizeDesignSystem(graph.designSystem);
  savedDesignSystem = cloneDesignSystem(graph.designSystem);
  savedBookmarks = cloneBookmarks(graph.bookmarks);
  graph.presentation_frames = clonePresentationFrames(
    graph.presentation_frames ?? [],
  );
  savedPresentationFrames = clonePresentationFrames(graph.presentation_frames);
  savedExpandedTrunks = [...expandedTrunks];
  graph.expanded_trunks = [...expandedTrunks];
  if (Array.isArray(result?.trunks)) trunks = cloneTrunks(result.trunks);
  graph.trunks = cloneTrunks(trunks);
  if (result && Object.hasOwn(result, "workspaceDefaults"))
    workspaceToolDefaults = normalizeToolDefaults(result.workspaceDefaults);
  if (result && Object.hasOwn(result, "toolDefaults")) {
    const normalized = normalizeToolDefaults(result.toolDefaults);
    if (!sameToolDefaults(docToolDefaults, normalized))
      docToolDefaults = cloneToolDefaults(normalized);
  }
  savedDocToolDefaults = cloneToolDefaults(docToolDefaults);
  graph.toolDefaults = cloneToolDefaults(docToolDefaults);
  graph.workspaceDefaults = cloneToolDefaults(workspaceToolDefaults);
  if (result && Object.hasOwn(result, "resolvedDefaults"))
    graph.resolvedDefaults = result.resolvedDefaults;
}

async function save() {
  if ($("save").disabled || historyScrub || historyPending) return;
  pendingReflowFrames.clear();
  saving = true;
  pending?.abort();
  generation++;
  controls("Saving…");
  let message;
  try {
    const saveEdits = changes();
    const split = frameRemovalSplit(saveEdits);
    let result;
    if (split) {
      const intermediate = await request("/api/diagram", "PATCH", {
        ...previewLayoutForSplit(saveEdits, split),
        focus_edge: selectedEdge?.link.id,
      });
      if (typeof intermediate?.revision === "string")
        graph.revision = intermediate.revision;
      result = await request("/api/diagram", "PATCH", {
        revision: graph.revision,
        remove_nodes: split.removeIds,
        focus_edge: selectedEdge?.link.id,
      });
    } else {
      result = await request("/api/diagram", "PATCH", {
        ...saveEdits,
        focus_edge: selectedEdge?.link.id,
      });
    }
    graph.revision = result.revision;
    if (Array.isArray(result.versions)) graph.versions = result.versions;
    if (
      Number.isFinite(Number(result.maxVersions)) &&
      Number(result.maxVersions) > 0
    )
      graph.maxVersions = Math.floor(Number(result.maxVersions));
    if (Array.isArray(result.pages)) graph.pages = normalizePages(result.pages);
    if (typeof result.activePage === "string")
      graph.activePage = result.activePage;
    if (Number.isFinite(Number(result.maxPages)))
      graph.maxPages = Number(result.maxPages);
    if (Array.isArray(result.presentation_frames))
      graph.presentation_frames = clonePresentationFrames(
        result.presentation_frames,
      );
    graph.connections = result.connections;
    connections(result.connections, result.highlight);
    applyResultShapes(result);
    applyVisibility(result);
    if (result.symbols) applyResultSymbols(result.symbols);
    if (result.symbols) previewedStyle = normalizeVisualStyle(graph.style);
    renderNodes(result, true);
    syncSavedBaselines(result);
    normalizePageNav();
    showTrunks();
    showRoute();
    message = "Saved";
  } catch (e) {
    message = e.message;
  } finally {
    saving = false;
    controls(message);
    if (historyOpen) renderHistoryMenu();
    else syncHistoryChrome();
    syncSearchAfterChange();
  }
}

function aim(e) {
  const { line, anchor, probe } = drag;
  probe.point = worldPoint(e);
  const dx = e.clientX - anchor.x,
    dy = e.clientY - anchor.y;
  line.style.width = `${Math.hypot(dx, dy)}px`;
  line.style.transform = `rotate(${Math.atan2(dy, dx)}rad)`;
  line.hidden = false;
  line.classList.remove("blocked");
  drag.target?.classList.remove("target");
  preview();
}

function aimLink(e) {
  if (typeof e?.clientX === "number") drag.probe.point = worldPoint(e);
  if (e?.shiftKey !== undefined) drag.probe.shift = e.shiftKey;
  const end = constrainLink(drag.origin, drag.probe.point, drag.probe.shift);
  const dx = (end.x - drag.origin.x) * zoom,
    dy = (end.y - drag.origin.y) * zoom;
  drag.line.style.width = `${Math.hypot(dx, dy)}px`;
  drag.line.style.transform = `rotate(${Math.atan2(dy, dx)}rad)`;
  drag.line.hidden =
    drag.released ||
    Math.hypot(end.x - drag.origin.x, end.y - drag.origin.y) < 2;
  drag.line.classList.remove("blocked");
  for (const button of drag.targets) button.classList.remove("target");
  drag.targets = [];
  preview();
}

function connectorDefaults(toolKind) {
  const isArrow = toolKind === "arrow";
  const resolved = resolveToolDefaults(workspaceToolDefaults, docToolDefaults);
  const entry = resolved[toolKind] ?? resolved.arrow;
  const routeName = routeToUi(entry.route);
  const routeKey =
    graph?.routes && Object.hasOwn(graph.routes, routeName)
      ? routeName
      : "Straight";
  const routesMap = graph?.routes ?? {};
  const edgeType = routesMap[routeKey] ?? routesMap.Straight ?? "Straight";
  const startMarker = entry.start_marker ?? "None";
  const endMarker =
    entry.end_marker ??
    (isArrow ? (graph?.arrowHead ?? "ArrowClosed") : "None");
  return {
    edge_type: edgeType,
    waypoints: [],
    dashed: Boolean(entry.dashed),
    marker_start: startMarker,
    marker_end: endMarker,
  };
}

function showTarget(arrow) {
  const snap = arrow?.handle
    ? {
        nodeId: arrow.target,
        portId: String(arrow.handle),
        role: arrow.handleType ?? null,
      }
    : null;
  if (!drag.tool && arrow?.state === "blocked" && snap) {
    blockedPortTarget = snap;
    snapPortTarget = null;
  } else if (!drag.tool && arrow?.state === "blocked" && drag.probe?.point) {
    const reconnect = drag.probe.reconnect;
    let role = null;
    let ignoreNode = null;
    if (reconnect && selectedEdge) {
      role = reconnect.end === "source" ? "Source" : "Target";
      ignoreNode =
        reconnect.end === "source"
          ? selectedEdge.link.target
          : selectedEdge.link.source;
    } else if (drag.probe.source) {
      role = "Target";
      ignoreNode = drag.probe.source;
    }
    blockedPortTarget = role
      ? nearestNamedPortAt(
          drag.probe.point,
          drag.probe.zoom ?? zoom,
          role,
          ignoreNode,
        )
      : null;
    snapPortTarget = null;
  } else {
    snapPortTarget = !drag.tool ? snap : null;
    blockedPortTarget = null;
  }
  renderPorts();
  if (drag.tool) {
    for (const button of drag.targets) button.classList.remove("target");
    drag.targets = [];
    drag.line.classList.remove("blocked");
    if (drag.released) {
      if (arrow.state === "attached") {
        const edge = {
          id: `arrow-${crypto.randomUUID()}`,
          source: arrow.source,
          target: arrow.target,
          ...connectorDefaults(drag.tool),
        };
        const sticky = resolveToolDefaults(
          workspaceToolDefaults,
          docToolDefaults,
        ).sticky;
        graph.edges.push(edge);
        undo.push({ edge });
        redo.length = 0;
        endArrow();
        if (sticky) controls();
        else chooseTool("select");
        preview();
      } else if (arrow.state === "loose") {
        const pad =
          drag.tool === "arrow"
            ? graph.pencil.arrowPadding
            : graph.pencil.padding;
        const a = drag.origin,
          b = arrow.end;
        const x = Math.min(a.x, b.x) - pad,
          y = Math.min(a.y, b.y) - pad;
        const width = Math.abs(b.x - a.x) + 2 * pad,
          height = Math.abs(b.y - a.y) + 2 * pad;
        const toolKind = drag.tool;
        const n = {
          id: `stroke-${crypto.randomUUID()}`,
          kind: toolKind,
          samples: [a, b],
          stroke_points: [
            { x: (a.x - x) / width, y: (a.y - y) / height },
            { x: (b.x - x) / width, y: (b.y - y) / height },
          ],
          x,
          y,
          width,
          height,
          z: 0,
          label: "",
          draggable: true,
          connectable: false,
          resize: { minWidth: 8, minHeight: 8 },
          sketch:
            normalizeVisualStyle(graph.style) !== "clean"
              ? false
              : graph.shapes.rectangle.appearance.sketch,
          symbol: looseSymbol(toolKind, x, y, width, height, a, b),
        };
        endArrow();
        if (!resolveToolDefaults(workspaceToolDefaults, docToolDefaults).sticky)
          chooseTool("select");
        commitStroke(n);
      } else if (arrow.state === "blocked") {
        endArrow();
        controls("Choose a different shape");
      } else {
        endArrow();
        controls();
      }
      return;
    }
    if (arrow.state === "attached") {
      drag.line.hidden = true;
      for (const id of [arrow.source, arrow.target]) {
        const button = buttons.get(id);
        if (button) {
          button.classList.add("target");
          drag.targets.push(button);
        }
      }
      status("Release to connect shapes · Esc to cancel");
    } else if (arrow.state === "blocked") {
      drag.line.hidden = false;
      drag.line.classList.add("blocked");
      status("Choose a different shape · Esc to cancel");
    } else if (arrow.state === "loose") {
      drag.line.hidden = false;
      drag.line.classList.remove("blocked");
      status(`Release to draw a loose ${drag.tool} · Esc to cancel`);
    } else {
      drag.line.hidden = true;
      drag.line.classList.remove("blocked");
      controls();
    }
    return;
  }
  const { state, target } = arrow;
  if (drag.released) {
    const reconnect = drag.probe.reconnect;
    const handle = arrow.handle ?? null;
    if (state === "attached" && target && reconnect) {
      const { link } = selectedEdge;
      const key = reconnect.end;
      const previous = {
        source: link.source,
        target: link.target,
        source_handle: link.source_handle ?? null,
        target_handle: link.target_handle ?? null,
      };
      undo.push({ link, previous });
      redo.length = 0;
      link[key] = target;
      if (key === "source") link.source_handle = handle;
      else link.target_handle = handle;
      endArrow();
      controls();
      preview();
    } else if (state === "attached" && target) {
      const edge = {
        id: `arrow-${crypto.randomUUID()}`,
        source: drag.probe.source,
        target,
        source_handle: drag.probe.source_handle ?? null,
        target_handle: handle,
        ...connectorDefaults("arrow"),
      };
      graph.edges.push(edge);
      undo.push({ edge });
      redo.length = 0;
      endArrow();
      preview();
    } else {
      endArrow();
      preview();
    }
    return;
  }
  drag.line.hidden = !!target;
  drag.line.classList.toggle("blocked", state === "blocked");
  drag.target = buttons.get(target);
  drag.target?.classList.add("target");
  status(
    target
      ? "Release to connect"
      : state === "blocked"
        ? "Cannot connect here"
        : "Drag to another shape · Esc to cancel",
  );
}

function endArrow() {
  drag.target?.classList.remove("target");
  for (const button of drag.targets ?? []) button.classList.remove("target");
  drag.line.remove();
  snapPortTarget = null;
  blockedPortTarget = null;
  drag = null;
  renderPorts();
  controls();
}

canvas.onpointerdown = (e) => {
  if (e.pointerType === "pen") {
    stylusActive = true;
    canvas.dataset.stylus = "pen";
  }
  if (e.target.closest?.("#radial-menu")) return;
  cancelCamera();
  if (!graph || saving || drag || e.button !== 0) return;
  abortPendingGestureProbes();
  clearGestureFeedback();
  if (historyPending) {
    e.preventDefault();
    return;
  }
  if (historyScrub) {
    const historyNode = e.target.closest?.(".node");
    if (historyNode) {
      e.preventDefault();
      if (historyNode.dataset.id)
        focusHistoryDiff("node", historyNode.dataset.id);
      return;
    }
    if (
      e.target.closest?.(
        ".port-pin, [data-connect], [data-direction], [data-endpoint], [data-bend], button[data-edge-label], #edge-labels, #trunks, #format, #route, #task-tray, #tray-defaults-popover, #slash-palette",
      ) ||
      tool !== "select"
    ) {
      e.preventDefault();
      return;
    }
  }
  if (layoutOpen || layoutPreview || layoutPending) {
    cancelLayoutPreview();
    return;
  }
  if (e.target.closest?.(".frame-toggle")) return;
  if (e.target === editor) return;
  editor?.blur();
  if (
    e.target.closest(
      "#format,#tools,#route,#task-tray,#tray-defaults-popover,#exit-focus,#exit-present,#presenter-bar,#slash-palette,#minimap-wrap,#search-bar,#layers-panel,#ports-popover,#link-page-popover,#component-popover,#role-popover,#breadcrumbs-bar,#pages-menu,#link-badges,.page-link-badge",
    )
  )
    return;
  const portPin = e.target.closest?.(".port-pin");
  if (portPin && tool === "select") {
    e.preventDefault();
    if (portPin.dataset.role !== "Source") return;
    const nodeId = portPin.dataset.nodeId;
    const portId = portPin.dataset.portId;
    const node = graph.nodes.find((n) => n.id === nodeId);
    if (node?.locked) {
      status("Layer is locked — unlock in Layers to edit");
      return;
    }
    if (conflict) return;
    clearEdge();
    const box = canvas.getBoundingClientRect();
    const rect = portPin.getBoundingClientRect();
    const anchor = {
      x: rect.left + rect.width / 2,
      y: rect.top + rect.height / 2,
    };
    const line = document.createElement("div");
    line.id = "arrow-preview";
    line.style.left = `${anchor.x - box.left}px`;
    line.style.top = `${anchor.y - box.top}px`;
    line.hidden = true;
    canvas.append(line);
    canvas.setPointerCapture(e.pointerId);
    snapPortTarget = null;
    blockedPortTarget = null;
    drag = {
      id: e.pointerId,
      line,
      start: { x: e.clientX, y: e.clientY },
      anchor,
      probe: {
        source: nodeId,
        source_handle: portId,
        zoom,
      },
    };
    controls("Drag to another shape · Esc to cancel");
    renderPorts();
    return;
  }
  const labelButton = e.target.closest?.("button[data-edge-label]");
  if (labelButton && selectedEdge && !conflict) {
    const target = labelButton.dataset.edgeLabel;
    const labelItem = selectedEdge.labels?.find((label) => label.id === target);
    if (labelItem) {
      const previous = labelStateOf(selectedEdge.link);
      const origin = { x: labelItem.x, y: labelItem.y };
      labelButton.focus({ preventScroll: true });
      labelButton.setPointerCapture(e.pointerId);
      drag = {
        id: e.pointerId,
        edgeLabel: target,
        link: selectedEdge.link,
        previous,
        x: e.clientX,
        y: e.clientY,
        origin,
        latestPlacement: null,
        labelDrag: null,
        moved: false,
        capture: labelButton,
      };
      controls("Drag to move label · Esc to cancel");
      return;
    }
  }
  if (e.target.closest?.("#edge-labels")) return;
  if (e.target.closest?.("#trunks")) return;
  if (e.target.dataset.bend != null && selectedEdge && !conflict) {
    const { link } = selectedEdge;
    drag = {
      id: e.pointerId,
      bend: Number(e.target.dataset.bend),
      link,
      previous: routeOf(link),
      x: e.clientX,
      y: e.clientY,
      lift: parseFloat(e.target.style.getPropertyValue("--lift")),
    };
    e.target.setPointerCapture(e.pointerId);
    controls("Drag to move bend · Esc to cancel");
    return;
  }
  const end = e.target.dataset.endpoint;
  if (!end) clearEdge();
  if (e.target.dataset.connect || end) {
    if (!end) e.preventDefault();
    const fixed = end === "source" ? "target" : "source";
    const sourceId = end ? selectedEdge.link[fixed] : [...selection][0].id;
    const line = document.createElement("div");
    line.id = "arrow-preview";
    const box = canvas.getBoundingClientRect();
    const start = { x: e.clientX, y: e.clientY };
    const side = e.target.dataset.connect;
    const bounds = end ? null : buttons.get(sourceId).getBoundingClientRect();
    const anchor = end
      ? {
          x: box.left + tx + selectedEdge.endpoints[fixed].x * zoom,
          y: box.top + ty + selectedEdge.endpoints[fixed].y * zoom,
        }
      : {
          x:
            side === "w"
              ? bounds.left
              : side === "e"
                ? bounds.right
                : bounds.left + bounds.width / 2,
          y:
            side === "n"
              ? bounds.top
              : side === "s"
                ? bounds.bottom
                : bounds.top + bounds.height / 2,
        };
    line.style.left = `${anchor.x - box.left}px`;
    line.style.top = `${anchor.y - box.top}px`;
    line.hidden = true;
    canvas.append(line);
    canvas.setPointerCapture(e.pointerId);
    drag = {
      id: e.pointerId,
      line,
      side,
      start,
      anchor,
      probe: {
        source: sourceId,
        zoom,
        reconnect: end ? { id: selectedEdge.link.id, end } : undefined,
      },
    };
    controls(
      branchSource()
        ? "Click to add a step · Drag to connect"
        : "Drag to another shape · Esc to cancel",
    );
    return;
  }
  if (e.target.dataset.direction) {
    e.preventDefault();
    canvas.setPointerCapture(e.pointerId);
    drag = {
      id: e.pointerId,
      x: e.clientX,
      y: e.clientY,
      direction: e.target.dataset.direction,
      group: snapshot([...selection]),
      rectsBefore: captureFrameRects(),
    };
    controls();
    return;
  }
  if ((tool === "pencil" || tool === "eraser") && !conflict) {
    e.preventDefault();
    const isEraser = tool === "eraser";
    if (e.pointerType === "pen") {
      stylusActive = true;
      if (canvas) canvas.dataset.stylus = "pen";
    }
    const ink = strokeLayer(!isEraser);
    ink.id = "pencil-preview";
    world.append(ink);
    canvas.setPointerCapture(e.pointerId);
    drag = {
      id: e.pointerId,
      ink,
      samples: [],
      rawSamples: [],
      gestureOptionBypass: Boolean(e.altKey),
      releaseAlt: Boolean(e.altKey),
      gestureResult: null,
    };
    if (isEraser) {
      drag.eraser = eraserTip(ink);
      drag.whole = Boolean(
        e.shiftKey ||
        resolveToolDefaults(workspaceToolDefaults, docToolDefaults).eraser
          .whole,
      );
    } else applyPencilPreviewStyle(ink);
    sampleInk(e);
    controls();
    if (drag.eraser && hasWholeErasables()) preview();
    return;
  }
  if (isLinkTool(tool) && !conflict) {
    e.preventDefault();
    const line = document.createElement("div");
    line.id = "arrow-preview";
    line.classList.toggle("plain", tool === "line");
    line.hidden = true;
    const box = canvas.getBoundingClientRect();
    const start = worldPoint(e);
    const anchor = {
      x: box.left + tx + start.x * zoom,
      y: box.top + ty + start.y * zoom,
    };
    line.style.left = `${anchor.x - box.left}px`;
    line.style.top = `${anchor.y - box.top}px`;
    canvas.append(line);
    canvas.setPointerCapture(e.pointerId);
    drag = {
      id: e.pointerId,
      line,
      tool,
      origin: start,
      start: { x: e.clientX, y: e.clientY },
      anchor,
      targets: [],
      probe: { start, point: start, zoom, tool, shift: e.shiftKey },
    };
    controls();
    return;
  }
  if (tool !== "select" && !conflict) {
    const ghost = shapeGhost(tool);
    canvas.setPointerCapture(e.pointerId);
    drag = {
      id: e.pointerId,
      ghost,
      shape: shapeDraft(),
      start: worldPoint(e),
    };
    showGhost(e);
    controls();
    return;
  }
  const button = e.target.closest(".node");
  if (button?.disabled) return;
  const node = button && graph.nodes.find((n) => n.id === button.dataset.id);
  if (brushing && button) {
    if (node?.locked) {
      layersState.selectedId = node.id;
      renderLayers();
      status("Layer is locked — unlock in Layers to edit");
      return;
    }
    paint([node]);
    return;
  }
  if (!brushing) select(node, e.shiftKey);
  if (node?.locked) {
    layersState.selectedId = node.id;
    renderLayers();
    status("Layer is locked — unlock in Layers to edit");
    return;
  }
  if (e.shiftKey && node) return;
  button?.focus({ preventScroll: true });
  button?.classList.add("active");
  (button || canvas).setPointerCapture(e.pointerId);
  drag = {
    id: e.pointerId,
    x: e.clientX,
    y: e.clientY,
    tx,
    ty,
    button,
    node,
    group: button && groupFor(button.dataset.id),
    rectsBefore: button ? captureFrameRects() : null,
  };
  controls();
};
canvas.ondblclick = (e) => {
  if (historyScrub || historyPending) return;
  if (tool !== "select") return;
  const button = e.target.closest(".node");
  if (button) editLabel(graph.nodes.find((n) => n.id === button.dataset.id));
  else if (
    graph?.board === "architecture" &&
    !saving &&
    !drag &&
    !editor &&
    !brushing &&
    !conflict &&
    (e.target === canvas || e.target === world)
  )
    pickAt(e, true);
};
canvas.onkeydown = (e) => {
  if (radialState) return;
  if (historyScrub || historyPending) return;
  if (
    e.target.matches(".node") &&
    ["Enter", " "].includes(e.key) &&
    !drag &&
    !saving
  ) {
    e.preventDefault();
    const node = graph.nodes.find((n) => n.id === e.target.dataset.id);
    if (brushing) paint([node]);
    else if (e.key === "Enter") {
      if (node?.locked) status("Layer is locked — unlock in Layers to edit");
      else if (node.editableLabel) editLabel(node);
      else select(node, e.shiftKey);
    } else select(node, e.shiftKey);
  }
};
function resize(e) {
  const {
    direction: d,
    group: [{ n, x, y, width, height, wrap }],
  } = drag;
  const limits = n.resize;
  const dx = (e.clientX - drag.x) / zoom,
    dy = (e.clientY - drag.y) / zoom;
  let w = width + (d.includes("w") ? -dx : d.includes("e") ? dx : 0);
  let h = height + (d.includes("n") ? -dy : d.includes("s") ? dy : 0);
  const maxW = limits.maxWidth ?? 1e6,
    maxH = limits.maxHeight ?? 1e6;
  if (limits.ratio || (e.shiftKey && d.length === 2)) {
    const ratio = height / width;
    w = Math.abs(w - width) >= Math.abs(h - height) / ratio ? w : h / ratio;
    w = Math.max(
      limits.minWidth,
      limits.minHeight / ratio,
      Math.min(w, maxW, maxH / ratio),
    );
    h = w * ratio;
  } else {
    w = Math.max(limits.minWidth, Math.min(w, maxW));
    h = Math.max(limits.minHeight, Math.min(h, maxH));
  }
  n.x = x + (d.includes("w") ? width - w : 0);
  n.y = y + (d.includes("n") ? height - h : 0);
  n.width = w;
  n.height = h;
  if (n.kind === "text") n.wrap = w !== width || h !== height ? true : wrap;
  place(n);
  const button = buttons.get(n.id);
  button.style.width = `${w}px`;
  button.style.height = `${h}px`;
  showGrips();
  if (isReflowFrame(n)) preview([{ id: n.id, constrain_width: n.width }]);
  else preview();
}
canvas.onpointermove = (e) => {
  if (e.pointerType === "pen") {
    stylusActive = true;
    canvas.dataset.stylus = "pen";
  }
  if (drag?.id !== e.pointerId || drag.released) return;
  if (drag.ink) {
    for (const sample of e.getCoalescedEvents?.() ?? []) sampleInk(sample);
    sampleInk(e);
    if (!drag.eraser) {
      drag.gestureOptionBypass = Boolean(e.altKey);
      if (e.altKey) {
        drag.gestureResult = null;
        cancelLiveGesturePreview(drag);
        if (gestureFeedbackActive) {
          clearGestureFeedback();
          setDefaultPencilHint();
        }
      } else {
        requestGesturePreview(drag);
      }
      checkPause(e);
    } else if (hasWholeErasables()) preview();
    return;
  }
  if (drag.bend != null) return moveBend(e);
  if (drag.edgeLabel != null) return moveEdgeLabel(e);
  if (drag.probe) {
    if (drag.tool) return aimLink(e);
    if (
      !drag.released &&
      (drag.probe.point ||
        Math.hypot(e.clientX - drag.start.x, e.clientY - drag.start.y) >= 4)
    )
      aim(e);
    return;
  }
  if (drag.direction) return resize(e);
  if (drag.ghost) return showGhost(e);
  const dx = e.clientX - drag.x,
    dy = e.clientY - drag.y;
  if (drag.group) {
    const n = drag.group[0]?.n;
    drag.candidate =
      (dx || dy) &&
      drag.group.length === 1 &&
      graph.edges.length &&
      graph.shapeCycle?.includes(n.kind)
        ? n
        : null;
    drag.insert = e.altKey ? null : drag.candidate;
    move(drag.group, dx / zoom, dy / zoom);
  } else {
    if (!drag.panned && Math.hypot(dx, dy) < 4) return;
    drag.panned = true;
    tx = drag.tx + dx;
    ty = drag.ty + dy;
    view();
  }
};
function finish(cancel, split) {
  if (drag.request) {
    drag.request.abort();
    drag = null;
    controls();
    return;
  }
  if (drag.probe) {
    const wasLinkTool = Boolean(drag.tool);
    endArrow();
    if (
      wasLinkTool &&
      (!resolveToolDefaults(workspaceToolDefaults, docToolDefaults).sticky ||
        cancel)
    )
      chooseTool("select");
    preview();
    return;
  }
  const current = drag;
  if (current.outlined) showInsertion(null);
  drag = null;
  if (current.eraser) {
    clearErasing();
    current.ink.remove();
    connections(plainLines);
    controls();
    return;
  }
  if (current.ink) return finishInk(current, cancel);
  if (current.edgeLabel != null) {
    current.capture?.classList.remove("dragging");
    if (current.capture?.hasPointerCapture?.(current.id))
      current.capture.releasePointerCapture(current.id);
    const { link, previous, latestPlacement } = current;
    if (cancel || !current.moved || !latestPlacement) {
      applyLabelState(link, previous);
      controls();
      preview();
      return;
    }
    if (applyLabelPlacement(link, current.edgeLabel, latestPlacement)) {
      undo.push({ link, previous });
      redo.length = 0;
    } else {
      applyLabelState(link, previous);
    }
    controls();
    preview();
    return;
  }
  if (current.bend != null) {
    const { link, previous, bend } = current;
    const a = link.waypoints[bend],
      b = previous.waypoints[bend];
    if (cancel || (a.x === b.x && a.y === b.y)) Object.assign(link, previous);
    else {
      undo.push({ link, previous });
      redo.length = 0;
    }
    controls();
    preview();
    return;
  }
  if (current.ghost) {
    current.ghost.remove();
    if (cancel) {
      chooseTool("select");
      preview();
    } else createShape(current.shape, false, split);
    return;
  }
  current.button?.classList.remove("active");
  if (split) {
    undo.push(insertStep(current.insert, split, current.group[0]));
    redo.length = 0;
    controls();
    preview();
    return;
  }
  if (cancel && current.direction && current.rectsBefore)
    applyFrameRects(current.rectsBefore);
  if (cancel && current.direction) {
    const { n, width, height, wrap } = current.group[0];
    Object.assign(n, { width, height, wrap });
  }
  if (cancel && current.group) move(current.group, 0, 0);
  if (cancel && !current.group) {
    tx = current.tx;
    ty = current.ty;
    view();
  }
  const finishReflowUndo = (message) => {
    controls(message);
    Promise.resolve(done).then((ok) => {
      if (ok === false) return;
      if (!entry.frameEdit.after) entry.frameEdit.after = captureFrameRects();
      showGrips();
      syncFrameControls();
      controls();
    });
  };
  let entry, done;
  if (!cancel && current.direction) {
    const frame = current.group?.[0]?.n;
    if (frame && isReflowFrame(frame) && current.rectsBefore) {
      entry = { frameEdit: { before: current.rectsBefore, after: null } };
      undo.push(entry);
      redo.length = 0;
      done = preview([{ id: frame.id, constrain_width: frame.width }]);
      finishReflowUndo();
      return;
    }
  }
  if (!cancel && !current.direction && current.node?.parent) {
    const parent = graph.nodes.find((n) => n.id === current.node.parent);
    const moved = current.group?.some(
      ({ n, x, y, width, height }) =>
        n.x !== x || n.y !== y || n.width !== width || n.height !== height,
    );
    if (parent && isReflowFrame(parent) && current.rectsBefore) {
      if (moved) {
        entry = { frameEdit: { before: current.rectsBefore, after: null } };
        undo.push(entry);
        redo.length = 0;
        done = preview([{ id: parent.id }]);
        finishReflowUndo();
      } else controls();
      return;
    }
  }
  record(current.group || []);
}
canvas.onpointerup = (e) => {
  if (drag?.id === e.pointerId) {
    if (drag.ink) {
      drag.releaseAlt = Boolean(e.altKey);
      drag.gestureOptionBypass = Boolean(e.altKey);
      sampleInk(e, true);
      if (drag.eraser) {
        drag.whole = Boolean(
          e.shiftKey ||
          resolveToolDefaults(workspaceToolDefaults, docToolDefaults).eraser
            .whole,
        );
        drag.released = true;
        return preview();
      }
      checkPause(e, true);
      finish(false);
      return;
    }
    if (drag.bend != null) {
      moveBend(e);
      finish(false);
      return;
    }
    if (drag.edgeLabel != null) {
      finish(false);
      return;
    }
    if (drag.probe) {
      if (drag.tool) {
        drag.released = true;
        aimLink(e);
        return;
      }
      if (
        !drag.probe.point &&
        Math.hypot(e.clientX - drag.start.x, e.clientY - drag.start.y) < 4
      ) {
        const direction = directions[drag.side];
        endArrow();
        if (direction) branch(direction);
        return;
      }
      drag.released = true;
      aim(e);
      return;
    }
    if (drag.ghost || drag.candidate) canvas.onpointermove(e);
    if (drag.insert) {
      drag.released = true;
      return;
    }
    if (drag.direction) resize(e);
    const pick =
      !drag.button &&
      !drag.direction &&
      !drag.ghost &&
      !drag.panned &&
      !e.shiftKey &&
      !brushing &&
      !conflict &&
      !historyScrub &&
      !historyPending &&
      graph.board === "architecture" &&
      Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 4;
    finish(false);
    if (pick) pickAt(e);
  }
};
canvas.onpointercancel = canvas.onlostpointercapture = (e) => {
  if (drag?.id === e.pointerId && !drag.released) {
    finish(true);
    clearGestureFeedback();
    return;
  }
  if (!drag) clearGestureFeedback();
};
canvas.addEventListener(
  "wheel",
  (e) => {
    if (
      editor ||
      e.target.closest?.(
        "#ports-popover, #component-popover, #role-popover, #tray-defaults-popover",
      )
    )
      return;
    e.preventDefault();
    if (!drag)
      scale(
        Math.exp(-e.deltaY * 0.002),
        e.clientX,
        e.clientY - canvas.getBoundingClientRect().top,
      );
  },
  { passive: false },
);
function bypass(e) {
  if (!drag || drag.released || e.repeat) return;
  if (drag.tool && e.key === "Shift") {
    drag.probe.shift = e.shiftKey;
    aimLink();
    return;
  }
  if (drag.ink && drag.eraser && e.key === "Shift") {
    drag.whole = Boolean(
      e.shiftKey ||
      resolveToolDefaults(workspaceToolDefaults, docToolDefaults).eraser.whole,
    );
    if (hasWholeErasables()) preview();
    return;
  }
  if (e.key !== "Alt") return;
  if (drag.ink && !drag.eraser) {
    drag.gestureOptionBypass = Boolean(e.altKey);
    if (e.altKey) {
      drag.gestureResult = null;
      cancelLiveGesturePreview(drag);
      if (gestureFeedbackActive) {
        clearGestureFeedback();
        setDefaultPencilHint();
      }
    } else {
      drag.gesturePreviewAt = 0;
    }
    showRecognition(e.altKey);
    return;
  }
  if (!drag.candidate) return;
  drag.insert = e.altKey ? null : drag.candidate;
  preview();
}
document.addEventListener("keydown", bypass);
document.addEventListener("keyup", bypass);
canvas.addEventListener("pointermove", (e) => {
  if (!focus.on || !graph?.shapes || drag) return;
  const y = e.clientY - canvas.getBoundingClientRect().top;
  const toolsLimit = Math.max(
    76,
    $("tools").offsetTop + $("tools").offsetHeight + 16,
  );
  const popoverLimit =
    defaultsMenuOpen && trayDefaultsPopover && !trayDefaultsPopover.hidden
      ? trayDefaultsPopover.offsetTop + trayDefaultsPopover.offsetHeight + 16
      : 0;
  const limit = focus.revealed
    ? Math.max(
        toolsLimit,
        !taskTray.hidden ? taskTray.offsetTop + taskTray.offsetHeight + 16 : 0,
        popoverLimit,
      )
    : 18;
  setRevealed(y >= 0 && y <= limit);
});
canvas.addEventListener("pointerleave", () => {
  if (focus.revealed && !drag) setRevealed(false);
});
canvas.addEventListener("pointermove", (e) => {
  lastPointer = { clientX: e.clientX, clientY: e.clientY };
});
canvas.addEventListener("pointerleave", () => {
  lastPointer = null;
});
document.onkeydown = (e) => {
  const typingInField = Boolean(
    e.target.closest?.("input, textarea, [contenteditable]"),
  );
  const historyLabelTyping = Boolean(
    e.target.closest?.("#history-label-input"),
  );
  if (radialState) {
    if (e.key === "Escape") {
      e.preventDefault();
      closeRadial(true);
      return;
    }
    if (!e.metaKey && !e.ctrlKey && !e.altKey && /^[1-8]$/.test(e.key)) {
      e.preventDefault();
      if (!e.repeat) executeRadialDigit(e.key);
      return;
    }
    if (
      e.key === "ArrowUp" ||
      e.key === "ArrowRight" ||
      e.key === "ArrowDown" ||
      e.key === "ArrowLeft"
    ) {
      e.preventDefault();
      if (!e.repeat) {
        const direction = {
          ArrowUp: "north",
          ArrowRight: "east",
          ArrowDown: "south",
          ArrowLeft: "west",
        }[e.key];
        const next = radialNearestEnabledInDirection(
          direction,
          radialEnabledDirs(radialState),
        );
        if (next) {
          radialState.activeDir = next;
          updateRadialHighlight();
        }
      }
      return;
    }
    if (e.key === "Tab") {
      e.preventDefault();
      if (!e.repeat) stepRadialActive(e.shiftKey ? -1 : 1);
      return;
    }
    if (e.key === "[" || e.key === "]") {
      e.preventDefault();
      if (!e.repeat) stepRadialActive(e.key === "]" ? 1 : -1);
      return;
    }
    if (e.key === "Enter" || e.key === " " || e.code === "Space") {
      e.preventDefault();
      if (!e.repeat) {
        const active = radialState.items.find(
          (entry) =>
            entry.dir === radialState.activeDir &&
            radialEnabledDirs(radialState).includes(entry.dir),
        );
        if (active) executeRadialItem(active, radialState);
      }
      return;
    }
  }
  if (e.target.closest?.("#tray-defaults-popover")) {
    if (e.key === "Escape") {
      e.preventDefault();
      setDefaultsMenu(false);
      canvas.focus({ preventScroll: true });
    }
    return;
  }
  if (e.key === "Escape" && defaultsMenuOpen) {
    e.preventDefault();
    setDefaultsMenu(false);
    canvas.focus({ preventScroll: true });
    return;
  }
  if (e.key === "Escape" && (historyOpen || historyScrub || historyPending)) {
    e.preventDefault();
    exitHistoryScrub(false);
    return;
  }
  if (
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    e.shiftKey &&
    !e.repeat &&
    !typingInField &&
    !presentState.active &&
    !focus.on &&
    !editor &&
    graph?.shapes &&
    (e.code === "KeyV" || e.key.toLowerCase() === "v")
  ) {
    e.preventDefault();
    setHistoryMenu(!historyOpen);
    return;
  }
  if (
    historyOpen &&
    !historyLabelTyping &&
    !presentState.active &&
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    (e.key === "[" ||
      e.key === "]" ||
      e.key === "ArrowLeft" ||
      e.key === "ArrowRight")
  ) {
    e.preventDefault();
    stepHistory(e.key === "[" || e.key === "ArrowLeft" ? -1 : 1);
    return;
  }
  if (historyScrub || historyPending) return;
  if (historyOpen) return;
  if (
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    e.shiftKey &&
    !e.repeat &&
    !typingInField &&
    !presentState.active &&
    !editor &&
    !drag &&
    !saving &&
    !conflict &&
    !historyScrub &&
    !historyPending &&
    graph?.shapes &&
    (e.code === "KeyR" || e.key.toLowerCase() === "r")
  ) {
    e.preventDefault();
    toggleRadialForSelection();
    return;
  }
  if (
    !e.repeat &&
    !typingInField &&
    !presentState.active &&
    !editor &&
    !drag &&
    !saving &&
    !conflict &&
    !historyScrub &&
    !historyPending &&
    graph?.shapes &&
    (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10"))
  ) {
    e.preventDefault();
    if (!radialState) openRadialFromSelection();
    return;
  }
  if (
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    e.shiftKey &&
    !e.repeat &&
    !typingInField &&
    !presentState.active &&
    !focus.on &&
    !editor &&
    graph?.shapes &&
    (e.code === "KeyD" || e.key.toLowerCase() === "d")
  ) {
    e.preventDefault();
    openStyleTokens();
    return;
  }
  if (e.target.closest?.("#present-menu")) {
    if (e.key === "Escape") {
      e.preventDefault();
      if (editingSlideId) cancelPresentEdit();
      else setPresentMenu(false, true);
    }
    return;
  }
  if (presentState.active) {
    if (e.key === "Escape" || (e.shiftKey && e.key === "Enter")) {
      e.preventDefault();
      if (!e.repeat) stopPresentation();
      return;
    }
    if (["ArrowRight", "ArrowDown", "PageDown", "Enter"].includes(e.key)) {
      e.preventDefault();
      if (!e.repeat) stepPresentation(1);
      return;
    }
    if (["ArrowLeft", "ArrowUp", "PageUp"].includes(e.key)) {
      e.preventDefault();
      if (!e.repeat) stepPresentation(-1);
      return;
    }
    if (e.key === " " || e.code === "Space") {
      e.preventDefault();
      if (!e.repeat) togglePresentationPause();
      return;
    }
    if (!e.metaKey && !e.ctrlKey && !e.altKey && /^[1-9]$/.test(e.key)) {
      e.preventDefault();
      const target = Number(e.key) - 1;
      if (!e.repeat && target < (graph?.presentation_frames?.length ?? 0))
        gotoPresentationFrame(target);
      return;
    }
    if (
      !e.metaKey &&
      !e.ctrlKey &&
      !e.altKey &&
      e.shiftKey &&
      (e.code === "KeyM" || e.key.toLowerCase() === "m")
    ) {
      e.preventDefault();
      if (!e.repeat) {
        reducedMotionOverride = !prefersReducedMotion();
        renderJourneyOverlay();
      }
      return;
    }
    return;
  }
  if (e.target.closest?.("#style-menu")) {
    if (e.key === "Escape") {
      e.preventDefault();
      setStyleMenu(false, true);
    }
    return;
  }
  if (e.target.closest?.("#ports-popover")) {
    if (e.key === "Escape") {
      e.preventDefault();
      setPortsPopover(false, true);
    }
    return;
  }
  if (e.target.closest?.("#views-menu")) {
    if (e.key === "Escape") {
      e.preventDefault();
      setViewsMenu(false);
      canvas.focus({ preventScroll: true });
    }
    return;
  }
  if (e.target.closest?.("#link-page-popover")) {
    if (e.key === "Escape") {
      e.preventDefault();
      setLinkPagePopover(false, true);
    }
    return;
  }
  if (e.target.closest?.("#component-popover")) {
    if (e.key === "Escape") {
      e.preventDefault();
      setComponentPopover(false, true);
    }
    return;
  }
  if (e.target.closest?.("#role-popover")) {
    if (e.key === "Escape") {
      e.preventDefault();
      setRolePopover(false, true);
    }
    return;
  }
  if (e.target.closest?.("#components-menu")) {
    if (e.key === "Escape") {
      e.preventDefault();
      if (renamingComponentId) {
        renamingComponentId = null;
        renderComponentsMenu();
      } else {
        setComponentsMenu(false, true);
      }
    }
    return;
  }
  if (e.target.closest?.("#pages-menu")) {
    if (e.key === "Escape") {
      e.preventDefault();
      if (renamingPageId) {
        renamingPageId = null;
        renderPagesMenu();
      } else {
        setPagesMenu(false, true);
      }
    }
    return;
  }
  if (e.target.closest?.("#layers-panel")) {
    if (e.key === "Escape") {
      e.preventDefault();
      escapeLayers();
    }
    return;
  }
  if (slashState) {
    if (e.key === "Escape") {
      e.preventDefault();
      closeSlash(true);
    }
    return;
  }
  if (searchState.open && e.target.closest?.("#search-bar")) {
    if (e.key === "Escape") {
      e.preventDefault();
      closeSearch();
    }
    return;
  }
  const typingEarly = Boolean(
    e.target.closest?.("input, textarea, [contenteditable]"),
  );
  const navMod = (e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey;
  if (!typingEarly && graph) {
    if (
      (navMod && e.key === "[") ||
      (e.altKey && !e.metaKey && !e.ctrlKey && e.key === "ArrowLeft")
    ) {
      e.preventDefault();
      if (!e.repeat) navigateBack();
      return;
    }
    if (
      (navMod && e.key === "]") ||
      (e.altKey && !e.metaKey && !e.ctrlKey && e.key === "ArrowRight")
    ) {
      e.preventDefault();
      if (!e.repeat) navigateForward();
      return;
    }
    if (navMod && e.key === "ArrowDown") {
      const selected = selection.size === 1 ? [...selection][0] : null;
      if (selected?.linkPage) {
        e.preventDefault();
        if (!e.repeat) drillSelected();
        return;
      }
    }
    if (navMod && e.key === "ArrowUp" && pageNav.breadcrumbs.length >= 2) {
      e.preventDefault();
      if (!e.repeat) navigateUp();
      return;
    }
  }
  if (
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    e.shiftKey &&
    !e.repeat &&
    !typingEarly &&
    !focus.on &&
    !editor &&
    graph?.shapes &&
    (e.code === "KeyY" || e.key.toLowerCase() === "y")
  ) {
    e.preventDefault();
    cycleVisualStyle();
    return;
  }
  if (
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    e.shiftKey &&
    !e.repeat &&
    !typingEarly &&
    !focus.on &&
    !editor &&
    (e.code === "KeyL" || e.key.toLowerCase() === "l")
  ) {
    e.preventDefault();
    toggleLayers();
    return;
  }
  if (
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    e.shiftKey &&
    !e.repeat &&
    !typingEarly &&
    !focus.on &&
    !editor &&
    (e.code === "KeyK" || e.key.toLowerCase() === "k")
  ) {
    e.preventDefault();
    setComponentsMenu(!componentsOpen);
    return;
  }
  if (
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    e.shiftKey &&
    !e.repeat &&
    !typingEarly &&
    !focus.on &&
    !editor &&
    graph?.board === "architecture" &&
    !saving &&
    (e.code === "KeyA" || e.key.toLowerCase() === "a")
  ) {
    e.preventDefault();
    setLayoutMenu(!layoutOpen);
    return;
  }
  if (
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    e.shiftKey &&
    !e.repeat &&
    !typingEarly &&
    !focus.on &&
    !editor &&
    graph?.board === "architecture" &&
    (e.code === "KeyS" || e.key.toLowerCase() === "s")
  ) {
    e.preventDefault();
    setPresentMenu(!presentOpen);
    return;
  }
  if (
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    e.shiftKey &&
    !e.repeat &&
    !typingEarly &&
    !focus.on &&
    !editor &&
    graph?.board === "architecture" &&
    e.key === "Enter" &&
    !paperOpen &&
    !styleOpen &&
    !viewsOpen &&
    !pagesOpen &&
    !presentOpen &&
    !defaultsMenuOpen &&
    !layersState.open &&
    !layoutOpen &&
    !layoutPreview &&
    !layoutPending &&
    !portsPopoverOpen &&
    !linkPagePopoverOpen &&
    !componentPopoverOpen &&
    !rolePopoverOpen &&
    !componentsOpen &&
    !searchState.open &&
    !slashState &&
    !drag
  ) {
    e.preventDefault();
    startPresentation(0);
    return;
  }
  if (!graph || saving) return;
  if (selectedEdge && e.key === "Enter" && !e.target.closest("button")) {
    e.preventDefault();
    editConnector();
    return;
  }
  if (drag) {
    if (e.key === "Escape") {
      finish(true);
      clearGestureFeedback();
    }
    return;
  }
  if (
    e.key === "Escape" &&
    (gestureReleaseController || gestureFeedbackActive)
  ) {
    e.preventDefault();
    abortPendingGestureProbes();
    clearGestureFeedback();
    controls();
    return;
  }
  if (e.key === "Escape") {
    if (defaultsMenuOpen) {
      e.preventDefault();
      setDefaultsMenu(false);
      canvas.focus({ preventScroll: true });
      return;
    }
    if (rolePopoverOpen) {
      e.preventDefault();
      setRolePopover(false, true);
      return;
    }
    if (styleOpen) {
      e.preventDefault();
      setStyleMenu(false);
      canvas.focus({ preventScroll: true });
      return;
    }
    if (layoutOpen || layoutPreview || layoutPending) {
      e.preventDefault();
      cancelLayoutPreview();
      return;
    }
    if (escapeLayers()) {
      e.preventDefault();
      return;
    }
    if (searchState.open) {
      e.preventDefault();
      closeSearch();
      return;
    }
    if (viewsOpen) {
      setViewsMenu(false);
      canvas.focus({ preventScroll: true });
      return;
    }
    if (paperOpen) {
      setPaperMenu(false);
      canvas.focus({ preventScroll: true });
      return;
    }
    if (presentOpen) {
      e.preventDefault();
      setPresentMenu(false, true);
      return;
    }
    if (linkPagePopoverOpen) {
      e.preventDefault();
      setLinkPagePopover(false, true);
      return;
    }
    if (componentPopoverOpen) {
      e.preventDefault();
      setComponentPopover(false, true);
      return;
    }
    if (componentsOpen) {
      e.preventDefault();
      setComponentsMenu(false, true);
      return;
    }
    if (pagesOpen) {
      e.preventDefault();
      setPagesMenu(false, true);
      return;
    }
    if (portsPopoverOpen) {
      e.preventDefault();
      setPortsPopover(false, true);
      return;
    }
    if (textStyling) {
      e.preventDefault();
      textStyling = false;
      showStyle();
      showGrips();
      return;
    }
    if (cancelCamera()) return;
    if (tool !== "select") chooseTool("select");
    else if (brushing) brushing = false;
    else if (selection.size || selectedEdge) {
      clearEdge();
      select(null);
    } else if (focus.on) {
      setFocus(false);
      return;
    }
    controls();
    return;
  }
  if (
    paperOpen &&
    e.target.closest?.("#paper-menu") &&
    (e.key === "Enter" || e.key === " ")
  )
    return;
  const typing = Boolean(
    e.target.closest?.("input, textarea, [contenteditable]"),
  );
  if (
    layoutPreview &&
    !layoutPending &&
    !editor &&
    !typing &&
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    !e.repeat &&
    e.key === "Enter" &&
    !e.target.closest?.("button, a")
  ) {
    e.preventDefault();
    applyLayoutPreview();
    return;
  }
  if (
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    e.shiftKey &&
    !e.repeat &&
    !editor &&
    !typing &&
    !focus.on &&
    (e.code === "KeyP" || e.key.toLowerCase() === "p")
  ) {
    e.preventDefault();
    toggleSelectedPinned();
    return;
  }
  if (
    e.shiftKey &&
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    !e.repeat &&
    !editor &&
    !typing &&
    (e.code === "KeyM" || e.key.toLowerCase() === "m")
  ) {
    e.preventDefault();
    reducedMotionOverride = !prefersReducedMotion();
    controls(
      reducedMotionOverride ? "Reduced motion on" : "Reduced motion off",
    );
    return;
  }
  if (
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    !e.shiftKey &&
    !e.repeat &&
    !editor &&
    !drag &&
    !typing &&
    !focus.on &&
    e.key.toLowerCase() === "m"
  ) {
    e.preventDefault();
    toggleMinimap();
    return;
  }
  if (
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    !e.shiftKey &&
    !e.repeat &&
    !editor &&
    !drag &&
    !typing &&
    graph.shapes
  ) {
    if ((e.key === "z" || e.key === "Z") && !slashState && !viewsOpen) {
      e.preventDefault();
      cycleSemanticZoom();
      return;
    }
    if ((e.key === "b" || e.key === "B") && !focus.on) {
      e.preventDefault();
      setViewsMenu(!viewsOpen);
      return;
    }
    if (/^[1-9]$/.test(e.key)) {
      if (jumpToBookmark(Number(e.key) - 1)) {
        e.preventDefault();
        return;
      }
    }
  }
  if (
    graph.shapes &&
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    !e.shiftKey &&
    !e.repeat &&
    !editor &&
    !drag &&
    !typing &&
    !slashState &&
    !viewsOpen &&
    !historyOpen &&
    !historyScrub &&
    !layoutPreview &&
    !presentState.active &&
    !saving &&
    !conflict &&
    (e.key === "Backspace" || e.key === "Delete") &&
    selection.size
  ) {
    const selected = [...selection].filter((n) => n && !n.hidden);
    if (selected.length) {
      e.preventDefault();
      deleteSelectedNodes();
      return;
    }
  }
  if (
    graph.shapes &&
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    !e.shiftKey &&
    !e.repeat &&
    !editor &&
    !drag &&
    !typing &&
    !slashState &&
    !viewsOpen &&
    !saving &&
    !conflict &&
    e.key.toLowerCase() === "c"
  ) {
    const boundaries = [...selection].filter(
      (n) => n?.kind === "Boundary" && !n.hidden,
    );
    const boundary = boundaries.find((n) => !n.locked);
    if (boundaries.length && !boundary) {
      e.preventDefault();
      status("Layer is locked — unlock in Layers to edit");
      return;
    }
    if (boundary) {
      e.preventDefault();
      toggleBoundaryCollapse(boundary);
      return;
    }
  }
  if (e.metaKey || e.ctrlKey) {
    if (paperOpen && e.key !== "Meta" && e.key !== "Control")
      setPaperMenu(false);
    if (styleOpen && e.key !== "Meta" && e.key !== "Control")
      setStyleMenu(false);
    const inChrome = Boolean(
      e.target.closest?.(
        "input, textarea, [contenteditable], [role='menu'], [role='dialog'], #present-menu, #style-menu, #views-menu, #pages-menu, #paper-menu, #layout-menu, #ports-popover, #link-page-popover, #component-popover, #role-popover, #components-menu, #search-bar, #layers-panel, #slash-palette, #presenter-bar",
      ),
    );
    if (
      !e.altKey &&
      !e.shiftKey &&
      (e.key.toLowerCase() === "b" || e.key.toLowerCase() === "i") &&
      !presentState.active &&
      !editor &&
      !typing &&
      !inChrome
    ) {
      e.preventDefault();
      if (!e.repeat)
        toggleTextEmphasis(e.key.toLowerCase() === "b" ? "bold" : "italic");
      return;
    }
    if (e.key.toLowerCase() === "f") {
      e.preventDefault();
      if (!e.repeat) openSearch();
      return;
    }
    if (searchState.open && e.key.toLowerCase() === "g") {
      e.preventDefault();
      if (!e.repeat) stepSearch(e.shiftKey ? -1 : 1);
      return;
    }
    if (
      !e.shiftKey &&
      !e.altKey &&
      /^Arrow(Up|Down|Right|Left)$/.test(e.key) &&
      branchSource() &&
      tool === "select" &&
      !brushing
    ) {
      e.preventDefault();
      if (!e.repeat) branch(e.key.slice(5).toLowerCase());
      return;
    }
    if (
      e.altKey &&
      ["KeyC", "KeyV"].includes(e.code) &&
      graph.board === "architecture"
    ) {
      e.preventDefault();
      if (e.code === "KeyC") copyStyle(false);
      else paint(selection);
      return;
    }
    if (e.key.toLowerCase() === "s") {
      e.preventDefault();
      save();
    }
    if (e.key.toLowerCase() === "z") {
      e.preventDefault();
      $(e.shiftKey ? "redo" : "undo").click();
    }
    if (!e.altKey && !e.shiftKey && e.key === "\\") {
      e.preventDefault();
      if (!e.repeat) setFocus(!focus.on);
      return;
    }
    return;
  }
  if (
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    !e.shiftKey &&
    e.key === "/" &&
    !e.repeat &&
    graph.shapes &&
    !conflict &&
    !drag &&
    !editor &&
    !brushing &&
    !e.target.closest?.("input, textarea, [contenteditable]")
  ) {
    e.preventDefault();
    openSlash();
    return;
  }
  if (
    !e.metaKey &&
    !e.ctrlKey &&
    !e.altKey &&
    (e.key === "f" || e.key === "F") &&
    !e.repeat
  ) {
    e.preventDefault();
    setPaperMenu(false);
    setStyleMenu(false);
    setFocus(!focus.on);
    return;
  }
  if (graph.shapes && !e.altKey && !e.shiftKey && !conflict) {
    if (e.key === "[" || e.key === "]") {
      e.preventDefault();
      if (!e.repeat) {
        if (paperOpen) setPaperMenu(false);
        if (styleOpen) setStyleMenu(false);
        cycleShape(e.key === "[");
      }
      return;
    }
    const b = tools.find((b) => b.textContent.trim() === e.key.toUpperCase());
    if (b || (Object.hasOwn(graph.shapes, tool) && e.key === "Enter")) {
      e.preventDefault();
      if (!e.repeat) {
        if (paperOpen) setPaperMenu(false);
        if (styleOpen) setStyleMenu(false);
        if (b) chooseTool(b.dataset.tool);
        else keyboardShape();
      }
      return;
    }
  }
  const step = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowDown: [0, 1],
    ArrowUp: [0, -1],
  }[e.key];
  if (!step) return;
  const [dx, dy] = step.map((v) => v * (e.shiftKey ? 10 : 1));
  if (e.target.dataset.edgeLabel != null && selectedEdge && !editingBlocked()) {
    e.preventDefault();
    const { link } = selectedEdge;
    const target = e.target.dataset.edgeLabel;
    const previous = labelStateOf(link);
    const clampOffset = (value) => Math.max(-120, Math.min(120, value));
    let changed = false;
    if (target === "primary") {
      const current = link.label_placement ?? {
        t: 0.5,
        offset_x: 0,
        offset_y: 0,
      };
      const offsetX = clampOffset((current.offset_x ?? 0) + dx);
      const offsetY = clampOffset((current.offset_y ?? 0) + dy);
      if (
        offsetX !== (current.offset_x ?? 0) ||
        offsetY !== (current.offset_y ?? 0)
      ) {
        link.label_placement = {
          t: current.t ?? 0.5,
          offset_x: offsetX,
          offset_y: offsetY,
        };
        changed = true;
      }
    } else {
      const extras = (link.extra_labels ?? []).map((label) => ({
        ...label,
      }));
      const entry = extras.find((label) => label.id === target);
      if (entry) {
        const offsetX = clampOffset((entry.offset_x ?? 0) + dx);
        const offsetY = clampOffset((entry.offset_y ?? 0) + dy);
        if (
          offsetX !== (entry.offset_x ?? 0) ||
          offsetY !== (entry.offset_y ?? 0)
        ) {
          entry.offset_x = offsetX;
          entry.offset_y = offsetY;
          link.extra_labels = extras;
          changed = true;
        }
      }
    }
    if (changed) {
      undo.push({ link, previous });
      redo.length = 0;
      controls();
      preview();
    }
    return;
  }
  if (e.target.dataset.bend != null && selectedEdge && !editingBlocked()) {
    e.preventDefault();
    const { link } = selectedEdge;
    const index = Number(e.target.dataset.bend),
      p = link.waypoints[index];
    applyRoute(link, {
      waypoints: link.waypoints.with(index, { x: p.x + dx, y: p.y + dy }),
    });
    return;
  }
  if (!e.target.matches(".node")) return;
  e.preventDefault();
  const targetNode = graph.nodes.find((n) => n.id === e.target.dataset.id);
  if (targetNode?.locked) {
    status("Layer is locked — unlock in Layers to edit");
    return;
  }
  const group = groupFor(e.target.dataset.id);
  move(group, dx, dy);
  record(group);
};
$("undo").onclick = () => restore(undo, redo);
$("copy").onclick = () => copyStyle(false);
$("paste").onclick = () => paint(selection);
$("brush").onclick = () => {
  if (!brushing) copyStyle(true);
  else {
    brushing = false;
    controls();
  }
};
$("redo").onclick = () => restore(redo, undo);
$("save").onclick = save;
$("views").onclick = () => setViewsMenu(!viewsOpen);
pagesBtn.onclick = () => setPagesMenu(!pagesOpen);
pagesForm.onsubmit = (e) => {
  e.preventDefault();
  addPageFromMenu(pagesInput.value);
};
pagesCancel.onclick = () => {
  renamingPageId = null;
  renderPagesMenu();
};
pagesInput.onkeydown = (e) => {
  e.stopPropagation();
  if (e.key === "Escape") {
    e.preventDefault();
    if (renamingPageId) {
      renamingPageId = null;
      renderPagesMenu();
    } else {
      setPagesMenu(false, true);
    }
  }
};
linkPageToggle.onclick = () => {
  if (!selectedLinkNode()) return;
  setLinkPagePopover(!linkPagePopoverOpen);
};
linkPageClose.onclick = () => setLinkPagePopover(false, true);
linkPageOpen.onclick = () => {
  const node = selectedLinkNode();
  const target = node?.linkPage;
  if (!target) return;
  setLinkPagePopover(false, false);
  drillToPage(target);
};
linkPageCreate.onclick = () => {
  const node = selectedLinkNode();
  if (!node) return;
  createLinkedPageForNode(node);
};
componentsBtn.onclick = () => setComponentsMenu(!componentsOpen);
componentsMakeSelected.onclick = () => {
  const node = selection.size === 1 ? [...selection][0] : null;
  if (!node) return;
  makeComponentFromNode(node, "");
};
componentToggle.onclick = () => {
  if (!componentEligibleNode()) return;
  setComponentPopover(!componentPopoverOpen);
};
componentPopoverClose.onclick = () => setComponentPopover(false, true);
roleToggle.onclick = () => {
  if (!roleEligibleNode()) return;
  setRolePopover(!rolePopoverOpen);
};
rolePopoverClose.onclick = () => setRolePopover(false, true);
compMakeForm.onsubmit = (e) => {
  e.preventDefault();
  const node = componentEligibleNode();
  if (!node) return;
  if (node.componentId) {
    compMakeInput.value = "";
    return;
  }
  const id = makeComponentFromNode(node, compMakeInput.value);
  if (id) {
    compMakeInput.value = "";
    compMakeInput.removeAttribute("aria-invalid");
    if (
      document.activeElement &&
      componentPopover.contains(document.activeElement)
    )
      document.activeElement.blur?.();
  } else {
    compMakeInput.setAttribute("aria-invalid", "true");
  }
};
compMakeInput.oninput = () => compMakeInput.removeAttribute("aria-invalid");
compMakeInput.onkeydown = (e) => {
  if (e.key === "Escape") {
    e.preventDefault();
    e.stopPropagation();
    setComponentPopover(false, true);
  }
};
compInstAdd.onclick = () => {
  const node = selection.size === 1 ? [...selection][0] : null;
  if (!node?.componentId) return;
  instantiateComponent(node.componentId, node);
};
compInstPush.onclick = () => {
  const node = selection.size === 1 ? [...selection][0] : null;
  if (!node) return;
  pushInstanceToMaster(node);
};
compInstReset.onclick = () => {
  const node = selection.size === 1 ? [...selection][0] : null;
  if (!node) return;
  resetInstanceOverrides(node);
};
compInstDetach.onclick = () => {
  const node = selection.size === 1 ? [...selection][0] : null;
  if (!node) return;
  detachComponentInstance(node);
};
navBack.onclick = () => navigateBack();
navForward.onclick = () => navigateForward();
layersBtn.onclick = () => toggleLayers();
layoutBtn.onclick = () => setLayoutMenu(!layoutOpen);
layoutCancel.onclick = () => cancelLayoutPreview();
layoutApply.onclick = () => applyLayoutPreview();
if (layoutPinBtn) layoutPinBtn.onclick = () => toggleSelectedPinned();
if (layoutRuleActions)
  for (const button of layoutRuleActions.querySelectorAll(
    "[data-constraint-kind]",
  ))
    button.onclick = () => addConstraint(button.dataset.constraintKind);
$("layers-close").onclick = () => closeLayersPanel(true);
$("layers-isolated-clear").onclick = () => clearLayerIsolation();
layersFilter.oninput = () => {
  layersState.query = layersFilter.value;
  renderLayers();
};
layersFilter.onkeydown = (e) => {
  e.stopPropagation();
  if (e.key === "Escape") {
    e.preventDefault();
    closeLayersPanel(true);
  }
};
layerOrderButtons.back.onclick = () =>
  reorderLayer(layersState.selectedId, "back");
layerOrderButtons.down.onclick = () =>
  reorderLayer(layersState.selectedId, "backward");
layerOrderButtons.up.onclick = () =>
  reorderLayer(layersState.selectedId, "forward");
layerOrderButtons.front.onclick = () =>
  reorderLayer(layersState.selectedId, "front");
layersParent.onchange = () =>
  reparentLayer(layersState.selectedId, layersParent.value || null);
viewForm.onsubmit = (e) => {
  e.preventDefault();
  addBookmark(viewNameInput.value);
};
viewNameInput.onkeydown = (e) => {
  e.stopPropagation();
  if (e.key === "Escape") {
    e.preventDefault();
    setViewsMenu(false);
    canvas.focus({ preventScroll: true });
  }
};
presentBtn.onclick = () => setPresentMenu(!presentOpen);
presentStart.onclick = () => startPresentation(0);
presentAuto.onclick = () => autoBuildPresentation();
presentCapture.onclick = () => capturePresentationFrame();
presentForm.onsubmit = (e) => {
  e.preventDefault();
  submitPresentForm();
};
presentCancel.onclick = () => cancelPresentEdit();
presentUseSelection.onclick = () => useSelectionForEditingSlide();
presentUseCamera.onclick = () => useCameraForEditingSlide();
exitPresent.onclick = () => stopPresentation();
presentPrev.onclick = () => stepPresentation(-1);
presentNext.onclick = () => stepPresentation(1);
presentPause.onclick = () => togglePresentationPause();
styleBtn.onclick = () => setStyleMenu(!styleOpen);
styleTabMedium.onclick = () => setStyleTab("medium");
styleTabTokens.onclick = () => setStyleTab("tokens");
styleMenu?.querySelector(".style-tabs")?.addEventListener("keydown", (e) => {
  if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
  e.preventDefault();
  const nextTab = styleTab === "medium" ? "tokens" : "medium";
  setStyleTab(nextTab);
  (nextTab === "tokens" ? styleTabTokens : styleTabMedium)?.focus({
    preventScroll: true,
  });
});
dsReset.onclick = () => resetDesignSystemOverrides();
dsCopyJson.onclick = () => copyDesignSystemJson();
dsImportToggle.onclick = () => setImportBoxOpen(!dsImportOpen);
dsImportApply.onclick = () => applyImportedDesignSystem();
dsImportCancel.onclick = () => closeImportBox(true);
dsImportInput.oninput = () => {
  if (dsImportError && !dsImportError.hidden) showImportError("");
};
$("paper").onclick = () => setPaperMenu(!paperOpen);
for (const b of paperMenu.querySelectorAll("[data-paper-pattern]"))
  b.onclick = () => setPaper({ pattern: b.dataset.paperPattern });
for (const b of paperMenu.querySelectorAll("[data-paper-tone]"))
  b.onclick = () => setPaper({ tone: b.dataset.paperTone });
document.addEventListener("pointerdown", (e) => {
  if (
    radialState &&
    !e.target.closest?.("#radial-menu") &&
    !(e.button === 2 && radialState.dragging)
  )
    closeRadial(false);
  if (
    (historyOpen || historyScrub || historyPending) &&
    !e.target.closest?.("#history-wrap") &&
    !e.target.closest?.("main")
  )
    setHistoryMenu(false);
  if (styleOpen && !e.target.closest?.("#style-wrap")) setStyleMenu(false);
  if (paperOpen && !e.target.closest?.("#paper-wrap")) setPaperMenu(false);
  if (viewsOpen && !e.target.closest?.("#views-wrap")) setViewsMenu(false);
  if (pagesOpen && !e.target.closest?.("#pages-wrap")) setPagesMenu(false);
  if (presentOpen && !e.target.closest?.("#present-wrap"))
    setPresentMenu(false);
  if (
    linkPagePopoverOpen &&
    !e.target.closest?.("#link-page-popover, #link-page-toggle")
  )
    setLinkPagePopover(false);
  if (
    componentPopoverOpen &&
    !e.target.closest?.("#component-popover, #component-toggle")
  )
    setComponentPopover(false);
  if (rolePopoverOpen && !e.target.closest?.("#role-popover, #role-toggle"))
    setRolePopover(false);
  if (componentsOpen && !e.target.closest?.("#components-wrap"))
    setComponentsMenu(false);
  if (
    defaultsMenuOpen &&
    !e.target.closest?.("#tray-defaults-popover, #task-tray")
  )
    setDefaultsMenu(false);
  if (slashState && !e.target.closest?.("#slash-palette")) closeSlash(false);
  if (
    (layoutOpen || layoutPreview || layoutPending) &&
    layoutWrap &&
    !layoutWrap.contains(e.target)
  )
    cancelLayoutPreview();
});
portsToggle.onclick = () => {
  if (!selectedPortsNode()) return;
  setPortsPopover(!portsPopoverOpen);
};
portsClose.onclick = () => setPortsPopover(false, true);
portsRole.onclick = () => {
  if (portEditState.editing) return;
  const next = portEditState.role === "Source" ? "Target" : "Source";
  portEditState.role = next;
  portEditState.side = next === "Source" ? "Right" : "Left";
  syncPortForm();
};
portsSide.onclick = () => {
  if (portEditState.editing) return;
  portEditState.side = nextPortSide(portEditState.side);
  syncPortForm();
};
portsForm.onsubmit = (e) => {
  e.preventDefault();
  const node = selectedPortsNode();
  if (!node || saving || conflict) return;
  const editing = portEditState.editing;
  if (editing) {
    const ok = renamePort(node, editing.role, editing.oldId, portsInput.value);
    if (ok) {
      resetPortEdit();
      syncPortForm();
      syncPortsPopover();
    }
    return;
  }
  const ok = addPort(
    node,
    portsInput.value,
    portEditState.role,
    portEditState.side,
  );
  if (ok) {
    portsInput.value = "";
    portsInput.removeAttribute("aria-invalid");
    syncPortForm();
    syncPortsPopover();
    portsInput.focus({ preventScroll: true });
  }
};
portsCancelEdit.onclick = () => {
  resetPortEdit();
  syncPortForm();
  syncPortsPopover();
  portsInput.focus({ preventScroll: true });
};
portsInput.oninput = () => portsInput.removeAttribute("aria-invalid");
portsInput.onkeydown = (e) => {
  if (e.key === "Escape") {
    e.preventDefault();
    e.stopPropagation();
    setPortsPopover(false, true);
  }
};
$("focus").onclick = () => setFocus(!focus.on);
$("exit-focus").onclick = () => setFocus(false);
const findButton = $("find");
const searchInput = $("search-input");
findButton.onclick = () => (searchState.open ? closeSearch() : openSearch());
$("search-prev").onclick = () => {
  stepSearch(-1);
  searchInput.focus({ preventScroll: true });
};
$("search-next").onclick = () => {
  stepSearch(1);
  searchInput.focus({ preventScroll: true });
};
$("search-close").onclick = () => closeSearch();
searchInput.oninput = () => {
  searchState.query = searchInput.value;
  refreshSearch(true);
};
searchInput.onkeydown = (e) => {
  e.stopPropagation();
  const mod = e.metaKey || e.ctrlKey;
  const key = e.key.toLowerCase();
  if (mod && key === "f") {
    e.preventDefault();
    searchInput.select();
    return;
  }
  if (mod && key === "g") {
    e.preventDefault();
    stepSearch(e.shiftKey ? -1 : 1);
    return;
  }
  if (mod && e.key === "Enter") {
    e.preventDefault();
    const activeMatch = searchState.matches[searchState.active];
    if (activeMatch?.collapsedProxy) revealSearchMatch(activeMatch);
    else closeSearch();
    return;
  }
  if (e.key === "Enter") {
    e.preventDefault();
    stepSearch(e.shiftKey ? -1 : 1);
    return;
  }
  if (e.key === "ArrowDown") {
    e.preventDefault();
    stepSearch(1);
    return;
  }
  if (e.key === "ArrowUp") {
    e.preventDefault();
    stepSearch(-1);
    return;
  }
  if (e.key === "Escape") {
    e.preventDefault();
    closeSearch();
  }
};
minimapToggle.onclick = () => {
  minimapExpanded = true;
  renderMinimap();
};
minimapClose.onclick = () => {
  minimapExpanded = false;
  renderMinimap();
};
minimapEl.addEventListener("pointerdown", (e) => {
  if (e.button !== 0 || e.target.closest?.("button")) return;
  e.stopPropagation();
  e.preventDefault();
  minimapDrag = e.pointerId;
  minimapEl.setPointerCapture?.(e.pointerId);
  panToMinimapClient(e.clientX, e.clientY);
});
minimapEl.addEventListener("pointermove", (e) => {
  if (minimapDrag !== e.pointerId) return;
  panToMinimapClient(e.clientX, e.clientY);
});
const endMinimapDrag = (e) => {
  if (minimapDrag !== e.pointerId) return;
  minimapDrag = null;
  if (minimapEl.hasPointerCapture?.(e.pointerId))
    minimapEl.releasePointerCapture(e.pointerId);
};
minimapEl.addEventListener("pointerup", endMinimapDrag);
minimapEl.addEventListener("pointercancel", endMinimapDrag);
minimapEl.addEventListener(
  "wheel",
  (e) => {
    e.preventDefault();
    e.stopPropagation();
    scale(Math.exp(-e.deltaY * 0.002));
  },
  { passive: false },
);
$("fit").onclick = fit;
$("detail-tier").onclick = cycleSemanticZoom;
$("minus").onclick = () => scale(0.8);
$("plus").onclick = () => scale(1.25);
window.onresize = fit;
window.addEventListener("resize", () => {
  if (rolePopoverOpen) positionRolePopover();
  if (radialState) {
    const clamped = clampRadialCenter(
      radialState.centerX,
      radialState.centerY,
      canvas.clientWidth,
      canvas.clientHeight,
    );
    radialState.centerX = clamped.x;
    radialState.centerY = clamped.y;
    renderRadialMenu();
  }
});
window.onbeforeunload = (e) => {
  if (
    editor ||
    (original && (historyScrub ? historyScrub.baselineDirty : dirty(changes())))
  ) {
    e.preventDefault();
    e.returnValue = true;
  }
};
function historyVersions() {
  const list = historyScrub?.liveSceneSnapshot?.versions ?? graph?.versions;
  return Array.isArray(list) ? list : [];
}

function historyVersionIndex(snapshotId, versions) {
  return versions.findIndex((version) => version && version.id === snapshotId);
}

function normalizeHistoryDiff(raw) {
  const diff = raw && typeof raw === "object" ? raw : {};
  const count = (value) => {
    const number = Number(value);
    return Number.isFinite(number) ? number : 0;
  };
  return {
    snapshotId: diff.snapshotId ?? "",
    nodes: Array.isArray(diff.nodes) ? diff.nodes : [],
    edges: Array.isArray(diff.edges) ? diff.edges : [],
    deletedNodes: count(diff.deletedNodes),
    modifiedNodes: count(diff.modifiedNodes),
    addedNodes: count(diff.addedNodes),
    unchangedNodes: count(diff.unchangedNodes),
    deletedEdges: count(diff.deletedEdges),
    modifiedEdges: count(diff.modifiedEdges),
    addedEdges: count(diff.addedEdges),
    styleChanged: Boolean(diff.styleChanged),
    paperChanged: Boolean(diff.paperChanged),
    designSystemChanged: Boolean(diff.designSystemChanged),
  };
}

function historyTimestamp(value) {
  const number = Number(value);
  if (!Number.isFinite(number) || number <= 0) return "";
  const date = new Date(number < 1e12 ? number * 1000 : number);
  if (Number.isNaN(date.getTime())) return "";
  return date.toLocaleString([], {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function historyDiffSummary(diff) {
  const parts = [];
  const deleted = (diff?.deletedNodes ?? 0) + (diff?.deletedEdges ?? 0);
  const modified = (diff?.modifiedNodes ?? 0) + (diff?.modifiedEdges ?? 0);
  const added = (diff?.addedNodes ?? 0) + (diff?.addedEdges ?? 0);
  if (deleted) parts.push(`${deleted} deleted`);
  if (modified) parts.push(`${modified} modified`);
  if (added) parts.push(`${added} added`);
  return parts.length ? parts.join(" · ") : "No object differences";
}

function captureLiveHistorySnapshot(liveChanges, baselineDirty, viewport) {
  return {
    graph,
    original,
    versions: graph.versions,
    undo,
    redo,
    savedEdges,
    savedComponents,
    savedLayoutConstraints,
    savedPaper: { ...savedPaper },
    savedStyle,
    savedDesignSystem,
    savedBookmarks,
    savedPresentationFrames,
    savedExpandedTrunks,
    expandedTrunks: [...expandedTrunks],
    trunks: cloneTrunks(trunks),
    layoutConstraints: cloneConstraints(layoutConstraints),
    previewedStyle,
    selectionIds: [...selection].map((node) => node.id),
    selectionOrder: [...selectionOrder],
    selectedEdge,
    viewport: { x: viewport.x, y: viewport.y, zoom: viewport.zoom },
    baselineDirty,
    liveChanges,
  };
}

function resetHistoryState() {
  const priorAbort = historyAbort;
  historyAbort = null;
  priorAbort?.abort();
  historyPending = false;
  historyScrub = null;
  historyOpen = false;
  historyNoteText = "";
  historyLinesCache = { key: "", uri: "" };
  if (document.body) document.body.classList.remove("history-focusing");
  if (document.activeElement && historyMenu?.contains(document.activeElement))
    document.activeElement.blur?.();
  if (historyMenu) historyMenu.hidden = true;
  if (historyBtn) historyBtn.setAttribute("aria-expanded", "false");
  syncHistoryChrome();
}

function syncHistoryChrome() {
  if (!historyWrap) return;
  const supported = Boolean(graph?.shapes);
  historyWrap.hidden = !supported;
  const versions = historyVersions();
  const count = versions.length;
  historyCount.hidden = count === 0;
  historyCount.textContent = count > 99 ? "99+" : String(count);
  historyBtn.setAttribute("aria-expanded", String(historyOpen));
  historyBtn.classList.toggle("scrubbing", Boolean(historyScrub));
  historyBtn.classList.toggle("pending", Boolean(historyPending));
  historyMenu.hidden = !historyOpen;
  historyMenu.classList.toggle("scrubbing", Boolean(historyScrub));
  historyBadge.textContent = historyScrub ? "Previewing" : "Live";
  historyBadge.classList.toggle("previewing", Boolean(historyScrub));
  const captureBlocked = saving || conflict || historyPending;
  if (historyCaptureBtn) historyCaptureBtn.disabled = captureBlocked;
  if (historyLabelInput) historyLabelInput.disabled = captureBlocked;
}

function renderHistoryMenu() {
  syncHistoryChrome();
  if (!historyOpen) return;
  const versions = historyVersions();
  const scrub = historyScrub;
  const activeIndex = scrub
    ? (() => {
        const found = historyVersionIndex(scrub.snapshotId, versions);
        if (found >= 0) return found;
        return Math.max(
          0,
          Math.min(versions.length, scrub.index ?? versions.length - 1),
        );
      })()
    : versions.length;
  const hasVersions = versions.length > 0;
  historyScrubber.hidden = !hasVersions;
  if (hasVersions) {
    historyRange.min = "0";
    historyRange.max = String(versions.length);
    historyRange.value = String(
      Math.max(0, Math.min(versions.length, activeIndex)),
    );
    historyRange.disabled = false;
    historyPrev.disabled = activeIndex <= 0;
    historyNext.disabled = activeIndex >= versions.length;
    const fragment = document.createDocumentFragment();
    versions.forEach((version, index) => {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "history-stop";
      button.dataset.historyIndex = String(index);
      button.textContent = `v${index + 1}`;
      button.setAttribute("aria-pressed", String(index === activeIndex));
      const label = version?.label || `Version ${index + 1}`;
      const when = historyTimestamp(version?.createdAt);
      button.title = [label, when, version?.trigger]
        .filter(Boolean)
        .join(" · ");
      fragment.append(button);
    });
    const nowButton = document.createElement("button");
    nowButton.type = "button";
    nowButton.className = "history-stop history-stop-now";
    nowButton.dataset.historyIndex = String(versions.length);
    nowButton.textContent = "Now";
    nowButton.setAttribute(
      "aria-pressed",
      String(activeIndex === versions.length),
    );
    nowButton.title = "Current live scene";
    fragment.append(nowButton);
    historyStops.replaceChildren(fragment);
  } else {
    historyStops.replaceChildren();
    historyRange.value = "0";
  }
  historyEmpty.hidden = hasVersions || Boolean(scrub);
  if (scrub) {
    historyMeta.hidden = false;
    const metaFragment = document.createDocumentFragment();
    const title = document.createElement("div");
    title.className = "history-meta-title";
    title.textContent =
      scrub.label || `Version v${Math.max(1, activeIndex + 1)}`;
    metaFragment.append(title);
    const infoRow = document.createElement("div");
    infoRow.className = "history-meta-row";
    const trigger = document.createElement("span");
    trigger.className = "history-trigger";
    trigger.textContent = scrub.trigger || "version";
    infoRow.append(trigger);
    const when = historyTimestamp(scrub.createdAt);
    if (when) {
      const time = document.createElement("span");
      time.textContent = when;
      infoRow.append(time);
    }
    metaFragment.append(infoRow);
    const actionRow = document.createElement("div");
    actionRow.className = "history-meta-row";
    const counts = document.createElement("span");
    counts.textContent = `${scrub.nodeCount ?? 0} nodes · ${scrub.edgeCount ?? 0} edges`;
    actionRow.append(counts);
    const remove = document.createElement("button");
    remove.type = "button";
    remove.className = "history-delete";
    remove.textContent = "Delete";
    remove.title = "Delete checkpoint";
    remove.disabled = saving || historyPending;
    actionRow.append(remove);
    metaFragment.append(actionRow);
    historyMeta.replaceChildren(metaFragment);
    historyActions.hidden = false;
    historyRestore.disabled = saving || historyPending;
    historyLive.disabled = false;
    const diff = scrub.diff ?? normalizeHistoryDiff(null);
    historyDiffSection.hidden = false;
    historyDiffCounts.textContent = historyDiffSummary(diff);
    const listFragment = document.createDocumentFragment();
    const previewNodesById = new Map(
      (graph?.nodes ?? []).map((node) => [node.id, node]),
    );
    const addRow = (kind, item) => {
      if (!item || !item.id) return;
      const status = ["deleted", "modified", "added"].includes(item.status)
        ? item.status
        : "modified";
      const row = document.createElement("div");
      row.className = `history-diff-row status-${status}`;
      row.dataset.diffKind = kind;
      row.dataset.diffId = item.id;
      row.tabIndex = 0;
      const focused =
        kind === "node"
          ? scrub.focusedNode === item.id
          : scrub.focusedEdge === item.id;
      if (focused) row.classList.add("focused");
      const badge = document.createElement("span");
      badge.className = `history-diff-badge status-${status}`;
      badge.textContent = status;
      row.append(badge);
      const info = document.createElement("span");
      info.className = "history-diff-info";
      const nameEl = document.createElement("span");
      nameEl.className = "history-diff-name";
      const summaryEl = document.createElement("span");
      summaryEl.className = "history-diff-summary";
      let name = "";
      let summary = item.summary ? String(item.summary) : "";
      if (kind === "node") {
        name = item.label || item.id || "Shape";
        if (!summary && item.nodeType) summary = String(item.nodeType);
        if (!summary && item.connectedEdges)
          summary = `${item.connectedEdges} connected link${item.connectedEdges === 1 ? "" : "s"}`;
      } else {
        const sourceNode = previewNodesById.get(item.source);
        const targetNode = previewNodesById.get(item.target);
        const sourceName = firstLine(sourceNode?.label) || item.source || "";
        const targetName = firstLine(targetNode?.label) || item.target || "";
        name =
          item.label ||
          (sourceName && targetName
            ? `${sourceName} → ${targetName}`
            : sourceName || targetName || item.id || "Connector");
        if (!summary && item.source && item.target)
          summary = `${sourceName || item.source} → ${targetName || item.target}`;
      }
      nameEl.textContent = name || "Object";
      if (summary && summary !== name) summaryEl.textContent = summary;
      else summaryEl.hidden = true;
      info.append(nameEl, summaryEl);
      row.append(info);
      if (status !== "added") {
        const button = document.createElement("button");
        button.type = "button";
        button.className = "history-recover-btn";
        button.dataset.recoverKind = kind;
        button.dataset.recoverId = item.id;
        button.textContent = status === "deleted" ? "Recover" : "Revert";
        button.title =
          status === "deleted"
            ? `Recover ${name} from this version`
            : `Revert ${name} to this version`;
        button.disabled = saving || historyPending;
        row.append(button);
      }
      row.setAttribute("aria-label", `${status} ${kind}: ${name}`);
      listFragment.append(row);
    };
    for (const node of diff.nodes ?? []) addRow("node", node);
    for (const edge of diff.edges ?? []) addRow("edge", edge);
    historyDiffList.replaceChildren(listFragment);
  } else {
    historyMeta.hidden = true;
    historyMeta.replaceChildren();
    historyActions.hidden = true;
    historyDiffSection.hidden = true;
    historyDiffCounts.textContent = "";
    historyDiffList.replaceChildren();
  }
  historyNote.hidden = !historyNoteText;
  historyNote.textContent = historyNoteText;
}

function setHistoryMenu(open, refocus = false) {
  const supported = Boolean(graph?.shapes);
  renderTaskTray();
  const next = Boolean(open && supported && !saving && !conflict && !drag);
  if (!next) {
    if (historyScrub || historyPending) {
      exitHistoryScrub(false);
      return;
    }
    if (!historyOpen) {
      historyMenu.hidden = true;
      historyBtn.setAttribute("aria-expanded", "false");
      syncHistoryChrome();
      return;
    }
    historyOpen = false;
    historyMenu.hidden = true;
    historyBtn.setAttribute("aria-expanded", "false");
    if (document.activeElement && historyMenu.contains(document.activeElement))
      document.activeElement.blur?.();
    if (refocus && graph) canvas.focus({ preventScroll: true });
    syncHistoryChrome();
    return;
  }
  if (historyOpen) {
    if (refocus && graph) canvas.focus({ preventScroll: true });
    return;
  }
  if (layoutOpen || layoutPreview || layoutPending) cancelLayoutPreview();
  setPaperMenu(false);
  setStyleMenu(false);
  setViewsMenu(false);
  if (pagesOpen) setPagesMenu(false);
  if (presentOpen) setPresentMenu(false);
  if (layersState.open) setLayersPanel(false);
  if (linkPagePopoverOpen) setLinkPagePopover(false);
  if (portsPopoverOpen) setPortsPopover(false);
  if (componentPopoverOpen) closeComponentPopover();
  closeRolePopover();
  if (componentsOpen) setComponentsMenu(false);
  closeSlash(false);
  if (searchState.open) closeSearch();
  closeDefaultsMenu();
  historyOpen = true;
  historyNoteText = "";
  historyMenu.hidden = false;
  historyBtn.setAttribute("aria-expanded", "true");
  renderHistoryMenu();
}

function applyHistoryResultMeta(result) {
  if (!result) return;
  if (result.revision != null) graph.revision = result.revision;
  const versions = Array.isArray(result.versions)
    ? result.versions
    : Array.isArray(result.scene?.versions)
      ? result.scene.versions
      : null;
  if (versions) graph.versions = versions;
  const maxVersions = result.maxVersions ?? result.scene?.maxVersions;
  if (Number.isFinite(Number(maxVersions)) && Number(maxVersions) > 0)
    graph.maxVersions = Math.floor(Number(maxVersions));
}

function applyHistoryDiffClasses() {
  const diff = historyScrub?.diff;
  const statusById = new Map();
  for (const node of diff?.nodes ?? [])
    if (node?.id) statusById.set(node.id, node.status);
  const focusedNode = historyScrub?.focusedNode ?? null;
  for (const [id, button] of buttons) {
    button.classList.remove("diff-deleted", "diff-modified", "diff-focused");
    const status = statusById.get(id);
    if (status === "deleted") button.classList.add("diff-deleted");
    else if (status === "modified") button.classList.add("diff-modified");
    if (focusedNode && focusedNode === id) button.classList.add("diff-focused");
  }
  document.body.classList.toggle(
    "history-focusing",
    Boolean(
      historyScrub && (historyScrub.focusedNode || historyScrub.focusedEdge),
    ),
  );
}

function applyHistoryDiffLines(force = false) {
  const linesEl = $("lines");
  if (!linesRaw) return;
  const tierKey = currentDetailTier === "system" ? "system" : "full";
  const base = linesRaw[tierKey] ?? linesRaw.full;
  if (!base) return;
  const diff = historyScrub?.diff;
  const edgeStatus = new Map();
  for (const edge of diff?.edges ?? []) {
    if (edge?.id && (edge.status === "deleted" || edge.status === "modified"))
      edgeStatus.set(edge.id, edge.status);
  }
  const focused = historyScrub?.focusedEdge ?? null;
  if (!edgeStatus.size && !focused) {
    const next = linesVariants?.[tierKey] ?? linesVariants?.full;
    if (next && linesEl.getAttribute("src") !== next) linesEl.src = next;
    historyLinesCache = { key: "", uri: "" };
    return;
  }
  const signature = `${tierKey}|${base.length}|${[...edgeStatus]
    .map(([id, status]) => `${id}:${status}`)
    .join(",")}|${focused ?? ""}`;
  if (!force && historyLinesCache.key === signature && historyLinesCache.uri) {
    if (linesEl.getAttribute("src") !== historyLinesCache.uri)
      linesEl.src = historyLinesCache.uri;
    return;
  }
  let doc;
  try {
    doc = new DOMParser().parseFromString(base, "image/svg+xml");
  } catch {
    return;
  }
  const root = doc?.documentElement;
  if (!root || doc.querySelector("parsererror")) return;
  const groups = [...root.querySelectorAll("g[data-edge-id]")];
  if (!groups.length) {
    const next = linesVariants?.[tierKey] ?? linesVariants?.full;
    if (next) linesEl.src = next;
    return;
  }
  for (const group of groups) {
    const id = group.getAttribute("data-edge-id");
    const status = edgeStatus.get(id);
    const active = Boolean(focused && id === focused);
    if (!active && !status) {
      if (focused) group.setAttribute("opacity", "0.3");
      continue;
    }
    group.setAttribute("opacity", focused && !active ? "0.45" : "1");
    const isLabel = group.getAttribute("data-edge-label") === "1";
    const color = active
      ? "#0284c7"
      : status === "deleted"
        ? "#10b981"
        : "#f59e0b";
    const haloColor = active
      ? "#0284c7"
      : status === "deleted"
        ? "#34d399"
        : "#fbbf24";
    const haloOpacity = active ? "0.3" : "0.24";
    const boost = active ? 2 : 1;
    const haloBoost = active ? 8 : 6;
    if (active && isLabel) {
      group.removeAttribute("display");
      group.setAttribute("display", "inline");
    }
    for (const el of [group, ...group.querySelectorAll("*")]) {
      const tag = el.tagName.toLowerCase();
      const fill = el.getAttribute("fill");
      if (fill && fill !== "none") el.setAttribute("fill", color);
      if (tag === "text" || tag === "tspan") continue;
      const stroke = el.getAttribute("stroke");
      if (stroke && stroke !== "none") el.setAttribute("stroke", color);
    }
    if (isLabel) continue;
    for (const pathEl of [...group.querySelectorAll("path")]) {
      const width = parseFloat(pathEl.getAttribute("stroke-width"));
      const baseWidth = Number.isFinite(width) ? width : 2;
      if (!pathEl.hasAttribute("transform")) {
        const halo = pathEl.cloneNode(true);
        halo.setAttribute("fill", "none");
        halo.setAttribute("stroke", haloColor);
        halo.setAttribute("stroke-opacity", haloOpacity);
        halo.setAttribute("stroke-width", String(baseWidth + haloBoost));
        halo.removeAttribute("marker-start");
        halo.removeAttribute("marker-end");
        pathEl.parentNode?.insertBefore(halo, pathEl);
      }
      pathEl.setAttribute("stroke", color);
      pathEl.setAttribute("stroke-opacity", "1");
      pathEl.setAttribute("stroke-width", String(baseWidth + boost));
    }
  }
  const uri = image(new XMLSerializer().serializeToString(doc));
  historyLinesCache = { key: signature, uri };
  if (linesEl.getAttribute("src") !== uri) linesEl.src = uri;
}

function centerHistoryPreview(wx, wy) {
  if (!Number.isFinite(wx) || !Number.isFinite(wy) || !graph) return;
  const targetZoom = Math.max(0.55, Math.min(1.5, zoom));
  const x = canvas.clientWidth / 2 - wx * targetZoom;
  const y = canvas.clientHeight / 2 - wy * targetZoom;
  animateViewportTo({ x, y, zoom: targetZoom }, 260);
}

function historyEdgeFocusPoint(edge) {
  if (Array.isArray(edge.waypoints) && edge.waypoints.length) {
    const point = edge.waypoints[Math.floor(edge.waypoints.length / 2)];
    if (point) return { x: point.x, y: point.y };
  }
  const source = graph.nodes.find((node) => node.id === edge.source);
  const target = graph.nodes.find((node) => node.id === edge.target);
  const a = source
    ? { x: source.x + source.width / 2, y: source.y + source.height / 2 }
    : null;
  const b = target
    ? { x: target.x + target.width / 2, y: target.y + target.height / 2 }
    : null;
  if (a && b) return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
  return a ?? b ?? null;
}

function focusHistoryDiff(kind, id) {
  if (!historyScrub || !graph || !id) return;
  if (kind === "node") {
    const node = graph.nodes?.find((item) => item.id === id);
    if (!node) return;
    historyScrub.focusedNode = id;
    historyScrub.focusedEdge = null;
    applyHistoryDiffClasses();
    applyHistoryDiffLines(true);
    centerHistoryPreview(node.x + node.width / 2, node.y + node.height / 2);
  } else if (kind === "edge") {
    const edge = graph.edges?.find((item) => item.id === id);
    if (!edge) return;
    historyScrub.focusedNode = null;
    historyScrub.focusedEdge = id;
    applyHistoryDiffClasses();
    applyHistoryDiffLines(true);
    const point = historyEdgeFocusPoint(edge);
    if (point) centerHistoryPreview(point.x, point.y);
  } else {
    return;
  }
  for (const row of historyDiffList.querySelectorAll(".history-diff-row")) {
    const active =
      (row.dataset.diffKind === "node" &&
        historyScrub.focusedNode === row.dataset.diffId) ||
      (row.dataset.diffKind === "edge" &&
        historyScrub.focusedEdge === row.dataset.diffId);
    row.classList.toggle("focused", active);
  }
}

function mountHistoryPreviewScene(scene, diff) {
  historyLinesCache = { key: "", uri: "" };
  mountScene(scene, {
    preserveUndo: true,
    preserveBaselines: true,
    keepHistory: true,
    historyPreview: true,
  });
  applyHistoryDiffClasses();
  applyHistoryDiffLines(true);
  renderHistoryMenu();
}

async function scrubToIndex(index) {
  if (!graph?.shapes) return;
  const versions = historyVersions();
  const max = versions.length;
  if (!versions.length) {
    if (historyScrub) exitHistoryScrub(true);
    return;
  }
  const clamped = Math.max(0, Math.min(max, Math.round(Number(index) || 0)));
  if (clamped >= max) {
    if (historyScrub) {
      exitHistoryScrub(true);
    } else {
      if (historyPending || historyAbort) {
        const priorAbort = historyAbort;
        historyAbort = null;
        historyPending = false;
        priorAbort?.abort();
        controls();
      }
      renderHistoryMenu();
    }
    return;
  }
  const version = versions[clamped];
  if (!version?.id) return;
  if (historyScrub) {
    const activeIndex = (() => {
      const found = historyVersionIndex(historyScrub.snapshotId, versions);
      return found >= 0 ? found : (historyScrub.index ?? -1);
    })();
    if (activeIndex === clamped) {
      if (historyPending && historyAbort?.historyIndex !== clamped) {
        const priorAbort = historyAbort;
        historyAbort = null;
        historyPending = false;
        priorAbort?.abort();
        controls();
        if (historyOpen) renderHistoryMenu();
      }
      return;
    }
  }
  if (historyPending && historyAbort?.historyIndex === clamped) return;
  let liveSnapshot = historyScrub?.liveSceneSnapshot;
  let liveChanges = historyScrub?.liveChanges;
  let baselineDirty = historyScrub?.baselineDirty;
  let baselineViewport = historyScrub?.baselineViewport;
  if (!liveSnapshot) {
    pending?.abort();
    generation++;
    const edits = changes();
    baselineDirty = dirty(edits);
    liveChanges = { ...edits, revision: graph.revision };
    baselineViewport = { x: tx, y: ty, zoom };
    liveSnapshot = captureLiveHistorySnapshot(
      liveChanges,
      baselineDirty,
      baselineViewport,
    );
  }
  historyPending = true;
  const priorAbort = historyAbort;
  const controller = new AbortController();
  controller.historyIndex = clamped;
  historyAbort = controller;
  priorAbort?.abort();
  controls();
  try {
    const result = await request(
      "/api/preview",
      "POST",
      {
        ...(historyScrub?.liveChanges ?? liveChanges),
        history_preview: { snapshot_id: version.id },
      },
      controller.signal,
    );
    if (controller !== historyAbort) return;
    const preview = result?.historyPreview;
    if (!preview?.scene) throw new Error("Version preview unavailable");
    historyAbort = null;
    historyPending = false;
    const previous = historyScrub;
    historyScrub = {
      snapshotId: preview.snapshotId ?? version.id,
      label: preview.label || version.label || "",
      createdAt: preview.createdAt ?? version.createdAt ?? null,
      trigger: preview.trigger ?? version.trigger ?? "",
      diff: normalizeHistoryDiff(preview.diff),
      liveSceneSnapshot: previous?.liveSceneSnapshot ?? liveSnapshot,
      liveChanges: previous?.liveChanges ?? liveChanges,
      baselineDirty: previous?.baselineDirty ?? baselineDirty,
      baselineViewport: previous?.baselineViewport ?? baselineViewport,
      focusedNode: null,
      focusedEdge: null,
      index: clamped,
      nodeCount: Array.isArray(preview.scene.nodes)
        ? preview.scene.nodes.length
        : (version.nodeCount ?? 0),
      edgeCount: Array.isArray(preview.scene.edges)
        ? preview.scene.edges.length
        : (version.edgeCount ?? 0),
    };
    historyNoteText = "";
    mountHistoryPreviewScene(preview.scene, historyScrub.diff);
  } catch (e) {
    if (controller !== historyAbort) return;
    historyAbort = null;
    historyPending = false;
    if (e.name === "AbortError") {
      controls();
      return;
    }
    historyNoteText = e.message;
    controls(e.message);
    if (historyOpen) renderHistoryMenu();
  }
}

function exitHistoryScrub(keepOpen = true) {
  const scrub = historyScrub;
  const priorAbort = historyAbort;
  historyAbort = null;
  priorAbort?.abort();
  historyPending = false;
  historyScrub = null;
  document.body.classList.remove("history-focusing");
  historyLinesCache = { key: "", uri: "" };
  if (scrub?.liveSceneSnapshot) {
    const snap = scrub.liveSceneSnapshot;
    mountScene(snap.graph, {
      preserveUndo: true,
      preserveBaselines: true,
      keepHistory: true,
      preserveViewport: true,
    });
    expandedTrunks = [...(snap.expandedTrunks ?? [])];
    trunks = cloneTrunks(snap.trunks ?? []);
    for (const trunk of trunks) {
      if (trunk && trunk.id != null)
        trunk.expanded = expandedTrunks.includes(String(trunk.id));
    }
    layoutConstraints = cloneConstraints(snap.layoutConstraints ?? []);
    if (snap.layoutConstraints)
      graph.layout_constraints = cloneConstraints(snap.layoutConstraints);
    previewedStyle = snap.previewedStyle;
    selection.clear();
    for (const id of snap.selectionIds ?? []) {
      const node = graph.nodes.find((item) => item.id === id);
      if (node && !node.hidden) selection.add(node);
    }
    const selectionById = new Map(
      [...selection].map((node) => [node.id, node]),
    );
    selectionOrder = (snap.selectionOrder ?? [])
      .filter((id) => selectionById.has(id))
      .map((id) => selectionById.get(id));
    for (const node of graph.nodes)
      buttons.get(node.id)?.classList.toggle("chosen", selection.has(node));
    selectedEdge =
      snap.selectedEdge && graph.edges.includes(snap.selectedEdge.link)
        ? { ...snap.selectedEdge }
        : null;
    const viewport = snap.viewport ?? scrub.baselineViewport ?? {};
    if (Number.isFinite(viewport.x)) tx = viewport.x;
    if (Number.isFinite(viewport.y)) ty = viewport.y;
    if (Number.isFinite(viewport.zoom))
      zoom = Math.max(0.02, Math.min(5, viewport.zoom));
    view();
    if (selectedEdge && plainLines) {
      connections(plainLines, {
        id: selectedEdge.link.id,
        center: selectedEdge.center,
        endpoints: selectedEdge.endpoints,
        labels: selectedEdge.labels,
        svg: plainLines,
      });
    }
    showTrunks();
    showRoute();
    controls();
  }
  historyOpen = Boolean(keepOpen && graph?.shapes && !saving && !conflict);
  historyNoteText = "";
  historyMenu.hidden = !historyOpen;
  historyBtn.setAttribute("aria-expanded", String(historyOpen));
  if (historyOpen) {
    renderHistoryMenu();
  } else {
    if (document.activeElement && historyMenu.contains(document.activeElement))
      document.activeElement.blur?.();
    syncHistoryChrome();
    if (keepOpen && graph) canvas.focus?.({ preventScroll: true });
  }
}

async function captureCheckpoint(label) {
  if (!graph?.shapes || saving || conflict || historyPending) return;
  if (historyScrub) exitHistoryScrub(true);
  const trimmed = String(label ?? "").trim();
  pendingReflowFrames.clear();
  pending?.abort();
  generation++;
  saving = true;
  historyNoteText = "";
  const edits = changes();
  const hadEdits = dirty(edits);
  controls("Saving checkpoint…");
  try {
    const result = await request("/api/diagram", "PATCH", {
      ...edits,
      history_action: {
        action: "capture",
        ...(trimmed ? { label: trimmed } : {}),
      },
    });
    graph.revision =
      result.revision ?? result.scene?.revision ?? graph.revision;
    const nextVersions = Array.isArray(result.versions)
      ? result.versions
      : result.scene?.versions;
    if (Array.isArray(nextVersions)) graph.versions = nextVersions;
    const maxVersions = result.maxVersions ?? result.scene?.maxVersions;
    if (Number.isFinite(Number(maxVersions)) && Number(maxVersions) > 0)
      graph.maxVersions = Math.floor(Number(maxVersions));
    if (hadEdits)
      syncSavedBaselines({
        ...result,
        trunks: result.trunks ?? result.scene?.trunks,
      });
    historyLabelInput.value = "";
    historyNoteText = "";
    saving = false;
    controls("Saved checkpoint");
    if (historyOpen) renderHistoryMenu();
    else syncHistoryChrome();
  } catch (e) {
    saving = false;
    historyNoteText = e.message;
    controls(e.message);
    if (historyOpen) renderHistoryMenu();
  }
}

async function restoreVersion(snapshotId) {
  if (!historyScrub || saving || conflict || historyPending) return;
  const scrub = historyScrub;
  const snap = scrub.liveSceneSnapshot;
  const liveChanges = scrub.liveChanges ?? snap.liveChanges;
  const priorAbort = historyAbort;
  historyAbort = null;
  priorAbort?.abort();
  historyPending = true;
  historyNoteText = "";
  controls("Restoring version…");
  try {
    const result = await request("/api/diagram", "PATCH", {
      ...liveChanges,
      history_action: { action: "restore", snapshot_id: snapshotId },
    });
    if (!result?.scene) throw new Error("Restore scene unavailable");
    historyScrub = null;
    historyPending = false;
    document.body.classList.remove("history-focusing");
    historyLinesCache = { key: "", uri: "" };
    if (result.previousSnapshot)
      undo.push({
        historySnapshot: {
          snapshot: result.previousSnapshot,
          label: "Restore version",
        },
      });
    redo.length = 0;
    mountScene(result.scene, { preserveUndo: true, keepHistory: true });
    applyHistoryResultMeta(result);
    historyOpen = true;
    historyNoteText = "Restored version (Undo to revert)";
    controls("Restored version (Undo to revert)");
    renderHistoryMenu();
  } catch (e) {
    historyPending = false;
    historyNoteText = e.message;
    controls(e.message);
    if (historyOpen) renderHistoryMenu();
  }
}

function historyRecoveredIds(value) {
  if (!value) return [];
  if (typeof value === "string") return [value];
  if (typeof value === "number") return [];
  if (Array.isArray(value))
    return value
      .map((item) =>
        typeof item === "string"
          ? item
          : item && typeof item === "object"
            ? (item.id ?? null)
            : null,
      )
      .filter((item) => typeof item === "string" && item);
  if (typeof value === "object") {
    if (typeof value.id === "string") return [value.id];
    if (Array.isArray(value.ids))
      return value.ids.filter((item) => typeof item === "string");
  }
  return [];
}

async function recoverObject(isNode, id) {
  if (!historyScrub || saving || conflict || historyPending) return;
  const scrub = historyScrub;
  const snap = scrub.liveSceneSnapshot;
  const liveChanges = scrub.liveChanges ?? snap.liveChanges;
  const priorAbort = historyAbort;
  historyAbort = null;
  priorAbort?.abort();
  historyPending = true;
  historyNoteText = "";
  controls("Recovering object…");
  try {
    const result = await request("/api/diagram", "PATCH", {
      ...liveChanges,
      history_action: isNode
        ? {
            action: "recover-node",
            snapshot_id: scrub.snapshotId,
            node_id: id,
          }
        : {
            action: "recover-edge",
            snapshot_id: scrub.snapshotId,
            edge_id: id,
          },
    });
    if (!result?.scene) throw new Error("Recovery scene unavailable");
    historyScrub = null;
    historyPending = false;
    document.body.classList.remove("history-focusing");
    historyLinesCache = { key: "", uri: "" };
    if (result.previousSnapshot)
      undo.push({
        historySnapshot: {
          snapshot: result.previousSnapshot,
          label: "Recover object",
        },
      });
    redo.length = 0;
    mountScene(result.scene, { preserveUndo: true, keepHistory: true });
    applyHistoryResultMeta(result);
    historyOpen = true;
    const rawNodes = result.recoveredNodes;
    const rawEdges = result.recoveredEdges;
    const nodeIds = historyRecoveredIds(rawNodes);
    const edgeIds = historyRecoveredIds(rawEdges);
    const nodeCount = typeof rawNodes === "number" ? rawNodes : nodeIds.length;
    const edgeCount = typeof rawEdges === "number" ? rawEdges : edgeIds.length;
    const selectedNodeIds = nodeIds.length
      ? nodeIds
      : isNode && nodeCount > 0
        ? [id]
        : [];
    const selectedEdgeIds = edgeIds.length
      ? edgeIds
      : !isNode && edgeCount > 0
        ? [id]
        : [];
    if (selectedNodeIds.length) {
      clearEdge();
      selectedNodeIds.forEach((nodeId, index) => {
        const node = graph.nodes.find((item) => item.id === nodeId);
        if (node) select(node, index > 0);
      });
    } else if (selectedEdgeIds.length) {
      const link = graph.edges.find((edge) => edge.id === selectedEdgeIds[0]);
      if (link) {
        select(null);
        const source = graph.nodes.find((node) => node.id === link.source);
        const target = graph.nodes.find((node) => node.id === link.target);
        const point = (node) =>
          node
            ? { x: node.x + node.width / 2, y: node.y + node.height / 2 }
            : { x: 0, y: 0 };
        const endpoints = { source: point(source), target: point(target) };
        const center = {
          x: (endpoints.source.x + endpoints.target.x) / 2,
          y: (endpoints.source.y + endpoints.target.y) / 2,
        };
        selectedEdge = { link, center, endpoints, labels: [] };
        if (plainLines)
          connections(plainLines, {
            id: link.id,
            center,
            endpoints,
            labels: [],
            svg: plainLines,
          });
      }
    }
    let note;
    if (nodeCount > 0)
      note = `Recovered ${nodeCount} object${nodeCount === 1 ? "" : "s"}${edgeCount > 0 ? ` (+${edgeCount} link${edgeCount === 1 ? "" : "s"})` : ""} · Undo to revert`;
    else if (edgeCount > 0)
      note = `Recovered ${edgeCount} link${edgeCount === 1 ? "" : "s"} · Undo to revert`;
    else note = "Recovered object · Undo to revert";
    historyNoteText = note;
    controls(note);
    renderHistoryMenu();
  } catch (e) {
    historyPending = false;
    historyNoteText = e.message;
    controls(e.message);
    if (historyOpen) renderHistoryMenu();
  }
}

async function deleteSnapshot(snapshotId) {
  if (!snapshotId || saving || conflict || historyPending) return;
  if (historyScrub) exitHistoryScrub(true);
  historyPending = true;
  historyNoteText = "";
  controls("Deleting checkpoint…");
  try {
    const result = await request("/api/diagram", "PATCH", {
      positions: {},
      history_action: { action: "delete", snapshot_id: snapshotId },
    });
    graph.revision = result.revision ?? graph.revision;
    const nextVersions = Array.isArray(result.versions)
      ? result.versions
      : result.scene?.versions;
    if (Array.isArray(nextVersions)) graph.versions = nextVersions;
    const maxVersions = result.maxVersions ?? result.scene?.maxVersions;
    if (Number.isFinite(Number(maxVersions)) && Number(maxVersions) > 0)
      graph.maxVersions = Math.floor(Number(maxVersions));
    historyPending = false;
    controls("Checkpoint deleted");
    if (historyOpen) renderHistoryMenu();
    else syncHistoryChrome();
  } catch (e) {
    historyPending = false;
    historyNoteText = e.message;
    controls(e.message);
    if (historyOpen) renderHistoryMenu();
  }
}

function stepHistory(delta) {
  if (!graph?.shapes) return;
  const versions = historyVersions();
  if (!versions.length) return;
  const max = versions.length;
  let current = max;
  if (historyScrub) {
    const found = historyVersionIndex(historyScrub.snapshotId, versions);
    current =
      found >= 0
        ? found
        : Math.min(Math.max(0, historyScrub.index ?? 0), max - 1);
  } else if (historyPending && historyAbort?.historyIndex != null) {
    current = historyAbort.historyIndex;
  }
  const next = Math.max(0, Math.min(max, current + delta));
  if (next === current) return;
  if (next === max) exitHistoryScrub(true);
  else scrubToIndex(next);
}

historyBtn.onclick = () => setHistoryMenu(!historyOpen);
historyClose.onclick = () => setHistoryMenu(false, true);
historyCaptureForm.onsubmit = (e) => {
  e.preventDefault();
  captureCheckpoint(historyLabelInput.value);
};
historyPrev.onclick = () => stepHistory(-1);
historyNext.onclick = () => stepHistory(1);
historyLive.onclick = () => exitHistoryScrub(true);
historyRestore.onclick = () => {
  if (historyScrub) restoreVersion(historyScrub.snapshotId);
};
historyRange.oninput = () => scrubToIndex(Number(historyRange.value));
historyStops.addEventListener("click", (e) => {
  const button = e.target.closest?.("button[data-history-index]");
  if (!button) return;
  const index = Number(button.dataset.historyIndex);
  if (!Number.isFinite(index)) return;
  scrubToIndex(index);
});
historyMeta.addEventListener("click", (e) => {
  const button = e.target.closest?.(".history-delete");
  if (!button || !historyScrub) return;
  deleteSnapshot(historyScrub.snapshotId);
});
historyDiffList.addEventListener("click", (e) => {
  const recover = e.target.closest?.(".history-recover-btn");
  if (recover) {
    e.stopPropagation();
    const kind = recover.dataset.recoverKind;
    const id = recover.dataset.recoverId;
    if (kind && id) recoverObject(kind === "node", id);
    return;
  }
  const row = e.target.closest?.(".history-diff-row");
  if (!row) return;
  focusHistoryDiff(row.dataset.diffKind, row.dataset.diffId);
});
historyDiffList.addEventListener("keydown", (e) => {
  if (e.key !== "Enter" && e.key !== " ") return;
  if (e.target.closest?.(".history-recover-btn")) return;
  const row = e.target.closest?.(".history-diff-row");
  if (!row) return;
  e.preventDefault();
  focusHistoryDiff(row.dataset.diffKind, row.dataset.diffId);
});

function mountScene(data, opts = {}) {
  if (!opts.keepHistory) resetHistoryState();
  pending?.abort();
  pending = null;
  previewing = false;
  previewWaiters = [];
  generation++;
  cancelCamera();
  stopPresentation();
  pendingReflowFrames.clear();
  picking?.abort();
  picking = null;
  snapPortTarget = null;
  blockedPortTarget = null;
  drag = null;
  abortPendingGestureProbes();
  clearGestureFeedback();
  brushing = false;
  const staleEditor = editor;
  editor = null;
  staleEditor?.remove();
  selectedEdge = null;
  selection.clear();
  selectionOrder = [];
  if (!opts.preserveUndo) {
    undo.length = 0;
    redo.length = 0;
  }
  conflict = false;
  tool = "select";
  resetDefaultsMenuState();
  if (trayDefaultsPopover) {
    trayDefaultsPopover.hidden = true;
    trayDefaultsPopover.replaceChildren();
    trayDefaultsPopover.dataset.signature = "";
  }
  styling = false;
  textStyling = false;
  channel = "fill";
  frameStyling = false;
  frameChannel = "fill";
  frameControlsId = null;
  canvas.classList.remove("drawing", "painting");
  for (const button of tools)
    button.setAttribute(
      "aria-pressed",
      String(button.dataset.tool === "select"),
    );
  paperOpen = false;
  paperMenu.hidden = true;
  $("paper").setAttribute("aria-expanded", "false");
  styleOpen = false;
  styleTab = "medium";
  dsImportOpen = false;
  styleMenu.hidden = true;
  styleBtn.setAttribute("aria-expanded", "false");
  viewsOpen = false;
  viewsMenu.hidden = true;
  $("views").setAttribute("aria-expanded", "false");
  renamingBookmarkId = null;
  presentOpen = false;
  presentMenu.hidden = true;
  presentBtn.setAttribute("aria-expanded", "false");
  presentAutoBusy = false;
  resetPresentForm(false);
  setOverlayHidden(journeyOverlay, true);
  journeyOverlay.replaceChildren();
  pagesOpen = false;
  pagesMenu.hidden = true;
  pagesBtn.setAttribute("aria-expanded", "false");
  renamingPageId = null;
  linkPagePopoverOpen = false;
  linkPagePopoverNodeId = null;
  linkPagePopover.hidden = true;
  componentPopoverOpen = false;
  componentPopoverNodeId = null;
  componentPopover.hidden = true;
  rolePopoverOpen = false;
  rolePopoverNodeId = null;
  rolePopover.hidden = true;
  compMakeInput.value = "";
  compMakeInput.removeAttribute("aria-invalid");
  componentsOpen = false;
  componentsMenu.hidden = true;
  componentsBtn.setAttribute("aria-expanded", "false");
  componentsBtn.classList.remove("active");
  renamingComponentId = null;
  portsPopoverOpen = false;
  portsPopoverNodeId = null;
  resetPortEdit();
  portsPopover.hidden = true;
  slashState = null;
  slashPalette.hidden = true;
  slashAnchor.hidden = true;
  closeRadial(false);
  radialPointerAt = 0;
  layoutPreviewAbort?.abort();
  layoutPreviewAbort = null;
  layoutPending = false;
  layoutPreview = null;
  layoutOpen = false;
  layoutMenu.hidden = true;
  layoutBtn.setAttribute("aria-expanded", "false");
  layoutBtn.removeAttribute("aria-busy");
  layersState.open = false;
  layersState.query = "";
  layersState.selectedId = null;
  layersState.isolatedId = null;
  layersPanel.hidden = true;
  layersBtn.setAttribute("aria-expanded", "false");
  layersFilter.value = "";
  syncLayerIsolationUI(null);
  searchState.open = false;
  searchState.query = "";
  searchState.matches = [];
  searchState.active = -1;
  searchRevealTarget = null;
  searchLinesCache = null;
  searchHighlight = {
    active: false,
    matchedNodeIds: new Set(),
    matchedEdgeIds: new Set(),
    activeNodeId: null,
    activeEdgeId: null,
    matchedKey: "",
  };
  $("search-bar").hidden = true;
  $("find").setAttribute("aria-expanded", "false");
  $("search-input").value = "";
  $("search-count").textContent = "";
  $("search-results").hidden = true;
  $("search-results").replaceChildren();
  $("search-prev").disabled = true;
  $("search-next").disabled = true;
  $("bends").replaceChildren();
  $("bends").hidden = true;
  $("edge-labels").replaceChildren();
  $("edge-labels").hidden = true;
  $("endpoints").hidden = true;
  $("route").hidden = true;
  grips.hidden = true;
  minimapDrag = null;
  for (const button of buttons.values()) button.remove();
  buttons.clear();
  for (const child of [...world.children])
    if (
      child.id !== "lines" &&
      child.id !== "journey-overlay" &&
      child.id !== "gesture-overlay"
    )
      child.remove();
  for (const pin of portPins.values()) pin.remove();
  portPins.clear();
  portsLayer.hidden = true;
  for (const button of linkBadgeButtons.values()) button.remove();
  linkBadgeButtons.clear();
  linkBadgesLayer.hidden = true;
  trunksLayer.replaceChildren();
  trunksLayer.hidden = true;
  if (
    document.activeElement &&
    document.activeElement.closest?.(
      "#search-bar, #layers-panel, #views-menu, #pages-menu, #present-menu, #presenter-bar, #exit-present, #ports-popover, #link-page-popover, #component-popover, #role-popover, #components-wrap, #style-wrap, #paper-wrap, #layout-wrap",
    )
  )
    document.activeElement.blur?.();
  linesRaw = null;
  linesVariants = null;
  plainLines = null;
  $("lines").removeAttribute("src");

  graph = data;
  graph.toolDefaults = normalizeToolDefaults(graph.toolDefaults);
  const hasWorkspaceDefaults = Object.hasOwn(graph, "workspaceDefaults");
  graph.workspaceDefaults = hasWorkspaceDefaults
    ? normalizeToolDefaults(graph.workspaceDefaults)
    : cloneToolDefaults(workspaceToolDefaults);
  docToolDefaults = cloneToolDefaults(graph.toolDefaults);
  savedDocToolDefaults = cloneToolDefaults(docToolDefaults);
  workspaceToolDefaults = cloneToolDefaults(graph.workspaceDefaults);
  graph.resolvedDefaults = resolveToolDefaults(
    workspaceToolDefaults,
    docToolDefaults,
  );
  graph.components = Array.isArray(graph.components)
    ? graph.components.map(cloneComponentDef)
    : [];
  const maxComponentsValue = Number(graph.maxComponents);
  graph.maxComponents =
    Number.isFinite(maxComponentsValue) && maxComponentsValue > 0
      ? Math.floor(maxComponentsValue)
      : 64;
  if (!Array.isArray(graph.cardinalities))
    graph.cardinalities = CARDINALITY_CYCLE;
  for (const node of graph.nodes ?? []) {
    normalizeNode(node);
    node.handles = cloneHandles(node.handles);
    node.portsEditable = Boolean(node.portsEditable);
    node.pinned = Boolean(node.pinned);
    if (node.locked) node._wasLockedLoad = true;
    ensureUnlockedMetadata(node);
  }
  syncAllComponentOverrides();
  if (!opts.preserveBaselines)
    savedComponents = (graph.components ?? []).map(cloneComponentDef);
  graph.layout_constraints = cloneConstraints(graph.layout_constraints ?? []);
  layoutConstraints = cloneConstraints(graph.layout_constraints);
  if (!opts.preserveBaselines)
    savedLayoutConstraints = cloneConstraints(graph.layout_constraints);
  graph.paper = {
    pattern: graph.paper?.pattern ?? "dots",
    tone: graph.paper?.tone ?? "theme",
  };
  if (!opts.preserveBaselines) savedPaper = { ...graph.paper };
  graph.style = normalizeVisualStyle(graph.style);
  if (!opts.preserveBaselines) savedStyle = graph.style;
  previewedStyle = graph.style;
  graph.designSystem = normalizeDesignSystem(graph.designSystem);
  if (!opts.preserveBaselines)
    savedDesignSystem = cloneDesignSystem(graph.designSystem);
  renderStyleMenu();
  renderDesignSystemMenu();
  applyGrid();
  graph.bookmarks = cloneBookmarks(graph.bookmarks ?? []);
  graph.collaborators = Array.isArray(graph.collaborators)
    ? graph.collaborators
    : [];
  if (!opts.preserveBaselines) savedBookmarks = cloneBookmarks(graph.bookmarks);
  expandedTrunks = normalizeTrunks(graph.expanded_trunks ?? []);
  if (!opts.preserveBaselines) savedExpandedTrunks = [...expandedTrunks];
  graph.trunks = cloneTrunks(graph.trunks);
  trunks = cloneTrunks(graph.trunks);
  graph.pages = normalizePages(graph.pages);
  if (typeof graph.activePage !== "string" || !graph.activePage)
    graph.activePage = graph.pages[0]?.id ?? "";
  const maxPages = Number(graph.maxPages);
  graph.maxPages = Number.isFinite(maxPages) && maxPages > 0 ? maxPages : 32;
  graph.presentation_frames = clonePresentationFrames(
    graph.presentation_frames ?? [],
  );
  const maxPresentationFrames = Number(graph.maxPresentationFrames);
  graph.maxPresentationFrames =
    Number.isFinite(maxPresentationFrames) && maxPresentationFrames > 0
      ? Math.floor(maxPresentationFrames)
      : 32;
  const hopDurationMs = Number(graph.presentationHopDurationMs);
  graph.presentationHopDurationMs =
    Number.isFinite(hopDurationMs) && hopDurationMs > 0 ? hopDurationMs : 1150;
  const loopPauseMs = Number(graph.presentationLoopPauseMs);
  graph.presentationLoopPauseMs =
    Number.isFinite(loopPauseMs) && loopPauseMs >= 0 ? loopPauseMs : 350;
  prunePresentationFrames();
  if (!opts.preserveBaselines) {
    savedPresentationFrames = clonePresentationFrames(
      graph.presentation_frames,
    );
    savedEdges = rememberEdges();
  }
  syncFocusChrome();
  $("board").textContent = {
    architecture: "Draw",
    mindmap: "Mind Map",
    builder: "Flow Builder",
  }[graph.board];
  $("name").textContent = graph.name;
  document.title = `${graph.name} · Subspace Diagrams`;
  if (graph.connections) connections(graph.connections);
  else {
    const linesEl = $("lines");
    linesEl.removeAttribute("src");
    linesEl.style.width = "0px";
    linesEl.style.height = "0px";
  }
  showTrunks();
  if (!opts.preserveBaselines) original = snapshot(graph.nodes);
  for (const node of graph.nodes) if (!node.hidden) mount(node);
  const savedViewport = opts.restoreViewport
    ? pageViewports.get(graph.activePage)
    : null;
  if (savedViewport) {
    tx = savedViewport.x;
    ty = savedViewport.y;
    zoom = Math.max(0.02, Math.min(5, savedViewport.zoom));
    view();
  } else {
    fit();
  }
  syncDetailTier(true);
  renderPagesMenu();
  renderBreadcrumbs();
  renderLinkBadges();
  syncLinkPagePopover();
  controls(
    buttons.size || graph.board === "architecture"
      ? ""
      : "This document has no visible nodes.",
  );
}

try {
  const data = await request("/api/scene");
  mountScene(data);
  pageNav = {
    back: [],
    forward: [],
    breadcrumbs: data.activePage ? [data.activePage] : [],
  };
  renderBreadcrumbs();
} catch (e) {
  $("name").textContent = "Unable to open";
  layersBtn.hidden = true;
  layersPanel.hidden = true;
  layoutWrap.hidden = true;
  componentsWrap.hidden = true;
  componentsMenu.hidden = true;
  componentPopover.hidden = true;
  status(e.message);
}
