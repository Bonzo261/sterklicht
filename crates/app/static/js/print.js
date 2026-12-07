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
    el("div", { class: "dipon" }, on.length ? "aan: " + on.join(", ") : "alles uit"));
}

function sortedFixtures(order) {
  const list = fixtures().slice();
  const places = (S.show.stage && S.show.stage.places) || {};
  if (order === "address") list.sort((a, b) => a.universe - b.universe || a.address - b.address || a.number - b.number);
  else if (order === "place") list.sort((a, b) => {
    const pa = places[a.number], pb = places[b.number];
    if (!pa || !pb) return (pa ? -1 : pb ? 1 : 0) || a.number - b.number;
    return pb.y - pa.y || pa.x - pb.x || a.number - b.number;  // achteraan eerst, dan links → rechts
  });
  else list.sort((a, b) => a.number - b.number);
  return list;
}

function fmtM(v) { return (Math.round(v * 100) / 100).toString().replace(".", ","); }

function printPlan(list) {
  const NS = "http://www.w3.org/2000/svg";
  const s = (tag, attrs, text) => {
    const e = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
    if (text !== undefined) e.textContent = text;
    return e;
  };
  const sd = S.show.stage, places = sd.places || {};
  const root = s("svg", { viewBox: [-1, -1.2, sd.width + 2, sd.depth + 3.4].join(" "), class: "printplan" });
  root.append(s("rect", { class: "floor", x: 0, y: 0, width: sd.width, height: sd.depth }));
  for (let x = 1; x < sd.width; x++) root.append(s("line", { class: "grid", x1: x, y1: 0, x2: x, y2: sd.depth }));
  for (let y = 1; y < sd.depth; y++) root.append(s("line", { class: "grid", x1: 0, y1: y, x2: sd.width, y2: y }));
  root.append(s("line", { class: "edge", x1: 0, y1: sd.depth, x2: sd.width, y2: sd.depth }));
  root.append(s("text", { class: "aud", x: sd.width / 2, y: sd.depth + 1.6, "text-anchor": "middle" }, "PUBLIEK"));
  root.append(s("text", { class: "dim", x: sd.width, y: -0.4, "text-anchor": "end" }, fmtM(sd.width) + " × " + fmtM(sd.depth) + " m · raster 1 m"));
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
    el("h1", null, "Patchlijst" + (S.show.name ? " · " + S.show.name : "")),
    el("div", null, list.length + (list.length === 1 ? " armatuur" : " armaturen") + " · gesorteerd " +
      ({ number: "op nummer", address: "op adres", place: "op plek" })[order] + " · " +
      now.toLocaleDateString("nl-NL") + " " + now.toLocaleTimeString("nl-NL", { hour: "2-digit", minute: "2-digit" }))));
  const head = ["", "Nr", "Naam", "Type", "Modus", "Adres", "Kan.", "t/m"];
  if (dip) head.push("DIP-switches");
  if (anyPlaced) head.push("Plek (x · y · hoogte)");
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
      el("td", null, f.mode),
      el("td", { class: "addr" }, f.universe + "." + f.address),
      el("td", null, String(f.footprint)),
      el("td", null, f.universe + "." + (f.address + f.footprint - 1)),
      dip ? dipCell(f.address) : null,
      anyPlaced ? el("td", null, p ? fmtM(p.x) + " · " + fmtM(p.y) + " · " + fmtM(p.height) + " m" : "–") : null));
  }
  out.append(el("table", null, el("thead", null, el("tr", null, head.map((h) => el("th", null, h)))), body));
  out.append(el("p", { class: "foot" }, "Adres = universe.startadres. Plek: x vanaf links (gezien vanuit de zaal), y vanaf de voorrand. Vakje vooraan om af te vinken."));
  if (plan && anyPlaced) {
    out.append(el("section", { class: "planpage" }, el("h2", null, "Toneelplattegrond"), printPlan(list)));
  }
}

$("patch-print").onclick = () => {
  if (!fixtures().length) { message("Nog niets gepatcht om af te drukken.", true); return; }
  const placed = Object.keys((S.show.stage && S.show.stage.places) || {}).length > 0;
  $("pr-plan").disabled = !placed;
  $("pr-plan").parentElement.title = placed ? "" : "Zet eerst lampen op het toneel (tabblad Toneel).";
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
