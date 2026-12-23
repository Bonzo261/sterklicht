"use strict";
// Patchlijst om af te drukken: nummer, naam, type, adres en DIP-switches,
// en desgewenst de toneelplattegrond met per lamp nummer en adres.

const pr = { order: "number" };

function dipSwitches(address) {
  // Schakelaar k staat voor 2^(k-1). Adres 512 heeft schakelaar 10 nodig.
  const count = address >= 512 ? 10 : 9;
  return Array.from({ length: count }, (_, i) => (address >> i) & 1);
}

function dipCell(address) {
  const bits = dipSwitches(address);
  const on = bits.map((b, i) => (b ? i + 1 : 0)).filter(Boolean);
  return el("td", { class: "dip" },
    el("span", { class: "dipbox" }, bits.map((b, i) => el("span", { class: b ? "sw on" : "sw" }, el("i"), el("small", null, String(i + 1))))),
    el("div", { class: "dipon" }, on.length ? tx`aan: ${on.join(", ")}` : tx("alles uit")));
}

function rigY(id) { const r = (S.show.stage.positions || []).find((q) => q.id === id); return r ? (r.y1 + r.y2) / 2 : 0; }

function sortedFixtures(order) {
  const list = fixtures().slice();
  const places = (S.show.stage && S.show.stage.places) || {};
  if (order === "address") list.sort((a, b) => a.universe - b.universe || a.address - b.address || a.number - b.number);
  else if (order === "place") list.sort((a, b) => {
    const pa = places[a.number], pb = places[b.number];
    if (!pa || !pb) return (pa ? -1 : pb ? 1 : 0) || a.number - b.number;
    // Per ophangpunt bij elkaar (achteraan eerst), dan links → rechts.
    const ra = pa.on ?? 1e9, rb = pb.on ?? 1e9;
    if (ra !== rb) { const ya = ra === 1e9 ? pa.y : rigY(ra), yb = rb === 1e9 ? pb.y : rigY(rb); return yb - ya || ra - rb; }
    return pb.y - pa.y || pa.x - pb.x || a.number - b.number;
  });
  else list.sort((a, b) => a.number - b.number);
  return list;
}

function fmtM(v) { return (Math.round(v * 100) / 100).toString().replace(".", DEC); }

function printPlan(list) {
  const NS = "http://www.w3.org/2000/svg";
  const s = (tag, attrs, text) => {
    const e = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
    if (text !== undefined) e.textContent = text;
    return e;
  };
  const sd = S.show.stage, places = sd.places || {};
  const wg = sd.wings ?? 3, au = sd.audience ?? 8;
  // Alleen zaal en coulissen tekenen als daar iets hangt; anders het toneel groot.
  const all = [...Object.values(places), ...(sd.positions || []).flatMap((r) => [{ x: r.x1, y: r.y1 }, { x: r.x2, y: r.y2 }])];
  const minX = Math.min(0, ...all.map((q) => q.x)) - 1, maxX = Math.max(sd.width, ...all.map((q) => q.x)) + 1;
  const minY = Math.min(0, ...all.map((q) => q.y)) - 1.2;
  const root = s("svg", { viewBox: [Math.max(-wg - 0.6, minX), -1.2, Math.min(sd.width + wg + 0.6, maxX) - Math.max(-wg - 0.6, minX), sd.depth - Math.max(-au, minY) + 2.6].join(" "), class: "printplan" });
  root.append(s("rect", { class: "floor", x: 0, y: 0, width: sd.width, height: sd.depth }));
  for (const r of sd.positions || []) {
    const ax = r.x1, ay = sd.depth - r.y1, bx = r.x2, by = sd.depth - r.y2;
    if (r.kind === "tower") root.append(s("rect", { class: "rig", x: ax - 0.25, y: ay - 0.25, width: 0.5, height: 0.5 }));
    else root.append(s("line", { class: "rig", x1: ax, y1: ay, x2: bx, y2: by }));
    root.append(s("text", { class: "rigname", x: Math.min(ax, bx) + (r.kind === "bar" ? 0.05 : 0), y: Math.min(ay, by) - (r.kind === "tower" ? 0.4 : 0.12),
      "text-anchor": r.kind === "bar" ? "start" : "middle" }, r.name + (r.kind === "tower" ? "" : " · " + r.height + " m")));
  }
  for (let x = 1; x < sd.width; x++) root.append(s("line", { class: "grid", x1: x, y1: 0, x2: x, y2: sd.depth }));
  for (let y = 1; y < sd.depth; y++) root.append(s("line", { class: "grid", x1: 0, y1: y, x2: sd.width, y2: y }));
  root.append(s("line", { class: "edge", x1: 0, y1: sd.depth, x2: sd.width, y2: sd.depth }));
  root.append(s("text", { class: "aud", x: sd.width / 2, y: sd.depth - Math.max(-au, minY) + 1.1, "text-anchor": "middle" }, tx("PUBLIEK")));
  root.append(s("text", { class: "dim", x: sd.width, y: -0.4, "text-anchor": "end" }, tx`${fmtM(sd.width)} × ${fmtM(sd.depth)} m · raster 1 m`));
  for (const f of list) {
    const p = places[f.number]; if (!p) continue;
    const g = s("g", { transform: "translate(" + p.x + " " + (sd.depth - p.y) + ")" });
    g.append(f.moving_head
      ? s("rect", { class: "lamp", x: -0.3, y: -0.3, width: 0.6, height: 0.6, rx: 0.08 })
      : s("circle", { class: "lamp", r: 0.3 }));
    g.append(s("text", { class: "num", y: 0.1, "text-anchor": "middle" }, String(f.number)));
    g.append(s("text", { class: "addr", y: 0.62, "text-anchor": "middle" }, f.universe + "." + f.address));
    root.append(g);
  }
  return root;
}

function buildPrintout() {
  const order = pr.order, dip = $("pr-dip").checked, plan = $("pr-plan").checked;
  const list = sortedFixtures(order);
  const places = (S.show.stage && S.show.stage.places) || {};
  const anyPlaced = list.some((f) => places[f.number]);
  const now = new Date();
  const out = $("printout"); out.replaceChildren();
  out.append(el("header", null,
    el("h1", null, tx`Patchlijst${S.show.name ? " · " + S.show.name : ""}`),
    el("div", null, tx`${list.length + (list.length === 1 ? tx(" armatuur") : tx(" armaturen"))} · gesorteerd ${({ number: tx("op nummer"), address: tx("op adres"), place: tx("op plek") })[order]} · ${now.toLocaleDateString(LOCALE)} ${now.toLocaleTimeString(LOCALE, { hour: "2-digit", minute: "2-digit" })}`)));
  const head = ["", tx("Nr"), tx("Naam"), "Type", tx("Modus"), tx("Adres"), tx("Kan."), tx("t/m")];
  if (dip) head.push(tx("DIP-switches"));
  if (anyPlaced) head.push(tx("Ophangpunt"), tx("Plek (x · y · hoogte)"));
  const body = el("tbody");
  let lastUni = null;
  for (const f of list) {
    if (order === "address" && f.universe !== lastUni) {
      body.append(el("tr", { class: "uni" }, el("td", { colspan: head.length }, "Universe " + f.universe)));
      lastUni = f.universe;
    }
    const p = places[f.number];
    body.append(el("tr", null,
      el("td", { class: "tick" }, el("span")),
      el("td", { class: "nr" }, String(f.number)),
      el("td", null, f.label || ""),
      el("td", null, f.type_name),
      el("td", null, txMode(f.mode)),
      el("td", { class: "addr" }, f.universe + "." + f.address),
      el("td", null, String(f.footprint)),
      el("td", null, f.universe + "." + (f.address + f.footprint - 1)),
      dip ? dipCell(f.address) : null,
      anyPlaced ? el("td", null, p && p.on ? ((S.show.stage.positions || []).find((r) => r.id === p.on) || {}).name || "–" : "–") : null,
      anyPlaced ? el("td", null, p ? fmtM(p.x) + " · " + fmtM(p.y) + " · " + fmtM(p.height) + " m" : "–") : null));
  }
  out.append(el("table", null, el("thead", null, el("tr", null, head.map((h) => el("th", null, h)))), body));
  out.append(el("p", { class: "foot" }, tx("Adres = universe.startadres. Plek: x vanaf links (gezien vanuit de zaal), y vanaf de voorrand. Vakje vooraan om af te vinken.")));
  if (plan && anyPlaced) {
    out.append(el("section", { class: "planpage" }, el("h2", null, tx("Toneelplattegrond")), printPlan(list)));
  }
}

$("patch-print").onclick = () => {
  if (!fixtures().length) { message(tx("Nog niets gepatcht om af te drukken."), true); return; }
  const placed = Object.keys((S.show.stage && S.show.stage.places) || {}).length > 0;
  $("pr-plan").disabled = !placed;
  $("pr-plan").parentElement.title = placed ? "" : tx("Zet eerst lampen op het toneel (tabblad Toneel).");
  $("printdlg").showModal();
};
for (const b of document.querySelectorAll("#pr-order button")) b.onclick = () => {
  pr.order = b.dataset.order;
  for (const x of document.querySelectorAll("#pr-order button")) x.classList.toggle("on", x === b);
};
$("pr-cancel").onclick = () => $("printdlg").close();
$("pr-go").onclick = () => {
  buildPrintout();
  $("printdlg").close();
  $("printout").hidden = false;
  document.body.classList.add("printing");
  // Na het afdrukvenster weer terug naar de gewone weergave.
  const done = () => { document.body.classList.remove("printing"); $("printout").hidden = true; };
  window.addEventListener("afterprint", done, { once: true });
  setTimeout(() => window.print(), 50);
};
