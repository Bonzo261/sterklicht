"use strict";
// Tabblad Presets: vier rasters naast elkaar met groepen, presets of macro's op
// vaste plekken. Tik = toepassen, een lege plek = daar opslaan. De plekken staan
// in de show; welk raster in welk vak staat, onthoudt dit scherm zelf.

/** Plekken per bladzijde (3 breed, 7 hoog) en de hoogste plek (MAX_PLACE in pools.rs). */
const PR_CELLS = 21, PR_MAX = 999;
const PR_KEY = () => "sterklicht-presetvakken-" + screenNo;
const PR_START = ["group", "color", "position", "beam"];
/** Per vak: welk raster (zie POOLS) en welke bladzijde (vanaf 0). */
let prPanes = null, prPanesOf = 0;
/** Wat de volgende tik doet: null = toepassen, of "update", "move", "name", "delete". */
let prMode = null;
/** Bij Verplaatsen: de aangetikte tegel, { pool, place }. */
let prFrom = null;
/** Getekende tegels: { b, pool, id }. */
let prTiles = [];

function panes() {
  if (prPanes && prPanesOf === screenNo) return prPanes;
  let saved = null;
  try { saved = JSON.parse(localStorage.getItem(PR_KEY())); } catch { /* opnieuw beginnen */ }
  setPanes(saved);
  return prPanes;
}
/** Neemt alleen over wat klopt; de rest krijgt de standaardindeling. */
function setPanes(list) {
  prPanesOf = screenNo;
  prPanes = PR_START.map((pool, i) => {
    const p = Array.isArray(list) && list[i];
    return p && POOLS.some(([k]) => k === p.pool) ? { pool: p.pool, page: Math.max(0, Math.min(Math.ceil(PR_MAX / PR_CELLS) - 1, Math.floor(p.page) || 0)) } : { pool, page: 0 };
  });
}
function savePanes() { localStorage.setItem(PR_KEY(), JSON.stringify(prPanes)); }

const poolLabel = (pool) => POOLS.find(([k]) => k === pool)[1];
function poolItems(pool) {
  if (!S.show) return [];
  return pool === "group" ? S.show.groups : pool === "macro" ? S.show.macros : S.show.presets.filter((p) => p.kind === pool);
}
const poolItem = (pool, id) => poolItems(pool).find((x) => x.id === id);

// --- Tekeningetjes -------------------------------------------------------------
/** De verschillende kleuren in een kleurpreset, hooguit 6. */
function presetColors(p) {
  const out = [];
  for (const [n, o] of Object.entries(p.sample)) {
    const c = colorOf(Number(n), o);
    if (c && !out.includes(c)) out.push(c);
  }
  return out.length ? out.slice(0, 6) : p.swatch ? [p.swatch] : [];
}

/** Waar een moving head met deze pan en tilt de vloer raakt: [x, y] in meters,
 *  en of hij de vloer echt raakt (anders is het alleen de richting). */
function landing(f, o) {
  const sd = stageData();
  const p = placeOf(f.number) || { x: sd.width / 2, y: sd.depth / 2, height: 5, rotation: 0, on: 1 };
  const standing = !p.on && p.height < 1.5;
  const dir = aimDir(p.rotation + (standing ? -1 : 1) * ((o.pan ?? FULL / 2) / FULL - 0.5) * panRange(f), ((o.tilt ?? FULL / 2) / FULL - 0.5) * tiltRange(f));
  const down = standing ? dir[2] : -dir[2];
  const far = 2 * (sd.width + sd.depth);
  const k = down > 0.02 ? Math.min(far, Math.max(0.5, p.height) / down) : far;
  return [p.x + dir[0] * k, p.y + dir[1] * k, down > 0.02];
}

/** Positiepreset: het toneel van boven (zaal onder), met een stip per lamp. */
function positionIcon(p) {
  const sd = stageData(), hall = Math.min(sd.audience ?? 8, sd.depth * 0.4), m = Math.max(sd.width, sd.depth) * 0.06;
  const s = svg("svg", { class: "pric", viewBox: `${-m} ${-m} ${sd.width + 2 * m} ${sd.depth + hall + 2 * m}`, "aria-hidden": "true" },
    svg("rect", { x: 0, y: 0, width: sd.width, height: sd.depth, class: "prstage" }));
  const spots = Object.entries(p.sample).map(([n, o]) => [fixture(Number(n)), o])
    .filter(([f, o]) => f && (o.pan !== undefined || o.tilt !== undefined)).map(([f, o]) => landing(f, o));
  // Lampen die omhoog schijnen alleen als er geen andere zijn.
  const floor = spots.filter((q) => q[2]);
  for (const [x, y] of floor.length ? floor : spots) {
    s.append(svg("circle", { cx: Math.max(0, Math.min(sd.width, x)), cy: Math.max(0, Math.min(sd.depth + hall, sd.depth - y)), r: (sd.depth + hall) * 0.075 }));
  }
  return s;
}

/** Beampreset: een rondje zo groot als de bundel, met gobo, prisma of flits. */
function beamIcon(p) {
  const e = Object.entries(p.sample).find(([n]) => fixture(Number(n)));
  if (!e) return null;
  const f = fixture(Number(e[0])), o = e[1];
  const c = document.createElement("canvas"); c.width = c.height = 96; c.className = "pric";
  const g = c.getContext("2d");
  g.translate(48, 48); g.scale(46, 46); g.fillStyle = g.strokeStyle = "#fff";
  const name = (attr) => {
    const k = f.controls.find((x) => x.attr === attr);
    if (o[attr] === undefined || !k || !k.ranges.length) return "";
    const v = o[attr] / 257;
    return k.ranges.reduce((a, b) => (Math.abs(b.value - v) < Math.abs(a.value - v) ? b : a)).name;
  };
  const strobe = o.shutter !== undefined && (zoneAt(f.optics && f.optics.shutter, o.shutter) === "strobe" || /strob/i.test(name("shutter")));
  if (strobe) {
    g.beginPath(); for (const [x, y] of [[0.15, -0.95], [-0.55, 0.15], [-0.08, 0.15], [-0.25, 0.95], [0.55, -0.2], [0.06, -0.2]]) g.lineTo(x, y);
    g.closePath(); g.fill();
    return c;
  }
  const [shape] = gobo3d(f, o, 0);
  const r = o.zoom === undefined ? 0.8 : 0.25 + 0.75 * Math.min(1, Math.max(0, (beamAngle(f, o) - 5) / 45));
  if (shape) {
    g.save(); g.globalAlpha = 0.25; disc(g, 0, 0, 1); g.restore();
    g.beginPath(); g.arc(0, 0, 1, 0, 7); g.clip();
    V3_GOBOS[shape - 1][1](g);
  } else if (o.prism !== undefined && o.prism > 0 && !/^(open|geen|no )/i.test(name("prism"))) {
    for (let i = 0; i < 3; i++) disc(g, 0.52 * Math.sin(i * 2.094), -0.52 * Math.cos(i * 2.094), 0.42);
  } else disc(g, 0, 0, r);
  return c;
}

function prPicture(pool, x) {
  if (pool === "color") {
    const cols = presetColors(x), n = cols.length;
    if (!n) return null;
    return el("span", { class: "prcol", style: "background:" + (n === 1 ? cols[0] : `linear-gradient(90deg,${cols.map((c, i) => `${c} ${i * 100 / n}% ${(i + 1) * 100 / n}%`)})`) });
  }
  if (pool === "position") return positionIcon(x);
  if (pool === "beam") return beamIcon(x);
  if (pool === "intensity") {
    const v = Object.values(x.sample).map((o) => o.dimmer).filter((d) => d !== undefined);
    if (!v.length) return null;
    const lo = Math.min(...v), hi = Math.max(...v);
    return el("span", { class: "prlvl" }, pct16(lo) === pct16(hi) ? pctLabel(hi) : pct16(lo) + "–" + pct16(hi) + "%");
  }
  return null;
}

// --- Tekenen -------------------------------------------------------------------
function renderPresets() {
  if (currentTab !== "presets") return;
  prTiles = [];
  $("prpanes").replaceChildren(...panes().map((p, i) => renderPane(p, i)));
  updatePresets();
}

function renderPane(p, i) {
  const pick = el("select", { class: "prpick", "aria-label": tx`Raster ${i + 1}`, title: tx("Kies wat dit raster toont") });
  for (const [k, l] of POOLS) pick.append(new Option(l, k));
  pick.value = p.pool;
  pick.onchange = () => { p.pool = pick.value; p.page = 0; savePanes(); renderPresets(); };
  const last = Math.ceil(PR_MAX / PR_CELLS) - 1;
  const turn = (d) => () => { p.page = Math.max(0, Math.min(last, p.page + d)); savePanes(); renderPresets(); };
  const grid = el("div", { class: "prgrid", dataset: { pool: p.pool } });
  const places = (S.show && S.show.places[p.pool]) || {};
  const first = p.page * PR_CELLS + 1, end = Math.min(PR_MAX, first + PR_CELLS - 1);
  for (let place = first; place <= end; place++) {
    const x = places[place] === undefined ? null : poolItem(p.pool, places[place]);
    grid.append(x ? filledTile(p.pool, place, x) : emptyTile(p.pool, place));
  }
  return el("div", { class: "card prpane" },
    el("div", { class: "cardhead" }, pick, el("span", { class: "spacer" }),
      el("button", { type: "button", class: "prturn", disabled: p.page === 0, onclick: turn(-1), "aria-label": tx("Vorige plekken") }, "◀"),
      el("span", { class: "muted small prrange" }, first + "–" + end),
      el("button", { type: "button", class: "prturn", disabled: p.page === last, onclick: turn(1), "aria-label": tx("Volgende plekken") }, "▶")),
    grid);
}

function filledTile(pool, place, x) {
  const pic = prPicture(pool, x);
  const sub = pool === "group" ? tx`${x.fixtures.length} lampen` : pool === "macro" ? macroState(x) : null;
  const b = el("button", { type: "button", class: "ptile prtile" + (pic ? " pic" : ""), dataset: { place }, title: (pool === "group" ? tx("Groep") : pool === "macro" ? "Macro" : "Preset") + " " + x.id + ": " + x.name },
    pic,
    el("span", { class: "prcap" }, el("span", { class: "pid" }, String(x.id)), el("span", { class: "pname" }, x.name || "–")),
    sub === null ? null : el("span", { class: "psub" }, sub));
  if (pool === "macro") b.dataset.macro = x.id;
  b.onclick = () => tapTile(pool, place, x.id);
  onHold(b, () => { if (prMode !== "move") removeItem(pool, x.id); });
  prTiles.push({ b, pool, id: x.id });
  return b;
}

function emptyTile(pool, place) {
  return el("button", { type: "button", class: "ptile prtile prempty", dataset: { place }, "aria-label": tx`Lege plek ${place}`, title: tx("Lege plek: tik om hier op te slaan"),
    onclick: () => tapEmpty(pool, place) }, el("span", { class: "plus" }, "+"));
}

/** Alleen wat aan staat en wat je kunt gebruiken; de tegels zelf blijven staan,
 *  zodat een tik niet verloren gaat als er net iets binnenkomt. */
function updatePresets() {
  if (currentTab !== "presets") return;
  const sel = selection(), work = active();
  const used = new Set();
  for (const n of work) for (const v of Object.values(progValues(n))) if (v && typeof v === "object") used.add(v.preset);
  for (const t of prTiles) {
    const x = poolItem(t.pool, t.id);
    if (!x || t.pool === "macro") continue;
    const group = t.pool === "group";
    t.b.classList.toggle("on", group ? sel.length > 0 && x.fixtures.length === sel.length && x.fixtures.every((n) => sel.includes(n)) : used.has(x.id));
    // Met een andere stand (naam, wissen, …) zijn alle tegels te kiezen.
    t.b.classList.toggle("dim", !group && !prMode && !x.fixtures.some((n) => work.includes(n)));
  }
  updateMacros();
  for (const b of document.querySelectorAll("#prmodes button")) {
    b.classList.toggle("on", b.dataset.do === prMode);
    b.setAttribute("aria-pressed", String(b.dataset.do === prMode));
  }
  $("page-presets").classList.toggle("moving", prMode === "move");
  for (const b of document.querySelectorAll("#prpanes .prtile")) {
    b.classList.toggle("from", !!prFrom && b.parentNode.dataset.pool === prFrom.pool && Number(b.dataset.place) === prFrom.place);
  }
  $("prinfo").textContent = prMode ? {
    update: tx("Tik op de groep of preset die je wilt bijwerken"),
    move: prFrom ? tx("Tik op de nieuwe plek") : tx("Sleep een tegel, of tik erop en dan op de nieuwe plek"),
    name: tx("Tik op de tegel die een andere naam krijgt"),
    delete: tx("Tik op de tegel die weg mag"),
  }[prMode] : chosenText(sel);
  $("prrecord").disabled = !S.prog || Object.keys(S.prog.values).length + (S.prog.effects || []).length === 0;
}

function chosenText(sel) {
  if (!sel.length) return tx("Geen lampen gekozen. Tik eerst op een groep.");
  if (S.prog.single) return tx`Gekozen: lamp ${S.prog.single}`;
  const g = S.show && S.show.groups.find((x) => x.fixtures.length === sel.length && x.fixtures.every((n) => sel.includes(n)));
  const count = sel.length === 1 ? tx("1 lamp") : tx`${sel.length} lampen`;
  return g ? tx`Gekozen: ${g.name}, ${count}` : tx`Gekozen: ${count}`;
}

// --- Bedienen --------------------------------------------------------------------
function setPrMode(m) { prMode = m; prFrom = null; updatePresets(); }

function tapTile(pool, place, id) {
  const x = poolItem(pool, id);
  if (!x) return;
  if (prMode === "move") return tapMove(pool, place);
  if (!prMode) return pool === "group" ? cmd("select_group", { id }) : pool === "macro" ? runMacro(x) : cmd("apply_preset", { id });
  const m = prMode;
  setPrMode(null);
  if (m === "update") updateItem(pool, x);
  else if (m === "name") renameItem(pool, x);
  else removeItem(pool, id);
}

function tapEmpty(pool, place) {
  if (prMode === "move") { if (prFrom) tapMove(pool, place); return; }
  if (prMode) { message(tx("Op deze plek staat nog niets."), true); return; }
  storeAt(pool, place);
}

function tapMove(pool, place) {
  if (!prFrom) prFrom = { pool, place };
  else {
    if (prFrom.pool !== pool) message(tx("Verplaatsen kan alleen binnen hetzelfde soort raster."), true);
    else if (prFrom.place !== place) cmd("pool_move", { pool, from: prFrom.place, to: place });
    prFrom = null;
  }
  updatePresets();
}

/** Staan er waarden van deze soort in de programmer voor de gekozen lampen? */
function hasValues(kind) {
  return active().some((n) => {
    const f = fixture(n), own = Object.keys(progValues(n)).map(baseAttr);
    return f && f.controls.some((c) => c.group === kind && own.includes(c.attr));
  });
}

/** Kan dit nu worden opgeslagen? Zo niet, dan staat er waarom. */
function canStore(pool) {
  if (!selection().length) message(tx("Selecteer eerst armaturen."), true);
  else if (pool !== "group" && !hasValues(pool)) message(tx`Zet eerst een waarde bij ${poolLabel(pool)} voor de gekozen lampen.`, true);
  else return true;
  return false;
}

async function storeAt(pool, place) {
  if (pool === "macro") { editMacro(null, place); return; }
  if (!canStore(pool)) return;
  const group = pool === "group";
  const r = await ask(group ? tx("Selectie als groep opslaan") : tx`${poolLabel(pool)}-preset opslaan`, [{ id: "name", label: tx("Naam"), value: "" }], tx("Opslaan"));
  if (!r) return;
  if (group) cmd("store_group", { name: r.name, place });
  else cmd("store_preset", { name: r.name, kind: pool, merge: false, place });
}

async function updateItem(pool, x) {
  if (pool === "macro") { editMacro(x); return; }
  if (!canStore(pool)) return;
  if (pool === "group") {
    if (await ask(tx`Groep ${x.id} (${x.name}) bijwerken?`, [{ text: tx("De groep bestaat daarna uit de lampen die nu gekozen zijn.") }], tx("Bijwerken"))) cmd("store_group", { id: x.id, name: x.name });
  } else if (await ask(tx`Preset ${x.id} (${x.name}) bijwerken?`, [{ text: tx("Cues die deze preset gebruiken, veranderen mee.") }], tx("Bijwerken"))) {
    cmd("store_preset", { id: x.id, name: "", kind: pool, merge: true });
  }
}

async function renameItem(pool, x) {
  const r = await ask(tx("Naam wijzigen"), [{ id: "name", label: tx("Naam"), value: x.name }], tx("Opslaan"));
  if (r && r.name.trim() && r.name.trim() !== x.name) cmd("pool_rename", { pool, id: x.id, name: r.name });
}

async function removeItem(pool, id) {
  const x = poolItem(pool, id);
  if (!x) return;
  const q = pool === "group" ? tx`Groep ${id} (${x.name}) verwijderen?` : pool === "macro" ? tx`Macro ${id} verwijderen?` : tx`Preset ${id} (${x.name}) verwijderen?`;
  if (await ask(q, [], tx("Verwijderen"))) cmd(pool === "group" ? "delete_group" : pool === "macro" ? "macro_delete" : "delete_preset", { id });
}

// Verplaatsen door te slepen (alleen in die stand, zodat een tik verder altijd een
// tik is). Loslaten op dezelfde tegel is gewoon een tik.
let prDrag = null;
const prTileAt = (e) => { const t = document.elementFromPoint(e.clientX, e.clientY); return t && t.closest("#prpanes .prtile"); };
$("prpanes").addEventListener("pointerdown", (e) => {
  const b = prMode === "move" && !prFrom && e.button === 0 && e.target.closest(".prtile:not(.prempty)");
  prDrag = b ? { pool: b.parentNode.dataset.pool, place: Number(b.dataset.place), id: e.pointerId, b } : null;
});
addEventListener("pointermove", (e) => {
  if (!prDrag || e.pointerId !== prDrag.id) return;
  const over = prTileAt(e);
  for (const b of document.querySelectorAll("#prpanes .over")) b.classList.remove("over");
  if (over && over !== prDrag.b && over.parentNode.dataset.pool === prDrag.pool) over.classList.add("over");
});
addEventListener("pointerup", (e) => {
  if (!prDrag || e.pointerId !== prDrag.id) return;
  const d = prDrag, over = prTileAt(e);
  prDrag = null;
  for (const b of document.querySelectorAll("#prpanes .over")) b.classList.remove("over");
  if (!over || over === d.b) return;
  prFrom = { pool: d.pool, place: d.place };
  tapMove(over.parentNode.dataset.pool, Number(over.dataset.place));
});
addEventListener("pointercancel", () => { prDrag = null; });

for (const b of document.querySelectorAll("#prmodes button")) b.onclick = () => setPrMode(prMode === b.dataset.do ? null : b.dataset.do);
document.addEventListener("keydown", (e) => { if (e.key === "Escape" && prMode && !document.querySelector("dialog[open]")) setPrMode(null); });
$("prrecord").onclick = () => cmd("record", { number: null, mode: "track" });

on("showdata", renderPresets);
on("programmer", updatePresets);
on("tab", (t) => { if (t === "presets") renderPresets(); else { prMode = null; prFrom = null; } });
