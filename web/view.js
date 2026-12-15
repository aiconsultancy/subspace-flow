// Browser renderer. The only dependency is the loopback diagram API.
const $ = (id) => document.getElementById(id);
const canvas = document.querySelector("main");
const world = $("world");
const buttons = new Map();
const undo = [],
  redo = [];
let graph,
  original,
  drag,
  saving = false,
  conflict = false;
let zoom = 1,
  tx = 0,
  ty = 0;
let generation = 0,
  previewing = false,
  pending;
const status = (message) => ($("status").textContent = message);
const image = (svg) =>
  `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
const rgb = (n) => `#${n.toString(16).padStart(6, "0")}`;

async function request(path, method = "GET", positions, signal) {
  const options = { method, signal };
  if (positions) {
    options.headers = { "Content-Type": "application/json" };
    options.body = JSON.stringify({ revision: graph.revision, positions });
  }
  const response = await fetch(path, options);
  const result = await response.json();
  if (response.status === 409) conflict = true;
  if (!response.ok) throw new Error(result.error);
  return result;
}

function connections(svg) {
  // Images keep the server's SVG separate from the page's active DOM.
  const root = new DOMParser().parseFromString(
    svg,
    "image/svg+xml",
  ).documentElement;
  const [x, y, w, h] = root.getAttribute("viewBox").split(" ").map(Number);
  const lines = $("lines");
  Object.assign(lines.style, {
    left: `${x}px`,
    top: `${y}px`,
    width: `${w}px`,
    height: `${h}px`,
  });
  lines.src = image(svg);
}

function mount(node) {
  const button = document.createElement("button");
  button.className = "node";
  button.dataset.id = node.id;
  button.setAttribute("aria-label", node.label || node.id);
  button.title = node.label;
  button.disabled = !node.draggable;
  button.classList.toggle("frame", node.kind === "Boundary");
  Object.assign(button.style, {
    width: `${node.width}px`,
    height: `${node.height}px`,
    zIndex: node.z,
  });
  if (node.asset || node.symbol) {
    const img = new Image();
    img.alt = "";
    img.draggable = false;
    img.src = node.asset ? graph.assets[node.asset] : image(node.symbol);
    button.append(img);
    if (node.asset) {
      button.classList.add("icon");
      const label = document.createElement("span");
      label.textContent = node.label.split("\n")[0];
      button.append(label);
    }
  } else {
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
  buttons.set(node.id, button);
  world.append(button);
  place(node);
}

function place(n) {
  const el = buttons.get(n.id);
  if (el) el.style.transform = `translate(${n.x}px,${n.y}px)`;
}

function view() {
  world.style.transform = `translate(${tx}px,${ty}px) scale(${zoom})`;
  $("scale").textContent = `${Math.round(zoom * 100)}%`;
}

function fit() {
  if (!graph) return;
  const nodes = graph.nodes.filter((n) => !n.hidden);
  if (!nodes.length) return;
  const x = Math.min(...nodes.map((n) => n.x)),
    y = Math.min(...nodes.map((n) => n.y));
  const w = Math.max(...nodes.map((n) => n.x + n.width)) - x;
  const h = Math.max(...nodes.map((n) => n.y + n.height)) - y;
  zoom = Math.min(
    1.6,
    canvas.clientWidth / (w + 100),
    canvas.clientHeight / (h + 100),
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
  const next = Math.max(0.02, Math.min(5, zoom * factor));
  tx = x - ((x - tx) * next) / zoom;
  ty = y - ((y - ty) * next) / zoom;
  zoom = next;
  view();
}

function snapshot(nodes) {
  return nodes.map((n) => ({ n, x: n.x, y: n.y }));
}

function changes() {
  return Object.fromEntries(
    original
      .filter(({ n, x, y }) => n.x !== x || n.y !== y)
      .map(({ n }) => [n.id, { x: n.x, y: n.y }]),
  );
}

function controls(message) {
  const dirty = Object.keys(changes()).length > 0;
  $("save").disabled = saving || conflict || !dirty || Boolean(drag);
  $("undo").disabled = saving || Boolean(drag) || !undo.length;
  $("redo").disabled = saving || Boolean(drag) || !redo.length;
  status(
    message ||
      (conflict
        ? "File changed. Reload before saving."
        : dirty
          ? "Unsaved layout"
          : "Drag a box or use the arrow keys to move it."),
  );
}

// Keep one request in flight. Render its result even if the pointer is moving.
async function preview() {
  generation++;
  if (previewing || saving || conflict) return;
  previewing = true;
  pending = new AbortController();
  try {
    let version;
    do {
      version = generation;
      const positions = changes();
      const svg = Object.keys(positions).length
        ? (await request("/api/preview", "POST", positions, pending.signal))
            .connections
        : graph.connections;
      if (!saving) connections(svg);
    } while (version !== generation && !saving);
  } catch (e) {
    if (e.name !== "AbortError") controls(e.message);
  } finally {
    previewing = false;
  }
}

function move(group, dx, dy) {
  for (const { n, x, y } of group) {
    n.x = x + dx;
    n.y = y + dy;
    place(n);
  }
  preview();
}

function groupFor(id) {
  const ids = new Set([id]);
  const children = new Map();
  for (const n of graph.nodes) {
    if (!children.has(n.parent)) children.set(n.parent, []);
    children.get(n.parent).push(n.id);
  }
  for (const key of ids)
    for (const child of children.get(key) || []) ids.add(child);
  return snapshot(graph.nodes.filter((n) => ids.has(n.id) && n.draggable));
}

function record(group) {
  if (group.some(({ n, x, y }) => n.x !== x || n.y !== y)) {
    undo.push(group);
    redo.length = 0;
  }
  controls();
}

function restore(from, to) {
  if (saving || drag || !from.length) return;
  const group = from.pop();
  to.push(snapshot(group.map((item) => item.n)));
  move(group, 0, 0);
  controls();
}

async function save() {
  if ($("save").disabled) return;
  saving = true;
  pending?.abort();
  generation++;
  controls("Saving…");
  let message;
  try {
    const result = await request("/api/diagram", "PATCH", changes());
    graph.revision = result.revision;
    graph.connections = result.connections;
    connections(result.connections);
    original = snapshot(graph.nodes);
    message = "Layout saved";
  } catch (e) {
    message = e.message;
  } finally {
    saving = false;
    controls(message);
  }
}

canvas.onpointerdown = (e) => {
  if (!graph || saving || drag || e.button !== 0) return;
  const button = e.target.closest(".node");
  if (button?.disabled) return;
  button?.focus({ preventScroll: true });
  button?.classList.add("active");
  canvas.setPointerCapture(e.pointerId);
  drag = {
    id: e.pointerId,
    x: e.clientX,
    y: e.clientY,
    tx,
    ty,
    button,
    group: button && groupFor(button.dataset.id),
  };
  controls();
};
canvas.onpointermove = (e) => {
  if (drag?.id !== e.pointerId) return;
  const dx = e.clientX - drag.x,
    dy = e.clientY - drag.y;
  if (drag.group) move(drag.group, dx / zoom, dy / zoom);
  else {
    tx = drag.tx + dx;
    ty = drag.ty + dy;
    view();
  }
};
function finish(cancel) {
  const current = drag;
  drag = null;
  current.button?.classList.remove("active");
  if (cancel && current.group) move(current.group, 0, 0);
  if (cancel && !current.group) {
    tx = current.tx;
    ty = current.ty;
    view();
  }
  record(current.group || []);
}
canvas.onpointerup = (e) => {
  if (drag?.id === e.pointerId) finish(false);
};
canvas.onlostpointercapture = (e) => {
  if (drag?.id === e.pointerId) finish(true);
};
canvas.addEventListener(
  "wheel",
  (e) => {
    e.preventDefault();
    if (!drag)
      scale(
        Math.exp(-e.deltaY * 0.002),
        e.clientX,
        e.clientY - canvas.offsetTop,
      );
  },
  { passive: false },
);
document.onkeydown = (e) => {
  if (!graph || saving) return;
  if (drag) {
    if (e.key === "Escape") finish(true);
    return;
  }
  if (e.metaKey || e.ctrlKey) {
    if (e.key.toLowerCase() === "s") {
      e.preventDefault();
      save();
    }
    if (e.key.toLowerCase() === "z") {
      e.preventDefault();
      $(e.shiftKey ? "redo" : "undo").click();
    }
    return;
  }
  const step = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowDown: [0, 1],
    ArrowUp: [0, -1],
  }[e.key];
  if (!step || !e.target.matches(".node")) return;
  e.preventDefault();
  const group = groupFor(e.target.dataset.id);
  move(group, ...step.map((v) => v * (e.shiftKey ? 10 : 1)));
  record(group);
};
$("undo").onclick = () => restore(undo, redo);
$("redo").onclick = () => restore(redo, undo);
$("save").onclick = save;
$("fit").onclick = fit;
$("minus").onclick = () => scale(0.8);
$("plus").onclick = () => scale(1.25);
window.onresize = fit;
window.onbeforeunload = (e) => {
  if (original && Object.keys(changes()).length) {
    e.preventDefault();
    e.returnValue = true;
  }
};
try {
  graph = await request("/api/scene");
  $("board").textContent = {
    architecture: "Architecture",
    mindmap: "Mind Map",
    builder: "Flow Builder",
  }[graph.board];
  $("name").textContent = graph.name;
  document.title = `${graph.name} · Subspace Diagrams`;
  connections(graph.connections);
  original = snapshot(graph.nodes);
  for (const node of graph.nodes) if (!node.hidden) mount(node);
  fit();
  controls(buttons.size ? "" : "This document has no visible nodes.");
} catch (e) {
  $("name").textContent = "Unable to open";
  status(e.message);
}
