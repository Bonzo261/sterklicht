"use strict";
// 3D-weergave van het toneel: de zaal, de ophangpunten, de lampen, hun bundels
// en de lichtvlekken op de vloer en het achterdoek. Rechtstreeks via WebGL,
// zonder extra bibliotheek.
//
// Meters, zoals op het tabblad Toneel: x van links naar rechts (gezien vanuit
// de zaal), y van de voorrand (0) naar achteren, z omhoog.
//
// - De lichtvlekken komen eerst op twee "lichtkaarten" (vloer en achterdoek),
//   die alleen veranderen als er een lamp verandert. Rondkijken is daardoor
//   ook met veel lampen licht werk.
// - Lampen die een poosje niets doen, staan op een eigen lichtkaart. Loopt er
//   een effect op een paar lampen, dan worden alleen die opnieuw getekend.
// - Er wordt alleen getekend als er iets veranderd is.
// - Decor en poppetjes vangen licht en geven schaduw: per punt op een lichtkaart
//   wordt gekeken of er iets tussen dat punt en de lamp staat.
// - Het is een benadering: licht weerkaatst niet, en gobo's zijn standaardvormen.

/** Per lamp: nummer, x, y, hoogte, richting (3), halve bundelhoek (rad),
 *  sterkte (0–1), r, g, b, soort, gobo (0 = geen, anders een vorm uit
 *  V3_GOBOS) en draaiing van de gobo (rad). Soort is een som van bits (1 = moving head, 2 = staat op de vloer,
 *  4 = hangt aan een ophangpunt, 8 = geselecteerd). */
const V3_STRIDE = 15;
const V3 = { mover: 1, standing: 2, hung: 4, sel: 8 };
/** Bundels boven dit aantal lampen met minder hoeken tekenen. */
const V3_MANY = 120;

const v3add = (a, b, k = 1) => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k];
const v3dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const v3cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const v3norm = (a) => { const l = Math.hypot(a[0], a[1], a[2]) || 1; return [a[0] / l, a[1] / l, a[2] / l]; };
/** Twee richtingen haaks op `d`. */
function v3basis(d) {
  const u = v3norm(v3cross(d, Math.abs(d[2]) > 0.95 ? [0, 1, 0] : [0, 0, 1]));
  return [u, v3cross(u, d)];
}

/** Richting waarin een lamp schijnt. `rot` en `tilt` in graden: rot 0 = naar het
 *  publiek; tilt 0 = recht naar beneden, 90 = horizontaal, 180 = omhoog. */
function aimDir(rot, tilt) {
  const a = rot * Math.PI / 180, t = tilt * Math.PI / 180;
  return [Math.sin(a) * Math.sin(t), -Math.cos(a) * Math.sin(t), -Math.cos(t)];
}

/** Pan en tilt (graden vanaf het midden) waarmee een moving head op `p` naar
 *  punt `to` schijnt: het omgekeerde van aimDir. Er zijn meer standen mogelijk
 *  (een slag verder, of achterstevoren); dit is die met de kleinste beweging
 *  vanaf `now` = [pan, tilt] die binnen het bereik valt, of null. */
function aimAt(p, to, rot, standing, panRange, tiltRange, now) {
  const d = v3norm(v3add(to, p, -1)), deg = 180 / Math.PI;
  const t = Math.acos(Math.max(-1, Math.min(1, standing ? d[2] : -d[2]))) * deg;
  // Recht onder (of boven) de lamp maakt pan niet uit: laten staan.
  const turn = Math.atan2(d[0], -d[1]) * deg - rot;
  const pan0 = t < 0.05 ? now[0] : standing ? -turn : turn;
  let best = null, cost = Infinity;
  for (const [pb, tl] of [[pan0, t], [pan0 + 180, -t]]) {
    if (Math.abs(tl) > tiltRange / 2) continue;
    for (let k = -4; k <= 4; k++) {
      const pan = pb + k * 360;
      if (Math.abs(pan) > panRange / 2 + 1e-6) continue;
      const c = Math.max(Math.abs(pan - now[0]), Math.abs(tl - now[1]));
      if (c < cost) { cost = c; best = [pan, tl]; }
    }
  }
  return best;
}

const V3_SHADERS = {
  // Lichtvlek van één lamp op een vlak (naar de lichtkaart).
  // Per stuk in de weg drie vec4's: midden + soort, halve maten, cos/sin.
  spot: [`attribute vec2 uv; attribute vec3 pos; varying vec3 vP;
    void main() { vP = pos; gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0); }`,
  `precision highp float; varying vec3 vP;
    uniform vec3 normal, lamp, dir, side, up, col; uniform vec3 cone; uniform vec2 gobo;
    uniform sampler2D gobos; uniform int count; uniform vec4 prims[MAXP * 3];
    bool blocked(vec3 p, vec3 d, vec4 a, vec4 b, vec4 c) {
      vec3 q = p - a.xyz;
      q = vec3(c.x * q.x + c.y * q.y, -c.y * q.x + c.x * q.y, q.z) / b.xyz;
      vec3 e = vec3(c.x * d.x + c.y * d.y, -c.y * d.x + c.x * d.y, d.z) / b.xyz;
      e += vec3(equal(e, vec3(0.0))) * 1e-6;
      vec3 t1 = (-1.0 - q) / e, t2 = (1.0 - q) / e, lo = min(t1, t2), hi = max(t1, t2);
      float t0 = max(lo.z, 0.0), t9 = min(hi.z, 1.0);
      if (a.w < 0.5) { t0 = max(t0, max(lo.x, lo.y)); t9 = min(t9, min(hi.x, hi.y)); }
      else {
        float A = dot(e.xy, e.xy), B = dot(q.xy, e.xy), D = B * B - A * (dot(q.xy, q.xy) - 1.0);
        if (D <= 0.0) return false;
        D = sqrt(D); t0 = max(t0, (-B - D) / A); t9 = min(t9, (-B + D) / A);
      }
      return t0 < t9;
    }
    void main() {
      vec3 d = vP - lamp; float r2 = dot(d, d); d /= sqrt(max(r2, 0.0001));
      float c = dot(d, dir), edge = smoothstep(cone.x, cone.y, c);
      if (edge <= 0.0) discard;
      vec3 from = vP + normal * 0.02, to = lamp - from;
      for (int i = 0; i < MAXP; i++) {
        if (i >= count) break;
        if (blocked(from, to, prims[i * 3], prims[i * 3 + 1], prims[i * 3 + 2])) discard;
      }
      if (gobo.x > 0.5) {
        vec2 g = vec2(dot(d, side), dot(d, up)) / (c * cone.z);
        float cs = cos(gobo.y), sn = sin(gobo.y);
        g = vec2(cs * g.x - sn * g.y, sn * g.x + cs * g.y) * 0.46 + 0.5;
        float cel = gobo.x - 1.0;
        edge *= texture2D(gobos, (vec2(mod(cel, 4.0), floor(cel / 4.0)) + clamp(g, 0.01, 0.99)) / 4.0).r;
      }
      float face = 0.35 + 0.65 * max(0.0, -dot(d, normal));
      gl_FragColor = vec4(col * edge * face * min(1.3, 60.0 / (r2 + 12.0)), 1.0);
    }`],
  // Vloer, achterdoek en decor: kleur in het donker plus de lichtkaart keer de eigen kleur.
  plane: [`attribute vec3 pos; attribute vec2 uv; attribute vec3 amb; attribute vec3 alb; uniform mat4 mvp;
    varying vec2 vU; varying vec3 vM; varying vec3 vA;
    void main() { vU = uv; vM = amb; vA = alb; gl_Position = mvp * vec4(pos, 1.0); }`,
  `precision mediump float; varying vec2 vU; varying vec3 vM; varying vec3 vA; uniform sampler2D map;
    void main() { gl_FragColor = vec4(vM + texture2D(map, vU).rgb * vA, 1.0); }`],
  // Vaste dingen met een kleur per hoekpunt.
  solid: [`attribute vec3 pos; attribute vec3 col; uniform mat4 mvp; varying vec3 vC;
    void main() { vC = col; gl_Position = mvp * vec4(pos, 1.0); }`,
  `precision mediump float; varying vec3 vC; void main() { gl_FragColor = vec4(vC, 1.0); }`],
  // Bundel in de haze: zacht aan de randen, zwakker verder weg.
  beam: [`attribute vec3 pos; attribute vec3 nor; attribute vec3 col; attribute float dist; uniform mat4 mvp; uniform vec3 eye;
    varying vec3 vN; varying vec3 vV; varying vec3 vC; varying float vS;
    void main() { vN = nor; vV = eye - pos; vC = col; vS = dist; gl_Position = mvp * vec4(pos, 1.0); }`,
  `precision highp float; varying vec3 vN; varying vec3 vV; varying vec3 vC; varying float vS; uniform float haze;
    void main() {
      float f = abs(dot(normalize(vN), normalize(vV)));
      float a = haze * f * f / (1.0 + vS * vS * 0.03);
      float ruis = fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) - 0.5;
      gl_FragColor = vec4(max(vec3(0.0), vC * a + ruis / 255.0), 1.0);
    }`],
};

/** Poppetje van 1,75 m: [hoogte, straal] van voeten tot kruin. */
const V3_PERSON = [[0, 0.13], [0.5, 0.15], [0.95, 0.18], [1.25, 0.21], [1.42, 0.2], [1.5, 0.07], [1.54, 0.08], [1.63, 0.115], [1.71, 0.085], [1.75, 0.005]];

/** Gobovormen: woorden in de naam van de gobo, en hoe je hem tekent op een
 *  cirkel met straal 1 (wit = licht). Een gobo zonder bekende naam krijgt een
 *  vorm op volgorde. */
const V3_GOBOS = [
  [/dot|bubble|circle|sprinkle|drop|punt|stip|cirkel/i, (g) => { for (const [x, y, r] of [[0, 0, 0.2], ...Array.from({ length: 6 }, (_, i) => [0.58 * Math.cos(i * Math.PI / 3), 0.58 * Math.sin(i * Math.PI / 3), 0.19])]) disc(g, x, y, r); }],
  [/star|ster|sparkl/i, (g) => { for (const [x, y, r] of [[0, 0, 0.42], [0.62, 0.3, 0.22], [-0.55, 0.45, 0.24], [-0.5, -0.5, 0.26], [0.42, -0.6, 0.24]]) star(g, x, y, r, 5, 0.42); }],
  [/leaves|leaf|shatter|shred|organic|splash|glass|cloud|blob|break|blad/i, (g) => {
    // Vaste "toevallige" vlekken, zodat het patroon altijd gelijk is.
    let s = 7; const rnd = () => (s = (s * 16807) % 2147483647) / 2147483647;
    for (let i = 0; i < 34; i++) { const a = rnd() * 6.283, r = Math.sqrt(rnd()) * 0.9; g.save(); g.translate(r * Math.cos(a), r * Math.sin(a)); g.rotate(rnd() * 6.283); g.beginPath(); g.ellipse(0, 0, 0.09 + rnd() * 0.12, 0.04 + rnd() * 0.05, 0, 0, 7); g.fill(); g.restore(); }
  }],
  [/line|bar|slice|strip|lijn|balk/i, (g) => { for (let i = -2; i <= 2; i++) g.fillRect(-1, i * 0.38 - 0.09, 2, 0.18); }],
  [/triang|cone|kite|driehoek/i, (g) => { star(g, 0, 0, 0.9, 3, 0.5); g.globalCompositeOperation = "destination-out"; star(g, 0, 0, 0.5, 3, 0.5); g.globalCompositeOperation = "source-over"; }],
  [/swirl|spiral|hypno|hurricane|twist|wave|spiraal/i, (g) => { g.lineWidth = 0.16; for (let k = 0; k < 3; k++) { g.beginPath(); for (let t = 0.1; t <= 1; t += 0.04) g.lineTo(t * Math.cos(t * 4 + k * 2.094), t * Math.sin(t * 4 + k * 2.094)); g.stroke(); } }],
  [/square|diamond|chess|cross|pattern|vierkant|ruit/i, (g) => { for (let i = -2; i <= 2; i++) for (let j = -2; j <= 2; j++) if ((i + j) % 2 === 0) g.fillRect(i * 0.34 - 0.15, j * 0.34 - 0.15, 0.3, 0.3); }],
  [/flower|ray|sun|fan|bloem|zon/i, (g) => { disc(g, 0, 0, 0.18); for (let i = 0; i < 8; i++) { g.save(); g.rotate(i * Math.PI / 4); g.beginPath(); g.ellipse(0.58, 0, 0.32, 0.13, 0, 0, 7); g.fill(); g.restore(); } }],
  [/donut|tunnel|ring|eclipse/i, (g) => { g.lineWidth = 0.16; for (const r of [0.35, 0.75]) { g.beginPath(); g.arc(0, 0, r, 0, 7); g.stroke(); } }],
];
function disc(g, x, y, r) { g.beginPath(); g.arc(x, y, r, 0, 7); g.fill(); }
function star(g, x, y, r, n, inner) {
  g.beginPath();
  for (let i = 0; i < n * 2; i++) { const a = i * Math.PI / n - Math.PI / 2, q = i % 2 ? r * inner : r; g.lineTo(x + q * Math.cos(a), y + q * Math.sin(a)); }
  g.closePath(); g.fill();
}
/** Vorm (1…) voor een gobo met deze naam op plek `i` van het wiel. */
function goboShape(name, i) {
  if (/^gobo \d+$/i.test(name)) return 1 + (i + V3_GOBOS.length - 1) % V3_GOBOS.length;
  const k = V3_GOBOS.findIndex(([re]) => re.test(name));
  return 1 + (k >= 0 ? k : i % V3_GOBOS.length);
}
const V3_CELL = 128;
let goboPixels = null;
/** Alle vormen op één plaatje van 4 × 4 vakken; ook als pixels voor de bundels. */
function goboSheet() {
  const c = document.createElement("canvas"); c.width = c.height = V3_CELL * 4;
  const g = c.getContext("2d", { willReadFrequently: true });
  g.fillStyle = "#000"; g.fillRect(0, 0, c.width, c.height);
  V3_GOBOS.forEach(([, draw], i) => {
    // Eerst op een los vel, zodat uitsnijden het zwart niet raakt.
    const l = document.createElement("canvas"); l.width = l.height = V3_CELL;
    const q = l.getContext("2d");
    q.translate(V3_CELL / 2, V3_CELL / 2); q.scale(V3_CELL * 0.46, V3_CELL * 0.46);
    q.beginPath(); q.arc(0, 0, 1, 0, 7); q.clip();
    q.fillStyle = q.strokeStyle = "#fff"; draw(q);
    g.drawImage(l, (i % 4) * V3_CELL, Math.floor(i / 4) * V3_CELL);
  });
  goboPixels = g.getImageData(0, 0, c.width, c.height).data;
  return c;
}
/** Hoeveel licht een gobo aan de rand doorlaat onder hoek `a` (0–1). */
function goboAt(shape, a) {
  let sum = 0;
  for (const r of [0.55, 0.8]) {
    const x = Math.round((0.5 + 0.46 * r * Math.cos(a)) * V3_CELL) + ((shape - 1) % 4) * V3_CELL;
    const y = Math.round((0.5 + 0.46 * r * Math.sin(a)) * V3_CELL) + Math.floor((shape - 1) / 4) * V3_CELL;
    sum += goboPixels[(y * V3_CELL * 4 + x) * 4] / 510;
  }
  return sum;
}

// --- Dingen die licht tegenhouden ---------------------------------------------------
/** Een decorstuk als eenvoudige vormen: { c: midden, h: halve maten, cs, sn, round }. */
function decorPrims(d) {
  const a = d.rotation * Math.PI / 180, cs = Math.cos(a), sn = Math.sin(a);
  if (d.kind === "person") {
    const k = d.height / 1.75;
    const part = (z0, z1, r, w) => ({ c: [d.x, d.y, d.z + (z0 + z1) / 2 * k], h: [r * w * k, r * k, (z1 - z0) / 2 * k], cs, sn, round: true, id: d.id });
    return [part(0, 1.48, 0.17, 1.25), part(1.48, 1.75, 0.1, 1)];
  }
  // Een zuil is een veelhoek: de vorm net daarbinnen, zodat hij zichzelf niet beschaduwt.
  const k = d.kind === "column" ? Math.cos(Math.PI / V3_COL) * 0.995 : 1;
  return [{ c: [d.x, d.y, d.z + d.height / 2], h: [d.width / 2 * k, d.depth / 2 * k, d.height / 2], cs, sn, round: d.kind === "column", id: d.id }];
}
const V3_COL = 20;
/** Waar een straal (p + t·d) een vorm raakt: de kleinste t > 0, of Infinity. */
function primHit(pr, p, d) {
  const x = p[0] - pr.c[0], y = p[1] - pr.c[1], [hx, hy, hz] = pr.h;
  const q = [(pr.cs * x + pr.sn * y) / hx, (-pr.sn * x + pr.cs * y) / hy, (p[2] - pr.c[2]) / hz];
  const e = [(pr.cs * d[0] + pr.sn * d[1]) / hx, (-pr.sn * d[0] + pr.cs * d[1]) / hy, d[2] / hz].map((v) => v || 1e-9);
  let lo = 0, hi = Infinity;
  for (const i of pr.round ? [2] : [0, 1, 2]) {
    const a = (-1 - q[i]) / e[i], b = (1 - q[i]) / e[i];
    lo = Math.max(lo, Math.min(a, b)); hi = Math.min(hi, Math.max(a, b));
  }
  if (pr.round) {
    const A = e[0] * e[0] + e[1] * e[1], B = q[0] * e[0] + q[1] * e[1], D = B * B - A * (q[0] * q[0] + q[1] * q[1] - 1);
    if (D <= 0) return Infinity;
    lo = Math.max(lo, (-B - Math.sqrt(D)) / A); hi = Math.min(hi, (-B + Math.sqrt(D)) / A);
  }
  return lo < hi ? lo : Infinity;
}
/** Valt een bol om deze vorm (deels) in de bundel van de lamp? */
function inCone(l, c, r) {
  const d = v3add(c, l.lens, -1), dist = Math.hypot(...d);
  if (dist <= r) return true;
  return Math.acos(Math.max(-1, Math.min(1, v3dot(d, l.dir) / dist))) - Math.asin(r / dist) < l.half * 1.1;
}

const view3d = {
  wrap: null, canvas: null, over: null, gl: null, soft: false, failed: false,
  on: false, stage: null, items: new Float32Array(0), count: 0,
  cam: null, opts: { haze: 50, numbers: true },
  /** Tik op een lamp (nummer), decorstuk (id) of niets; en een decorstuk versleept. */
  onPick: null, onMove: null,
  /** Stand Richten: `onAim(punt, klaar)` bij tikken of slepen; `target` = laatste punt. */
  aim: false, onAim: null, target: null, decorSel: null, decor: [], prims: [], maxPrims: 24,
  /** Vormen die blijven staan zolang er niets aan verandert. */
  rigs: { stage: null, data: null }, bodies: new Map(),
  lightDirty: true, timer: null, raf: 0, last: 0, frames: 0, mvp: null, spots: [],

  // --- Opzetten -----------------------------------------------------------------
  init(wrap) {
    this.wrap = wrap;
    try { Object.assign(this.opts, JSON.parse(localStorage.getItem("sterklicht-3d") || "{}")); } catch { /* standaard */ }
    new ResizeObserver(() => this.request()).observe(wrap);
  },
  saveOpts() { localStorage.setItem("sterklicht-3d", JSON.stringify(this.opts)); },
  camKey: () => "sterklicht-3d-camera-" + screenNo,
  /** Canvas pas maken als de 3D-weergave voor het eerst aangaat. */
  start() {
    if (this.canvas) return;
    const c = document.createElement("canvas"), o = document.createElement("canvas");
    c.className = "stage3d"; o.className = "stage3d-labels";
    this.wrap.prepend(c, o);
    this.canvas = c; this.over = o;
    const gl = c.getContext("webgl", { alpha: false, antialias: true });
    if (!gl || !this.initGl(gl)) { this.failed = true; return; }
    this.soft = softwareGl(gl);
    this.gl = gl;
    c.addEventListener("webglcontextlost", (e) => { e.preventDefault(); this.gl = null; });
    c.addEventListener("webglcontextrestored", () => { if (this.initGl(gl)) { this.gl = gl; this.lightDirty = true; this.request(); } });
    this.bindPointer(c);
  },
  initGl(gl) {
    this.prog = {}; this.buf = {}; this.maps = null; this.still = null;
    // Zoveel dingen kunnen per lamp in de weg staan (3 vec4's per stuk).
    this.maxPrims = gl.getParameter(gl.MAX_FRAGMENT_UNIFORM_VECTORS) >= 128 ? 24 : 8;
    this.gobos = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, this.gobos);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, goboSheet());
    for (const f of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, f, gl.LINEAR);
    for (const [name, src] of Object.entries(V3_SHADERS)) {
      const p = gl.createProgram();
      for (const [i, type] of [gl.VERTEX_SHADER, gl.FRAGMENT_SHADER].entries()) {
        const s = gl.createShader(type);
        gl.shaderSource(s, src[i].replaceAll("MAXP", String(this.maxPrims))); gl.compileShader(s);
        if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) { console.error("3D:", name, gl.getShaderInfoLog(s)); return false; }
        gl.attachShader(p, s);
      }
      gl.linkProgram(p);
      if (!gl.getProgramParameter(p, gl.LINK_STATUS)) { console.error("3D:", name, gl.getProgramInfoLog(p)); return false; }
      const attrs = [];
      for (let i = 0; i < gl.getProgramParameter(p, gl.ACTIVE_ATTRIBUTES); i++) {
        const a = gl.getActiveAttrib(p, i);
        attrs.push(a.name);
      }
      this.prog[name] = { p, loc: Object.fromEntries(attrs.map((a) => [a, gl.getAttribLocation(p, a)])), u: {},
        uni(u) { return u in this.u ? this.u[u] : (this.u[u] = gl.getUniformLocation(p, u)); } };
    }
    return true;
  },

  setOn(on) {
    this.on = on;
    if (on) this.start();
    if (this.canvas) { this.canvas.hidden = !on; this.over.hidden = !on; }
    if (on) { this.lightDirty = true; this.request(); }
  },
  setStage(sd) {
    const rigs = sd.positions || [];
    const top = Math.max(5, ...rigs.map((r) => r.height), ...Object.values(sd.places).map((p) => p.height));
    this.stage = { w: sd.width, d: sd.depth, x0: -(sd.wings ?? 3), x1: sd.width + (sd.wings ?? 3), y0: -(sd.audience ?? 8), y1: sd.depth + 1.2, h: top + 1, rigs };
    this.decor = (sd.decor || []).map((d) => ({ ...d }));
    this.lightDirty = true;
    this.request();
  },
  /** Nieuwe lampgegevens (V3_STRIDE per lamp); tekent alleen als er iets anders is. */
  set(items, count) {
    const n = count * V3_STRIDE;
    let same = count === this.count;
    for (let i = 0; same && i < n; i++) if (items[i] !== this.items[i]) same = false;
    if (same) return;
    this.items = items.slice(0, n);
    this.count = count;
    this.lightDirty = true;
    this.request();
  },
  /** Tekenen inplannen, niet vaker dan de kwaliteit toestaat (rondkijken mag vlotter). */
  request(moving) {
    if (!this.on || this.raf) return;
    const max = LIGHT_QUALITY[liveLight.quality].fps;
    const fps = this.soft ? Math.min(12, max) : moving ? Math.max(30, max) : max;
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.raf = requestAnimationFrame(() => { this.raf = 0; this.draw(); });
    }, Math.max(0, this.last + 1000 / fps - performance.now()));
  },

  // --- Camera ---------------------------------------------------------------------
  /** Vaste standpunten; de afstand past zich aan het toneel en het scherm aan. */
  preset(name) {
    const s = this.stage; if (!s) return;
    const box = this.wrap.getBoundingClientRect();
    const aspect = Math.max(0.3, box.width / Math.max(1, box.height));
    // Halve breedte en hoogte (m) die in beeld moeten passen.
    const fit = (hw, hh) => Math.max(hh, hw / aspect) / Math.tan(V3_FOV / 2);
    const mid = [s.w / 2, s.d * 0.4, s.h * 0.4];
    this.cam = {
      zaal: { t: [s.w / 2, 0, s.h * 0.42], yaw: 0, pitch: 0.08, dist: fit(s.w / 2 + 1, s.h / 2 + 0.5) },
      schuin: { t: mid, yaw: -0.6, pitch: 0.38, dist: fit(s.w * 0.72, s.h * 0.75) + s.d / 2 },
      zij: { t: [s.w / 2, (s.y0 + s.y1) / 2, s.h * 0.45], yaw: -Math.PI / 2, pitch: 0.06, dist: fit((s.y1 - s.y0) / 2, s.h / 2 + 0.5) + s.w / 2 },
      boven: { t: [s.w / 2, (s.y0 + s.y1) / 2, 0], yaw: 0, pitch: Math.PI / 2, dist: fit((s.x1 - s.x0) / 2, (s.y1 - s.y0) / 2) + 1 },
    }[name];
    this.camChanged();
  },
  camChanged() {
    const c = this.cam, s = this.stage;
    c.pitch = Math.max(0.02, Math.min(Math.PI / 2, c.pitch));
    c.dist = Math.max(1.5, Math.min(300, c.dist));
    if (s) for (const [i, lo, hi] of [[0, s.x0, s.x1], [1, s.y0, s.y1], [2, 0, s.h]]) c.t[i] = Math.max(lo, Math.min(hi, c.t[i]));
    localStorage.setItem(this.camKey(), JSON.stringify(c));
    this.request(true);
  },
  loadCam() {
    try { this.cam = JSON.parse(localStorage.getItem(this.camKey())); } catch { this.cam = null; }
    const c = this.cam;
    if (!c || !Array.isArray(c.t) || ![...c.t, c.yaw, c.pitch, c.dist].every(Number.isFinite)) this.preset("schuin");
  },
  /** Kijkrichting: rechts, omhoog, vooruit en de plek van het oog. */
  axes() {
    const c = this.cam, cp = Math.cos(c.pitch), sp = Math.sin(c.pitch), cy = Math.cos(c.yaw), sy = Math.sin(c.yaw);
    const f = [-sy * cp, cy * cp, -sp], r = [cy, sy, 0];
    return { r, f, u: v3cross(r, f), eye: v3add(c.t, f, -c.dist) };
  },
  matrix(aspect) {
    const { r, u, f, eye } = this.axes();
    const near = 0.1, far = 600, k = 1 / Math.tan(V3_FOV / 2), kx = k / aspect;
    const a = (far + near) / (far - near), b = -2 * far * near / (far - near);
    const er = -v3dot(r, eye), eu = -v3dot(u, eye), ef = -v3dot(f, eye);
    // Kolommen; w = afstand langs de kijkrichting.
    return new Float32Array([
      kx * r[0], k * u[0], a * f[0], f[0],
      kx * r[1], k * u[1], a * f[1], f[1],
      kx * r[2], k * u[2], a * f[2], f[2],
      kx * er, k * eu, a * ef + b, ef]);
  },
  /** Punt in meters naar beeldpunten op het canvas, of null achter de camera. */
  project(p) {
    const m = this.mvp, w = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
    if (w < 0.1) return null;
    const x = (m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12]) / w, y = (m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13]) / w;
    const b = this.canvas.getBoundingClientRect();
    return [(x + 1) / 2 * b.width, (1 - y) / 2 * b.height];
  },
  /** Slepen = draaien, met rechts, Shift of twee vingers = schuiven, wiel of knijpen = zoomen. */
  bindPointer(c) {
    const pts = new Map();
    let moved = 0, multi = false, drag = null;
    const pan = (dx, dy) => {
      const { r, u } = this.axes(), k = 2 * this.cam.dist * Math.tan(V3_FOV / 2) / c.clientHeight;
      this.cam.t = v3add(v3add(this.cam.t, r, -dx * k), u, dy * k);
    };
    c.addEventListener("contextmenu", (e) => e.preventDefault());
    c.addEventListener("pointerdown", (e) => {
      c.setPointerCapture(e.pointerId);
      if (!pts.size) {
        moved = 0; multi = false; drag = null;
        // Op het gekozen decorstuk begonnen: dan schuift dat stuk in plaats van de camera.
        const main = e.button === 0 && !e.shiftKey && this.mvp;
        if (main && this.aim) { if (this.near(e, this.target) < 26) drag = { aim: true }; return void pts.set(e.pointerId, [e.clientX, e.clientY]); }
        const hit = main ? this.rayDecor(e) : null;
        if (hit && hit.id === this.decorSel) drag = { id: hit.id, z: hit.p[2], from: hit.p };
      } else if (drag) { if (!drag.aim) this.resetDecor(); drag = null; }
      pts.set(e.pointerId, [e.clientX, e.clientY]);
      if (pts.size > 1) multi = true;
    });
    c.addEventListener("pointermove", (e) => {
      const old = pts.get(e.pointerId); if (!old || !this.cam) return;
      const dx = e.clientX - old[0], dy = e.clientY - old[1];
      moved += Math.hypot(dx, dy);
      const now = [e.clientX, e.clientY];
      if (pts.size === 2) {
        const other = [...pts].find(([id]) => id !== e.pointerId)[1];
        const d0 = Math.hypot(old[0] - other[0], old[1] - other[1]), d1 = Math.hypot(now[0] - other[0], now[1] - other[1]);
        if (d0 > 10 && d1 > 10) this.cam.dist *= d0 / d1;
        pan(dx / 2, dy / 2);
      } else if (moved < 6) {
        return;  // nog een tik; de vorige plek blijft staan
      } else if (drag && drag.aim) {
        const to = this.rayScene(e);
        if (to) { this.target = to; this.onAim(to, false); this.request(true); }
        pts.set(e.pointerId, now);
        return;
      } else if (drag) {
        const { eye, d } = this.ray(e), t = (drag.z - eye[2]) / d[2], item = this.decor.find((x) => x.id === drag.id);
        if (item && t > 0) {
          const p = v3add(eye, d, t), s = this.stage;
          drag.at = drag.at || [item.x, item.y];
          const snap10 = (v) => Math.round(v * 10) / 10;
          item.x = Math.max(s.x0, Math.min(s.x1, snap10(drag.at[0] + p[0] - drag.from[0])));
          item.y = Math.max(s.y0, Math.min(s.d + 1, snap10(drag.at[1] + p[1] - drag.from[1])));
          drag.item = item;
          this.lightDirty = true; this.request(true);
        }
        pts.set(e.pointerId, now);
        return;
      } else if (e.shiftKey || (e.buttons & 6)) pan(dx, dy);
      else { this.cam.yaw -= dx * 0.006; this.cam.pitch += dy * 0.006; }
      pts.set(e.pointerId, now);
      this.camChanged();
    });
    const up = (e) => {
      if (!pts.delete(e.pointerId) || pts.size) return;
      if (drag && drag.aim && moved >= 6) { drag = null; this.onAim(this.target, true); return; }
      if (drag && drag.item) {
        if (e.type === "pointerup") this.onMove(drag.item); else this.resetDecor();
        drag = null; return;
      }
      if (e.type === "pointerup" && moved < 6 && !multi && e.button === 0) this.tap(e);
    };
    c.addEventListener("pointerup", up);
    c.addEventListener("pointercancel", up);
    c.addEventListener("wheel", (e) => {
      e.preventDefault(); if (!this.cam) return;
      this.cam.dist *= Math.exp(Math.max(-1, Math.min(1, e.deltaY / 400)));
      this.camChanged();
    }, { passive: false });
  },
  tap(e) {
    if (!this.mvp || !this.onPick) return;
    const b = this.canvas.getBoundingClientRect();
    // In de stand Richten telt een lamp alleen als je hem echt raakt.
    let best = null, bd = this.aim ? 14 : 26;
    for (const s of this.spots) {
      const p = this.project(s.c); if (!p) continue;
      const d = Math.hypot(p[0] - (e.clientX - b.left), p[1] - (e.clientY - b.top));
      if (d < bd) { bd = d; best = s.n; }
    }
    if (this.aim && best === null) {
      const to = this.rayScene(e);
      if (to) { this.target = to; this.onAim(to, true); this.request(true); }
      return;
    }
    const hit = best === null ? this.rayDecor(e) : null;
    this.onPick(best, hit ? hit.id : null);
  },
  /** Straal vanuit het oog door een plek op het scherm. */
  ray(e) {
    const b = this.canvas.getBoundingClientRect(), { r, u, f, eye } = this.axes(), k = Math.tan(V3_FOV / 2);
    const x = ((e.clientX - b.left) / b.width * 2 - 1) * k * b.width / b.height, y = (1 - (e.clientY - b.top) / b.height * 2) * k;
    return { eye, d: v3norm(v3add(v3add(f, r, x), u, y)) };
  },
  /** Het voorste decorstuk onder een plek op het scherm. */
  rayDecor(e) {
    const { eye, d } = this.ray(e);
    let best = null, bt = Infinity;
    for (const pr of this.prims) { const t = primHit(pr, eye, d); if (t < bt) { bt = t; best = pr.id; } }
    return best === null ? null : { id: best, p: v3add(eye, d, bt) };
  },
  /** Wat je op deze plek ziet: decor, de vloer of het achterdoek (null = erbuiten). */
  rayScene(e) {
    const { eye, d } = this.ray(e), s = this.stage, hit = this.rayDecor(e);
    let t = hit ? v3dot(v3add(hit.p, eye, -1), d) : Infinity;
    const plane = (k, ok) => { const p = v3add(eye, d, k); if (k > 0 && k < t && p[0] >= s.x0 && p[0] <= s.x1 && ok(p)) t = k; };
    plane(-eye[2] / d[2], (p) => p[1] >= s.y0 && p[1] <= s.y1);
    plane((s.y1 - eye[1]) / d[1], (p) => p[2] >= 0 && p[2] <= s.h);
    return Number.isFinite(t) ? v3add(eye, d, t) : null;
  },
  /** Afstand op het scherm (pixels) tussen een aanraking en een punt. */
  near(e, p) {
    const q = p && this.mvp ? this.project(p) : null; if (!q) return Infinity;
    const b = this.canvas.getBoundingClientRect();
    return Math.hypot(q[0] - (e.clientX - b.left), q[1] - (e.clientY - b.top));
  },
  /** Verslepen afgebroken: decor terug zoals het in de show staat. */
  resetDecor() { if (this.stage) this.setStage(stageData()); },

  // --- Vormen opbouwen (alleen als de lampen of het toneel veranderen) ------------------
  /** Lampen uit `items`, met het midden van de kop en de plek van de lens. */
  readLamps() {
    const d = this.items, out = [];
    for (let i = 0; i < this.count; i++) {
      const o = i * V3_STRIDE, kind = d[o + 12];
      const dir = [d[o + 4], d[o + 5], d[o + 6]], at = [d[o + 1], d[o + 2], d[o + 3]];
      const c = at.slice();
      if (kind & V3.mover) c[2] += kind & V3.standing ? 0.4 : -0.45;
      else if (kind & V3.hung) c[2] -= 0.25;
      c[2] = Math.max(0.16, c[2]);
      const dim = d[o + 8];
      out.push({ n: d[o], at, c, dir, half: d[o + 7], dim, col: [d[o + 9], d[o + 10], d[o + 11]], kind, gobo: d[o + 13], spin: d[o + 14], lens: v3add(c, dir, 0.2), prims: [] });
    }
    return out;
  },
  box(out, c, ax, ay, az, col) {
    const L = V3_LIGHT;
    for (const [n, a, b] of [[ax, ay, az], [ay, az, ax], [az, ax, ay]]) for (const s of [1, -1]) {
      const k = 0.62 + 0.38 * v3dot(v3norm(n), L) * s, cc = [col[0] * k, col[1] * k, col[2] * k];
      const m = v3add(c, n, s);
      const q = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([i, j]) => v3add(v3add(m, a, i), b, j));
      for (const j of [0, 1, 2, 0, 2, 3]) out.push(q[j][0], q[j][1], q[j][2], cc[0], cc[1], cc[2]);
    }
  },
  /** Rechthoekige staaf van a naar b. */
  bar(out, a, b, r, col) {
    const h = [(b[0] - a[0]) / 2, (b[1] - a[1]) / 2, (b[2] - a[2]) / 2];
    if (Math.hypot(...h) < 0.01) return;
    const [u, v] = v3basis(v3norm(h));
    this.box(out, [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2], h, u.map((x) => x * r), v.map((x) => x * r), col);
  },
  /** Voorrand en ophangpunten; veranderen alleen met het toneel. */
  buildRigs() {
    const s = this.stage, out = [], grey = [0.3, 0.32, 0.36], yellow = [1, 0.93, 0];
    // Voorrand van het toneel.
    this.box(out, [s.w / 2, 0, 0.01], [s.w / 2, 0, 0], [0, 0.04, 0], [0, 0, 0.012], yellow);
    for (const r of s.rigs) {
      const a = [r.x1, r.y1, r.height], b = [r.x2, r.y2, r.height];
      if (r.kind === "tower") {
        for (const [i, j] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) this.bar(out, [r.x1 + i * 0.2, r.y1 + j * 0.2, 0], [r.x1 + i * 0.2, r.y1 + j * 0.2, r.height], 0.025, grey);
        for (let z = 0.4; z <= r.height; z += 0.8) for (const j of [-0.2, 0.2]) {
          this.bar(out, [r.x1 - 0.2, r.y1 + j, z], [r.x1 + 0.2, r.y1 + j, z], 0.018, grey);
          this.bar(out, [r.x1 + j, r.y1 - 0.2, z], [r.x1 + j, r.y1 + 0.2, z], 0.018, grey);
        }
      } else {
        this.bar(out, a, b, 0.035, grey);
        if (r.kind === "bridge") this.bar(out, v3add(a, [0, 0, 0.45]), v3add(b, [0, 0, 0.45]), 0.035, grey);
        // Ophangkabels naar boven, zodat je ziet dat hij hangt.
        for (const p of [a, b]) this.bar(out, p, [p[0], p[1], s.h], 0.008, grey);
      }
    }
    return new Float32Array(out);
  },
  /** De kast van een lamp en de vorm van zijn lens (nog zonder kleur). */
  buildLamp(l) {
    const out = [], disc = [], [u, v] = v3basis(l.dir), body = l.kind & V3.sel ? [1, 0.93, 0] : [0.24, 0.25, 0.29];
    const k = (a, x) => [a[0] * x, a[1] * x, a[2] * x];
    if (l.kind & V3.mover) {
      const z = l.kind & V3.standing ? Math.max(0.08, l.at[2]) : l.at[2] - 0.12;
      this.box(out, [l.c[0], l.c[1], z], [0.17, 0, 0], [0, 0.13, 0], [0, 0, 0.07], body);
      for (const i of [-1, 1]) this.bar(out, [l.c[0] + i * 0.17, l.c[1], z], [l.c[0] + i * 0.17, l.c[1], l.c[2]], 0.025, body);
    }
    this.box(out, l.c, k(l.dir, 0.19), k(u, 0.125), k(v, 0.125), body);
    const m = v3add(l.c, l.dir, 0.193);
    for (let i = 0; i < 12; i++) {
      const p = [i, i + 1].map((j) => { const a = j * Math.PI / 6; return v3add(v3add(m, u, Math.cos(a) * 0.105), v, Math.sin(a) * 0.105); });
      disc.push(...m, 0, 0, 0, ...p[0], 0, 0, 0, ...p[1], 0, 0, 0);
    }
    return { body: new Float32Array(out), disc: new Float32Array(disc) };
  },
  buildSolid(lamps) {
    if (this.rigs.stage !== this.stage) this.rigs = { stage: this.stage, data: this.buildRigs() };
    const parts = [this.rigs.data];
    for (const l of lamps) {
      // Alleen opnieuw opbouwen als hij verplaatst, draait of gekozen wordt.
      const key = [...l.at, ...l.dir, l.kind];
      let c = this.bodies.get(l.n);
      if (!c || key.some((x, i) => x !== c.key[i])) this.bodies.set(l.n, c = { key, ...this.buildLamp(l) });
      // Lens: gekleurd als hij brandt.
      const g = l.dim > 0.01 ? l.col.map((x) => Math.min(1, 0.12 + 0.35 * l.dim + x * (0.3 + 0.7 * l.dim))) : [0.08, 0.09, 0.1];
      for (let i = 3; i < c.disc.length; i += 6) { c.disc[i] = g[0]; c.disc[i + 1] = g[1]; c.disc[i + 2] = g[2]; }
      parts.push(c.body, c.disc);
    }
    const people = [];
    for (const d of this.decor) if (d.kind === "person") this.buildPerson(people, lamps, d);
    parts.push(people);
    const out = new Float32Array(parts.reduce((a, p) => a + p.length, 0));
    let at = 0;
    for (const p of parts) { out.set(p, at); at += p.length; }
    return out;
  },
  /** Licht van alle lampen op een punt met een richting (voor het poppetje). */
  lightAt(p, n, lamps, id) {
    const sum = [0, 0, 0];
    for (const l of lamps) {
      if (l.dim <= 0.01) continue;
      const dx = p[0] - l.lens[0], dy = p[1] - l.lens[1], dz = p[2] - l.lens[2];
      const r2 = dx * dx + dy * dy + dz * dz, r = Math.sqrt(r2) || 1;
      const face = -(dx * n[0] + dy * n[1] + dz * n[2]) / r;
      if (face <= 0) continue;
      const [out, inn] = coneCos(l), t = Math.max(0, Math.min(1, ((dx * l.dir[0] + dy * l.dir[1] + dz * l.dir[2]) / r - out) / (inn - out)));
      if (t <= 0 || l.prims.some((pr) => pr.id !== id && primHit(pr, p, [-dx, -dy, -dz]) < 1)) continue;
      const k = l.dim * (l.gobo ? 0.5 : 1) * t * t * (3 - 2 * t) * face * Math.min(1.3, 60 / (r2 + 12));
      for (let j = 0; j < 3; j++) sum[j] += l.col[j] * k;
    }
    return sum;
  },
  buildPerson(out, lamps, d) {
    const SEG = 14, k = d.height / 1.75, a0 = d.rotation * Math.PI / 180, cr = Math.cos(a0), sr = Math.sin(a0);
    const lit = lamps.filter((l) => l.dim > 0.01 && inCone(l, [d.x, d.y, d.z + d.height / 2], d.height * 0.6));
    const body = hexRgb(d.color), sel = d.id === this.decorSel;
    const ring = V3_PERSON.map(([z, r], i) => {
      const a = V3_PERSON[Math.max(0, i - 1)], b = V3_PERSON[Math.min(V3_PERSON.length - 1, i + 1)];
      const nz = -(b[1] - a[1]), nr = b[0] - a[0], l = Math.hypot(nz, nr);
      const head = z > 1.5;
      return Array.from({ length: SEG }, (_, j) => {
        const an = j / SEG * 2 * Math.PI, ca = Math.cos(an), sa = Math.sin(an);
        const wide = head ? 1 : 1.25;  // schouders breder dan diep
        // Meedraaien met het poppetje: eerst in eigen maten, dan op zijn plek.
        const px = ca * r * wide * k, py = sa * r * k;
        const p = [d.x + cr * px - sr * py, d.y + sr * px + cr * py, d.z + z * k];
        const n = [(cr * ca - sr * sa) * nr / l, (sr * ca + cr * sa) * nr / l, nz / l];
        const base = sel ? [1, 0.93, 0.3] : head ? [0.75, 0.62, 0.52] : body, li = this.lightAt(p, n, lit, d.id);
        const amb = (sel ? 0.35 : 0.14) + 0.05 * v3dot(n, V3_LIGHT);
        return [...p, ...base.map((c, q) => c * Math.min(1.3, amb + li[q] * 1.2))];
      });
    });
    for (let i = 0; i + 1 < ring.length; i++) for (let j = 0; j < SEG; j++) {
      const k = (j + 1) % SEG, a = ring[i][j], b = ring[i][k], c = ring[i + 1][k], d = ring[i + 1][j];
      out.push(...a, ...b, ...c, ...a, ...c, ...d);
    }
  },
  /** Afstand langs een straal tot de vloer, het achterdoek of de rand van de ruimte. */
  hit(p, d, prims) {
    const s = this.stage;
    let t = 40;
    for (const pr of prims) t = Math.min(t, primHit(pr, p, d));
    if (d[2] < -1e-4) t = Math.min(t, p[2] / -d[2]);
    if (d[1] > 1e-4) {
      // Boven het achterdoek gaat het licht verder.
      const w = (s.y1 - p[1]) / d[1];
      if (w > 0 && p[2] + d[2] * w <= s.h) t = Math.min(t, w);
    }
    return Math.max(0, t);
  },
  buildBeams(lamps) {
    const lit = lamps.filter((l) => l.dim > 0.01), MAXSEG = 48;
    // Meer hoeken waar een gobo of decor de bundel in strepen snijdt.
    const segs = (l) => (lit.length > V3_MANY ? 10 : l.gobo || l.prims.length ? MAXSEG : 28);
    const out = new Float32Array(lit.reduce((a, l) => a + segs(l), 0) * 6 * 10);
    let k = 0;
    const put = (p, n, c, s) => { out[k++] = p[0]; out[k++] = p[1]; out[k++] = p[2]; out[k++] = n[0]; out[k++] = n[1]; out[k++] = n[2]; out[k++] = c[0]; out[k++] = c[1]; out[k++] = c[2]; out[k++] = s; };
    for (const l of lit) {
      const [u, v] = v3basis(l.dir), ch = Math.cos(l.half), sh = Math.sin(l.half), c = l.col.map((x) => x * l.dim), SEG = segs(l);
      const rays = Array.from({ length: SEG }, (_, i) => {
        const a = i / SEG * 2 * Math.PI, rad = v3add([0, 0, 0].map((_, j) => u[j] * Math.cos(a)), v, Math.sin(a));
        const d = v3add(l.dir.map((x) => x * ch), rad, sh), p = v3add(l.lens, rad, 0.1), t = this.hit(p, d, l.prims), g = l.gobo ? 0.12 + 0.88 * goboAt(l.gobo, a + l.spin) : 1;
        return { c: c.map((x) => x * g), p, e: v3add(p, d, t), n: v3add(rad.map((x) => x * ch), l.dir, -sh), t };
      });
      for (let i = 0; i < SEG; i++) {
        const a = rays[i], b = rays[(i + 1) % SEG];
        put(a.p, a.n, a.c, 0); put(b.p, b.n, b.c, 0); put(b.e, b.n, b.c, b.t);
        put(a.p, a.n, a.c, 0); put(b.e, b.n, b.c, b.t); put(a.e, a.n, a.c, a.t);
      }
    }
    return out;
  },
  /** Per brandende lamp een vierhoek op de lichtkaart, net groot genoeg voor de vlek.
   *  Geeft de hoekpunten en per lamp waar zijn vierhoek begint. */
  buildSpots(lamps, wall) {
    const s = this.stage, out = [], draws = [];
    const lo = [s.x0, wall ? 0 : s.y0], hi = [s.x1, wall ? s.h : s.y1], ax = wall ? 1 : 2;
    for (const l of lamps) {
      if (l.dim <= 0.01) continue;
      const [cosOut] = coneCos(l), half = Math.acos(cosOut), [u, v] = v3basis(l.dir);
      const gap = wall ? s.y1 - l.lens[1] : -l.lens[2];
      let min = [Infinity, Infinity], max = [-Infinity, -Infinity], hits = 0;
      const N = 24;
      for (let i = 0; i <= N; i++) {
        const a = i / N * 2 * Math.PI, sh = i === N ? 0 : Math.sin(half) * 1.02;  // laatste = het midden
        const d = v3add(v3add(l.dir, u, Math.cos(a) * sh / Math.cos(half)), v, Math.sin(a) * sh / Math.cos(half));
        const t = gap / d[ax];
        if (!(t > 0) || t > 200) continue;
        hits++;
        const q = [l.lens[0] + d[0] * t, wall ? l.lens[2] + d[2] * t : l.lens[1] + d[1] * t];
        for (const j of [0, 1]) { min[j] = Math.min(min[j], q[j]); max[j] = Math.max(max[j], q[j]); }
      }
      if (!hits) continue;
      // Raakt niet elke straal, dan loopt de vlek door tot de rand: het hele vlak nemen.
      if (hits <= N) { min = lo; max = hi; }
      const a = [Math.max(lo[0], min[0] - 0.1), Math.max(lo[1], min[1] - 0.1)], b = [Math.min(hi[0], max[0] + 0.1), Math.min(hi[1], max[1] + 0.1)];
      if (a[0] >= b[0] || a[1] >= b[1]) continue;
      draws.push({ l, first: out.length / 5, n: 6, normal: wall ? [0, -1, 0] : [0, 0, 1] });
      for (const [i, j] of [[0, 0], [1, 0], [1, 1], [0, 0], [1, 1], [0, 1]]) {
        const x = i ? b[0] : a[0], y = j ? b[1] : a[1];
        out.push((x - lo[0]) / (hi[0] - lo[0]), (y - lo[1]) / (hi[1] - lo[1]), x, wall ? s.y1 : y, wall ? y : 0);
      }
    }
    return { data: new Float32Array(out), draws };
  },
  buildPlanes() {
    const s = this.stage, floor = [], wall = [], lines = [];
    // rgb = eigen kleur in het donker, a = hoeveel licht het vlak terugkaatst.
    const rect = (x0, x1, y0, y1, mat) => {
      if (x1 <= x0 || y1 <= y0) return;
      for (const [i, j] of [[0, 0], [1, 0], [1, 1], [0, 0], [1, 1], [0, 1]]) {
        const x = i ? x1 : x0, y = j ? y1 : y0;
        floor.push(x, y, 0, (x - s.x0) / (s.x1 - s.x0), (y - s.y0) / (s.y1 - s.y0), mat[0], mat[1], mat[2], mat[3], mat[3], mat[3]);
      }
    };
    rect(0, s.w, 0, s.d, [0.085, 0.09, 0.105, 0.75]);
    const dark = [0.05, 0.053, 0.062, 0.45];
    rect(s.x0, s.x1, s.y0, 0, dark); rect(s.x0, 0, 0, s.y1, dark); rect(s.w, s.x1, 0, s.y1, dark); rect(0, s.w, s.d, s.y1, dark);
    for (const [i, j] of [[0, 0], [1, 0], [1, 1], [0, 0], [1, 1], [0, 1]]) wall.push(i ? s.x1 : s.x0, s.y1, j * s.h, i, j, 0.06, 0.065, 0.08, 0.8, 0.8, 0.8);
    const g = [0.15, 0.16, 0.18];
    for (let x = 0; x <= s.w; x++) lines.push(x, 0, 0.006, ...g, x, s.d, 0.006, ...g);
    for (let y = 0; y <= s.d; y++) lines.push(0, y, 0.006, ...g, s.w, y, 0.006, ...g);
    for (const d of this.decor) if (d.id === this.decorSel && d.kind !== "person") this.outline(lines, d);
    return { floor: new Float32Array(floor), wall: new Float32Array(wall), lines: new Float32Array(lines) };
  },

  /** Gele randen om het gekozen decorstuk. */
  outline(lines, d) {
    const pr = decorPrims(d)[0], y = [1, 0.93, 0];
    const at = (i, j, k) => { const x = i * (d.width / 2 + 0.01), q = j * (d.depth / 2 + 0.01); return [d.x + pr.cs * x - pr.sn * q, d.y + pr.sn * x + pr.cs * q, d.z + k * (d.height + 0.01) + 0.005]; };
    for (const [a, b] of [[-1, -1, 1, -1], [1, -1, 1, 1], [1, 1, -1, 1], [-1, 1, -1, -1]].map(([a, b, c, e]) => [[a, b], [c, e]])) {
      for (const k of [0, 1]) lines.push(...at(...a, k), ...y, ...at(...b, k), ...y);
      lines.push(...at(...a, 0), ...y, ...at(...a, 1), ...y);
    }
  },
  /** De vlakken van blokken en zuilen: { id, o: hoek, u, v: zijden, n: naar buiten }. */
  decorFaces() {
    const out = [];
    for (const d of this.decor) {
      if (d.kind === "person") continue;
      const a = d.rotation * Math.PI / 180, cs = Math.cos(a), sn = Math.sin(a), hx = d.width / 2, hy = d.depth / 2;
      const p = (x, y, z) => [d.x + cs * x - sn * y, d.y + sn * x + cs * y, d.z + z];
      const col = hexRgb(d.color);
      const face = (o, q, w) => {
        const u = v3add(q, o, -1), v = v3add(w, o, -1);
        out.push({ id: d.id, o, u, v, n: v3norm(v3cross(u, v)), col });
      };
      const pts = d.kind === "column"
        ? Array.from({ length: V3_COL }, (_, i) => { const t = (i + 0.5) / V3_COL * 2 * Math.PI; return [hx * Math.cos(t), hy * Math.sin(t)]; })
        : [[-hx, -hy], [hx, -hy], [hx, hy], [-hx, hy]];
      pts.forEach((q, i) => { const w = pts[(i + 1) % pts.length]; face(p(...q, 0), p(...w, 0), p(...q, d.height)); });
      face(p(-hx, -hy, d.height), p(hx, -hy, d.height), p(-hx, hy, d.height));
      if (d.kind === "column") out[out.length - 1].round = true;
      if (d.z > 0.01) { face(p(-hx, hy, 0), p(hx, hy, 0), p(-hx, -hy, 0)); if (d.kind === "column") out[out.length - 1].round = true; }
    }
    return out;
  },
  /** Alle decorvlakken naast elkaar op één lichtkaart leggen (rij voor rij).
   *  Geeft elk vlak `at` = [u0, v0, breedte, hoogte] op die kaart (0–1). */
  packFaces(faces, per) {
    const SIZE = 1024, len = (v) => Math.hypot(...v);
    for (let k = per; ; k *= 0.8) {
      let x = 0, y = 0, row = 0, fits = true;
      const order = faces.slice().sort((a, b) => len(b.v) - len(a.v));
      for (const f of order) {
        const w = Math.max(2, Math.ceil(len(f.u) * k)), h = Math.max(2, Math.ceil(len(f.v) * k));
        if (x + w + 4 > SIZE) { x = 0; y += row; row = 0; }
        if (w + 4 > SIZE || y + h + 4 > SIZE) { fits = false; break; }
        f.at = [(x + 2) / SIZE, (y + 2) / SIZE, w / SIZE, h / SIZE];
        x += w + 4; row = Math.max(row, h + 4);
      }
      if (fits || k < 0.5) return SIZE;
    }
  },
  /** Hoekpunten van de decorvlakken: om te tekenen en om licht op te zetten. */
  buildDecor(lamps, faces) {
    const show = [], light = [], draws = [], byId = new Map();
    for (const f of faces) {
      const amb = 0.1 + 0.06 * v3dot(f.n, V3_LIGHT), [u0, v0, uw, vh] = f.at;
      const put = (i, j) => show.push(...v3add(v3add(f.o, f.u, i), f.v, j), u0 + uw * i, v0 + vh * j, ...f.col.map((c) => c * amb + 0.015), ...f.col);
      if (f.round) for (let i = 0; i < V3_COL; i++) {
        put(0.5, 0.5);
        for (const j of [i + 0.5, i + 1.5]) { const t = j / V3_COL * 2 * Math.PI; put(0.5 + 0.5 * Math.cos(t), 0.5 + 0.5 * Math.sin(t)); }
      } else for (const [i, j] of V3_QUAD) put(i, j);
      // Het licht een randje groter, zodat de rand van het vlak geen zwarte pixels pakt.
      const eu = 1.5 / 1024 / uw, ev = 1.5 / 1024 / vh;
      f.first = light.length / 5;
      for (const [i, j] of V3_QUAD) { const a = i ? 1 + eu : -eu, b = j ? 1 + ev : -ev; light.push(u0 + uw * a, v0 + vh * b, ...v3add(v3add(f.o, f.u, a), f.v, b)); }
      if (!byId.has(f.id)) byId.set(f.id, []);
      byId.get(f.id).push(f);
    }
    for (const l of lamps) for (const id of new Set(l.near)) for (const f of byId.get(id) || []) {
      if (v3dot(f.n, v3add(l.lens, f.o, -1)) > 0) draws.push({ l, first: f.first, n: 6, normal: f.n });
    }
    return { show: new Float32Array(show), light: new Float32Array(light), draws };
  },
  /** Welke lampen staan stil? Die komen op een eigen lichtkaart (`l.still`), die
   *  blijft staan tot een van die lampen toch iets doet. Geeft of die kaart
   *  opnieuw getekend moet worden. */
  findStill(lamps) {
    const s = this.stage, key = JSON.stringify([s.x0, s.x1, s.y0, s.y1, s.h, this.decor, this.perMeter()]);
    if (!this.still || this.still.key !== key) this.still = { key, seen: new Map(), set: new Set() };
    const { seen, set } = this.still, left = new Set(set), ready = [];
    let stale = false, lit = 0;
    lamps.forEach((l, i) => {
      const row = this.items.slice(i * V3_STRIDE, (i + 1) * V3_STRIDE);
      row[12] &= ~V3.sel;  // kiezen verandert het licht niet
      left.delete(l.n);
      let o = seen.get(l.n);
      if (!o) seen.set(l.n, o = { row, age: 0, need: 3 });
      else if (row.every((x, j) => x === o.row[j])) o.age++;
      else {
        o.row = row; o.age = 0;
        // Bewoog hij terwijl hij stil leek (een looplicht), dan de volgende keer langer wachten.
        if (set.has(l.n)) { stale = true; o.need = Math.min(400, o.need * 2); }
      }
      if (l.dim <= 0.01) return;
      lit++;
      if (o.age >= o.need) ready.push(l.n);
    });
    const redo = stale || left.size > 0 || ready.length - set.size >= Math.max(3, lit * 0.15);
    if (redo) this.still.set = new Set(ready);
    for (const l of lamps) l.still = this.still.set.has(l.n);
    return redo;
  },
  /** Licht op een lichtkaart zetten: per lamp en vlak één keer tekenen, met de
   *  stilstaande lampen van hun eigen kaart. */
  drawSpots(name, size, data, draws, redo) {
    const gl = this.gl, map = this.lightMap(name, ...size);
    this.upload("spots", data, 5);
    if (!this.still.set.size) { this.paintSpots(map, draws, true); return; }
    const still = this.lightMap(name + " stil", ...size);
    if (redo) this.paintSpots(still, draws.filter((d) => d.l.still), true);
    gl.bindFramebuffer(gl.FRAMEBUFFER, still.fb);
    gl.bindTexture(gl.TEXTURE_2D, map.tex);
    gl.copyTexSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 0, 0, map.w, map.h);
    this.paintSpots(map, draws.filter((d) => !d.l.still), false);
  },
  paintSpots(map, draws, clear) {
    const gl = this.gl, pr = this.prog.spot;
    gl.bindFramebuffer(gl.FRAMEBUFFER, map.fb);
    gl.viewport(0, 0, map.w, map.h);
    if (clear) { gl.clearColor(0, 0, 0, 1); gl.clear(gl.COLOR_BUFFER_BIT); }
    if (!draws.length) return;
    gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_COLOR);
    gl.useProgram(pr.p);
    gl.bindTexture(gl.TEXTURE_2D, this.gobos);
    this.bind("spots", "spot", [["uv", 2], ["pos", 3]]);
    let last = null, normal = null;
    for (const d of draws) {
      const l = d.l;
      if (l !== last) {
        last = l;
        const [u, v] = v3basis(l.dir), [out, inn] = coneCos(l);
        gl.uniform3fv(pr.uni("lamp"), l.lens); gl.uniform3fv(pr.uni("dir"), l.dir);
        gl.uniform3fv(pr.uni("side"), u); gl.uniform3fv(pr.uni("up"), v);
        gl.uniform3f(pr.uni("col"), l.col[0] * l.dim, l.col[1] * l.dim, l.col[2] * l.dim);
        gl.uniform3f(pr.uni("cone"), out, inn, Math.tan(l.half));
        gl.uniform2f(pr.uni("gobo"), l.gobo, l.spin);
        gl.uniform1i(pr.uni("count"), l.prims.length);
        if (l.prims.length) gl.uniform4fv(pr.uni("prims[0]"), l.prims.flatMap((p) => [...p.c, p.round ? 1 : 0, ...p.h, 0, p.cs, p.sn, 0, 0]));
      }
      if (d.normal !== normal) { normal = d.normal; gl.uniform3fv(pr.uni("normal"), normal); }
      gl.drawArrays(gl.TRIANGLES, d.first, d.n);
    }
    this.unbind("spot");
  },

  // --- Tekenen -----------------------------------------------------------------------
  upload(name, data, stride) {
    const gl = this.gl, b = this.buf[name] || (this.buf[name] = { b: gl.createBuffer() });
    gl.bindBuffer(gl.ARRAY_BUFFER, b.b);
    gl.bufferData(gl.ARRAY_BUFFER, data, gl.DYNAMIC_DRAW);
    b.stride = stride; b.n = data.length / stride;
  },
  /** Buffer tekenen met een programma; `layout` = [attribuut, aantal getallen]… */
  run(name, prog, layout, mode) {
    const gl = this.gl, b = this.buf[name];
    if (!b || !b.n) return;
    this.bind(name, prog, layout);
    gl.drawArrays(mode ?? gl.TRIANGLES, 0, b.n);
    this.unbind(prog);
  },
  bind(name, prog, layout) {
    const gl = this.gl, b = this.buf[name], pr = this.prog[prog];
    gl.bindBuffer(gl.ARRAY_BUFFER, b.b);
    let off = 0;
    for (const [attr, size] of layout) {
      const l = pr.loc[attr];
      gl.enableVertexAttribArray(l);
      gl.vertexAttribPointer(l, size, gl.FLOAT, false, b.stride * 4, off * 4);
      off += size;
    }
  },
  unbind(prog) { for (const l of Object.values(this.prog[prog].loc)) this.gl.disableVertexAttribArray(l); },
  /** Lichtkaart (textuur met framebuffer) voor een vlak van w × h meter. */
  lightMap(name, w, h, scale) {
    const gl = this.gl, per = scale || Math.min(this.perMeter(), 2048 / w, 2048 / h);
    const pw = Math.max(8, Math.round(w * per)), ph = Math.max(8, Math.round(h * per));
    this.maps = this.maps || {};
    let m = this.maps[name];
    if (m && m.w === pw && m.h === ph) return m;
    if (m) { gl.deleteTexture(m.tex); gl.deleteFramebuffer(m.fb); }
    m = this.maps[name] = { w: pw, h: ph, tex: gl.createTexture(), fb: gl.createFramebuffer() };
    gl.bindTexture(gl.TEXTURE_2D, m.tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, pw, ph, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    for (const f of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, f, gl.LINEAR);
    for (const f of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, f, gl.CLAMP_TO_EDGE);
    gl.bindFramebuffer(gl.FRAMEBUFFER, m.fb);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, m.tex, 0);
    return m;
  },
  /** Beeldpunten per meter op de lichtkaarten: bepaalt hoe scherp gobo's en schaduwen zijn. */
  perMeter() { return this.soft ? 24 : { laag: 20, normaal: 48, hoog: 80 }[liveLight.quality]; },
  buildAll() {
    const gl = this.gl, s = this.stage, lamps = this.readLamps();
    this.spots = lamps;
    this.prims = this.decor.flatMap(decorPrims);
    for (const l of lamps) {
      if (l.dim <= 0.01) continue;
      // Wat in de bundel staat; past het niet allemaal, dan het dichtstbij.
      const all = this.prims.filter((p) => inCone(l, p.c, Math.hypot(...p.h)));
      l.near = all.map((p) => p.id);
      const dist = (p) => Math.hypot(...v3add(p.c, l.lens, -1));
      l.prims = all.length > this.maxPrims ? all.sort((a, b) => dist(a) - dist(b)).slice(0, this.maxPrims) : all;
    }
    const pl = this.buildPlanes();
    this.upload("floor", pl.floor, 11); this.upload("wall", pl.wall, 11); this.upload("lines", pl.lines, 6);
    this.upload("solid", this.buildSolid(lamps), 6);
    this.upload("beams", this.beamsOn() ? this.buildBeams(lamps) : new Float32Array(0), 10);
    gl.disable(gl.DEPTH_TEST);
    const redo = this.findStill(lamps);
    for (const [name, h] of [["floor", s.y1 - s.y0], ["wall", s.h]]) {
      const { data, draws } = this.buildSpots(lamps, name === "wall");
      this.drawSpots(name, [s.x1 - s.x0, h], data, draws, redo);
    }
    const faces = this.decorFaces();
    if (faces.length) {
      const size = this.packFaces(faces, this.perMeter());
      const { show, light, draws } = this.buildDecor(lamps, faces);
      this.upload("decor", show, 11);
      this.drawSpots("decor", [size, size, 1], light, draws, redo);
    } else this.upload("decor", new Float32Array(0), 11);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  },
  beamsOn() { return this.opts.haze > 0 && LIGHT_QUALITY[liveLight.quality].beams; },
  draw() {
    this.last = performance.now();
    if (!this.on || !this.gl || !this.stage) return;
    const box = this.wrap.getBoundingClientRect();
    if (box.width < 2 || box.height < 2) return;  // ander tabblad
    if (!this.cam) this.loadCam();
    const gl = this.gl, q = LIGHT_QUALITY[liveLight.quality];
    const dpr = this.soft ? 0.75 : Math.min(window.devicePixelRatio || 1, q.dpr);
    const w = Math.max(1, Math.round(box.width * dpr)), h = Math.max(1, Math.round(box.height * dpr));
    if (this.canvas.width !== w || this.canvas.height !== h) { this.canvas.width = w; this.canvas.height = h; }
    if (this.lightDirty) { this.lightDirty = false; this.buildAll(); }
    this.mvp = this.matrix(w / h);
    gl.viewport(0, 0, w, h);
    gl.clearColor(0.03, 0.033, 0.04, 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.disable(gl.BLEND); gl.enable(gl.DEPTH_TEST); gl.depthMask(true);
    const use = (name) => { const p = this.prog[name]; gl.useProgram(p.p); gl.uniformMatrix4fv(p.uni("mvp"), false, this.mvp); return p; };
    use("plane");
    for (const name of ["floor", "wall", "decor"]) {
      if (!this.buf[name].n) continue;
      gl.bindTexture(gl.TEXTURE_2D, this.maps[name].tex);
      this.run(name, "plane", [["pos", 3], ["uv", 2], ["amb", 3], ["alb", 3]]);
    }
    use("solid");
    this.run("solid", "solid", [["pos", 3], ["col", 3]]);
    gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_COLOR); gl.depthMask(false);
    this.run("lines", "solid", [["pos", 3], ["col", 3]], gl.LINES);
    if (this.buf.beams.n) {
      const p = use("beam");
      gl.uniform3fv(p.uni("eye"), this.axes().eye);
      gl.uniform1f(p.uni("haze"), this.opts.haze / 100 * 0.75);
      this.run("beams", "beam", [["pos", 3], ["nor", 3], ["col", 3], ["dist", 1]]);
    }
    gl.depthMask(true);
    this.drawLabels(box);
    this.frames++;
  },
  /** Stand Richten: stippellijn van elke gekozen moving head naar waar hij heen
   *  wijst (ook als hij uit staat), en een kruis op het gekozen punt. */
  drawAim(ctx) {
    ctx.strokeStyle = "#FFED00"; ctx.lineWidth = 1.5; ctx.setLineDash([6, 5]);
    for (const l of this.spots) {
      if (!(l.kind & V3.sel) || !(l.kind & V3.mover)) continue;
      const a = this.project(l.lens), b = this.project(v3add(l.lens, l.dir, this.hit(l.lens, l.dir, this.prims)));
      if (a && b) { ctx.beginPath(); ctx.moveTo(...a); ctx.lineTo(...b); ctx.stroke(); }
    }
    ctx.setLineDash([]);
    const q = this.target && this.project(this.target); if (!q) return;
    for (const [color, w] of [["#000", 5], ["#FFED00", 2.5]]) {
      ctx.strokeStyle = color; ctx.lineWidth = w;
      ctx.beginPath(); ctx.arc(q[0], q[1], 11, 0, 7);
      for (const [x, y] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) { ctx.moveTo(q[0] + x * 6, q[1] + y * 6); ctx.lineTo(q[0] + x * 17, q[1] + y * 17); }
      ctx.stroke();
    }
  },
  drawLabels(box) {
    const o = this.over, dpr = window.devicePixelRatio || 1, w = Math.round(box.width * dpr), h = Math.round(box.height * dpr);
    if (o.width !== w || o.height !== h) { o.width = w; o.height = h; }
    const ctx = o.getContext("2d");
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, box.width, box.height);
    if (this.aim) this.drawAim(ctx);
    if (!this.opts.numbers) return;
    ctx.font = "700 12px system-ui, sans-serif"; ctx.textAlign = "center"; ctx.lineWidth = 3; ctx.strokeStyle = "#000c";
    for (const l of this.spots) {
      const sel = l.kind & V3.sel;
      if (!sel && this.count > V3_MANY) continue;  // te vol: alleen de selectie
      const p = this.project(l.c); if (!p) continue;
      ctx.fillStyle = sel ? "#FFED00" : "#dfe3e8";
      ctx.strokeText(String(l.n), p[0], p[1] - 14); ctx.fillText(String(l.n), p[0], p[1] - 14);
    }
  },
};
const V3_QUAD = [[0, 0], [1, 0], [1, 1], [0, 0], [1, 1], [0, 1]];
const V3_FOV = 42 * Math.PI / 180;
/** Vast hulplicht waarmee vormen zichtbaar zijn als alles uit staat. */
const V3_LIGHT = v3norm([-0.4, -0.7, 0.6]);
/** Cosinus van de buiten- en binnenrand van de bundel (moving head scherper). */
function coneCos(l) {
  const soft = l.kind & V3.mover ? 0.8 : 0.45;
  return [Math.cos(Math.min(1.5, l.half * 1.08)), Math.cos(l.half * soft)];
}
