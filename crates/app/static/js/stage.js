"use strict";
// Tabblad Toneel: bovenaanzicht met de lampen op hun plek.
// Coördinaten in meters: x van links naar rechts (gezien vanuit de zaal),
// y van de voorrand (0) naar achteren. Op het scherm staat de zaal onderaan.

const SVGNS = "http://www.w3.org/2000/svg";
const st = { mode: localStorage.getItem("sterklicht-stage-mode") || "select", nodes: new Map(), placing: null, drag: null, built: null,
  live: localStorage.getItem("sterklicht-stage-live") === "1", rot: null, v3d: false, decorSel: null };
/** Kanteling van een gewone lamp als er niets is ingesteld (graden). */
const TILT_DEFAULT = 40;
/** Draaiing van een lamp, ook tijdens het draaien met het hendeltje. */
const rotOf = (n) => (st.rot && st.rot.has(n) ? st.rot.get(n) : (placeOf(n) || { rotation: 0 }).rotation);

function svg(tag, attrs, ...kids) {
  const e = document.createElementNS(SVGNS, tag);
  for (const [k, v] of Object.entries(attrs || {})) if (v !== undefined && v !== null) e.setAttribute(k, v);
  for (const k of kids) if (k) e.append(k);
  return e;
}

function stageData() { return (S.show && S.show.stage) || { width: 10, depth: 8, audience: 8, wings: 3, positions: [], places: {} }; }
const rigOf = (id) => (stageData().positions || []).find((r) => r.id === id);
const RIG_KIND = { bar: tx("Trek"), bridge: tx("Brug"), tower: tx("Toren") };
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
  const wg = sd.wings ?? 3, au = sd.audience ?? 8;
  root.setAttribute("viewBox", [-wg - 0.6, -1.2, sd.width + 2 * wg + 1.2, sd.depth + au + 2.4].join(" "));
  // Zaal (vóór het toneel) en coulissen (links en rechts), dan het toneel met raster.
  root.append(svg("rect", { class: "zaal", x: -wg, y: sd.depth, width: sd.width + 2 * wg, height: au }));
  if (wg > 0) root.append(svg("rect", { class: "wing", x: -wg, y: 0, width: wg, height: sd.depth }),
    svg("rect", { class: "wing", x: sd.width, y: 0, width: wg, height: sd.depth }));
  const grid = svg("g", { class: "grid" });
  for (let x = 0; x <= sd.width; x++) grid.append(svg("line", { x1: x, y1: 0, x2: x, y2: sd.depth }));
  for (let y = 0; y <= sd.depth; y++) grid.append(svg("line", { x1: 0, y1: y, x2: sd.width, y2: y }));
  root.append(svg("rect", { class: "floor", x: 0, y: 0, width: sd.width, height: sd.depth }), grid);
  root.append(svg("line", { class: "edge", x1: 0, y1: sd.depth, x2: sd.width, y2: sd.depth }));
  const label = (cls, x, y, text, anchor) => { const t = svg("text", { class: cls, x, y, "text-anchor": anchor || "middle" }); t.textContent = text; return t; };
  root.append(label("aud", sd.width / 2, sd.depth + au - 0.4, tx("PUBLIEK")), label("dim", sd.width, -0.3, sd.width + " × " + sd.depth + " m", "end"));
  if (wg >= 1) root.append(label("zone", -wg / 2, 0.6, tx("COULISSE L")), label("zone", sd.width + wg / 2, 0.6, tx("COULISSE R")));
  if (au >= 1) root.append(label("zone", -wg + 0.2, sd.depth + 0.7, tx("ZAAL"), "start"));
  // Ophangpunten.
  const rig = svg("g", { id: "st-rig" });
  root.append(rig);
  st.rigNodes = new Map();
  for (const r of sd.positions || []) {
    const [ax, ay] = toSvg(r.x1, r.y1), [bx, by] = toSvg(r.x2, r.y2);
    const g = svg("g", { class: "rigpos " + r.kind + (st.rigSel === r.id ? " sel" : ""), "data-id": r.id });
    if (r.kind === "tower") g.append(svg("rect", { class: "rigshape", x: ax - 0.3, y: ay - 0.3, width: 0.6, height: 0.6, rx: 0.06 }));
    else g.append(svg("line", { class: "righit", x1: ax, y1: ay, x2: bx, y2: by }), svg("line", { class: "rigshape", x1: ax, y1: ay, x2: bx, y2: by }));
    // Naam naast het begin (trek: links ervan; brug/toren: erboven).
    const tl = r.kind === "bar" ? label("rigname", Math.min(ax, bx) + 0.1, Math.min(ay, by) - 0.15, r.name + " · " + r.height + " m", "start")
      : r.kind === "bridge" ? label("rigname", ax, Math.min(ay, by) - 0.2, r.name + " · " + r.height + " m")
      : label("rigname", ax, ay - 0.45, r.name);
    g.append(tl);
    g.addEventListener("pointerdown", (e) => rigDown(e, r.id, g));
    rig.append(g);
    st.rigNodes.set(r.id, g);
  }
  // Decor: omtrek van bovenaf.
  for (const d of sd.decor || []) {
    const [x, y] = toSvg(d.x, d.y), w = d.kind === "person" ? 0.45 : d.width, h = d.kind === "person" ? 0.35 : d.depth;
    const g = svg("g", { class: "decor" + (st.decorSel === d.id ? " sel" : ""), "data-id": d.id });
    const turn = svg("g", { transform: "translate(" + x + " " + y + ") rotate(" + -d.rotation + ")" },
      d.kind === "block" ? svg("rect", { x: -w / 2, y: -h / 2, width: w, height: h, fill: d.color }) : svg("ellipse", { rx: w / 2, ry: h / 2, fill: d.color }));
    const t = svg("title"); t.textContent = d.name;
    g.append(turn, t);
    g.addEventListener("pointerdown", (e) => decorDown(e, d.id, g));
    rig.before(g);
  }
  // Live licht staat op een canvas onder deze SVG (livelight.js).
  const layer = svg("g", { id: "st-fixtures" });
  root.append(layer);
  liveLight.setStage(sd);
  if (st.v3d) view3d.setStage(sd);
  for (const f of fixtures()) {
    const p = placeOf(f.number); if (!p) continue;
    const [x, y] = toSvg(p.x, p.y);
    const halo = svg("circle", { class: "halo", r: 0.55 });
    const beam = f.moving_head ? svg("line", { class: "beam", x1: 0, y1: 0, x2: 0, y2: 0 }) : null;
    const body = svg("circle", { class: "lamp", r: 0.32 });
    const label = svg("text", { class: "num", y: 0.12, "text-anchor": "middle" }); label.textContent = String(f.number);
    // Bar of strip: elke pixel op zijn plek; het bolletje met het nummer staat erachter.
    const strip = f.pixels ? pixelNodes(f) : null;
    const tag = svg("g", null, body, label);
    const g = svg("g", { class: "fx" + (f.moving_head ? " mh" : ""), transform: "translate(" + x + " " + y + ")", "data-n": f.number }, halo, beam, strip && strip.g, tag);
    if (f.moving_head) g.append(svg("rect", { class: "mhmark", x: -0.42, y: -0.42, width: 0.84, height: 0.84, rx: 0.12 }));
    // Draaihendeltje (stand Verplaatsen, geselecteerde lampen): sleep om te draaien.
    const rot = svg("g", { class: "rot" }, svg("line", { x1: 0, y1: 0, x2: 0, y2: 0.95 }), svg("circle", { cx: 0, cy: 0.95, r: 0.2 }));
    rot.addEventListener("pointerdown", (e) => rotDown(e, f.number, rot));
    g.append(rot);
    g.addEventListener("pointerdown", (e) => fixtureDown(e, f.number, g));
    layer.append(g);
    st.nodes.set(f.number, { g, halo, beam, body, f, rot, strip, tag, c: {} });
  }
  updateStage();
  renderStageSide();
}

/** De pixels van een lamp als vakjes, om het midden van de lamp. */
function pixelNodes(f) {
  const [w, h] = pixelSize(f);
  const g = svg("g", { class: "pixels" });
  const px = f.pixels.map(([x, y]) => svg("rect", { x: x - w / 2, y: -y - h / 2, width: w, height: h }));
  // Rand om het geheel: makkelijker aan te tikken en te zien als alles uit is.
  const xs = f.pixels.map((p) => p[0]), ys = f.pixels.map((p) => p[1]);
  const [x0, x1, y0, y1] = [Math.min(...xs) - w / 2, Math.max(...xs) + w / 2, Math.min(...ys) - h / 2, Math.max(...ys) + h / 2];
  g.append(svg("rect", { class: "stripedge", x: x0, y: -y1, width: x1 - x0, height: y1 - y0 }), ...px);
  return { g, px, back: y1 };
}
/** Maat van één pixel op de tekening (meters): zo groot als de afstand tot de buurman. */
function pixelSize(f) {
  const gap = (k) => {
    const v = [...new Set(f.pixels.map((p) => Math.round(p[k] * 10000) / 10000))].sort((a, b) => a - b);
    let d = Infinity;
    for (let i = 1; i < v.length; i++) d = Math.min(d, v[i] - v[i - 1]);
    return d;
  };
  const dx = gap(0), dy = gap(1);
  // Eén rij: minstens 12 cm diep, anders is een strip bijna niet te zien.
  return [dx === Infinity ? Math.max(0.12, dy) : dx, dy === Infinity ? Math.max(0.12, Math.min(0.3, dx)) : dy];
}
/** Kleur van pixel `i` (vanaf 0) en hoe fel de lamp als geheel staat. */
const pixelColor = (n, i, fallback) => (S.pixels[n] ? S.pixels[n][i] : fallback);
function shade(hex, dim) { return "rgb(" + hexRgb(hex).map((v) => Math.round(v * dim * 255)).join(",") + ")"; }

/** Attribuut alleen zetten als het anders is dan vorige keer (scheelt veel
 *  werk voor de browser bij honderden lampen). */
function setA(o, el, name, v) {
  const key = name + (el === o.body ? "b" : el === o.halo ? "h" : el === o.beam ? "m" : el === o.rot ? "r" : "g");
  if (o.c[key] === v) return;
  o.c[key] = v;
  el.setAttribute(name, v);
}

function updateStage() {
  if (st.v3d) { update3d(); renderStageSideOne(); return; }
  const sel = new Set(selection());
  for (const [n, o] of st.nodes) {
    const out = S.output[n] || {};
    const dim = (out.dimmer ?? 0) / FULL;
    const col = tileColor(n) || "#fff1c9";
    setA(o, o.body, "fill", dim > 0.01 ? col : "#2a2d33");
    if (!st.live) {
      setA(o, o.halo, "fill", col);
      setA(o, o.halo, "opacity", (dim * 0.45).toFixed(2));
    }
    const isSel = sel.has(n), isProg = !!(S.prog && S.prog.values[n]);
    if (o.c.sel !== isSel) { o.c.sel = isSel; o.g.classList.toggle("sel", isSel); }
    if (o.c.prog !== isProg) { o.c.prog = isProg; o.g.classList.toggle("prog", isProg); }
    setA(o, o.rot, "transform", "rotate(" + (-rotOf(n)).toFixed(1) + ")");
    if (o.strip) {
      const s = Math.sqrt(dim);  // zwak licht blijft op de tekening zichtbaar
      const key = dim.toFixed(3) + (S.pixels[n] ? S.pixels[n].join("") : col);
      if (o.c.px !== key) {
        o.c.px = key;
        o.strip.px.forEach((r, i) => r.setAttribute("fill", dim > 0.005 ? shade(pixelColor(n, i, col), s) : "#2a2d33"));
      }
      const a = -rotOf(n), rad = a * Math.PI / 180, d = o.strip.back + 0.42;
      if (o.c.turn !== a) {
        o.c.turn = a;
        o.strip.g.setAttribute("transform", "rotate(" + a.toFixed(1) + ")");
        o.tag.setAttribute("transform", "translate(" + (Math.sin(rad) * d).toFixed(3) + " " + (-Math.cos(rad) * d).toFixed(3) + ")");
      }
    }
    if (o.beam && !st.live) {
      // Richting (bij benadering): pan 540°, tilt 270°, midden = recht naar beneden.
      const pan = (out.pan ?? FULL / 2) / FULL, tilt = (out.tilt ?? FULL / 2) / FULL;
      const ang = (rotOf(n) + (pan - 0.5) * panRange(o.f)) * Math.PI / 180;
      let len = (tilt - 0.5) * 2 * 3;
      setA(o, o.beam, "x2", (Math.sin(ang) * len).toFixed(2));
      setA(o, o.beam, "y2", (Math.cos(ang) * len).toFixed(2));
      setA(o, o.beam, "stroke", col);
      setA(o, o.beam, "opacity", Math.max(0.25, dim).toFixed(2));
    }
  }
  if (st.live) updateLight();
  renderStageSideOne();
}

/** Live licht: per lamp een bundel (driehoek) vanaf de lamp tot waar hij de vloer
 *  raakt, in zijn kleur en zo fel als de intensiteit. Bij benadering: gewone
 *  lampen schijnen schuin (40°) in hun draairichting, moving heads volgens
 *  pan/tilt; hoeken uit het profiel, of anders pan 540°, tilt 270° en een
 *  bundel van 30° (moving head 18°, of volgens zoom). */
const MAX_STRIP_BEAMS = 8;
/** Openingshoek van de bundel (graden): uit het profiel, anders een schatting. */
function beamAngle(f, out) {
  const o = f.optics || {}, [lo, hi] = o.beam || [0, 0], [z0, z1] = o.zoom || [0, 0];
  if (out.zoom !== undefined) return z0 || z1 ? z0 + (out.zoom / FULL) * (z1 - z0) : 8 + (out.zoom / FULL) * 37;
  return Math.min(120, lo && hi ? (lo + hi) / 2 : f.moving_head ? 18 : 30);
}
/** Bereik van pan en tilt in graden. */
const panRange = (f) => (f.optics && f.optics.pan) || 540;
const tiltRange = (f) => (f.optics && f.optics.tilt) || 270;
let lightBuf = new Float32Array(0);
function updateLight() {
  const deg = Math.PI / 180;
  // Een bar of strip krijgt een paar bundels naast elkaar, elk met de kleur van zijn stuk.
  const parts = (f) => (f.pixels ? Math.min(MAX_STRIP_BEAMS, f.pixels.length) : 1);
  let need = 0;
  for (const o of st.nodes.values()) need += parts(o.f);
  if (lightBuf.length < need * LIGHT_STRIDE) lightBuf = new Float32Array(need * LIGHT_STRIDE);
  let i = 0;
  for (const [n, o] of st.nodes) {
    const out = S.output[n] || {}, p = placeOf(n); if (!p) continue;
    const dim = Math.min(1, (out.dimmer ?? 0) / FULL);
    const beamDeg = beamAngle(o.f, out);
    const h = Math.max(0.5, p.height);
    let tilt = p.tilt ?? TILT_DEFAULT, ang = rotOf(n) * deg;
    if (o.f.moving_head) {
      const pan = (out.pan ?? FULL / 2) / FULL, tl = (out.tilt ?? FULL / 2) / FULL;
      tilt = (tl - 0.5) * tiltRange(o.f);
      ang = (rotOf(n) + (pan - 0.5) * panRange(o.f)) * deg;
      if (tilt < 0) { tilt = -tilt; ang += Math.PI; }  // de andere kant op
    }
    const t = Math.min(75, tilt) * deg;
    // Lengte op de vloer en breedte aan het eind (schuine afstand × bundel).
    let len = Math.max(0.6, h * Math.tan(t));
    let half = Math.max(0.15, (h / Math.cos(t)) * Math.tan(beamDeg / 2 * deg));
    // Een gewone lamp die horizontaal of omhoog schijnt raakt de vloer niet: een korte bundel.
    const up = !o.f.moving_head && tilt >= 85;
    if (up) { len = Math.max(0.6, 2.5 * Math.sin(tilt * deg)); half = 2.5 * Math.tan(beamDeg / 2 * deg); }
    const [sx, sy] = toSvg(p.x, p.y);
    const col = tileColor(n) || "#fff1c9", on = dim > 0.01 && (tilt < 85 || up) ? 0.2 + 0.8 * dim : 0;
    const count = parts(o.f), rad = rotOf(n) * deg;
    for (let j = 0; j < count; j++) {
      let x = sx, y = sy, c = col;
      if (count > 1) {
        const a = Math.floor(j * o.f.pixels.length / count), z = Math.floor((j + 1) * o.f.pixels.length / count);
        const part = o.f.pixels.slice(a, z);
        const ox = part.reduce((s, q) => s + q[0], 0) / part.length, oy = part.reduce((s, q) => s + q[1], 0) / part.length;
        x += ox * Math.cos(rad) - oy * Math.sin(rad); y -= ox * Math.sin(rad) + oy * Math.cos(rad);
        if (S.pixels[n]) c = meanColor(S.pixels[n].slice(a, z));
      }
      const [r, g, b] = hexRgb(c);
      const k = i * LIGHT_STRIDE;
      lightBuf[k] = x; lightBuf[k + 1] = y; lightBuf[k + 2] = -ang / deg; lightBuf[k + 3] = len; lightBuf[k + 4] = half;
      lightBuf[k + 5] = r; lightBuf[k + 6] = g; lightBuf[k + 7] = b;
      // Samen even fel als één lamp.
      lightBuf[k + 8] = Math.max(r, g, b) > 0.004 ? on / Math.sqrt(count) : 0;
      i++;
    }
  }
  liveLight.set(lightBuf, i);
}

/** Lampgegevens voor de 3D-weergave (zie V3_STRIDE in view3d.js). Een moving
 *  head die laag en los staat, staat op de vloer: die schijnt in het midden
 *  recht omhoog in plaats van recht naar beneden. */
let buf3d = new Float32Array(0), anim3d = 0;
/** Wat een kanaal nu doet volgens het profiel ("open", "strobe", "cw" …), of null. */
function zoneAt(zones, value) {
  const v = Math.floor((value || 0) / 256), z = (zones || []).find((x) => v >= x.from && v <= x.to);
  return z ? z.what : null;
}
/** Gobo van een lamp: [vorm, draaiing in rad, draait hij door?]. */
function gobo3d(f, out, now) {
  const c = out.gobo === undefined ? null : f.controls.find((x) => x.attr === "gobo");
  if (!c || !c.ranges.length) return [0, 0, false];
  const v = out.gobo / 257;
  let i = 0;
  c.ranges.forEach((r, j) => { if (Math.abs(r.value - v) < Math.abs(c.ranges[i].value - v)) i = j; });
  const name = c.ranges[i].name;
  if (/^(open|dicht|geen|no gobo)/i.test(name)) return [0, 0, false];
  const zone = out.gobo_rotation === undefined ? null : zoneAt(f.optics && f.optics.gobo_rotation, out.gobo_rotation);
  const spin = zone === "cw" ? -1 : zone === "ccw" ? 1 : 0;
  const angle = spin ? spin * (now / 1000) * 0.8 % (2 * Math.PI) : zone === "index" ? out.gobo_rotation / FULL * 2 * Math.PI : 0;
  return [goboShape(name, i), angle, spin !== 0];
}
function update3d() {
  const now = performance.now();
  let moving = false;
  const sel = new Set(selection()), list = fixtures().filter((f) => placeOf(f.number));
  if (buf3d.length < list.length * V3_STRIDE) buf3d = new Float32Array(list.length * V3_STRIDE);
  list.forEach((f, i) => {
    const n = f.number, p = placeOf(n), out = S.output[n] || {};
    const standing = f.moving_head && !p.on && p.height < 1.5;
    let dir;
    if (f.moving_head) {
      const pan = (out.pan ?? FULL / 2) / FULL, tilt = (out.tilt ?? FULL / 2) / FULL;
      // Ondersteboven draait pan de andere kant op.
      dir = aimDir(p.rotation + (standing ? -1 : 1) * (pan - 0.5) * panRange(f), (tilt - 0.5) * tiltRange(f));
      if (standing) dir[2] = -dir[2];
    } else dir = aimDir(p.rotation, p.tilt ?? TILT_DEFAULT);
    let dim = Math.min(1, (out.dimmer ?? 0) / FULL);
    const shutter = out.shutter === undefined ? null : zoneAt(f.optics && f.optics.shutter, out.shutter);
    if (shutter === "closed") dim = 0;
    // Rustig knipperen (2,5 keer per seconde), hoe snel de echte strobe ook gaat.
    if (shutter === "strobe" && dim > 0.01) { moving = true; if (now % 400 > 160) dim = 0; }
    const [gobo, angle, spins] = gobo3d(f, out, now);
    if (spins && dim > 0.01) moving = true;
    const kind = (f.moving_head ? V3.mover : 0) | (standing ? V3.standing : 0) | (sel.has(n) ? V3.sel : 0)
      | (p.on && (rigOf(p.on) || {}).kind !== "tower" ? V3.hung : 0);
    buf3d.set([n, p.x, p.y, p.height, ...dir, beamAngle(f, out) / 2 * Math.PI / 180,
      dim, ...hexRgb(tileColor(n) || "#fff1c9"), kind, gobo, angle], i * V3_STRIDE);
  });
  view3d.set(buf3d, list.length);
  // Knipperen en draaiende gobo's lopen door, ook als de uitvoer stilstaat.
  clearTimeout(anim3d);
  if (moving) anim3d = setTimeout(() => { if (st.v3d && currentTab === "stage" && !document.hidden) update3d(); }, 40);
}

/** "#rrggbb" (of "#rgb", "rgb(…)") naar r, g, b van 0 tot 1. */
const rgbCache = new Map();
function hexRgb(c) {
  let v = rgbCache.get(c);
  if (v) return v;
  let m = /^#([0-9a-f]{6})$/i.exec(c);
  if (m) v = [0, 2, 4].map((i) => parseInt(m[1].slice(i, i + 2), 16) / 255);
  else if ((m = /^#([0-9a-f]{3})$/i.exec(c))) v = [0, 1, 2].map((i) => parseInt(m[1][i] + m[1][i], 16) / 255);
  else if ((m = /rgba?\(([^)]+)\)/.exec(c))) v = m[1].split(",").slice(0, 3).map((x) => parseFloat(x) / 255);
  else v = [1, 0.95, 0.79];
  if (rgbCache.size > 500) rgbCache.clear();
  rgbCache.set(c, v);
  return v;
}

function setLive(on) {
  st.live = on; localStorage.setItem("sterklicht-stage-live", on ? "1" : "0");
  $("st-live").classList.toggle("on", on);
  $("stage").classList.toggle("live", on);
  $("st-quality").hidden = !on && !st.v3d;
  liveLight.setOn(on && !st.v3d);
  for (const o of st.nodes.values()) o.c = {};  // halo en bundellijn weer bijwerken
  if (st.nodes.size) updateStage();
}
liveLight.init($("stage"));
$("st-live").onclick = () => setLive(!st.live);
$("st-quality").value = liveLight.quality;
$("st-quality").onchange = (e) => { liveLight.setQuality(e.target.value); view3d.lightDirty = true; view3d.request(); };
setLive(st.live);

// --- 3D-weergave ---------------------------------------------------------------
view3d.init($("stage").parentNode);
view3d.onPick = (n, decor) => {
  if (n !== null) { cmd("toggle", { fixture: n }); return; }
  if (decor === null && selection().length) cmd("select", { fixtures: [] });
  selectDecor(decor);
};
/** Gekozen moving heads naar een punt laten wijzen (naar de programmer). */
let aimLast = new Map();
view3d.onAim = (to, done) => {
  const list = active().filter((n) => placeOf(n) && (fixture(n) || {}).moving_head);
  if (!list.length) { message(tx("Kies eerst een of meer moving heads, en tik dan waar ze heen moeten."), true); return; }
  const aims = [], far = [];
  for (const n of list) {
    const f = fixture(n), out = S.output[n] || {}, l = view3d.spots.find((s) => s.n === n); if (!l) continue;
    const pr = panRange(f), tr = tiltRange(f);
    // Tijdens slepen vanaf de vorige stand rekenen; de uitvoer loopt iets achter.
    const now = aimLast.get(n) || [((out.pan ?? FULL / 2) / FULL - 0.5) * pr, ((out.tilt ?? FULL / 2) / FULL - 0.5) * tr];
    const a = aimAt(l.c, to, placeOf(n).rotation, !!(l.kind & V3.standing), pr, tr, now);
    if (!a) { far.push(n); continue; }
    aimLast.set(n, a);
    const raw = (v, range) => Math.max(0, Math.min(FULL, Math.round((v / range + 0.5) * FULL)));
    aims.push({ fixture: n, pan: raw(a[0], pr), tilt: raw(a[1], tr) });
  }
  if (done) aimLast = new Map();
  if (aims.length) cmdThrottled("aim", "aim", { aims });
  if (far.length) message(tx`${far.length === 1 ? tx`Lamp ${far[0]} kan` : tx`Lampen ${far.join(", ")} kunnen`} daar niet heen draaien.`, true);
  else if (done) message(aims.length === 1 ? tx`Lamp ${aims[0].fixture} gericht.` : tx`${aims.length} lampen gericht.`);
};
function setAim(on) {
  view3d.aim = on; view3d.target = null; aimLast = new Map();
  $("st3d-aim").classList.toggle("on", on);
  setStageMode(st.mode);
  view3d.request();
}
$("st3d-aim").onclick = () => setAim(!view3d.aim);
view3d.onMove = (d) => cmd("decor_update", { decor: d });
document.addEventListener("visibilitychange", () => { if (st.v3d && currentTab === "stage" && !document.hidden) update3d(); });
const key3d = () => "sterklicht-stage-3d-" + screenNo;
/** Wisselen tussen het bovenaanzicht en 3D. Per scherm onthouden. */
function set3d(on) {
  st.v3d = on; localStorage.setItem(key3d(), on ? "1" : "0");
  st.placing = null;
  $("st-3d").classList.toggle("on", on);
  $("stage").parentNode.classList.toggle("in3d", on);
  $("st3d-tools").hidden = !on;
  for (const id of ["st-live", "st-mode", "st-unplaced-card"]) $(id).hidden = on;
  view3d.setOn(on);
  $("st3d-fail").hidden = !(on && view3d.failed);
  setLive(st.live);
  setStageMode(st.mode);
  if (S.show) { if (on) view3d.setStage(stageData()); buildStage(); }
}
$("st-3d").onclick = () => set3d(!st.v3d);
for (const b of document.querySelectorAll("#st3d-cams button")) b.onclick = () => view3d.preset(b.dataset.cam);
function render3dOpts() {
  $("st3d-haze").value = view3d.opts.haze;
  $("st3d-num").classList.toggle("on", view3d.opts.numbers);
}
const opt3d = (key, v) => { view3d.opts[key] = v; view3d.saveOpts(); view3d.lightDirty = true; view3d.request(); render3dOpts(); };
$("st3d-haze").oninput = (e) => opt3d("haze", Number(e.target.value));
$("st3d-num").onclick = () => opt3d("numbers", !view3d.opts.numbers);
render3dOpts();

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
  const sd = stageData(), wg = sd.wings ?? 3, au = sd.audience ?? 8;
  return [Math.max(-wg, Math.min(sd.width + wg, x)), Math.max(-au, Math.min(sd.depth + 1, y))];
};

/** Dichtstbijzijnd punt op een ophangpunt (lijnstuk of punt). */
function projectRig(r, x, y) {
  const vx = r.x2 - r.x1, vy = r.y2 - r.y1, l2 = vx * vx + vy * vy;
  if (l2 < 1e-6) return [r.x1, r.y1];
  const t = Math.max(0, Math.min(1, ((x - r.x1) * vx + (y - r.y1) * vy) / l2));
  return [r.x1 + t * vx, r.y1 + t * vy];
}
/** Klikt een plek vast op een ophangpunt in de buurt (binnen 60 cm). Geeft de
 *  nieuwe plek: op het ophangpunt (met zijn hoogte), of los. */
function attach(x, y, prev) {
  let best = null, bd = 0.6;
  for (const r of stageData().positions || []) {
    const [px, py] = projectRig(r, x, y), d = Math.hypot(px - x, py - y);
    if (d < bd) { bd = d; best = { r, x: px, y: py }; }
  }
  const p = Object.assign({ height: 5, rotation: 0 }, prev || {});
  if (!best) return { x, y, height: p.height, rotation: p.rotation, tilt: p.tilt, on: null };
  const r = best.r;
  // Net aan een ophangpunt in de zaal gehangen: naar het toneel laten wijzen.
  const rotation = !p.on && r.y1 < 0 && r.y2 < 0 && p.rotation === 0 ? 180 : p.rotation;
  return { x: Math.round(best.x * 100) / 100, y: Math.round(best.y * 100) / 100, height: r.kind === "tower" ? Math.min(p.height, r.height) : r.height, rotation, tilt: p.tilt, on: r.id };
}
function dragMove(e) {
  const d = st.drag; if (!d) return;
  const [x, y] = fromEvent(e);
  d.dx = snap(x - d.start[0]); d.dy = snap(y - d.start[1]);
  if (!d.moved && Math.abs(d.dx) < 0.25 && Math.abs(d.dy) < 0.25) return;
  d.moved = true;
  for (const it of d.items) {
    const [nx, ny] = clampPlace(snap(it.p.x + d.dx), snap(it.p.y + d.dy));
    it.to = attach(nx, ny, it.p);
    const [sx, sy] = toSvg(it.to.x, it.to.y);
    it.g.setAttribute("transform", "translate(" + sx + " " + sy + ")");
  }
}
function dragEnd() {
  const d = st.drag; st.drag = null;
  if (!d) return;
  d.g.removeEventListener("pointermove", dragMove);
  if (d.moved) {
    cmd("place_many", { places: d.items.map((it) => ({ fixture: it.n, place: it.to })) });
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

// --- Ophangpunten (stand Ophangpunten) ---------------------------------------------
function rigDown(e, id, g) {
  if (st.mode !== "rig") return;
  e.stopPropagation();
  const r = rigOf(id); if (!r) return;
  g.setPointerCapture(e.pointerId);
  const start = fromEvent(e);
  let moved = false, dx = 0, dy = 0;
  const move = (ev) => {
    const [x, y] = fromEvent(ev);
    dx = snap(x - start[0]); dy = snap(y - start[1]);
    if (!moved && Math.abs(dx) < 0.25 && Math.abs(dy) < 0.25) return;
    moved = true;
    g.setAttribute("transform", "translate(" + dx + " " + (-dy) + ")");
  };
  const up = () => {
    g.removeEventListener("pointermove", move);
    if (moved) {
      const [x1, y1] = clampPlace(r.x1 + dx, r.y1 + dy), [x2, y2] = clampPlace(r.x2 + dx, r.y2 + dy);
      cmd("rig_update", { position: Object.assign({}, r, { x1, y1, x2, y2 }) });
    }
    st.rigSel = id; renderRigCard(); buildStage();
  };
  g.addEventListener("pointermove", move);
  g.addEventListener("pointerup", up, { once: true });
  g.addEventListener("pointercancel", up, { once: true });
}

// --- Decor (stand Decor, en in 3D) ---------------------------------------------------
const decorOf = (id) => (stageData().decor || []).find((d) => d.id === id);
/** Decorstuk kiezen (null = geen). */
function selectDecor(id) {
  st.decorSel = id;
  view3d.decorSel = id; view3d.lightDirty = true; view3d.request();
  renderDecorCard();
  for (const g of document.querySelectorAll("#stage .decor")) g.classList.toggle("sel", Number(g.dataset.id) === id);
}
function decorDown(e, id, g) {
  if (st.mode !== "decor") return;
  e.stopPropagation();
  const d = decorOf(id); if (!d) return;
  g.setPointerCapture(e.pointerId);
  const start = fromEvent(e);
  let to = null;
  const move = (ev) => {
    const [x, y] = fromEvent(ev), dx = x - start[0], dy = y - start[1];
    if (!to && Math.hypot(dx, dy) < 0.15) return;
    const r1 = (v) => Math.round(v * 10) / 10;
    to = clampPlace(r1(d.x + dx), r1(d.y + dy));
    g.setAttribute("transform", "translate(" + (to[0] - d.x) + " " + (d.y - to[1]) + ")");
  };
  const up = (ev) => {
    g.removeEventListener("pointermove", move);
    if (to && ev.type === "pointerup") cmd("decor_update", { decor: Object.assign({}, d, { x: to[0], y: to[1] }) });
    else g.removeAttribute("transform");
    selectDecor(id);
  };
  g.addEventListener("pointermove", move);
  g.addEventListener("pointerup", up, { once: true });
  g.addEventListener("pointercancel", up, { once: true });
}
const DECOR_NEW = {
  block: { base: tx("Praktikabel"), width: 2, depth: 1, height: 0.4, color: "#8a7f72" },
  wall: { base: tx("Wand"), kind: "block", width: 3, depth: 0.1, height: 3, color: "#b9b2a4" },
  column: { base: tx("Zuil"), width: 0.5, depth: 0.5, height: 2.5, color: "#c8c4ba" },
  person: { base: tx("Poppetje"), width: 0.5, depth: 0.4, height: 1.75, color: "#8d8f99" },
};
const DECOR_FIELDS = [["dc-x", "x"], ["dc-y", "y"], ["dc-z", "z"], ["dc-w", "width"], ["dc-d", "depth"], ["dc-h", "height"], ["dc-rot", "rotation"]];
let decorWant = null;  // naam van een net toegevoegd stuk: kiezen zodra het er is
function addDecor(kind) {
  const { base, ...rest } = DECOR_NEW[kind], sd = stageData(), names = new Set((sd.decor || []).map((d) => d.name));
  let i = 1; while (names.has(base + " " + i)) i++;
  decorWant = base + " " + i;
  // Midden op het toneel; elk volgend stuk een stukje ernaast.
  const step = (sd.decor || []).length % 5 - 2;
  cmd("decor_add", { decor: Object.assign({ kind, name: decorWant, x: sd.width / 2 + step, y: Math.min(3, sd.depth / 2), z: 0, rotation: 0 }, rest) });
}
for (const b of document.querySelectorAll("#dc-add button")) b.onclick = () => addDecor(b.dataset.kind);
function renderDecorCard() {
  if (decorWant) {
    const d = (stageData().decor || []).find((x) => x.name === decorWant);
    if (d) { decorWant = null; selectDecor(d.id); return; }
  }
  const d = decorOf(st.decorSel);
  if (!d && st.decorSel !== null) { selectDecor(null); return; }
  $("dc-card").hidden = !(st.v3d || st.mode === "decor");
  $("dc-one").hidden = !d;
  if (!d) return;
  $("dc-title").textContent = d.name;
  const set = (id, v) => { if (document.activeElement !== $(id)) $(id).value = v; };
  set("dc-name", d.name); set("dc-color", d.color);
  for (const [id, key] of DECOR_FIELDS) set(id, Math.round(d[key] * 100) / 100);
  $("dc-size").hidden = d.kind === "person";
}
const saveDecor = () => {
  const d = decorOf(st.decorSel); if (!d) return;
  const v = { name: $("dc-name").value, color: $("dc-color").value };
  for (const [id, key] of DECOR_FIELDS) v[key] = $(id).value === "" ? d[key] : Number($(id).value);
  cmd("decor_update", { decor: Object.assign({}, d, v) });
};
for (const id of ["dc-name", "dc-color", ...DECOR_FIELDS.map((f) => f[0])]) $(id).onchange = saveDecor;
$("dc-del").onclick = () => { if (st.decorSel !== null) cmd("decor_remove", { id: st.decorSel }); };

function renderRigCard() {
  const r = st.mode === "rig" ? rigOf(st.rigSel) : null;
  $("st-rigcard").hidden = st.mode !== "rig" || st.v3d;
  $("st-rigone").hidden = !r;
  if (!r) return;
  $("st-rig-title").textContent = RIG_KIND[r.kind] + " · " + r.name;
  const set = (id, v) => { if (document.activeElement !== $(id)) $(id).value = Math.round(v * 100) / 100; };
  if (document.activeElement !== $("st-rig-name")) $("st-rig-name").value = r.name;
  set("st-rig-h", r.height); set("st-rig-x1", r.x1); set("st-rig-y1", r.y1); set("st-rig-x2", r.x2); set("st-rig-y2", r.y2);
  for (const e of document.querySelectorAll(".rig-end")) e.hidden = r.kind === "tower";
  $("st-rig-hlabel").firstChild.textContent = r.kind === "tower" ? tx("Hoogte toren (m) ") : tx("Hoogte (m) ");
  const n = Object.values(stageData().places).filter((p) => p.on === r.id).length;
  $("st-rig-count").textContent = n ? tx`${n + (n === 1 ? tx(" lamp hangt") : tx(" lampen hangen"))} hieraan en schuiven mee.` : tx("Er hangt nog niets aan.");
}
const saveRig = () => {
  const r = rigOf(st.rigSel); if (!r) return;
  const num = (id) => Number($(id).value);
  cmd("rig_update", { position: Object.assign({}, r, { name: $("st-rig-name").value, height: num("st-rig-h"),
    x1: num("st-rig-x1"), y1: num("st-rig-y1"), x2: r.kind === "tower" ? num("st-rig-x1") : num("st-rig-x2"), y2: r.kind === "tower" ? num("st-rig-y1") : num("st-rig-y2") }) });
};
for (const id of ["st-rig-name", "st-rig-h", "st-rig-x1", "st-rig-y1", "st-rig-x2", "st-rig-y2"]) $(id).onchange = saveRig;
$("st-rig-del").onclick = async () => {
  const r = rigOf(st.rigSel); if (!r) return;
  if (await ask(tx`${r.name} verwijderen?`, [{ text: tx("Lampen die eraan hangen blijven op hun plek staan, maar hangen dan los.") }], tx("Verwijderen"))) {
    cmd("rig_remove", { id: r.id }); st.rigSel = null;
  }
};
function nextName(base) {
  const names = new Set((stageData().positions || []).map((r) => r.name));
  for (let i = 1; ; i++) if (!names.has(base + " " + i)) return base + " " + i;
}
const addRig = (r) => cmd("rig_add", { position: Object.assign({ id: 0 }, r) });
$("st-add-bar").onclick = () => { const sd = stageData(); addRig({ name: nextName(tx("Trek")), kind: "bar", x1: 0, y1: snap(sd.depth / 2), x2: sd.width, y2: snap(sd.depth / 2), height: 7 }); };
$("st-add-foh").onclick = () => { const sd = stageData(); addRig({ name: nextName(tx("Zaalbrug")), kind: "bar", x1: 0, y1: -Math.min(4, sd.audience ?? 8), x2: sd.width, y2: -Math.min(4, sd.audience ?? 8), height: 7 }); };
$("st-add-bridge").onclick = () => { const sd = stageData(), x = -Math.min(1, sd.wings ?? 3); addRig({ name: nextName(tx("Zijbrug")), kind: "bridge", x1: x, y1: 0.5, x2: x, y2: sd.depth - 0.5, height: 6 }); };
$("st-add-tower").onclick = () => { const sd = stageData(); addRig({ name: nextName(tx("Toren")), kind: "tower", x1: -Math.min(1, sd.wings ?? 3), y1: 1, x2: 0, y2: 0, height: 4 }); };
// Een gangbare indeling om mee te beginnen.
$("st-add-std").onclick = () => {
  const sd = stageData(), w = sd.width, d = sd.depth, wg = Math.min(1, sd.wings ?? 3), au = sd.audience ?? 8;
  const list = [
    { name: tx("Zaalbrug"), kind: "bar", x1: 0, y1: -Math.min(5, au), x2: w, y2: -Math.min(5, au), height: 7 },
    { name: tx("Portaalbrug"), kind: "bar", x1: 0, y1: 0.5, x2: w, y2: 0.5, height: 6 },
    { name: tx("Trek 1"), kind: "bar", x1: 0, y1: snap(d * 0.35), x2: w, y2: snap(d * 0.35), height: 7 },
    { name: tx("Trek 2"), kind: "bar", x1: 0, y1: snap(d * 0.7), x2: w, y2: snap(d * 0.7), height: 7 },
    { name: tx("Toren L1"), kind: "tower", x1: -wg, y1: snap(d * 0.3), height: 4 }, { name: tx("Toren L2"), kind: "tower", x1: -wg, y1: snap(d * 0.65), height: 4 },
    { name: tx("Toren R1"), kind: "tower", x1: w + wg, y1: snap(d * 0.3), height: 4 }, { name: tx("Toren R2"), kind: "tower", x1: w + wg, y1: snap(d * 0.65), height: 4 },
  ];
  for (const r of list) addRig(Object.assign({ x2: r.x1, y2: r.y1 }, r));
};

/** Lampen in rijen neerzetten vanaf (x, y), een meter uit elkaar; past het niet, dan een rij erachter. */
function rowPlaces(list, x0, y0) {
  const sd = stageData();
  const per = Math.max(1, Math.floor(sd.width + (sd.wings ?? 3) - x0) + 1);
  return list.map((n, i) => {
    const [x, y] = clampPlace(snap(x0 + (i % per)), snap(y0 + Math.floor(i / per)));
    return { fixture: n, place: attach(x, y) };
  });
}

// Selectiekader slepen over een leeg stuk toneel (stand Selecteren), of een lamp neerzetten.
let band = null;
$("stage").addEventListener("pointerdown", (e) => {
  const [x, y] = fromEvent(e);
  if (st.mode === "rig") { if (st.rigSel != null) { st.rigSel = null; renderRigCard(); buildStage(); } return; }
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
  $("stage").classList.toggle("rigmode", m === "rig");
  $("stage").classList.toggle("decormode", m === "decor");
  renderRigCard(); renderDecorCard();
  $("st-hint").textContent = st.v3d && view3d.aim
    ? tx("Kies moving heads (tik ze aan of kies een groep) en tik waar ze heen moeten schijnen. Sleep het gele kruis om bij te sturen.")
    : st.v3d
    ? tx("Slepen = rondkijken, rechts of twee vingers = schuiven, wiel of knijpen = zoomen. Tik een lamp of decorstuk aan; gekozen decor kun je slepen.")
    : m === "decor"
    ? tx("Voeg rechts blokken, wanden, zuilen en poppetjes toe en sleep ze naar hun plek. In 3D vangen ze licht en geven ze schaduw.")
    : m === "rig"
    ? tx("Voeg trekken, bruggen en torens toe en sleep ze naar hun plek. Lampen die je er later op sleept, klikken eraan vast.")
    : m === "select"
    ? tx("Tik een lamp aan om hem te (de)selecteren, of sleep een kader om meerdere te kiezen.")
    : tx("Sleep lampen naar hun plek (stapjes van 25 cm). Sleep je een geselecteerde lamp, dan gaat de hele selectie mee.");
}
for (const b of document.querySelectorAll("#st-mode button")) b.onclick = () => setStageMode(b.dataset.mode);
setStageMode(st.mode);
if (localStorage.getItem(key3d()) === "1") set3d(true);

// --- Zijkant ----------------------------------------------------------------------
const unplacedSelection = () => selection().filter((n) => fixture(n) && !placeOf(n));

function renderStageSide() {
  if (!S.show) return;
  const sd = stageData();
  if (document.activeElement !== $("st-w")) $("st-w").value = sd.width;
  if (document.activeElement !== $("st-d")) $("st-d").value = sd.depth;
  if (document.activeElement !== $("st-au")) $("st-au").value = sd.audience ?? 8;
  if (document.activeElement !== $("st-wg")) $("st-wg").value = sd.wings ?? 3;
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
  $("st-place-sel").textContent = selUn.size ? tx`Selectie plaatsen (${selUn.size})` : tx("Selectie plaatsen");
  $("st-unplaced-hint").textContent = !fixtures().length ? tx("Nog niets gepatcht.")
    : !un.length ? tx("Alle lampen staan op het toneel.")
    : st.placing === "sel" ? tx("Tik nu op het toneel waar de eerste lamp komt; de rest komt ernaast, een meter uit elkaar.")
    : st.placing !== null ? tx`Tik nu op het toneel waar lamp ${st.placing} hangt.`
    : tx("Tik een lamp aan en daarna op het toneel. Of selecteer er meer (bijv. een groep) en kies Selectie plaatsen.");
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
  const show = (st.mode === "move" || st.v3d) && sel.length > 0;
  $("st-one").hidden = !show;
  if (!show) return;
  const p = placeOf(sel[0]), f = fixture(sel[0]);
  $("st-one-title").textContent = sel.length > 1 ? tx`${sel.length} lampen` : tx`Lamp ${sel[0]}${f && f.label ? " · " + f.label : ""}`;
  const ons = [...new Set(sel.map((n) => placeOf(n).on).map((id) => (id ? (rigOf(id) || {}).name : null)))];
  $("st-one-on").textContent = ons.length === 1 ? (ons[0] ? tx`Hangt aan ${ons[0]}.` : tx("Hangt los (niet aan een ophangpunt).")) : tx("Hangen aan verschillende ophangpunten.");
  $("st-align").hidden = sel.length < 2;
  $("st-unplace").textContent = sel.length > 1 ? tx`Van het toneel halen (${sel.length})` : tx("Van het toneel halen");
  if (document.activeElement !== $("st-height")) $("st-height").value = p.height;
  if (document.activeElement !== $("st-rot")) $("st-rot").value = Math.round(p.rotation);
  // Moving heads kantelen met hun eigen tilt.
  const fixed = sel.filter((n) => !(fixture(n) || {}).moving_head);
  $("st-tilt-row").hidden = !fixed.length;
  if (fixed.length && document.activeElement !== $("st-tilt")) $("st-tilt").value = Math.round(placeOf(fixed[0]).tilt ?? TILT_DEFAULT);
  $("st-one").dataset.n = sel.join(",");
}
const oneList = () => ($("st-one").dataset.n || "").split(",").filter(Boolean).map(Number).filter((n) => placeOf(n));
const placeAll = (fn) => {
  const list = oneList(); if (!list.length) return;
  cmd("place_many", { places: list.map((n, i) => ({ fixture: n, place: Object.assign({}, placeOf(n), fn(placeOf(n), i, list)) })) });
};
$("st-height").onchange = () => placeAll(() => ({ height: Number($("st-height").value) || 0 }));
$("st-rot").onchange = () => placeAll(() => ({ rotation: Number($("st-rot").value) || 0 }));
$("st-tilt").onchange = () => {
  const v = $("st-tilt").value === "" ? null : Number($("st-tilt").value);
  placeAll((p, i, list) => ((fixture(list[i]) || {}).moving_head ? {} : { tilt: v }));
};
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
$("st-size").onclick = () => cmd("stage_size", { width: Number($("st-w").value), depth: Number($("st-d").value),
  audience: Number($("st-au").value), wings: Number($("st-wg").value) });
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

on("showdata", () => { if (currentTab === "stage") { buildStage(); renderRigCard(); renderDecorCard(); } else st.built = null; });
on("tab", (t) => { if (t === "stage") { buildStage(); renderDecorCard(); } });
on("programmer", () => {
  if (currentTab !== "stage") return;
  updateStage();
  if (st.placing === "sel" && !unplacedSelection().length) st.placing = null;
  renderStageSide();
});
on("output", () => { if (currentTab === "stage" && !st.drag && !st.rot) updateStage(); });
