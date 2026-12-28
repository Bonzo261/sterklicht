"use strict";
// Paneel op de tablet: grote faders, draaiwielen en toetsen die het scherm
// vullen, met virtuele tape om zelf namen bij de faders te schrijven.
// Gebruikt de verbinding, de toetsen en de rechten uit remote.js.

const PN_GROUPS = [["intensity", tx("Intensiteit")], ["position", tx("Positie")], ["color", tx("Kleur")], ["beam", "Beam"], ["smoke", tx("Rook")], ["other", tx("Overig")]];
const PN_DOTS = { red: "#ff2a2a", green: "#23d14b", blue: "#3355ff", white: "#ffffff", amber: "#ffaa00", uv: "#8a3dff", cyan: "#00e5ff", magenta: "#ff30d0", yellow: "#ffe600" };
const PN_WHEELS = 4;
const GM = 0;               // fadernummer van de grandmaster
const LAST_FADER = 99;

const PN = {
  mode: localStorage.getItem("sterklicht-paneel") || "faders",
  first: Number(localStorage.getItem("sterklicht-paneel-fader")) || 1,
  group: "color", page: 0, taping: false,
  masters: null, output: {},
};
const panelOn = () => R.page === "panel";
const pct = (v) => Math.round((v || 0) / FULL * 100);

/** Hooguit één keer per beeldje versturen, met de laatste waarde. */
const pnQueue = new Map();
function pnSend(key, op, extra) {
  if (!pnQueue.size) requestAnimationFrame(() => {
    const list = [...pnQueue.values()]; pnQueue.clear();
    for (const [o, e] of list) cmd(o, e);
  });
  pnQueue.set(key, [op, extra]);
}

/** Verticaal slepen vanaf waar je aanraakt: er springt niets naar je vinger. */
function onSlide(elm, { start, move, end }) {
  let drag = null;
  elm.addEventListener("pointerdown", (e) => {
    if (drag || (e.pointerType === "mouse" && e.button)) return;
    e.preventDefault();
    elm.setPointerCapture(e.pointerId);
    drag = { id: e.pointerId, y: e.clientY, from: start() };
  });
  elm.addEventListener("pointermove", (e) => { if (drag && e.pointerId === drag.id) move(drag.from, drag.y - e.clientY); });
  const stop = (e) => { if (drag && e.pointerId === drag.id) { drag = null; end(); } };
  for (const n of ["pointerup", "pointercancel", "lostpointercapture"]) elm.addEventListener(n, stop);
}

// ---------------- Faders ----------------
const pnFaders = new Map();   // fadernummer -> onderdelen
const bankSize = () => (PN.mode === "both" || innerWidth < 620 ? 4 : 8);
const subOf = (id) => ((R.show && R.show.submasters) || []).find((s) => s.id === id);

function faderLevel(id) {
  const m = PN.masters; if (!m) return 0;
  return id === GM ? m.grandmaster : m.subs[id] || 0;
}
function setFader(id, level) {
  level = Math.max(0, Math.min(FULL, Math.round(level)));
  if (id === GM) pnSend("gm", "grandmaster", { level });
  else pnSend("sub" + id, "sub_level", { id, level });
  return level;
}

function drawFader(f, level) {
  if (f.drawn === level) return;
  f.drawn = level;
  f.box.style.setProperty("--v", level / FULL);
  f.box.classList.toggle("live", level > 0);
  f.val.textContent = f.used ? pct(level) : "";
  f.track.setAttribute("aria-valuenow", pct(level));
}

function makeFader(id) {
  const sub = subOf(id), used = id === GM || !!sub;
  const name = id === GM ? "Grandmaster" : sub ? sub.name : String(id);
  const short = id === GM && innerWidth < 900 ? "GM" : name;
  const val = el("div", { class: "sv" });
  const track = el("div", { class: "track", role: "slider", tabindex: used ? 0 : null, "aria-label": name, "aria-orientation": "vertical", "aria-valuemin": 0, "aria-valuemax": 100 }, el("em"), el("i"));
  const box = el("div", { class: "strip" + (id === GM ? " gm" : "") + (used ? "" : " off") }, el("div", { class: "sn" }, short), val, track);
  const f = { box, val, track, used, drawn: null, held: null };
  if (used) {
    onSlide(track, {
      start: () => (f.held = f.held ?? faderLevel(id)),
      move: (from, dy) => { f.held = setFader(id, from + dy / Math.max(1, track.clientHeight - 52) * FULL); drawFader(f, f.held); },
      end: () => { if (PN.masters && f.held !== null) { if (id === GM) PN.masters.grandmaster = f.held; else PN.masters.subs[id] = f.held; } f.held = null; },
    });
    track.addEventListener("keydown", (e) => {
      const d = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1, PageUp: 10, PageDown: -10 }[e.key];
      if (!d) return;
      e.preventDefault(); setFader(id, faderLevel(id) + d * FULL / 100);
    });
  }
  f.btn = makeFaderButton(id, sub, f);
  pnFaders.set(id, f);
  return f;
}

// Flash: vol zolang je drukt, daarna terug naar waar de fader stond. Valt de
// verbinding intussen weg, dan gaat hij alsnog terug zodra die er weer is.
const flashes = new Map();
function flashEnd(id) {
  if (!flashes.has(id) || !R.ws || R.ws.readyState !== 1) return;
  pnQueue.delete("sub" + id);
  cmd("sub_level", { id, level: flashes.get(id) });
  flashes.delete(id);
}
const flashHeld = new Set();
function flashRelease() { flashHeld.clear(); for (const id of [...flashes.keys()]) flashEnd(id); }
addEventListener("pagehide", flashRelease);
document.addEventListener("visibilitychange", () => { if (document.hidden) flashRelease(); });

function makeFaderButton(id, sub, f) {
  if (id === GM) return el("button", { class: "fb bo", onclick: () => { buzz(); cmd("blackout", { on: null }); } }, "Blackout");
  if (!sub) return el("button", { class: "fb", disabled: true }, "–");
  if (sub.cues) return el("button", { class: "fb list", onclick: () => { buzz(); cmd("sub_go", { id }); } }, "GO");
  // Een groepsmaster staat normaal op vol: daar is de knop aan en uit.
  if (sub.group) return el("button", { class: "fb group", onclick: () => { buzz(); cmd("sub_level", { id, level: faderLevel(id) > 0 ? 0 : FULL }); } }, tx("Uit"));
  const b = el("button", { class: "fb" }, "Flash");
  b.addEventListener("pointerdown", (e) => {
    if (f.held !== null || !R.ws || R.ws.readyState !== 1) return;
    b.setPointerCapture(e.pointerId); buzz();
    flashHeld.add(id);
    if (!flashes.has(id)) flashes.set(id, faderLevel(id));
    pnQueue.delete("sub" + id);
    cmd("sub_level", { id, level: FULL });
    b.classList.add("on");
  });
  for (const n of ["pointerup", "pointercancel", "lostpointercapture"]) b.addEventListener(n, () => { flashHeld.delete(id); b.classList.remove("on"); flashEnd(id); });
  b.addEventListener("contextmenu", (e) => e.preventDefault());
  return b;
}

function bankIds() {
  const n = bankSize();
  PN.first = Math.floor((Math.min(PN.first, LAST_FADER) - 1) / n) * n + 1;
  return Array.from({ length: n }, (_, i) => PN.first + i).filter((id) => id <= LAST_FADER);
}

let bankKey = "";
function renderBank() {
  const box = $("pn-bank");
  box.hidden = PN.mode === "prog";
  if (box.hidden) return;
  const ids = bankIds();
  const key = JSON.stringify([innerWidth < 900, ids, ids.map((id) => { const s = subOf(id); return s ? [s.name, !!s.cues, s.group] : 0; })]);
  if (key !== bankKey) {
    // Niet opnieuw opbouwen terwijl iemand een fader of flash vasthoudt.
    if ([...pnFaders.values()].some((f) => f.held !== null) || flashHeld.size) return void setTimeout(renderBank, 300);
    bankKey = key;
    pnFaders.clear();
    const list = [...ids, GM].map(makeFader);
    box.style.setProperty("--n", list.length);
    box.replaceChildren(...list.map((f) => f.box), $("pn-taperow") || el("div", { id: "pn-taperow", class: "taperow" }), ...list.map((f) => f.btn));
  }
  $("pn-range").textContent = ids[0] + "–" + ids[ids.length - 1];
  $("pn-prev").disabled = ids[0] === 1;
  $("pn-next").disabled = ids[ids.length - 1] >= LAST_FADER;
  renderTapeRow(ids);
  updateBank();
}

function updateBank() {
  const lists = (R.play && R.play.lists) || {};
  for (const [id, f] of pnFaders) {
    if (f.held === null) drawFader(f, faderLevel(id));
    if (id === GM) f.btn.classList.toggle("active", !!(PN.masters && PN.masters.blackout));
    if (f.btn.classList.contains("group")) f.btn.textContent = faderLevel(id) > 0 ? tx("Uit") : tx("Vol");
    if (f.btn.classList.contains("list")) {
      const cur = lists[id] && lists[id].current, cue = cur && (subOf(id).cues || []).find((c) => c.number === cur);
      f.btn.textContent = cur ? "GO · " + ((cue && cue.label) || cur) : "GO";
      f.btn.classList.toggle("on", !!cur && faderLevel(id) > 0);
    }
  }
}

function moveBank(d) { PN.first = Math.max(1, PN.first + d * bankSize()); localStorage.setItem("sterklicht-paneel-fader", PN.first); renderBank(); }

// ---------------- Tape ----------------
const TAPES = ["white", "yellow", "red", "green", "blue"];
const INKS = ["black", "red", "blue", "white"];
const UNIT = 1000;            // een fader is zo breed en de tape zo hoog
const MAX_POINTS = 6000, MAX_TEXT = 24, MAX_SPAN = 8;
const tapes = () => (R.show && R.show.tapes) || [];
const svgEl = (tag, attrs) => { const e = document.createElementNS("http://www.w3.org/2000/svg", tag); for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v); return e; };

/** Gescheurde randen, voor elk stuk anders maar steeds hetzelfde. */
function torn(seed, left, right) {
  let s = seed * 7919 + 17;
  const rnd = (on) => { s = (s * 16807) % 2147483647; return on ? (s / 2147483647 * 7).toFixed(1) : 0; };
  const p = [];
  for (let i = 0; i <= 9; i++) p.push(rnd(left) + "px " + i * 100 / 9 + "%");
  for (let i = 9; i >= 0; i--) p.push("calc(100% - " + rnd(right) + "px) " + i * 100 / 9 + "%");
  return "polygon(" + p.join(",") + ")";
}

/** Vloeiende lijn door de punten x, y, x, y, … */
function strokePath(p) {
  if (p.length < 4) return "M" + p[0] + " " + p[1] + "l1 0";
  let d = "M" + p[0] + " " + p[1];
  for (let i = 2; i < p.length - 2; i += 2) d += "Q" + p[i] + " " + p[i + 1] + " " + (p[i] + p[i + 2]) / 2 + " " + (p[i + 1] + p[i + 3]) / 2;
  return d + "L" + p[p.length - 2] + " " + p[p.length - 1];
}

/** Een stuk tape, of het deel ervan van fader `a` tot en met `b`. */
function drawTape(t, a = t.from, b = t.to) {
  const n = b - a + 1;
  const svg = svgEl("svg", { viewBox: (a - t.from) * UNIT + " 0 " + n * UNIT + " " + UNIT, preserveAspectRatio: "none", "aria-hidden": "true" });
  for (const s of t.strokes || []) svg.append(svgEl("path", { d: strokePath(s.points), class: "ink-" + (s.ink || "black") }));
  const words = Array.from({ length: n }, (_, i) => {
    const text = (t.texts || [])[a - t.from + i] || "";
    return el("div", { class: "word" }, el("span", { style: "--len:" + Math.max(3, text.length) }, text));
  });
  const piece = el("div", { class: "tape tape-" + t.color + " ink-" + (t.ink || "black"), style: "clip-path:" + torn(t.from + 1, a === t.from, b === t.to) + ";--n:" + n }, words, svg);
  return el("div", { class: "tapewrap", style: "--rot:" + ((t.from * 37 % 9 - 4) / 10 / Math.sqrt(n)).toFixed(2) + "deg" }, piece);
}

function renderTapeRow(ids) {
  const row = $("pn-taperow"), all = [...ids, GM], kids = [], place = (e, i, n) => { e.style.gridColumn = i + 1 + "/span " + n; kids.push(e); };
  const done = new Set();
  all.forEach((id, i) => {
    if (done.has(id)) return;
    const t = tapes().find((x) => x.from <= id && id <= x.to);
    if (!t) {
      if (PN.taping) place(el("button", { class: "tapeadd", "aria-label": tx("Tape plakken"), onclick: () => editTape(null, id) }, "+"), i, 1);
      return;
    }
    const last = id === GM ? GM : Math.min(t.to, ids[ids.length - 1]);
    for (let k = id; k <= last; k++) done.add(k);
    const e = drawTape(t, id, last);
    if (PN.taping) {
      e.classList.add("edit"); e.setAttribute("role", "button"); e.setAttribute("tabindex", 0);
      e.setAttribute("aria-label", tx("Tape beschrijven"));
      e.onclick = () => editTape(t, id);
    }
    place(e, i, last - id + 1);
  });
  row.replaceChildren(...kids);
  $("pn-bank").classList.toggle("notape", !tapes().length && !PN.taping);
}

function setTaping(on) {
  PN.taping = on;
  $("pn-tape").classList.toggle("on", on);
  if (on) toast(tx("Tik op een + of op een stuk tape"));
  renderBank();
}

let ed = null;
function editTape(t, id) {
  buzz();
  ed = t ? JSON.parse(JSON.stringify(t)) : { from: id, to: id, color: "white", ink: "black" };
  ed.texts = ed.texts || []; ed.strokes = ed.strokes || []; ed.isNew = !t;
  PN.typing = PN.typing ?? false;
  $("pn-editor").hidden = false;
  renderEditor();
}
function closeEditor() { ed = null; $("pn-editor").hidden = true; $("pn-editor").replaceChildren(); }

const canGrow = () => ed.from !== GM && ed.to < LAST_FADER && ed.to - ed.from + 1 < MAX_SPAN && !tapes().some((x) => x.from !== ed.from && x.from <= ed.to + 1 && ed.to + 1 <= x.to);

function renderEditor() {
  const ids = Array.from({ length: ed.to - ed.from + 1 }, (_, i) => ed.from + i);
  const seg = (on, label, f) => el("button", { class: on ? "on" : null, onclick: f }, label);
  const pick = (list, cur, cls, set) => list.map((c) => el("button", { class: "sw" + (c === cur ? " on" : ""), "aria-label": COLOR_NAMES[c], "aria-pressed": String(c === cur), onclick: () => { set(c); renderEditor(); } }, el("i", { class: cls + c })));
  const surface = el("div", { class: "surface" + (PN.typing ? "" : " writing") });
  const paint = () => surface.replaceChildren(drawTape(ed));
  paint();
  if (!PN.typing) onDraw(surface, paint);
  const under = ids.map((id, i) => {
    const sub = subOf(id), name = id === GM ? "Grandmaster" : sub ? id + " · " + sub.name : tx`${id} · leeg`;
    return el("label", null, PN.typing ? el("input", { type: "text", maxlength: MAX_TEXT, value: ed.texts[i] || "", "aria-label": name, autocomplete: "off",
      oninput: (e) => { ed.texts[i] = e.target.value; paint(); },
      onkeydown: (e) => { if (e.key === "Enter") saveTape(); } }) : null, el("span", null, name));
  });
  const size = (d) => () => { ed.to += d; renderEditor(); };
  const box = el("div", { class: "sheet", role: "dialog", "aria-modal": "true", "aria-label": tx("Schrijf op de tape"), style: "--n:" + ids.length },
    el("div", { class: "sh" }, el("h2", null, tx("Schrijf op de tape")), el("span", { class: "spacer" }),
      el("div", { class: "seg" },
        seg(!PN.typing, tx("Met je vinger"), () => { PN.typing = false; renderEditor(); }),
        seg(PN.typing, tx("Typen"), () => { PN.typing = true; renderEditor(); const i = $("pn-editor").querySelector("input"); if (i) i.focus(); }))),
    el("div", { class: "big" }, surface, el("div", { class: "under" }, under)),
    el("div", { class: "tools" },
      el("div", null, el("div", { class: "label" }, "Tape"), el("div", { class: "row" }, pick(TAPES, ed.color, "tape tape-", (c) => { ed.color = c; }))),
      el("div", null, el("div", { class: "label" }, tx("Stift")), el("div", { class: "row" }, pick(INKS, ed.ink, "pen pen-", (c) => { ed.ink = c; }))),
      ed.from === GM ? null : el("div", null, el("div", { class: "label" }, tx("Lengte")), el("div", { class: "row" },
        el("button", { onclick: size(-1), disabled: ed.to === ed.from }, tx("Korter")), el("button", { onclick: size(1), disabled: !canGrow() }, tx("Langer"))))),
    el("div", { class: "row ft" },
      ed.isNew ? null : el("button", { class: "danger", onclick: () => { cmd("tape_remove", { from: ed.from }); closeEditor(); } }, tx("Lostrekken")),
      PN.typing ? null : el("button", { onclick: () => { ed.strokes.pop(); renderEditor(); } }, tx("Haal terug")),
      el("button", { onclick: () => { ed.strokes = []; ed.texts = []; renderEditor(); } }, tx("Uitvegen")),
      el("button", { onclick: closeEditor }, tx("Annuleren")),
      el("button", { class: "primary", onclick: saveTape }, tx("Klaar"))));
  $("pn-editor").replaceChildren(box);
}
const COLOR_NAMES = { white: tx("Wit"), yellow: tx("Geel"), red: tx("Rood"), green: tx("Groen"), blue: tx("Blauw"), black: tx("Zwart") };

/** Schrijven op het vlak: één vinger of pen tegelijk. */
function onDraw(surface, paint) {
  let id = null, cur = null, last = null, frame = 0;
  const count = () => ed.strokes.reduce((a, s) => a + s.points.length / 2, 0);
  const add = (e) => {
    const r = surface.getBoundingClientRect(), n = ed.to - ed.from + 1;
    const x = e.clientX - r.left, y = e.clientY - r.top;
    if (last && Math.hypot(x - last[0], y - last[1]) < 3) return;
    last = [x, y];
    const c = (v, max) => Math.max(0, Math.min(max, Math.round(v)));
    cur.points.push(c(x / r.width * n * UNIT, n * UNIT), c(y / r.height * UNIT, UNIT));
    if (!frame) frame = requestAnimationFrame(() => { frame = 0; if (ed) paint(); });
  };
  surface.addEventListener("pointerdown", (e) => {
    if (id !== null) return;
    e.preventDefault();
    if (count() >= MAX_POINTS - 1) return toast(tx("De tape is vol. Veeg iets uit of plak een nieuw stuk."), true);
    id = e.pointerId; surface.setPointerCapture(id);
    cur = { ink: ed.ink, points: [] }; last = null;
    ed.strokes.push(cur); add(e);
  });
  surface.addEventListener("pointermove", (e) => {
    if (e.pointerId !== id || count() >= MAX_POINTS) return;
    for (const c of (e.getCoalescedEvents && e.getCoalescedEvents().length ? e.getCoalescedEvents() : [e])) if (count() < MAX_POINTS) add(c);
  });
  const stop = (e) => { if (e.pointerId === id) id = null; };
  surface.addEventListener("pointerup", stop);
  surface.addEventListener("pointercancel", stop);
}

function saveTape() {
  if (!R.ws || R.ws.readyState !== 1) return toast(tx("Geen verbinding met de lichttafel"), true);
  const max = (ed.to - ed.from + 1) * UNIT;
  // Wat voorbij een korter gemaakt stuk staat, valt eraf.
  const strokes = ed.strokes.map((s) => ({ ink: s.ink, points: s.points.filter((_, i) => s.points[i - i % 2] <= max) })).filter((s) => s.points.length);
  cmd("tape_store", { tape: { from: ed.from, to: ed.to, color: ed.color, ink: ed.ink, texts: Array.from(ed.texts, (x) => x || ""), strokes } });
  closeEditor();
}

// ---------------- Draaiwielen ----------------
const wheels = new Map();     // attr -> onderdelen
const WHEEL_LINES = 22;

const activeFix = () => (R.prog ? (R.prog.single ? [R.prog.single] : R.prog.selection) : []);
function pnControls() {
  const out = new Map();
  for (const n of activeFix()) {
    const f = R.show && R.show.fixtures.find((x) => x.number === n); if (!f) continue;
    for (const c of f.controls) if (!out.has(c.attr)) out.set(c.attr, { ...c, fixture: n });
  }
  return out;
}
/** Waarde van een eigenschap: uit de programmer, anders uit de uitvoer. */
function attrValue(n, attr) {
  const own = (R.prog && R.prog.values[n]) || {};
  const px = R.prog && R.prog.pixels && R.prog.pixels.length && (attr === "dimmer" || PN_DOTS[attr]) ? "px" + R.prog.pixels[0] + ":" : "";
  for (const k of [px + attr, attr]) if (typeof own[k] === "number") return { v: own[k], own: true };
  const o = PN.output[n];
  return { v: o && o[attr] !== undefined ? o[attr] : null, own: own[attr] !== undefined };
}

function wheelText(c, v) {
  if (v === null) return "–";
  let best = null;
  for (const r of c.ranges || []) if (r.value <= v >> 8 && (!best || r.value >= best.value)) best = r;
  return best ? best.name : pct(v) + "%";
}

function drawWheel(w, v, own) {
  if (w.v === v && w.own === own) return;
  w.v = v; w.own = own;
  const text = wheelText(w.c, v);
  w.val.textContent = text; w.val.classList.toggle("long", text.length > 6);
  w.box.classList.toggle("prog", own);
  w.wheel.setAttribute("aria-valuenow", pct(v)); w.wheel.setAttribute("aria-valuetext", text);
  // De ribbels rollen mee: omhoog slepen is meer.
  const shift = 1 - ((v || 0) / FULL * 40) % 1;
  w.lines.forEach((l, i) => {
    const a = (i + shift) / WHEEL_LINES * Math.PI;
    l.style.top = 50 - 50 * Math.cos(a) + "%"; l.style.opacity = 0.15 + 0.85 * Math.sin(a);
  });
}

function makeWheel(c) {
  const lines = Array.from({ length: WHEEL_LINES }, () => el("u"));
  const val = el("div", { class: "ev" }, "–");
  const wheel = el("div", { class: "wheel", role: "slider", tabindex: 0, "aria-label": c.label, "aria-valuemin": 0, "aria-valuemax": 100 }, lines, el("i"));
  const box = el("div", { class: "enc" }, el("div", { class: "en" }, PN_DOTS[c.attr] ? el("b", { style: "background:" + PN_DOTS[c.attr] }) : null, el("span", null, c.label)), val, wheel);
  const w = { c, box, val, wheel, lines, held: null };
  const set = (v) => { v = Math.max(0, Math.min(FULL, Math.round(v))); drawWheel(w, v, true); pnSend("attr" + c.attr, "set", { attr: c.attr, value: v }); return v; };
  onSlide(wheel, {
    start: () => (w.held = attrValue(c.fixture, c.attr).v || 0),
    move: (from, dy) => { w.held = set(from + dy / 400 * FULL); },
    end: () => { w.held = null; },
  });
  const step = (d) => set((attrValue(c.fixture, c.attr).v || 0) + d * FULL / 100);
  wheel.addEventListener("wheel", (e) => { e.preventDefault(); step(e.deltaY < 0 ? 1 : -1); }, { passive: false });
  wheel.addEventListener("keydown", (e) => {
    const d = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1, PageUp: 10, PageDown: -10 }[e.key];
    if (d) { e.preventDefault(); step(d); }
  });
  wheels.set(c.attr, w);
  return box;
}

let wheelKey = "";
function renderWheels() {
  if (PN.mode === "faders" || [...wheels.values()].some((w) => w.held !== null)) return;
  const controls = [...pnControls().values()];
  const groups = PN_GROUPS.filter(([g]) => controls.some((c) => c.group === g));
  const group = groups.some(([g]) => g === PN.group) ? PN.group : groups.length ? groups[0][0] : null;
  const list = controls.filter((c) => c.group === group);
  const pages = Math.max(1, Math.ceil(list.length / PN_WHEELS));
  PN.page = Math.min(PN.page, pages - 1);
  const shown = list.slice(PN.page * PN_WHEELS, (PN.page + 1) * PN_WHEELS);
  const key = JSON.stringify([group, groups.map(([g]) => g), PN.page, pages, shown.map((c) => [c.attr, c.fixture, c.label])]);
  if (key !== wheelKey) {
    wheelKey = key; wheels.clear();
    $("pn-groups").replaceChildren(...groups.map(([g, label]) => el("button", { class: g === group ? "on" : null, onclick: () => { PN.group = g; PN.page = 0; renderProg(); } }, label)),
      ...(pages > 1 ? [el("button", { class: "more", "aria-label": tx("Meer draaiwielen"), onclick: () => { PN.page = (PN.page + 1) % pages; renderWheels(); } }, PN.page + 1 + "/" + pages + " ▶")] : []));
    $("pn-wheels").replaceChildren(...(shown.length ? shown.map(makeWheel) : [el("p", { class: "hint" }, tx("Kies eerst lampen, met een groep of met de toetsen."))]));
  }
  updateWheels();
  return group;
}
function updateWheels() {
  for (const [attr, w] of wheels) {
    if (w.held !== null) continue;
    const { v, own } = attrValue(w.c.fixture, attr);
    drawWheel(w, v, own);
  }
}

/** Groepen, presets en draaiwielen. */
function renderProg() {
  renderWheels();
  if (PN.mode !== "prog") return;
  const sel = R.prog ? R.prog.selection : [];
  const same = (a) => a.length > 0 && a.length === sel.length && a.every((n) => sel.includes(n));
  keepButtons("pn-select", (R.show ? R.show.groups : []).map((g) => ({ on: same(g.fixtures), text: g.name || tx`Groep ${g.id}`, act: ["select_group", { id: g.id }] })));
  const on = $("pn-groups").querySelector(".on"), kind = on ? PN_GROUPS.find(([, l]) => l === on.textContent)[0] : null;
  keepButtons("pn-presets", (R.show ? R.show.presets : []).filter((p) => p.kind === kind)
    .map((p) => ({ off: !p.fixtures.some((f) => sel.includes(f)), swatch: p.swatch, text: p.name || String(p.id), act: ["apply_preset", { id: p.id }] })));
}
/** Rij knoppen; alleen opnieuw opbouwen als er iets veranderde, zodat een tik niet verloren gaat. */
function keepButtons(id, list) {
  const box = $(id), key = JSON.stringify(list);
  if (box.dataset.key === key) return;
  box.dataset.key = key; box.hidden = !list.length;
  box.replaceChildren(...list.map((b) => el("button", { class: (b.on ? "on" : "") + (b.swatch ? " pt" : ""), disabled: b.off, onclick: () => { buzz(); cmd(...b.act); } },
    b.swatch ? el("i", { style: "background:" + b.swatch }) : null, el("span", null, b.text))));
}

// ---------------- Opbouw ----------------
function renderPanelCue() {
  for (const [to, from] of [["pn-cur", "q-cur"], ["pn-label", "q-curlabel"], ["pn-nextcue", "q-next"], ["pn-pause", "q-pause"]]) $(to).textContent = $(from).textContent;
  $("pn-prog").style.width = $("q-prog").style.width;
  $("pn-pause").classList.toggle("on", !!(R.play && R.play.paused));
}

function renderPanel() {
  if (!panelOn()) return;
  if (R.access !== "full") { PN.mode = "faders"; PN.taping = false; closeEditor(); }
  // Op een telefoon passen faders en toetsen niet samen.
  if (PN.mode === "both" && Math.min(innerWidth, innerHeight) <= 560) PN.mode = "faders";
  $("p-panel").className = "page mode-" + PN.mode;
  $("pn-modes").hidden = R.access !== "full";
  for (const b of $("pn-modes").children) b.classList.toggle("on", b.dataset.m === PN.mode);
  $("pn-tape").hidden = R.access !== "full" || PN.mode === "prog";
  $("pn-tape").classList.toggle("on", PN.taping);
  renderBank(); renderProg(); renderPanelCue(); renderPanelLock();
}
function renderPanelLock() { for (const id of ["pn-go", "pn-go2", "pn-back", "pn-back2"]) $(id).classList.toggle("locked", $("q-lock").checked); }

(function buildPanel() {
  const locked = (f) => () => { if ($("q-lock").checked) return toast(tx("GO is vergrendeld")); buzz(); f(); };
  const go = locked(() => cmd("go")), back = locked(() => cmd("back"));
  const keypad = $("keypad").cloneNode(true); keypad.id = "pn-keypad"; keypad.onclick = $("keypad").onclick;
  $("p-panel").append(
    el("div", { id: "pn-bank", class: "bank" }),
    el("aside", { class: "pn-play" },
      el("div", { class: "cues-now" }, el("div", { class: "label" }, tx("Huidige cue")), el("div", { class: "cnum", id: "pn-cur" }, "–"), el("div", { class: "clabel", id: "pn-label" }),
        el("div", { class: "progress" }, el("div", { id: "pn-prog" })), el("div", { class: "label" }, tx("Volgende")), el("div", { class: "cnext", id: "pn-nextcue" })),
      el("div", { class: "row" }, el("button", { id: "pn-back", onclick: back }, "Back"), el("button", { id: "pn-pause", onclick: () => $("q-pause").onclick() }, "Pause")),
      el("button", { class: "go", id: "pn-go", onclick: go }, "GO")),
    el("section", { class: "pn-left" },
      el("div", { class: "ag", id: "pn-groups" }), el("div", { class: "encs", id: "pn-wheels" }), el("div", { class: "pre", id: "pn-presets" })),
    el("section", { class: "pn-right" },
      el("div", { class: "cmdline" }, el("div", { class: "cmd" }), el("div", { class: "cmdinfo" })),
      el("div", { class: "gr", id: "pn-select" }), keypad,
      el("div", { class: "row pn-rec" }, el("button", { class: "danger", onclick: () => $("k-clear").onclick() }, tx("Programmer leeg")), el("button", { class: "primary", onclick: () => $("k-record").onclick() }, tx("Opnemen"))),
      el("div", { class: "row pn-gorow" }, el("button", { id: "pn-back2", onclick: back }, "Back"), el("button", { class: "primary", id: "pn-go2", onclick: go }, "GO"))));
  document.body.append(el("div", { id: "pn-editor", class: "scrim", hidden: true }));
  for (const [m, label] of [["faders", "Faders"], ["prog", tx("Programmeren")], ["both", tx("Samen")]]) {
    $("pn-modes").append(el("button", { "data-m": m, onclick: () => { PN.mode = m; localStorage.setItem("sterklicht-paneel", m); renderPanel(); } }, label));
  }
  $("pn-tape").onclick = () => { buzz(); setTaping(!PN.taping); };
  $("pn-close").onclick = () => { PN.taping = false; showPage(R.before || "cues"); };
  $("pn-prev").onclick = () => moveBank(-1);
  $("pn-next").onclick = () => moveBank(1);
  addEventListener("resize", () => { if (panelOn()) { renderBank(); if (ed && !PN.typing) renderEditor(); } });

  // Meeluisteren met de berichten die remote.js al verwerkt.
  const also = (type, fn) => { const f = HANDLERS[type]; HANDLERS[type] = (m) => { if (f) f(m); fn(m); }; };
  const when = (fn) => () => { if (panelOn()) fn(); };
  also("hello", () => { for (const id of [...flashes.keys()]) if (!flashHeld.has(id)) flashEnd(id); });
  also("you", when(renderPanel));
  also("showdata", when(() => { renderBank(); renderProg(); renderPanelCue(); }));
  also("programmer", when(renderProg));
  also("playback", when(() => { renderPanelCue(); updateBank(); }));
  also("masters", (m) => { PN.masters = m; if (panelOn()) updateBank(); });
  also("output", (m) => { PN.output = m.levels; if (panelOn() && PN.mode !== "faders") updateWheels(); });
  window.PN_READY = true;
  renderLine();
  renderPanel();
})();
