// Tekent de kop op de pagina "Podiumverlichting uitgelegd" (site/): een
// paspop, per lamp één beeld. De pagina telt de beelden bij elkaar op,
// net zoals licht dat doet.
//
//   node tools/lichtrichting.js map/     (schrijft map/*.ppm)
//   ffmpeg -i map/recht.ppm -quality 82 site/img/licht/recht.webp   (en zo de rest)
const fs = require("fs");
const path = require("path");
const [uit = ".", B = 560] = process.argv.slice(2);
const b = +B, h = Math.round(b * 1.1), PER = 2;

// ---- Vorm: afstand tot de paspop (x rechts, y omhoog, z naar de zaal) --------
const bol = (x, y, z, r) => Math.hypot(x, y, z) - r;
const ei = (x, y, z, a, c, d) => {
  const k = Math.hypot(x / a, y / c, z / d), g = Math.hypot(x / (a * a), y / (c * c), z / (d * d));
  return g < 1e-6 ? -Math.min(a, c, d) : (k * (k - 1)) / g;
};
const staaf = (x, y, z, ay, az, by, bz, r1, r2) => {
  const dy = by - ay, dz = bz - az, t = Math.min(1, Math.max(0, ((y - ay) * dy + (z - az) * dz) / (dy * dy + dz * dz)));
  return Math.hypot(x, y - ay - t * dy, z - az - t * dz) - (r1 + (r2 - r1) * t);
};
const samen = (p, q, k) => { const t = Math.max(k - Math.abs(p - q), 0) / k; return Math.min(p, q) - t * t * k * .25; };
const zonder = (p, q, k) => -samen(-p, q, k);
function vorm(X, y, z) {
  const x = Math.abs(X);
  let d = samen(ei(x, y - .2, z + .12, .7, .84, .86), ei(x, y + .36, z - .1, .47, .6, .56), .32);
  if (y > -1.3) {
    d = samen(d, bol(x - .36, y + .12, z - .4, .17), .22);
    d = samen(d, bol(x, y + .78, z - .5, .13), .22);
    d = samen(d, ei(x - .2, y - .2, z - .64, .2, .06, .1), .13);
    d = zonder(d, bol(x - .25, y - .05, z - .86, .16), .14);
    d = samen(d, ei(x - .25, y - .05, z - .57, .125, .085, .12), .03);
    d = samen(d, staaf(x, y, z, .2, .66, -.15, .88, .045, .085), .09);
    d = samen(d, bol(x - .075, y + .18, z - .77, .055), .06);
    d = samen(d, ei(x, y + .4, z - .655, .17, .035, .07), .035);
    d = samen(d, ei(x, y + .485, z - .645, .14, .045, .075), .035);
    d = samen(d, ei(x - .7, y - .02, z + .1, .06, .19, .12), .05);
  }
  d = samen(d, staaf(x, y, z, -.6, -.2, -1.6, -.28, .33, .37), .16);
  const s = Math.max(0, x - .95);
  d = samen(d, Math.hypot(s, y + 1.78 + x * .16, z + .26) - .3, .42);
  return samen(d, ei(x, y + 2.35, z + .16, 1.12, .85, .5), .3);
}

// ---- Lampen: richting naar de lamp toe, sterkte en kleur ----------------------
const WARM = [1, .93, .82], WIT = [1, 1, 1], BLAUW = [.5, .66, 1];
const lampen = {
  recht: [0, .12, 1, 1, WARM], links: [-1, .95, 1, 1.25, WARM], rechts: [1, .95, 1, 1.25, WARM],
  zij: [-1, .12, -.05, 1.35, WIT], tegen: [.22, 1.15, -1, 2.6, BLAUW], boven: [0, 1, .12, 1.35, WIT], onder: [0, -1, .8, 1.1, WIT],
};
const buf = Object.fromEntries(Object.keys(lampen).map((n) => [n, new Float32Array(b * h)]));
const OOG = [0, -.35, 7.5];
for (let j = 0; j < h; j++) for (let i = 0; i < b; i++) for (let s = 0; s < PER * PER; s++) {
  const u = ((i + ((s % PER) + .5) / PER) / b - .5) * 3.1, v = (.5 - (j + (Math.floor(s / PER) + .5) / PER) / h) * 3.1 * h / b;
  const l = Math.hypot(u, v, OOG[2]), r = [u / l, v / l, -OOG[2] / l];
  let t = 5.8, d = 1;
  for (let n = 0; n < 90 && t < 9.5; n++) { d = vorm(r[0] * t, OOG[1] + r[1] * t, OOG[2] + r[2] * t); if (d < .0015) break; t += d * .85; }
  if (d >= .0015) continue;
  const p = [r[0] * t, OOG[1] + r[1] * t, OOG[2] + r[2] * t], e = .003;
  let N = [vorm(p[0] + e, p[1], p[2]) - vorm(p[0] - e, p[1], p[2]), vorm(p[0], p[1] + e, p[2]) - vorm(p[0], p[1] - e, p[2]), vorm(p[0], p[1], p[2] + e) - vorm(p[0], p[1], p[2] - e)];
  const nl = Math.hypot(...N); N = N.map((q) => q / nl);
  for (const naam in lampen) {
    const [a, c, f, sterk] = lampen[naam], ll = Math.hypot(a, c, f), L = [a / ll, c / ll, f / ll];
    const lam = N[0] * L[0] + N[1] * L[1] + N[2] * L[2];
    if (lam <= 0) continue;
    let sch = 1;
    for (let q = .03, n = 0; n < 45 && q < 3; n++) { const w = vorm(p[0] + N[0] * .01 + L[0] * q, p[1] + N[1] * .01 + L[1] * q, p[2] + N[2] * .01 + L[2] * q); sch = Math.min(sch, (14 * w) / q); if (sch < .004) { sch = 0; break; } q += Math.max(.02, w * .8); }
    const H = [L[0] - r[0], L[1] - r[1], L[2] - r[2]], hl = Math.hypot(...H);
    const glans = Math.pow(Math.max(0, (N[0] * H[0] + N[1] * H[1] + N[2] * H[2]) / hl), 28) * .16;
    buf[naam][j * b + i] += (sch * sterk * (lam * .62 + glans * lam)) / (PER * PER);
  }
}
for (const naam in buf) {
  const g = Buffer.alloc(b * h * 3), kleur = lampen[naam][4];
  buf[naam].forEach((w, i) => kleur.forEach((k, c) => { g[i * 3 + c] = Math.round(255 * k * Math.pow(1 - Math.exp(-1.5 * w), 1 / 2.2)); }));
  fs.writeFileSync(path.join(uit, naam + ".ppm"), Buffer.concat([Buffer.from(`P6\n${b} ${h}\n255\n`), g]));
}
