"use strict";
// RDM: lampen op afstand vinden en instellen (Beheer › RDM-lampen), en de
// gegevens van de lampen naast de patch.

let rdm = { devices: [], lines: [], searching: false };

function rdmName(d) {
  const det = d.details;
  if (!det) return d.uid;
  return det.label || det.model || d.uid;
}
function rdmModel(d) {
  const det = d.details;
  if (!det) return "";
  return [det.manufacturer, det.model].filter(Boolean).join(" · ");
}
function rdmMode(d) {
  const det = d.details;
  if (!det || !det.info.personality_count) return "";
  const p = det.personalities.find((x) => x.index === det.info.personality);
  const name = p && p.name ? p.name : tx`modus ${det.info.personality}`;
  return /\d/.test(name) ? name : tx`${name} (${det.info.footprint} kan.)`;
}
function rdmAddress(d) {
  const a = d.details && d.details.info.start_address;
  return a ? d.universe + "." + a : "–";
}
function rdmVia(d) {
  return d.via.kind === "artnet" ? "Art-Net " + d.via.node : "USB " + d.via.port;
}

/** Gepatchte armaturen die op hetzelfde adres staan als deze lamp. */
function rdmFixtures(d) {
  const a = d.details && d.details.info.start_address;
  if (!a || !S.show) return [];
  return fixtures().filter((f) => f.universe === d.universe && f.address === a);
}
/** Overlapt de lamp met armaturen op een ander adres? */
function rdmOverlap(d) {
  const info = d.details && d.details.info;
  if (!info || !info.start_address || !S.show) return [];
  const lo = info.start_address, hi = lo + Math.max(1, info.footprint) - 1;
  return fixtures().filter((f) => f.universe === d.universe && f.address !== lo && f.address <= hi && f.address + Math.max(1, f.footprint) - 1 >= lo);
}

function rdmPatchCell(d) {
  const same = rdmFixtures(d);
  if (same.length) {
    const f = same[0];
    const warn = d.details.info.footprint !== f.footprint;
    return el("span", { class: warn ? "rdmwarn" : "rdmok", title: warn ? tx`De lamp gebruikt ${d.details.info.footprint} kanalen, de patch ${f.footprint}. Kies op de lamp de modus die bij de patch hoort (Instellen…), of wissel het armatuur in Patch.` : tx("Adres klopt met de patch") },
      (warn ? "⚠ " : "✓ ") + f.number + (f.label ? " " + f.label : "") + (warn ? tx(" · kanalen verschillen") : ""));
  }
  const over = rdmOverlap(d);
  if (over.length) return el("span", { class: "rdmwarn", title: tx("Deze lamp gebruikt kanalen die in de patch al bij een ander armatuur horen.") }, tx`⚠ botst met ${over.map((f) => f.number).join(", ")}`);
  return el("span", { class: "muted" }, tx("niet gepatcht"));
}

function renderRdm() {
  const m = rdm;
  $("rdm-find").disabled = m.searching;
  $("rdm-find").textContent = m.searching ? tx("Zoeken…", "bezig") : (m.devices.length ? tx("Opnieuw zoeken") : tx("Zoeken"));
  $("rdm-offall").disabled = !m.devices.some((d) => d.identify);
  const info = $("rdm-info");
  info.textContent = m.error || m.progress || m.message || tx("Zoek de RDM-lampen op je uitgangen. Je ziet per lamp het type, het DMX-adres en de modus, en je kunt ze op afstand instellen.");
  info.classList.toggle("warn", !!m.error);
  const lines = $("rdm-lines"); lines.replaceChildren();
  for (const l of m.lines || []) lines.append(el("li", null, l));
  const body = $("rdm-rows"); body.replaceChildren();
  $("rdm-table").hidden = !m.devices.length;
  for (const d of m.devices) {
    const det = d.details;
    body.append(el("tr", { class: d.identify ? "identify" : "" },
      el("td", null, el("b", null, rdmName(d)),
        el("div", { class: "muted small" }, rdmModel(d) || (d.busy ? tx("uitlezen…") : "")),
        d.error ? el("div", { class: "small rdmwarn" }, d.error) : null),
      el("td", { class: "mono small" }, d.uid, el("div", { class: "muted small" }, d.category || "")),
      el("td", null, rdmVia(d), el("div", { class: "muted small" }, "universe " + d.universe)),
      el("td", { class: "num" }, rdmAddress(d)),
      el("td", null, rdmMode(d) || el("span", { class: "muted" }, det ? "–" : "")),
      el("td", null, det ? rdmPatchCell(d) : ""),
      el("td", { class: "act" },
        el("button", { type: "button", class: "small" + (d.identify ? " on" : ""), disabled: d.busy, title: tx("De lamp laat zich zien (knipperen of bewegen, verschilt per lamp)"), onclick: () => send({ type: "rdm_identify", uid: d.uid, on: !d.identify }) }, d.identify ? tx("Identify uit") : "Identify"), " ",
        el("button", { type: "button", class: "small", disabled: d.busy || !det, onclick: () => rdmEdit(d) }, tx("Instellen…")), " ",
        el("button", { type: "button", class: "small", disabled: !det || !det.info.start_address, title: tx("Deze lamp in Patch toevoegen, met dit adres"), onclick: () => rdmPatch(d) }, tx("Patchen…")), " ",
        el("button", { type: "button", class: "small", disabled: d.busy, title: tx("Opnieuw uitlezen"), onclick: () => send({ type: "rdm_refresh", uid: d.uid }) }, "↻"))));
  }
  if (typeof renderPatch === "function" && S.show) renderPatch();
}

async function rdmEdit(d) {
  const det = d.details, info = det.info;
  const fixturesHere = S.show ? fixtures().filter((f) => f.universe === d.universe) : [];
  const fields = [
    { text: tx`Dit gaat via RDM naar de lamp zelf. Het adres kan alleen binnen universe ${d.universe} (de lijn waar de lamp aan hangt). Lukt iets niet, dan zie je de melding van de lamp.` },
    { id: "label", label: tx("Naam op de lamp (max. 32 tekens)"), value: det.label || "", wide: true },
    { id: "address", label: tx("DMX-adres (1–512)"), value: String(info.start_address || ""), inputmode: "numeric", row: 0 },
  ];
  if (fixturesHere.length) fields.push({ id: "fixture", label: tx("of: adres van armatuur uit de patch"), row: 0, value: "", options: [["", "–"]].concat(fixturesHere.map((f) => [String(f.number), tx`${f.number + (f.label ? " " + f.label : "")} · ${f.type_name} · ${f.universe}.${f.address} (${f.footprint} kan.)`])) });
  if (det.personalities.length > 1) fields.push({ id: "mode", label: tx("Modus"), wide: true, value: String(info.personality), options: det.personalities.map((p) => [String(p.index), (p.name || tx`modus ${p.index}`) + (p.footprint ? tx` (${p.footprint} kan.)` : "")]) });
  const r = await ask(tx`Lamp ${rdmName(d)} instellen`, fields, tx("Versturen"));
  if (!r) return;
  const change = {};
  let address = r.fixture ? (fixtures().find((f) => String(f.number) === r.fixture) || {}).address : Number(String(r.address).trim());
  if (r.fixture) {
    // Bij een armatuur uit de patch ook de modus kiezen met hetzelfde aantal kanalen.
    const f = fixtures().find((x) => String(x.number) === r.fixture);
    const p = det.personalities.find((x) => x.footprint === f.footprint);
    if (f && f.footprint !== info.footprint && p && (!r.mode || Number(r.mode) === info.personality)) r.mode = String(p.index);
  }
  if (!Number.isInteger(address) || address < 1 || address > 512) { message(tx("Een DMX-adres is een getal van 1 t/m 512."), true); return; }
  if (address !== info.start_address) change.address = address;
  if (r.label !== (det.label || "")) change.label = r.label;
  if (r.mode && Number(r.mode) !== info.personality) change.personality = Number(r.mode);
  if (!Object.keys(change).length) return;
  send({ type: "rdm_set", uid: d.uid, change });
}

/** Naar Patch, met universe, adres en naam al ingevuld; het type kiest Sterklicht als het een bekend profiel ziet. */
function rdmPatch(d) {
  const det = d.details;
  showTab("patch");
  if (typeof resetForm === "function") resetForm();
  const want = (det.model || "").toLowerCase(), maker = (det.manufacturer || "").toLowerCase();
  const t = want && types().find((x) => x.name.toLowerCase() === want && (!maker || (x.manufacturer || "").toLowerCase().includes(maker.split(" ")[0])))
    || (want && types().find((x) => !x.builtin && want.includes(x.name.toLowerCase())));
  if (t) {
    $("pf-type").value = t.key; fillModes();
    const mode = t.modes.find((m) => m.footprint === det.info.footprint);
    if (mode) { $("pf-mode").value = mode.name; }
  }
  $("pf-universe").value = String(d.universe);
  $("pf-address").value = String(det.info.start_address);
  addressTouched = true;
  if (det.label) $("pf-label").value = det.label;
  autoFill();
  message(t ? tx("Ingevuld vanuit RDM: controleer type en modus en kies Toevoegen.")
    : tx`Universe en adres zijn ingevuld vanuit RDM. Kies zelf het type (${rdmModel(d) || tx("onbekend")}, ${det.info.footprint} kanalen) en dan Toevoegen.`);
}

/** Cel in de patchlijst: welke RDM-lamp er op dit adres zit. */
function rdmCellForFixture(f) {
  if (!rdm.devices.length) return "";
  const d = rdm.devices.find((x) => x.details && x.universe === f.universe && x.details.info.start_address === f.address);
  if (!d) return el("span", { class: "muted", title: tx("Geen RDM-lamp op dit adres gevonden") }, "–");
  const warn = d.details.info.footprint !== f.footprint;
  return el("span", { class: warn ? "rdmwarn" : "rdmok", title: rdmModel(d) + " · " + d.uid + (warn ? tx` · de lamp gebruikt ${d.details.info.footprint} kanalen, de patch ${f.footprint}` : "") },
    (warn ? "⚠ " : "✓ ") + rdmName(d) + (warn ? tx` (${d.details.info.footprint} kan.)` : ""));
}

on("rdm", (m) => { rdm = m; renderRdm(); });
$("rdm-find").onclick = () => send({ type: "rdm_discover" });
$("rdm-offall").onclick = () => send({ type: "rdm_identify_off" });
on("showdata", () => { if (rdm.devices.length) renderRdm(); });
