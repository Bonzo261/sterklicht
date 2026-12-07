"use strict";
// Tabblad Toneel: bovenaanzicht met de lampen op hun plek.
// Coördinaten in meters: x van links naar rechts (gezien vanuit de zaal),
// y van de voorrand (0) naar achteren. Op het scherm staat de zaal onderaan.

const SVGNS = "http://www.w3.org/2000/svg";
const st = { mode: localStorage.getItem("sterklicht-stage-mode") || "select", nodes: new Map(), placing: null, drag: null, built: null,
  live: localStorage.getItem("sterklicht-stage-live") === "1", rot: null };
/** Draaiing van een lamp, ook tijdens het draaien met het hendeltje. */
const rotOf = (n) => (st.rot && st.rot.has(n) ? st.rot.get(n) : (placeOf(n) || { rotation: 0 }).rotation);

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
  // Live licht: per lamp een lichtvlek op de vloer (onder de lampen).
  const defs = svg("defs");
  const light = svg("g", { id: "st-light" });
  const layer = svg("g", { id: "st-fixtures" });
  root.append(defs, light, layer);
  for (const f of fixtures()) {
    const p = placeOf(f.number); if (!p) continue;
    const [x, y] = toSvg(p.x, p.y);
    const halo = svg("circle", { class: "halo", r: 0.55 });
    const beam = f.moving_head ? svg("line", { class: "beam", x1: 0, y1: 0, x2: 0, y2: 0 }) : null;
    const body = svg("circle", { class: "lamp", r: 0.32 });
    const label = svg("text", { class: "num", y: 0.12, "text-anchor": "middle" }); label.textContent = String(f.number);
    const g = svg("g", { class: "fx" + (f.moving_head ? " mh" : ""), transform: "translate(" + x + " " + y + ")", "data-n": f.number }, halo, beam, body, label);
    if (f.moving_head) g.append(svg("rect", { class: "mhmark", x: -0.42, y: -0.42, width: 0.84, height: 0.84, rx: 0.12 }));
    // Draaihendeltje (stand Verplaatsen, geselecteerde lampen): sleep om te draaien.
    const rot = svg("g", { class: "rot" }, svg("line", { x1: 0, y1: 0, x2: 0, y2: 0.95 }), svg("circle", { cx: 0, cy: 0.95, r: 0.2 }));
    rot.addEventListener("pointerdown", (e) => rotDown(e, f.number, rot));
    g.append(rot);
    g.addEventListener("pointerdown", (e) => fixtureDown(e, f.number, g));
    layer.append(g);
    // Bundel: een driehoek vanaf de lamp, in een eigen assenstelsel (naar +y),
    // met een verloop van fel bij de lamp naar zwak aan het eind.
    const grad = svg("linearGradient", { id: "stg-" + f.number, x1: 0, y1: 0, x2: 0, y2: 1 },
      svg("stop", { offset: "0", "stop-opacity": "0.95" }), svg("stop", { offset: "1", "stop-opacity": "0.2" }));
    defs.append(grad);
    const cone = svg("polygon", { class: "cone", fill: "url(#stg-" + f.number + ")", points: "0,0 0,0 0,0" });
    const spot = svg("g", { class: "spot" }, cone);
    light.append(spot);
    st.nodes.set(f.number, { g, halo, beam, body, f, spot, cone, rot, stops: [...grad.children] });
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
    o.rot.setAttribute("transform", "rotate(" + (-rotOf(n)).toFixed(1) + ")");
    if (o.beam) {
      // Richting (bij benadering): pan 540°, tilt 270°, midden = recht naar beneden.
      const pan = (out.pan ?? FULL / 2) / FULL, tilt = (out.tilt ?? FULL / 2) / FULL;
      const ang = (rotOf(n) + (pan - 0.5) * 540) * Math.PI / 180;
      let len = (tilt - 0.5) * 2 * 3;
      o.beam.setAttribute("x2", (Math.sin(ang) * len).toFixed(2));
      o.beam.setAttribute("y2", (Math.cos(ang) * len).toFixed(2));
      o.beam.setAttribute("stroke", col);
      o.beam.setAttribute("opacity", Math.max(0.25, dim).toFixed(2));
    }
  }
  if (st.live) updateLight();
  renderStageSideOne();
}

/** Live licht: per lamp een bundel (driehoek) vanaf de lamp tot waar hij de vloer
 *  raakt, in zijn kleur en zo fel als de intensiteit. Bij benadering: gewone
 *  lampen schijnen schuin (40°) in hun draairichting, moving heads volgens
 *  pan/tilt (pan 540°, tilt 270°); bundel 30° (moving head 18°, of volgens zoom). */
function updateLight() {
  const deg = Math.PI / 180;
  for (const [n, o] of st.nodes) {
    const out = S.output[n] || {}, p = placeOf(n); if (!p) continue;
    const dim = Math.min(1, (out.dimmer ?? 0) / FULL);
    const col = tileColor(n) || "#fff1c9";
    const beamDeg = out.zoom !== undefined ? 8 + (out.zoom / FULL) * 37 : o.f.moving_head ? 18 : 30;
    const h = Math.max(0.5, p.height);
    let tilt = 40, ang = rotOf(n) * deg;
    if (o.f.moving_head) {
      const pan = (out.pan ?? FULL / 2) / FULL, tl = (out.tilt ?? FULL / 2) / FULL;
      tilt = (tl - 0.5) * 270;
      ang = (rotOf(n) + (pan - 0.5) * 540) * deg;
      if (tilt < 0) { tilt = -tilt; ang += Math.PI; }  // de andere kant op
    }
    const t = Math.min(75, tilt) * deg;
    // Lengte op de vloer en breedte aan het eind (schuine afstand × bundel).
    const len = Math.max(0.6, h * Math.tan(t));
    const half = Math.max(0.15, (h / Math.cos(t)) * Math.tan(beamDeg / 2 * deg));
    o.cone.setAttribute("points", "0,0 " + (-half).toFixed(2) + "," + len.toFixed(2) + " " + half.toFixed(2) + "," + len.toFixed(2));
    const [sx, sy] = toSvg(p.x, p.y);
    o.spot.setAttribute("transform", "translate(" + sx + " " + sy + ") rotate(" + (-ang / deg).toFixed(1) + ")");
    o.spot.setAttribute("opacity", dim > 0.01 && tilt < 85 ? (0.2 + 0.8 * dim).toFixed(2) : "0");
    for (const stop of o.stops) stop.setAttribute("stop-color", col);
  }
}

function setLive(on) {
  st.live = on; localStorage.setItem("sterklicht-stage-live", on ? "1" : "0");
  $("st-live").classList.toggle("on", on);
  $("stage").classList.toggle("live", on);
  if (on) updateLight();
}
$("st-live").onclick = () => setLive(!st.live);
setLive(st.live);

// --- Bediening ---------------------------------------------------------------
function fixtureDown(e, n, g) {
  e.stopPropagation();
  if (st.placing !== null) return;
  if (st.mode === "select") { cmd("toggle", { fixture: n }); return; }
  // Hoort de lamp bij de selectie, dan gaat de hele selectie mee.
  const sel = selection().filter((x) => placeOf(x) && st.nodes.has(x));
  const group = sel.includes(n) && sel.length > 1 ? sel : [n];
  g.setPointerCapture(e.pointerId);
  st.drag = {
    n, g, moved: false, start: fromEvent(e), dx: 0, dy: 0,
    items: group.map((x) => ({ n: x, g: st.nodes.get(x).g, p: placeOf(x) })),
  };
  g.addEventListener("pointermove", dragMove);
  g.addEventListener("pointerup", dragEnd, { once: true });
  g.addEventListener("pointercancel", dragEnd, { once: true });
}
const clampPlace = (x, y) => {
  const sd = stageData();
  return [Math.max(0, Math.min(sd.width, x)), Math.max(-2, Math.min(sd.depth, y))];
};
function dragMove(e) {
  const d = st.drag; if (!d) return;
  const [x, y] = fromEvent(e);
  d.dx = snap(x - d.start[0]); d.dy = snap(y - d.start[1]);
  if (!d.moved && Math.abs(d.dx) < 0.25 && Math.abs(d.dy) < 0.25) return;
  d.moved = true;
  for (const it of d.items) {
    const [nx, ny] = clampPlace(snap(it.p.x + d.dx), snap(it.p.y + d.dy));
    it.x = nx; it.y = ny;
    const [sx, sy] = toSvg(nx, ny);
    it.g.setAttribute("transform", "translate(" + sx + " " + sy + ")");
  }
}
function dragEnd() {
  const d = st.drag; st.drag = null;
  if (!d) return;
  d.g.removeEventListener("pointermove", dragMove);
  if (d.moved) {
    cmd("place_many", { places: d.items.map((it) => ({ fixture: it.n, place: { x: it.x, y: it.y, height: it.p.height, rotation: it.p.rotation } })) });
  }
  // Losse lamp vastgepakt: die is nu de selectie (hoogte en draaiing staan rechts).
  if (d.items.length === 1) cmd("select", { fixtures: [d.n] });
}

// Draaien met het hendeltje. Hoort de lamp bij de selectie, dan draait de hele
// selectie mee naar dezelfde richting. Stapjes van 5°.
function rotDown(e, n, handle) {
  e.stopPropagation();
  if (st.mode !== "move") return;
  const sel = selection().filter((x) => placeOf(x) && st.nodes.has(x));
  const list = sel.includes(n) ? sel : [n];
  handle.setPointerCapture(e.pointerId);
  const p = placeOf(n);
  st.rot = new Map(list.map((x) => [x, rotOf(x)]));
  const move = (ev) => {
    const [x, y] = fromEvent(ev);
    // Meters: y naar achteren; op het scherm (SVG) is naar beneden = naar het publiek.
    const dx = x - p.x, dy = -(y - p.y);
    if (Math.hypot(dx, dy) < 0.1) return;
    let a = Math.round(Math.atan2(dx, dy) * 180 / Math.PI / 5) * 5;
    a = ((a % 360) + 360) % 360;
    for (const k of st.rot.keys()) st.rot.set(k, a);
    updateStage();
    $("st-rot").value = a;
  };
  const up = () => {
    handle.removeEventListener("pointermove", move);
    const r = st.rot; st.rot = null;
    if (r) cmd("place_many", { places: [...r].map(([k, a]) => ({ fixture: k, place: Object.assign({}, placeOf(k), { rotation: a }) })) });
  };
  handle.addEventListener("pointermove", move);
  handle.addEventListener("pointerup", up, { once: true });
  handle.addEventListener("pointercancel", up, { once: true });
}

/** Lampen in rijen neerzetten vanaf (x, y), een meter uit elkaar; past het niet, dan een rij erachter. */
function rowPlaces(list, x0, y0) {
  const sd = stageData();
  const per = Math.max(1, Math.floor(sd.width - x0) + 1);
  return list.map((n, i) => {
    const [x, y] = clampPlace(snap(x0 + (i % per)), snap(y0 + Math.floor(i / per)));
    return { fixture: n, place: { x, y, height: 5, rotation: 0 } };
  });
}

// Selectiekader slepen over een leeg stuk toneel (stand Selecteren), of een lamp neerzetten.
let band = null;
$("stage").addEventListener("pointerdown", (e) => {
  const [x, y] = fromEvent(e);
  if (st.placing !== null) {
    const list = st.placing === "sel" ? unplacedSelection() : [st.placing];
    if (list.length) cmd("place_many", { places: rowPlaces(list, x, y) });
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
    : "Sleep lampen naar hun plek (stapjes van 25 cm). Sleep je een geselecteerde lamp, dan gaat de hele selectie mee.";
}
for (const b of document.querySelectorAll("#st-mode button")) b.onclick = () => setStageMode(b.dataset.mode);
setStageMode(st.mode);

// --- Zijkant ----------------------------------------------------------------------
const unplacedSelection = () => selection().filter((n) => fixture(n) && !placeOf(n));

function renderStageSide() {
  if (!S.show) return;
  const sd = stageData();
  if (document.activeElement !== $("st-w")) $("st-w").value = sd.width;
  if (document.activeElement !== $("st-d")) $("st-d").value = sd.depth;
  const box = $("st-unplaced"); box.replaceChildren();
  const un = fixtures().filter((f) => !placeOf(f.number));
  const selUn = new Set(unplacedSelection());
  for (const f of un) {
    box.append(el("button", { type: "button", class: st.placing === f.number ? "on" : selUn.has(f.number) ? "sel" : "", title: f.type_name,
      onclick: () => { st.placing = st.placing === f.number ? null : f.number; renderStageSide(); } }, f.number + (f.label ? " " + f.label : "")));
  }
  $("st-row").disabled = !un.length;
  $("st-place-sel").disabled = !selUn.size;
  $("st-place-sel").classList.toggle("on", st.placing === "sel");
  $("st-place-sel").textContent = selUn.size ? "Selectie plaatsen (" + selUn.size + ")" : "Selectie plaatsen";
  $("st-unplaced-hint").textContent = !fixtures().length ? "Nog niets gepatcht."
    : !un.length ? "Alle lampen staan op het toneel."
    : st.placing === "sel" ? "Tik nu op het toneel waar de eerste lamp komt; de rest komt ernaast, een meter uit elkaar."
    : st.placing !== null ? "Tik nu op het toneel waar lamp " + st.placing + " hangt."
    : "Tik een lamp aan en daarna op het toneel. Of selecteer er meer (bijv. een groep) en kies Selectie plaatsen.";
  renderStageGroups();
  renderStageSideOne();
}

function renderStageGroups() {
  const box = $("st-groups"); box.replaceChildren();
  const groups = (S.show && S.show.groups) || [];
  $("st-groups-card").hidden = !groups.length;
  const sel = selection().join(",");
  for (const g of groups) {
    box.append(el("button", { type: "button", class: g.fixtures.join(",") === sel ? "on" : "", title: g.fixtures.join(", "),
      onclick: () => cmd("select_group", { id: g.id }) }, g.name));
  }
}

function renderStageSideOne() {
  const sel = selection().filter((n) => placeOf(n));
  const show = st.mode === "move" && sel.length > 0;
  $("st-one").hidden = !show;
  if (!show) return;
  const p = placeOf(sel[0]), f = fixture(sel[0]);
  $("st-one-title").textContent = sel.length > 1 ? sel.length + " lampen" : "Lamp " + sel[0] + (f && f.label ? " · " + f.label : "");
  $("st-align").hidden = sel.length < 2;
  $("st-unplace").textContent = sel.length > 1 ? "Van het toneel halen (" + sel.length + ")" : "Van het toneel halen";
  if (document.activeElement !== $("st-height")) $("st-height").value = p.height;
  if (document.activeElement !== $("st-rot")) $("st-rot").value = Math.round(p.rotation);
  $("st-one").dataset.n = sel.join(",");
}
const oneList = () => ($("st-one").dataset.n || "").split(",").filter(Boolean).map(Number).filter((n) => placeOf(n));
const placeAll = (fn) => {
  const list = oneList(); if (!list.length) return;
  cmd("place_many", { places: list.map((n, i) => ({ fixture: n, place: Object.assign({}, placeOf(n), fn(placeOf(n), i, list)) })) });
};
$("st-height").onchange = () => placeAll(() => ({ height: Number($("st-height").value) || 0 }));
$("st-rot").onchange = () => placeAll(() => ({ rotation: Number($("st-rot").value) || 0 }));
$("st-unplace").onclick = () => cmd("unplace", { fixtures: oneList() });
// Uitlijnen: op één lijn (gemiddelde diepte), of gelijk verdelen tussen de buitenste twee.
$("st-line").onclick = () => {
  const list = oneList(); const y = snap(list.reduce((a, n) => a + placeOf(n).y, 0) / list.length);
  placeAll(() => ({ y }));
};
$("st-spread").onclick = () => {
  const list = oneList().sort((a, b) => placeOf(a).x - placeOf(b).x || a - b);
  const x0 = placeOf(list[0]).x, x1 = placeOf(list[list.length - 1]).x;
  const order = new Map(list.map((n, i) => [n, i]));
  placeAll((p, i, all) => ({ x: Math.round((x0 + (x1 - x0) * order.get(all[i]) / Math.max(1, list.length - 1)) * 100) / 100 }));
};
$("st-size").onclick = () => cmd("stage_size", { width: Number($("st-w").value), depth: Number($("st-d").value) });
$("st-place-sel").onclick = () => { st.placing = st.placing === "sel" ? null : "sel"; renderStageSide(); };
$("st-row").onclick = () => {
  const sd = stageData();
  const un = fixtures().filter((f) => !placeOf(f.number));
  // Minstens een meter tussen de lampen; past het niet, dan een rij erachter.
  const per = Math.max(1, Math.floor(sd.width));
  const places = un.map((f, i) => {
    const row = Math.floor(i / per), inRow = Math.min(per, un.length - row * per);
    const x = Math.round(sd.width * ((i % per) + 1) / (inRow + 1) * 100) / 100;
    return { fixture: f.number, place: { x, y: Math.min(sd.depth, 1 + row), height: 5, rotation: 0 } };
  });
  if (places.length) cmd("place_many", { places });
};

on("showdata", () => { if (currentTab === "stage") buildStage(); else st.built = null; });
on("tab", (t) => { if (t === "stage") buildStage(); });
on("programmer", () => {
  if (currentTab !== "stage") return;
  updateStage();
  if (st.placing === "sel" && !unplacedSelection().length) st.placing = null;
  renderStageSide();
});
on("output", () => { if (currentTab === "stage" && !st.drag && !st.rot) updateStage(); });
