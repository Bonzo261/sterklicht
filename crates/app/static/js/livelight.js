"use strict";
// Live licht: de bundels op de vloer, getekend op een canvas onder het
// toneel (de lampen, ophangpunten en het raster staan er in de SVG bovenop).
//
// - Via de grafische chip (WebGL) als dat kan, anders met een gewoon canvas
//   (ook als WebGL alleen in software zou draaien: dan is het canvas sneller).
// - Er wordt alleen getekend als er iets veranderd is, en hooguit zo vaak per
//   seconde als de kwaliteit toestaat.
// - Kwaliteit Laag tekent vlekken in plaats van bundels. Op Normaal gebeurt
//   dat ook vanzelf bij heel veel lampen als er geen grafische chip is.

const LIGHT_QUALITY = {
  laag: { fps: 6, beams: false, dpr: 1 },
  normaal: { fps: 30, beams: true, dpr: 1.5, simpleAbove: 120 },
  hoog: { fps: 60, beams: true, dpr: 2 },
};
/** Kleuren van de vlakken onder het licht (gelijk aan app.css). */
const LIGHT_BG = { back: [11, 12, 14], zaal: [16, 17, 20], wing: [18, 19, 23], floor: [7, 8, 10] };
/** Per lamp in `items`: x, y (lamp, SVG-maat), hoek (graden, SVG-rotatie),
 *  lengte, halve breedte, r, g, b (0–1), sterkte (0–1). */
const LIGHT_STRIDE = 9;

/** Draait WebGL zonder echte grafische chip (SwiftShader, llvmpipe)? */
function softwareGl(gl) {
  const ext = gl.getExtension("WEBGL_debug_renderer_info");
  const name = ext ? gl.getParameter(ext.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER);
  return /swiftshader|llvmpipe|softpipe|software|basic render/i.test(String(name || ""));
}

const liveLight = {
  wrap: null, svg: null, canvas: null, gl: null, ctx: null, prog: null, buf: null,
  quality: LIGHT_QUALITY[localStorage.getItem("sterklicht-livelicht-kwaliteit")] ? localStorage.getItem("sterklicht-livelicht-kwaliteit") : "normaal",
  items: new Float32Array(0), count: 0, stage: null, on: false,
  dirty: false, timer: null, raf: 0, last: 0, verts: new Float32Array(0), frames: 0,

  /** Eenmalig: canvas onder de SVG van het toneel zetten. */
  init(svgEl) {
    this.svg = svgEl;
    this.wrap = svgEl.parentNode;
    this.newCanvas();
    new ResizeObserver(() => this.request()).observe(this.wrap);
  },

  /** Nieuw canvas: WebGL proberen, anders 2D. Met `localStorage
   *  sterklicht-livelicht-gl` = 0 altijd 2D, = 1 altijd WebGL (om te vergelijken). */
  newCanvas() {
    if (this.canvas) this.canvas.remove();
    const c = document.createElement("canvas");
    c.className = "stagelight";
    c.hidden = !this.on;
    this.wrap.prepend(c);
    this.canvas = c; this.gl = null; this.ctx = null;
    // Eerst op een los canvas kijken of WebGL op een echte grafische chip draait;
    // een canvas dat eenmaal WebGL heeft gehad kan geen 2D meer.
    const opts = { alpha: false, antialias: true, premultipliedAlpha: true, preserveDrawingBuffer: false, failIfMajorPerformanceCaveat: true };
    let useGl = localStorage.getItem("sterklicht-livelicht-gl") !== "0";
    if (useGl && localStorage.getItem("sterklicht-livelicht-gl") !== "1") {
      const probe = document.createElement("canvas").getContext("webgl", opts);
      useGl = !!probe && !softwareGl(probe);
      if (probe) { const lose = probe.getExtension("WEBGL_lose_context"); if (lose) lose.loseContext(); }
    }
    const gl = useGl && c.getContext("webgl", opts);
    if (gl && this.initGl(gl)) {
      this.gl = gl;
      c.addEventListener("webglcontextlost", (e) => { e.preventDefault(); this.gl = null; });
      c.addEventListener("webglcontextrestored", () => { if (this.initGl(gl)) { this.gl = gl; this.request(); } });
    } else {
      this.ctx = c.getContext("2d", { alpha: false });
    }
  },

  initGl(gl) {
    const sh = (type, src) => {
      const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s);
      return gl.getShaderParameter(s, gl.COMPILE_STATUS) ? s : null;
    };
    const vs = sh(gl.VERTEX_SHADER,
      "attribute vec2 p; attribute vec4 c; uniform vec2 size; varying vec4 v;" +
      "void main() { v = c; gl_Position = vec4(p / size * 2.0 - 1.0, 0.0, 1.0); gl_Position.y = -gl_Position.y; }");
    const fs = sh(gl.FRAGMENT_SHADER, "precision mediump float; varying vec4 v; void main() { gl_FragColor = v; }");
    if (!vs || !fs) return false;
    const prog = gl.createProgram();
    gl.attachShader(prog, vs); gl.attachShader(prog, fs); gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return false;
    this.prog = prog;
    this.buf = gl.createBuffer();
    this.loc = { p: gl.getAttribLocation(prog, "p"), c: gl.getAttribLocation(prog, "c"), size: gl.getUniformLocation(prog, "size") };
    return true;
  },

  /** Welke manier van tekenen er nu gebruikt wordt (voor de uitleg). */
  engine() { return this.gl ? tx("grafische chip") : "processor"; },

  setQuality(q) {
    if (!LIGHT_QUALITY[q]) return;
    this.quality = q;
    localStorage.setItem("sterklicht-livelicht-kwaliteit", q);
    this.request();
  },

  setOn(on) {
    this.on = on;
    if (this.canvas) this.canvas.hidden = !on;
    if (on) this.request();
  },

  /** Afmetingen van toneel, zaal en coulissen (meters). */
  setStage(sd) { this.stage = { width: sd.width, depth: sd.depth, wings: sd.wings ?? 3, audience: sd.audience ?? 8 }; this.request(); },

  /** Nieuwe lampgegevens; tekent alleen als er iets anders is dan vorige keer. */
  set(items, count) {
    const n = count * LIGHT_STRIDE;
    let same = n === this.count * LIGHT_STRIDE;
    for (let i = 0; same && i < n; i++) if (items[i] !== this.items[i]) same = false;
    if (same) return;
    if (this.items.length < n) this.items = new Float32Array(n);
    this.items.set(items.subarray(0, n));
    this.count = count;
    this.request();
  },

  /** Tekenen inplannen, niet vaker dan de kwaliteit toestaat. */
  request() {
    this.dirty = true;
    if (!this.on || this.timer !== null || this.raf) return;
    const wait = Math.max(0, this.last + 1000 / LIGHT_QUALITY[this.quality].fps - performance.now());
    this.timer = setTimeout(() => {
      this.timer = null;
      this.raf = requestAnimationFrame(() => { this.raf = 0; if (this.dirty) this.draw(); });
    }, wait);
  },

  draw() {
    this.dirty = false;
    this.last = performance.now();
    if (!this.on || !this.stage || (!this.gl && !this.ctx)) return;
    const q = LIGHT_QUALITY[this.quality];
    const dpr = Math.min(window.devicePixelRatio || 1, q.dpr);
    const box = this.wrap.getBoundingClientRect();
    const w = Math.max(1, Math.round(box.width * dpr)), h = Math.max(1, Math.round(box.height * dpr));
    if (this.canvas.width !== w || this.canvas.height !== h) { this.canvas.width = w; this.canvas.height = h; }
    // Van SVG-maat naar pixels op het canvas.
    const m = this.svg.getScreenCTM();
    if (!m) return;
    const T = [m.a * dpr, m.b * dpr, m.c * dpr, m.d * dpr, (m.e - box.left) * dpr, (m.f - box.top) * dpr];
    let lit = 0;
    for (let i = 0; i < this.count; i++) if (this.items[i * LIGHT_STRIDE + 8] > 0) lit++;
    const beams = q.beams && !(q.simpleAbove && !this.gl && lit > q.simpleAbove);
    if (this.gl) this.drawGl(T, w, h, beams); else this.draw2d(T, w, h, beams);
    this.frames++;
  },

  /** Vlakken onder het licht: [x, y, b, h, kleur] in SVG-maat. */
  rects() {
    const s = this.stage, out = [];
    out.push([-s.wings, s.depth, s.width + 2 * s.wings, s.audience, LIGHT_BG.zaal]);
    if (s.wings > 0) out.push([-s.wings, 0, s.wings, s.depth, LIGHT_BG.wing], [s.width, 0, s.wings, s.depth, LIGHT_BG.wing]);
    out.push([0, 0, s.width, s.depth, LIGHT_BG.floor]);
    return out;
  },

  /** Hoekpunten van één lamp in pixels: bundel (driehoek) of vlek (midden + rand). */
  shape(i, T, beams) {
    const d = this.items, o = i * LIGHT_STRIDE;
    const x = d[o], y = d[o + 1], a = d[o + 2] * Math.PI / 180, len = d[o + 3], half = d[o + 4];
    const cs = Math.cos(a), sn = Math.sin(a);
    const pt = (lx, ly) => { const sx = x + lx * cs - ly * sn, sy = y + lx * sn + ly * cs; return [T[0] * sx + T[2] * sy + T[4], T[1] * sx + T[3] * sy + T[5]]; };
    if (beams) return { apex: pt(0, 0), left: pt(-half, len), right: pt(half, len) };
    const c = pt(0, len * 0.8), r = Math.max(0.3, half * 0.9) * Math.hypot(T[0], T[1]);
    return { center: c, r };
  },

  drawGl(T, w, h, beams) {
    const gl = this.gl;
    const rects = this.rects();
    const SEG = 8;
    const per = beams ? 3 : SEG * 3;
    const need = (rects.length * 6 + this.count * per) * 6;
    if (this.verts.length < need) this.verts = new Float32Array(need * 1.25 | 0);
    const v = this.verts;
    let k = 0;
    const put = (p, r, g, b, a) => { v[k++] = p[0]; v[k++] = p[1]; v[k++] = r * a; v[k++] = g * a; v[k++] = b * a; v[k++] = a; };
    const px = (x, y) => [T[0] * x + T[2] * y + T[4], T[1] * x + T[3] * y + T[5]];
    for (const [x, y, rw, rh, col] of rects) {
      const [r, g, b] = col.map((c) => c / 255);
      const p1 = px(x, y), p2 = px(x + rw, y), p3 = px(x + rw, y + rh), p4 = px(x, y + rh);
      for (const p of [p1, p2, p3, p1, p3, p4]) put(p, r, g, b, 1);
    }
    const bgVerts = k / 6;
    const d = this.items;
    for (let i = 0; i < this.count; i++) {
      const o = i * LIGHT_STRIDE, op = d[o + 8];
      if (op <= 0) continue;
      const r = d[o + 5], g = d[o + 6], b = d[o + 7];
      const s = this.shape(i, T, beams);
      if (beams) {
        put(s.apex, r, g, b, 0.95 * op); put(s.left, r, g, b, 0.2 * op); put(s.right, r, g, b, 0.2 * op);
      } else {
        for (let j = 0; j < SEG; j++) {
          const a1 = (j / SEG) * 2 * Math.PI, a2 = ((j + 1) / SEG) * 2 * Math.PI;
          put(s.center, r, g, b, 0.85 * op);
          put([s.center[0] + Math.cos(a1) * s.r, s.center[1] + Math.sin(a1) * s.r], r, g, b, 0);
          put([s.center[0] + Math.cos(a2) * s.r, s.center[1] + Math.sin(a2) * s.r], r, g, b, 0);
        }
      }
    }
    const total = k / 6;
    gl.viewport(0, 0, w, h);
    gl.clearColor(LIGHT_BG.back[0] / 255, LIGHT_BG.back[1] / 255, LIGHT_BG.back[2] / 255, 1);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.useProgram(this.prog);
    gl.uniform2f(this.loc.size, w, h);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buf);
    gl.bufferData(gl.ARRAY_BUFFER, v.subarray(0, k), gl.STREAM_DRAW);
    gl.enableVertexAttribArray(this.loc.p);
    gl.vertexAttribPointer(this.loc.p, 2, gl.FLOAT, false, 24, 0);
    gl.enableVertexAttribArray(this.loc.c);
    gl.vertexAttribPointer(this.loc.c, 4, gl.FLOAT, false, 24, 8);
    gl.disable(gl.BLEND);
    gl.drawArrays(gl.TRIANGLES, 0, bgVerts);
    // Licht telt op zoals in het echt (blend "screen"): bron + doel × (1 − bron).
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_COLOR);
    if (total > bgVerts) gl.drawArrays(gl.TRIANGLES, bgVerts, total - bgVerts);
  },

  draw2d(T, w, h, beams) {
    const ctx = this.ctx;
    const rgb = (c) => "rgb(" + c.join(",") + ")";
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.globalCompositeOperation = "source-over";
    ctx.fillStyle = rgb(LIGHT_BG.back);
    ctx.fillRect(0, 0, w, h);
    ctx.setTransform(T[0], T[1], T[2], T[3], T[4], T[5]);
    for (const [x, y, rw, rh, col] of this.rects()) { ctx.fillStyle = rgb(col); ctx.fillRect(x, y, rw, rh); }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.globalCompositeOperation = "screen";
    const d = this.items;
    for (let i = 0; i < this.count; i++) {
      const o = i * LIGHT_STRIDE, op = d[o + 8];
      if (op <= 0) continue;
      const c = [d[o + 5], d[o + 6], d[o + 7]].map((x) => Math.round(x * 255)).join(",");
      const s = this.shape(i, T, beams);
      if (beams) {
        const mx = (s.left[0] + s.right[0]) / 2, my = (s.left[1] + s.right[1]) / 2;
        const g = ctx.createLinearGradient(s.apex[0], s.apex[1], mx, my);
        g.addColorStop(0, "rgba(" + c + "," + (0.95 * op).toFixed(3) + ")");
        g.addColorStop(1, "rgba(" + c + "," + (0.2 * op).toFixed(3) + ")");
        ctx.fillStyle = g;
        ctx.beginPath(); ctx.moveTo(s.apex[0], s.apex[1]); ctx.lineTo(s.left[0], s.left[1]); ctx.lineTo(s.right[0], s.right[1]); ctx.closePath(); ctx.fill();
      } else {
        ctx.fillStyle = "rgba(" + c + "," + (0.6 * op).toFixed(3) + ")";
        ctx.beginPath(); ctx.arc(s.center[0], s.center[1], s.r * 0.9, 0, 2 * Math.PI); ctx.fill();
      }
    }
  },
};
