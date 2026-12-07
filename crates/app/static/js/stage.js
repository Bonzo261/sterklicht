"use strict";
// Tabblad Toneel: bovenaanzicht met de lampen op hun plek.
// Coördinaten in meters: x van links naar rechts (gezien vanuit de zaal),
// y van de voorrand (0) naar achteren. Op het scherm staat de zaal onderaan.

const SVGNS = "http://www.w3.org/2000/svg";
const st = { mode: localStorage.getItem("sterklicht-stage-mode") || "select", nodes: new Map(), placing: null, drag: null, built: null };

function svg(tag, attrs, ...kids) {
  const e = document.createElementNS(SVGNS, tag);
  for (const [k, v] of Object.entries(attrs || {})) if (v !== undefined && v !== null) e.setAttribute(k, v);
  for (const k of kids) if (k) e.append(k);
  return e;
}

function stageData() { return (S.show && S.show.stage) || { width: 10, depth: 8, places: {} }; }
function placeOf(n) { return stageData().places[n]; }

/** Scherm-coördinaten (SVG) uit meters, en terug. */
function toSvg(x, y) { return [x, stageData().depth - y]; }
function fromEvent(e) {
  const el = $("stage"), pt = el.createSVGPoint();
  pt.x = e.clientX; pt.y = e.clientY;
  const p = pt.matrixTransform(el.getScreenCTM().inverse());
  return [p.x, stageData().depth - p.y];
}
const snap = (v) => Math.round(v * 4) / 4;

function buildStage() {
  if (!S.show) return;
  const sd = stageData();
  const root = $("stage"); root.replaceChildren();
  st.nodes.clear();
  root.setAttribute("viewBox", [-1, -1, sd.width + 2, sd.depth + 4].join(" "));
  // Raster per meter en de toneelvloer.
  const grid = svg("g", { class: "grid" });
  for (let x = 0; x <= sd.width; x++) grid.append(svg("line", { x1: x, y1: 0, x2: x, y2: sd.depth }));
  for (let y = 0; y <= sd.depth; y++) grid.append(svg("line", { x1: 0, y1: y, x2: sd.width, y2: y }));
  root.append(svg("rect", { class: "floor", x: 0, y: 0, width: sd.width, height: sd.depth }), grid);
  root.append(svg("line", { class: "edge", x1: 0, y1: sd.depth, x2: sd.width, y2: sd.depth }));
  const t = svg("text", { class: "aud", x: sd.width / 2, y: sd.depth + 2.4, "text-anchor": "middle" }); t.textContent = "PUBLIEK";
  const m = svg("text", { class: "dim", x: sd.width, y: -0.3, "text-anchor": "end" }); m.textContent = sd.width + " × " + sd.depth + " m";
  root.append(t, m);
  const layer = svg("g", { id: "st-fixtures" });
  root.append(layer);
  for (const f of fixtures()) {
    const p = placeOf(f.number); if (!p) continue;
    const [x, y] = toSvg(p.x, p.y);
    const halo = svg("circle", { class: "halo", r: 0.55 });
    const beam = f.moving_head ? svg("line", { class: "beam", x1: 0, y1: 0, x2: 0, y2: 0 }) : null;
    const body = svg("circle", { class: "lamp", r: 0.32 });
    const label = svg("text", { class: "num", y: 0.12, "text-anchor": "middle" }); label.textContent = String(f.number);
    const g = svg("g", { class: "fx" + (f.moving_head ? " mh" : ""), transform: "translate(" + x + " " + y + ")", "data-n": f.number }, halo, beam, body, label);
    if (f.moving_head) g.append(svg("rect", { class: "mhmark", x: -0.42, y: -0.42, width: 0.84, height: 0.84, rx: 0.12 }));
    g.addEventListener("pointerdown", (e) => fixtureDown(e, f.number, g));
    layer.append(g);
    st.nodes.set(f.number, { g, halo, beam, body, f });
  }
  updateStage();
  renderStageSide();
}

function updateStage() {
  const sel = new Set(selection());
  for (const [n, o] of st.nodes) {
    const out = S.output[n] || {};
    const dim = (out.dimmer ?? 0) / FULL;
    const col = tileColor(n) || "#fff1c9";
    o.body.setAttribute("fill", dim > 0.01 ? col : "#2a2d33");
    o.halo.setAttribute("fill", col);
    o.halo.setAttribute("opacity", (dim * 0.45).toFixed(2));
    o.g.classList.toggle("sel", sel.has(n));
    o.g.classList.toggle("prog", !!(S.prog && S.prog.values[n]));
    if (o.beam) {
      // Richting (bij benadering): pan 540°, tilt 270°, midden = recht naar beneden.
      const p = placeOf(n) || { rotation: 0 };
      const pan = (out.pan ?? FULL / 2) / FULL, tilt = (out.tilt ?? FULL / 2) / FULL;
      const ang = (p.rotation + (pan - 0.5) * 540) * Math.PI / 180;
      let len = (tilt - 0.5) * 2 * 3;
      o.beam.setAttribute("x2", (Math.sin(ang) * len).toFixed(2));
      o.beam.setAttribute("y2", (Math.cos(ang) * len).toFixed(2));
      o.beam.setAttribute("stroke", col);
      o.beam.setAttribute("opacity", Math.max(0.25, dim).toFixed(2));
    }
  }
  renderStageSideOne();
}

// --- Bediening ---------------------------------------------------------------
function fixtureDown(e, n, g) {
  e.stopPropagation();
  if (st.placing !== null) return;
  if (st.mode === "select") { cmd("toggle", { fixture: n }); return; }
  g.setPointerCapture(e.pointerId);
  st.drag = { n, g, moved: false };
  g.addEventListener("pointermove", dragMove);
  g.addEventListener("pointerup", dragEnd, { once: true });
  g.addEventListener("pointercancel", dragEnd, { once: true });
}
function dragMove(e) {
  if (!st.drag) return;
  const sd = stageData();
  let [x, y] = fromEvent(e);
  x = Math.max(0, Math.min(sd.width, snap(x))); y = Math.max(-2, Math.min(sd.depth, snap(y)));
  st.drag.x = x; st.drag.y = y; st.drag.moved = true;
  const [sx, sy] = toSvg(x, y);
  st.drag.g.setAttribute("transform", "translate(" + sx + " " + sy + ")");
}
function dragEnd() {
  const d = st.drag; st.drag = null;
  if (!d) return;
  d.g.removeEventListener("pointermove", dragMove);
  if (d.moved) {
    const p = placeOf(d.n) || { height: 5, rotation: 0 };
    cmd("place", { fixture: d.n, place: { x: d.x, y: d.y, height: p.height, rotation: p.rotation } });
  }
  // De lamp die je net vastpakte is de geselecteerde: hoogte en draaiing staan dan rechts.
  cmd("select", { fixtures: [d.n] });
}

// Selectiekader slepen over een leeg stuk toneel (stand Selecteren), of een lamp neerzetten.
let band = null;
$("stage").addEventListener("pointerdown", (e) => {
  const [x, y] = fromEvent(e);
  if (st.placing !== null) {
    const sd = stageData();
    cmd("place", { fixture: st.placing, place: { x: Math.max(0, Math.min(sd.width, snap(x))), y: Math.max(-2, Math.min(sd.depth, snap(y))), height: 5, rotation: 0 } });
    st.placing = null; renderStageSide();
    return;
  }
  if (st.mode !== "select") return;
  $("stage").setPointerCapture(e.pointerId);
  const [sx, sy] = toSvg(x, y);
  band = { x0: x, y0: y, rect: svg("rect", { class: "band", x: sx, y: sy, width: 0, height: 0 }) };
  $("stage").append(band.rect);
});
$("stage").addEventListener("pointermove", (e) => {
  if (!band) return;
  const [x, y] = fromEvent(e);
  const [ax, ay] = toSvg(Math.min(x, band.x0), Math.max(y, band.y0));
  band.rect.setAttribute("x", ax); band.rect.setAttribute("y", ay);
  band.rect.setAttribute("width", Math.abs(x - band.x0)); band.rect.setAttribute("height", Math.abs(y - band.y0));
  band.x1 = x; band.y1 = y;
});
const endBand = () => {
  if (!band) return;
  const b = band; band = null; b.rect.remove();
  if (b.x1 === undefined || (Math.abs(b.x1 - b.x0) < 0.2 && Math.abs(b.y1 - b.y0) < 0.2)) {
    cmd("select", { fixtures: [] });  // tik op leeg toneel: selectie leeg
    return;
  }
  const [xa, xb] = [Math.min(b.x0, b.x1), Math.max(b.x0, b.x1)], [ya, yb] = [Math.min(b.y0, b.y1), Math.max(b.y0, b.y1)];
  const hit = [...st.nodes.keys()].filter((n) => { const p = placeOf(n); return p.x >= xa && p.x <= xb && p.y >= ya && p.y <= yb; });
  cmd("select", { fixtures: hit });
};
$("stage").addEventListener("pointerup", endBand);
$("stage").addEventListener("pointercancel", endBand);

function setStageMode(m) {
  st.mode = m; localStorage.setItem("sterklicht-stage-mode", m);
  for (const b of document.querySelectorAll("#st-mode button")) b.classList.toggle("on", b.dataset.mode === m);
  $("stage").classList.toggle("moving", m === "move");
  $("st-hint").textContent = m === "select"
    ? "Tik een lamp aan om hem te (de)selecteren, of sleep een kader om meerdere te kiezen."
    : "Sleep lampen naar hun plek (stapjes van 25 cm). Tik er een aan voor hoogte en draaiing.";
}
for (const b of document.querySelectorAll("#st-mode button")) b.onclick = () => setStageMode(b.dataset.mode);
setStageMode(st.mode);

// --- Zijkant ----------------------------------------------------------------------
function renderStageSide() {
  if (!S.show) return;
  const sd = stageData();
  if (document.activeElement !== $("st-w")) $("st-w").value = sd.width;
  if (document.activeElement !== $("st-d")) $("st-d").value = sd.depth;
  const box = $("st-unplaced"); box.replaceChildren();
  const un = fixtures().filter((f) => !placeOf(f.number));
  for (const f of un) {
    box.append(el("button", { type: "button", class: st.placing === f.number ? "on" : "", title: f.type_name,
      onclick: () => { st.placing = st.placing === f.number ? null : f.number; renderStageSide(); } }, f.number + (f.label ? " " + f.label : "")));
  }
  $("st-row").disabled = !un.length;
  $("st-unplaced-hint").textContent = !fixtures().length ? "Nog niets gepatcht."
    : !un.length ? "Alle lampen staan op het toneel."
    : st.placing !== null ? "Tik nu op het toneel waar lamp " + st.placing + " hangt."
    : "Tik een lamp aan en daarna op het toneel, of zet ze allemaal in een rij en sleep ze daarna (stand Verplaatsen).";
  renderStageSideOne();
}

function renderStageSideOne() {
  const sel = selection().filter((n) => placeOf(n));
  const one = st.mode === "move" && sel.length === 1 ? sel[0] : null;
  $("st-one").hidden = one === null;
  if (one === null) return;
  const p = placeOf(one), f = fixture(one);
  $("st-one-title").textContent = "Lamp " + one + (f && f.label ? " · " + f.label : "");
  if (document.activeElement !== $("st-height")) $("st-height").value = p.height;
  if (document.activeElement !== $("st-rot")) $("st-rot").value = Math.round(p.rotation);
  $("st-one").dataset.n = one;
}
const saveOne = () => {
  const n = Number($("st-one").dataset.n), p = placeOf(n); if (!p) return;
  cmd("place", { fixture: n, place: { x: p.x, y: p.y, height: Number($("st-height").value) || 0, rotation: Number($("st-rot").value) || 0 } });
};
$("st-height").onchange = saveOne;
$("st-rot").onchange = saveOne;
$("st-unplace").onclick = () => cmd("unplace", { fixtures: [Number($("st-one").dataset.n)] });
$("st-size").onclick = () => cmd("stage_size", { width: Number($("st-w").value), depth: Number($("st-d").value) });
$("st-row").onclick = () => {
  const sd = stageData();
  const un = fixtures().filter((f) => !placeOf(f.number));
  // Minstens een meter tussen de lampen; past het niet, dan een rij erachter.
  const per = Math.max(1, Math.floor(sd.width));
  un.forEach((f, i) => {
    const row = Math.floor(i / per), inRow = Math.min(per, un.length - row * per);
    const x = Math.round(sd.width * ((i % per) + 1) / (inRow + 1) * 100) / 100;
    const y = Math.min(sd.depth, 1 + row);
    cmd("place", { fixture: f.number, place: { x, y, height: 5, rotation: 0 } });
  });
};

on("showdata", () => { if (currentTab === "stage") buildStage(); else st.built = null; });
on("tab", (t) => { if (t === "stage") buildStage(); });
on("programmer", () => { if (currentTab === "stage") { updateStage(); renderStageSide(); } });
on("output", () => { if (currentTab === "stage" && !st.drag) updateStage(); });
