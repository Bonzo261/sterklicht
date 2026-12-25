"use strict";
// Beheer: netwerk, showbestand, back-ups, MIDI-apparaten, tablet en schermen.

let admin = null;

// Beheer is verdeeld in onderdelen; links kies je welk onderdeel je ziet.
function adminGroup(key) {
  const keys = [...document.querySelectorAll("#adminnav button")].map((b) => b.dataset.group);
  if (!keys.includes(key)) key = keys[0];
  localStorage.setItem("sterklicht-beheer", key);
  for (const b of document.querySelectorAll("#adminnav button")) b.classList.toggle("on", b.dataset.group === key);
  for (const g of document.querySelectorAll(".admgroup")) g.hidden = g.dataset.group !== key;
  const body = document.querySelector(".adminbody");
  if (body) body.scrollTop = 0;
}
for (const b of document.querySelectorAll("#adminnav button")) b.onclick = () => adminGroup(b.dataset.group);
adminGroup(localStorage.getItem("sterklicht-beheer"));

on("tab", (tab) => {
  if (tab !== "admin") return;
  document.querySelector(".adminbody").scrollTop = 0;
  send({ type: "get_admin" });
  send({ type: "getbackups" });
  if (UPD && UPD.os) send({ type: "osnet_get" });
  renderScreens();
  renderNetSummary();
});

// --- Netwerk -------------------------------------------------------------------
function renderNetSummary() {
  if (!netInfo) return;
  const s = netInfo.settings, parts = [];
  if (s.artnet) parts.push("Art-Net " + (s.artnet_nodes.length ? tx`naar ${s.artnet_nodes.map((n) => n.ip + (n.universes.length ? " (U " + listText(n.universes) + ")" : "")).join(", ")}` : "broadcast"));
  if (s.sacn) parts.push("sACN " + (s.sacn_target ? tx`naar ${s.sacn_target}` : "multicast"));
  const used = [...new Set((S.show ? S.show.fixtures : []).map((f) => f.universe))].sort((a, b) => a - b);
  $("adm-universes").textContent = tx`Universes: ${s.universes}` + " · " + (used.length ? tx`met lampen, dus het netwerk op: ${used.join(", ")}` : tx("nog geen lampen, dus er gaat niets het netwerk op"));
  const missed = missedUniverses(s);
  $("adm-missed").hidden = !missed.length;
  $("adm-missed").textContent = tx`Let op: op universe ${missed.join(", ")} zitten lampen, maar geen enkele node krijgt die. Kies ze bij Uitgangen instellen.`;
  const iface = s.interface ? tx`netwerkkaart ${s.interface}` : tx("netwerkkaart automatisch");
  $("adm-net").textContent = (parts.length ? parts.join(" · ") + " · " + iface : tx("Geen netwerkuitgang aan"));
  const kinds = { udmx: "uDMX", pro: "DMX USB Pro", open: "Open DMX", mdmx: "NX-DMX", umx2: "UMX2" };
  const usb = (s.usb || []).map((u) => kinds[u.kind] + " → universe " + u.universe);
  $("adm-usb").textContent = usb.length ? "USB: " + usb.join(" · ") : tx("Geen USB-DMX-adapter ingesteld.");
}
on("network", renderNetSummary);
on("showdata", renderNetSummary);

// --- Art-Net-nodes ---------------------------------------------------------------
let nodeList = [];
function portsLabel(n) {
  const outs = n.ports.filter((p) => p.output);
  if (!outs.length) return tx("geen uitgangen");
  return outs.map((p) => String.fromCharCode(65 + p.index) + ": " + p.universe + (p.active ? " ●" : "")).join("  ");
}
function renderNodes(m) {
  if (m) {
    // Na het instellen komt alleen die ene node terug: de rest blijft staan.
    if (!m.searching) nodeList = m.message ? nodeList.filter((n) => !m.nodes.some((x) => x.ip === n.ip)).concat(m.nodes).sort((a, b) => a.ip.localeCompare(b.ip, undefined, { numeric: true })) : m.nodes;
    $("nodes-find").disabled = m.searching;
    $("nodes-find").textContent = m.searching ? tx("Zoeken…", "bezig") : tx("Opnieuw zoeken");
    $("nodes-info").textContent = m.error ? m.error
      : m.searching ? tx("Even wachten, de nodes krijgen een paar seconden om te antwoorden…")
      : (m.message ? m.message + " " : "") + (nodeList.length ? tx`${nodeList.length + (nodeList.length === 1 ? tx(" node gevonden.") : tx(" nodes gevonden."))} ● = er gaat nu DMX over die uitgang.`
        : tx("Geen nodes gevonden. Staan ze aan, zit de kabel goed en zit de computer in hetzelfde netwerk (bijv. 2.x.x.x of 10.x.x.x)?"));
    $("nodes-info").classList.toggle("warn", !!m.error);
    if (m.searching) return;
  }
  const body = $("nodes"); body.replaceChildren();
  for (const n of nodeList) {
    body.append(el("tr", null,
      el("td", null, el("b", null, n.short_name || tx("(geen naam)")), n.long_name && n.long_name !== n.short_name ? el("div", { class: "muted small" }, n.long_name) : null),
      el("td", null, n.ip + (n.bind_index > 1 ? tx` · blok ${n.bind_index}` : ""), n.mac ? el("div", { class: "muted small" }, n.mac) : null),
      el("td", null, portsLabel(n)),
      el("td", { class: "muted small" }, n.report),
      el("td", { class: "act" },
        el("button", { type: "button", class: "small", onclick: () => editNode(n) }, tx("Instellen…")), " ",
        el("button", { type: "button", class: "small", title: tx`Opent http://${n.ip} in de browser`, onclick: () => send({ type: "artnet_web", ip: n.ip }) }, tx("Webinterface openen")))));
  }
}
async function editNode(n) {
  const outs = n.ports.filter((p) => p.output);
  const fields = [
    { text: tx`Dit stuurt een ArtAddress naar ${n.ip}. Niet elke node laat zich zo instellen; na het versturen wordt de node opnieuw gevraagd, zodat je ziet of het gelukt is. Alle uitgangen van één node liggen in hetzelfde blok van 16 universes (1–16, 17–32, …).` },
    { id: "short", label: tx("Korte naam (max. 17 tekens)"), value: n.short_name, row: 0 },
    { id: "long", label: tx("Lange naam"), value: n.long_name, row: 0, wide: true },
    ...outs.map((p) => ({ id: "u" + p.index, label: tx`Uitgang ${String.fromCharCode(65 + p.index)}`, value: String(p.universe), inputmode: "numeric", row: 1 })),
  ];
  const r = await ask(tx`Node ${n.short_name || n.ip} instellen`, fields, tx("Versturen"));
  if (!r) return;
  const universes = [0, 1, 2, 3].map((i) => {
    const v = r["u" + i];
    if (v === undefined || String(v).trim() === "") return null;
    const p = n.ports.find((x) => x.index === i);
    const u = Number(v);
    return p && u === p.universe ? null : u;
  });
  // Bij één gewijzigde uitgang ook de andere meesturen: ze delen het blok.
  if (universes.some((u) => u !== null)) for (const p of outs) if (universes[p.index] === null) universes[p.index] = Number(r["u" + p.index]) || p.universe;
  const set = universes.filter((u) => u !== null);
  if (set.some((u) => !Number.isInteger(u) || u < 1 || u > 32768)) { message(tx("Een universe is een getal van 1 t/m 32768."), true); return; }
  if (set.length && set.some((u) => Math.floor((u - 1) / 16) !== Math.floor((set[0] - 1) / 16))) {
    const lo = Math.floor((set[0] - 1) / 16) * 16 + 1;
    message(tx`Alle uitgangen van één node liggen in hetzelfde blok van 16 universes. Zet ze bijv. allemaal tussen ${lo} en ${lo + 15}.`, true);
    return;
  }
  const change = {
    short_name: r.short !== n.short_name ? r.short : null,
    long_name: r.long !== n.long_name ? r.long : null,
    universes,
  };
  send({ type: "artnet_program", ip: n.ip, bind_index: n.bind_index, change });
}
$("nodes-find").onclick = () => send({ type: "artnet_discover" });
on("artnet_nodes", renderNodes);

// --- Back-ups ------------------------------------------------------------------
function backupLabel(name) {
  // 2026-12-06_20-15-03_automatisch.json → 6-12-2026 20:15 (automatisch); tijd in UTC.
  const m = /^(\d{4})-(\d\d)-(\d\d)_(\d\d)-(\d\d)-(\d\d)[-_]?(.*)\.json$/.exec(name);
  if (!m) return name;
  const d = new Date(Date.UTC(+m[1], +m[2] - 1, +m[3], +m[4], +m[5], +m[6]));
  return d.toLocaleString(LOCALE, { dateStyle: "medium", timeStyle: "short" }) + (m[7] ? " · " + m[7].replace(/-/g, " ") : "");
}
on("backups", (m) => {
  const body = $("backups"); body.replaceChildren();
  if (!m.list.length) body.append(el("tr", null, el("td", { class: "muted" }, tx("Nog geen back-ups."))));
  for (const b of m.list) {
    body.append(el("tr", null,
      el("td", null, backupLabel(b.name)),
      el("td", { class: "muted small" }, Math.max(1, Math.round(b.size / 1024)) + " kB"),
      el("td", { class: "act" }, el("button", { type: "button", onclick: async () => {
        if (await ask(tx("Back-up terugzetten?"), [{ text: tx`De show gaat terug naar ${backupLabel(b.name)}. Van de huidige show wordt eerst zelf een back-up gemaakt.` }], tx("Terugzetten"))) {
          cmd("restore_backup", { name: b.name });
          setTimeout(() => send({ type: "getbackups" }), 300);
        }
      } }, tx("Terugzetten")))));
  }
});
$("bk-refresh").onclick = () => send({ type: "getbackups" });

// --- MIDI ----------------------------------------------------------------------
const MIDI_FNS = [["go", "GO"], ["back", "Back"], ["pause", "Pause"], ["blackout", "Blackout"], ["grandmaster", "Grandmaster (fader)"], ["sub", "Submaster (fader)"], ["subgo", tx("GO cuelijst-fader")], ["subtoggle", tx("Submaster aan/uit (cuelijst: GO)")],
  ["fxstop", tx("Effecten stoppen")], ["fxspeed", tx("Snelheid alle effecten (fader/draaiknop)")], ["subspeed", tx("Snelheid effecten submaster (fader/draaiknop)")],
  ["smokestop", tx("Rook uit (noodstop)")], ["smokeburst", tx("Rookstoot")], ["smokehold", tx("Rook (vasthouden)")], ["hazetimer", tx("Haze-timer aan/uit")],
  ["group", tx("Groep selecteren")], ["preset", tx("Preset toepassen")], ["clear", tx("Programmer wissen")],
  ["macro", tx("Macro starten/stoppen")], ["macrostop", tx("Alle macro's stoppen")],
  ["cue", tx("GO naar cue")], ["tcstart", tx("Tijdcode start/stop (eigen klok)")], ["tcreset", tx("Tijdcode naar begin (eigen klok)")], ["beattap", tx("Maat tikken (effecten op muziek)")]];
const MIDI_WITH_ID = ["cue", "sub", "subgo", "subtoggle", "subspeed", "group", "preset", "macro"];
for (const [v, l] of MIDI_FNS) $("midi-fn").append(new Option(l, v));
/** Nummervak bij een functie: alleen als er een nummer bij hoort. Een cue mag 2.5 zijn. */
function syncFnId(input, fn, max) {
  input.hidden = !MIDI_WITH_ID.includes(fn);
  input.step = fn === "cue" ? "any" : "1";
  input.min = fn === "cue" ? "0.001" : "1";
  input.max = fn === "cue" ? "99999" : String(max);
}
/** De functie zoals de server hem kent, met het nummer uit het vak. */
function fnAction(fn, input, max) {
  if (!MIDI_WITH_ID.includes(fn)) return { fn };
  const n = Number(input.value) || 1;
  if (fn === "cue") return { fn, id: String(Math.max(0.001, Math.min(99999, Math.round(n * 1000) / 1000))) };
  return { fn, id: Math.max(1, Math.min(max, Math.round(n))) };
}
const syncSub = () => syncFnId($("midi-sub"), $("midi-fn").value, 99);
$("midi-fn").onchange = syncSub; syncSub();
$("midi-learn").onclick = () => {
  send({ type: "midi_learn", action: fnAction($("midi-fn").value, $("midi-sub"), 99) });
};
$("midi-cancel").onclick = () => send({ type: "midi_learn", action: null });

on("midi", (m) => {
  $("midi-ports").textContent = m.ports.length
    ? tx`Aangesloten: ${m.ports.join(", ")}`
    : tx("Geen andere MIDI-apparaten gevonden. Sluit er een aan via USB; Sterklicht ziet hem binnen een paar seconden.");
  $("midi-learning").hidden = !m.learning;
  $("midi-last").textContent = m.last ? tx`Laatst ontvangen: ${m.last}` : "";
  const body = $("midi-maps"); body.replaceChildren();
  m.mappings.forEach((x, i) => {
    body.append(el("tr", null,
      el("td", null, el("b", null, x.label)),
      el("td", { class: "muted small" }, x.key),
      el("td", { class: "act" }, el("button", { type: "button", class: "danger", onclick: () => send({ type: "midi_delete", index: i }) }, tx("Weg")))));
  });
  if (!m.mappings.length) body.append(el("tr", null, el("td", { class: "muted" }, tx("Nog geen koppelingen. Kies een functie, druk op Leren en beweeg de knop of fader."))));
});

// --- BCF2000: tekening met wat elke knop doet ----------------------------------
// Knopnummers zoals de server ze kent: 0–7 bovenste rij, 8–15 onderste rij,
// 16–23 draaiknop indrukken. Draaiknop 8 indrukken (23) wisselt de stand en ligt vast.
const BCF_FIXED = 23;
let bcfMode = null;   // stand die de tekening toont (null = die van het paneel)
let bcfSel = null;    // { kind, index } dat nu bewerkt wordt
const BCF_LEVEL_FNS = ["grandmaster", "sub", "fxspeed", "subspeed", "smokehold"];
const BCF_BUTTON_SKIP = ["grandmaster", "fxspeed", "subspeed"];

function bcfFnLabel(a) {
  if (!a) return tx("Niets");
  const id = a.id;
  switch (a.fn) {
    case "go": return "GO";
    case "back": return "Back";
    case "pause": return "Pause";
    case "blackout": return "Blackout";
    case "grandmaster": return "Grandmaster";
    case "sub": return subName(id);
    case "subgo": return "GO " + subName(id);
    case "subtoggle": return tx`${subName(id)} aan/uit`;
    case "fxstop": return tx("Effecten stop");
    case "fxspeed": return tx("Snelheid alle fx");
    case "subspeed": return tx`Snelheid fx ${subName(id)}`;
    case "smokestop": return tx("Rook noodstop");
    case "smokeburst": return tx("Rookstoot");
    case "smokehold": return tx("Rook (vasthouden)");
    case "hazetimer": return tx("Haze-timer");
    case "group": return groupName(id);
    case "preset": return presetName(id);
    case "clear": return tx("Programmer wissen");
    case "cue": return "GO cue " + id;
    case "tcstart": return tx("Tijdcode start/stop");
    case "beattap": return tx("Maat tikken");
    case "tcreset": return tx("Tijdcode naar begin");
    case "macro": return macroName(id);
    case "macrostop": return tx("Macro's stoppen");
  }
  return a.fn;
}
function groupName(id) {
  const g = ((S.show && S.show.groups) || []).find((x) => x.id === id);
  return g && g.name ? g.name : tx`Groep ${id}`;
}
function macroName(id) {
  const m = ((S.show && S.show.macros) || []).find((x) => x.id === id);
  return m ? m.name : `Macro ${id}`;
}
function presetName(id) {
  const p = ((S.show && S.show.presets) || []).find((x) => x.id === id);
  return p && p.name ? p.name : `Preset ${id}`;
}
function subName(id) {
  const s = ((S.show && S.show.submasters) || []).find((x) => x.id === id);
  return s && s.name ? `Sub ${id} ${s.name}` : `Sub ${id}`;
}
function attrLabel(attr) {
  for (const f of (S.show && S.show.fixtures) || []) {
    const c = (f.controls || []).find((x) => x.attr === attr);
    if (c) return c.label;
  }
  return attr;
}

// De standaardindeling (zie crates/app/src/surface.rs).
function bcfDefault(mode, kind, i, p) {
  if (kind === "button") {
    if (i === 8) return "Back";
    if (i === 9) return "GO";
    if (i === 10) return "Pause";
    if (i === BCF_FIXED) return tx("Stand");
  }
  if (mode === "channels") {
    const ch = (p.first_channel || 1) + (i % 8);
    if (kind === "fader") return tx`Kanaal ${p.universe}.${ch}`;
    if (kind === "encoder") return p.encoders && p.encoders[i] ? attrLabel(p.encoders[i]) : "–";
    if (i < 8) return tx`Kanaal ${ch} vol/uit`;
    return { 12: "Universe −", 13: "Universe +", 14: tx("Kanalen −8"), 15: tx("Kanalen +8") }[i] || "–";
  }
  const sub = (p.sub_page || 0) * 7 + (i % 8) + 1;
  if (kind === "fader") return i === 7 ? "Grandmaster" : subName(sub);
  if (kind === "encoder") return i === 7 ? tx("Snelheid alle fx") : tx`Snelheid fx ${subName(sub)}`;
  if (i < 7) return tx`${subName(sub)} vol/uit`;
  if (i === 7) return "Blackout";
  return { 12: tx("Pagina −"), 13: tx("Pagina +") }[i] || "–";
}

function bcfCustom(p, mode, kind, index) {
  return (p.custom || []).find((c) => c.mode === mode && c.element.kind === kind && c.element.index === index);
}

function bcfElementName(kind, i) {
  if (kind === "fader") return `Fader ${i + 1}`;
  if (kind === "encoder") return tx`Draaiknop ${i + 1} (draaien)`;
  if (i < 8) return tx`Bovenste knop ${i + 1}`;
  if (i < 16) return tx`Onderste knop ${i - 7}`;
  return tx`Draaiknop ${i - 15} (indrukken)`;
}

const BCF_MIDI_KEYS = ["channel", "faders", "encoders", "encoder_push", "top_row", "bottom_row"];
const BCF_MIDI_FACTORY = { channel: 1, faders: 81, encoders: 1, encoder_push: 33, top_row: 65, bottom_row: 73 };
function renderBcf() {
  const p = S.panel;
  if (!p) return;
  const mode = bcfMode || p.mode;
  $("bcf-status").textContent = p.name
    ? tx`Aangesloten. Het paneel staat nu in de stand ${p.mode === "channels" ? tx("Kanalen") : "Masters"}.`
    : tx("Niet aangesloten. Je kunt de indeling toch al aanpassen.");
  $("bcf-foreign").hidden = !(p.name && p.foreign);
  if (p.midi && !$("bcf-midi").contains(document.activeElement)) {
    for (const k of BCF_MIDI_KEYS) $("bcfm-" + k).value = p.midi[k];
  }
  const busy = p.program === "busy";
  $("bcf-program").disabled = !p.name || busy;
  $("bcf-program-status").textContent = !p.program ? ""
    : busy ? tx("Bezig… (ongeveer 7 seconden, niet aan het paneel komen)")
    : p.program === "ok" ? tx("Klaar: preset 1 op het paneel heet nu Sterklicht.")
    : tx`Mislukt: ${p.program}`;
  for (const b of document.querySelectorAll(".bcfmodes button")) b.classList.toggle("on", b.dataset.mode === mode);
  const item = (kind, i, cls, ...shape) => {
    const custom = bcfCustom(p, mode, kind, i);
    const fixed = kind === "button" && i === BCF_FIXED;
    const def = bcfDefault(mode, kind, i, p);
    const label = custom ? bcfFnLabel(custom.action) : def;
    const sel = bcfSel && bcfSel.kind === kind && bcfSel.index === i;
    return el("button", {
      type: "button", class: `bcf-el ${cls}${custom ? " custom" : ""}${fixed ? " fixed" : ""}${sel ? " sel" : ""}`,
      title: bcfElementName(kind, i) + ": " + label + (custom ? tx` (standaard: ${def === "–" ? tx("niets") : def})` : ""), disabled: fixed,
      onclick: () => { bcfSel = { kind, index: i }; renderBcf(); },
    }, ...shape, el("span", { class: "lbl" }, label));
  };
  const cols = [];
  for (let i = 0; i < 8; i++) {
    cols.push(el("div", { class: "bcf-col" },
      item("encoder", i, "knob", el("span", { class: "dial" })),
      item("button", 16 + i, "push", el("span", { class: "tag" }, tx("druk"))),
      item("button", i, "key"),
      item("button", 8 + i, "key"),
      item("fader", i, "fader", el("span", { class: "slot" }, el("span", { class: "cap" })))));
  }
  const side = el("div", { class: "bcf-side", "aria-hidden": "true" },
    el("div", { class: "name" }, "BCF2000"),
    el("div", { class: "grid4" }, el("i"), el("i"), el("i"), el("i")),
    el("div", { class: "muted small" }, "Preset"),
    el("div", { class: "grid2" }, el("i"), el("i")),
    el("div", { class: "spacer" }),
    el("div", { class: "grid4" }, el("i"), el("i"), el("i"), el("i")));
  $("bcf").replaceChildren(el("div", { class: "bcf-main" }, ...cols), side);
  renderBcfEdit(p, mode);
}

function renderBcfEdit(p, mode) {
  const box = $("bcf-edit");
  box.hidden = !bcfSel;
  if (!bcfSel) return;
  const { kind, index } = bcfSel;
  const custom = bcfCustom(p, mode, kind, index);
  $("bcf-edit-name").textContent = tx`${bcfElementName(kind, index)} · stand ${mode === "channels" ? tx("Kanalen") : "Masters"}`;
  const def = bcfDefault(mode, kind, index, p);
  const defText = def === "–" ? tx("niets") : def;
  $("bcf-edit-default").textContent = tx`Standaardfunctie: ${defText}`;
  const fns = MIDI_FNS.filter(([v]) => kind === "button" ? !BCF_BUTTON_SKIP.includes(v) : BCF_LEVEL_FNS.includes(v));
  const sel = $("bcf-fn");
  sel.replaceChildren(new Option(tx`Standaard (${defText})`, "default"), new Option(tx("Niets"), "none"),
    ...fns.map(([v, l]) => new Option(kind === "button" && v === "sub" ? tx("Submaster (vol zolang ingedrukt)") : l, v)));
  sel.value = !custom ? "default" : !custom.action ? "none" : custom.action.fn;
  if (custom && custom.action && custom.action.id) $("bcf-sub").value = custom.action.id;
  syncBcfSub();
}
const syncBcfSub = () => syncFnId($("bcf-sub"), $("bcf-fn").value, 99);
$("bcf-fn").onchange = syncBcfSub;
$("bcf-apply").onclick = () => {
  if (!bcfSel || !S.panel) return;
  const mode = bcfMode || S.panel.mode;
  const f = $("bcf-fn").value;
  const msg = { type: "panel_assign", mode, element: bcfSel };
  if (f === "default") msg.reset = true;
  else if (f === "none") msg.action = null;
  else msg.action = fnAction(f, $("bcf-sub"), 99);
  // Back/GO/Pause gelden in beide standen: dan ook in beide aanpassen.
  const both = bcfSel.kind === "button" && [8, 9, 10].includes(bcfSel.index);
  send(msg);
  if (both) send({ ...msg, mode: mode === "channels" ? "masters" : "channels" });
};
$("bcf-close").onclick = () => { bcfSel = null; renderBcf(); };
$("bcfm-save").onclick = () => {
  const midi = {};
  for (const k of BCF_MIDI_KEYS) midi[k] = Math.max(0, Math.min(127, Math.round(Number($("bcfm-" + k).value) || 0)));
  send({ type: "panel_midi", midi });
  document.activeElement.blur();
};
$("bcfm-factory").onclick = () => { send({ type: "panel_midi", midi: { ...BCF_MIDI_FACTORY } }); document.activeElement.blur(); };
$("bcf-program").onclick = async () => {
  if (await ask(tx("Indeling naar de BCF2000 sturen?"), [
    { text: tx("Sterklicht zet preset 1 op het paneel zelf goed: faders, draaiknoppen en knoppen sturen dan precies wat Sterklicht verwacht, en alle knoppen worden gewone drukknoppen.") },
    { text: tx("Wat nu op preset 1 van de BCF2000 staat, wordt overschreven. Je eigen functies hieronder blijven gewoon bestaan.") },
  ], tx("Versturen"))) send({ type: "panel_program" });
};
$("bcf-reset").onclick = async () => {
  if (await ask(tx("BCF2000 terug naar standaard?"), [{ text: tx("Alle eigen functies op de knoppen, faders en draaiknoppen gaan weg, in beide standen.") }], tx("Terugzetten"))) {
    bcfSel = null; send({ type: "panel_reset" });
  }
};
for (const b of document.querySelectorAll(".bcfmodes button")) b.onclick = () => { bcfMode = b.dataset.mode; bcfSel = null; renderBcf(); };
on("surface", renderBcf);
on("showdata", renderBcf);

// --- Tablet en bestanden ---------------------------------------------------------
on("admin", (m) => {
  admin = m;
  $("remote").checked = m.remote_saved;
  let info;
  if (m.remote_active) info = tx("Aan. Open op de tablet of telefoon (zelfde netwerk) een van deze adressen; de eerste (sterklicht.local) blijft altijd hetzelfde. Werkt die niet, neem dan een IP-adres. Je krijgt dan de tabletschermen (Toetsen, Stellen, Cues); met Volledig de gewone bediening.");
  else if (m.remote_saved) info = tx("Staat aan, maar werkt pas na opnieuw starten van Sterklicht.");
  else info = tx("Uit: alleen deze computer kan de bedienpagina openen.");
  if (m.remote_active && !m.remote_saved) info = tx("Nu aan (gestart met --network). Adressen voor de tablet:");
  $("remote-info").textContent = info;
  const ul = $("remote-addr"); ul.replaceChildren();
  if (m.remote_active) for (const a of m.addresses) ul.append(el("li", null, el("code", null, a)));
  const dl = $("paths"); dl.replaceChildren();
  for (const [k, v] of [["Show", m.show_file], [tx("Back-ups"), m.backup_dir], [tx("Instellingen"), m.settings_file]]) {
    dl.append(el("dt", null, k), el("dd", null, el("code", null, v || "–")));
  }
});
$("remote").onchange = () => send({ type: "remote", on: $("remote").checked });

// --- Schermen ----------------------------------------------------------------------
let screensDirty = false;
function renderScreens() {
  if (!S.show || screensDirty) return;
  const box = $("screens"); box.replaceChildren();
  for (const sc of S.show.screens) {
    const tabs = el("div", { class: "tabchecks" });
    for (const [t, l] of Object.entries(TAB_NAMES)) {
      const c = el("input", { type: "checkbox", dataset: { tab: t } });
      c.checked = sc.tabs.includes(t);
      tabs.append(el("label", { class: "row" }, c, " " + l));
    }
    const open = el("button", { type: "button", onclick: () => openScreen(sc.id) }, DESKTOP ? tx("Openen in eigen venster") : tx("Openen in nieuw venster"));
    const here = el("button", { type: "button", onclick: () => setScreen(sc.id) }, sc.id === screenNo ? tx("Dit venster") : tx`Dit venster wordt ${sc.id}`);
    here.classList.toggle("on", sc.id === screenNo);
    box.append(el("fieldset", { class: "screen", dataset: { id: sc.id } },
      el("legend", null, tx`Scherm ${sc.id}`),
      el("label", null, tx("Naam"), el("input", { type: "text", value: sc.name, class: "scrname" })),
      tabs,
      el("div", { class: "actions wrap" }, here, open)));
  }
}
$("screens").addEventListener("input", () => { screensDirty = true; });
$("scr-save").onclick = () => {
  const screens = [...document.querySelectorAll("#screens .screen")].map((f) => ({
    id: Number(f.dataset.id),
    name: f.querySelector(".scrname").value.trim() || tx`Scherm ${f.dataset.id}`,
    tabs: [...f.querySelectorAll("input[data-tab]")].filter((c) => c.checked).map((c) => c.dataset.tab),
  }));
  if (screens.some((x) => !x.tabs.length)) { message(tx("Geef elk scherm minstens één tabblad."), true); return; }
  screensDirty = false;
  cmd("screens", { screens });
};
on("showdata", () => { if (currentTab === "admin") renderScreens(); });

// --- Extra schermen in het programmavenster -------------------------------------
const OPEN_KEY = "sterklicht-open-schermen";
const openList = () => { try { return JSON.parse(localStorage.getItem(OPEN_KEY)) || []; } catch (e) { return []; } };
const setOpenList = (l) => localStorage.setItem(OPEN_KEY, JSON.stringify([...new Set(l)]));

/** Opent scherm `id` als eigen venster. Bekend venster: naar voren halen. De
 *  plek en volledig scherm onthoudt Sterklicht per scherm. */
async function openDesktopScreen(id, quiet) {
  const W = DESKTOP.webviewWindow.WebviewWindow, label = "scherm-" + id;
  const have = await W.getByLabel(label);
  if (have) { await have.unminimize(); await have.setFocus(); return; }
  const opts = { url: location.origin + "/?scherm=" + id, title: tx`Sterklicht · scherm ${id}`, width: 1600, height: 900 };
  if (!localStorage.getItem("sterklicht-scherm-geplaatst-" + id)) {
    // De eerste keer: op een ander beeldscherm zetten, als dat er is.
    try {
      const mons = await DESKTOP.window.availableMonitors(), cur = await DESKTOP.window.currentMonitor();
      const others = mons.filter((m) => !cur || m.name !== cur.name);
      const m = others[(id - 2 + others.length) % Math.max(1, others.length)];
      if (m) {
        const f = m.scaleFactor || 1;
        Object.assign(opts, { x: m.position.x / f + 40, y: m.position.y / f + 40, width: m.size.width / f - 80, height: m.size.height / f - 80 });
      }
    } catch (e) { /* dan maar op dit beeldscherm */ }
    localStorage.setItem("sterklicht-scherm-geplaatst-" + id, "1");
  }
  const w = new W(label, opts);
  w.once("tauri://error", (e) => message(tx`Kon scherm ${id} niet openen: ${JSON.stringify(e.payload)}`, true));
  setOpenList([...openList(), id]);
  if (!quiet) message(tx`Scherm ${id} is geopend. Zet het venster op het juiste beeldscherm en druk daar op ⛶ (of F11); dat onthoudt Sterklicht.`);
}

if (DESKTOP) {
  const me = desktopWindow();
  if (me.label === "main") {
    // Schermen die bij het afsluiten openstonden weer openen.
    if (!sessionStorage.getItem("sterklicht-heropend")) {
      sessionStorage.setItem("sterklicht-heropend", "1");
      for (const id of openList()) openDesktopScreen(id, true);
    }
  } else {
    // Dit scherm met de hand dichtgedaan: de volgende keer niet meer openen.
    // (Bij het afsluiten van Sterklicht krijgen de schermen geen sluitverzoek.)
    me.onCloseRequested(() => {
      const id = Number(me.label.replace("scherm-", ""));
      setOpenList(openList().filter((x) => x !== id));
    });
  }
}

/** Opent een scherm in een nieuw venster, zo mogelijk op een ander beeldscherm. */
async function openScreen(id) {
  if (DESKTOP) return openDesktopScreen(id);
  let features = "popup=yes,width=1920,height=1080";
  try {
    if ("getScreenDetails" in window) {
      const d = await window.getScreenDetails();
      const others = d.screens.filter((x) => x !== d.currentScreen);
      const target = others[(id - 2 + others.length) % Math.max(1, others.length)] || d.currentScreen;
      features = "popup=yes,left=" + target.availLeft + ",top=" + target.availTop + ",width=" + target.availWidth + ",height=" + target.availHeight;
    }
  } catch (e) { /* geen toestemming: gewoon een nieuw venster */ }
  const w = window.open("/?scherm=" + id, "sterklicht-scherm-" + id, features);
  if (!w) message(tx("De browser blokkeerde het nieuwe venster. Sta pop-ups toe voor Sterklicht."), true);
  else message(tx`Scherm ${id} is geopend. Sleep het venster naar het juiste beeldscherm en druk daar op ⛶ (of F11).`);
}

// --- Afsluiten --------------------------------------------------------------------
$("quitbtn").onclick = async () => {
  if (await ask(tx("Sterklicht afsluiten?"), [{ text: tx("De show wordt bewaard. Alle schermen en tablets verliezen de verbinding. DMX-nodes houden meestal het laatste beeld vast.") }], tx("Afsluiten"))) {
    send({ type: "quit" });
  }
};

// Sterklicht OS: de computer zelf uitzetten of herstarten.
$("powerbtn").onclick = async () => {
  if (await ask(tx("Lichttafel uitzetten?"), [{ text: tx("De show wordt bewaard en de computer gaat uit. Alle schermen en tablets verliezen de verbinding. DMX-nodes houden meestal het laatste beeld vast.") }], tx("Uitzetten"))) {
    send({ type: "power", reboot: false });
  }
};
$("rebootbtn").onclick = async () => {
  if (await ask(tx("Lichttafel opnieuw opstarten?"), [{ text: tx("De show wordt bewaard. Het licht kan even wegvallen tot Sterklicht weer draait.") }], tx("Opnieuw opstarten"))) {
    send({ type: "power", reboot: true });
  }
};

// --- Updates ----------------------------------------------------------------------
let UPD = null;
/** "2026.1-0.8.0" naar "Sterklicht 0.8.0, OS 2026.1". */
function osVersion(v) {
  const [os, sw] = v.split("-");
  return "Sterklicht " + sw + ", OS " + os;
}
function renderUpdate() {
  const u = UPD; if (!u) return;
  const sys = u.system || {}, ready = sys.ready;
  // "0.7.2+412" is testbuild 412, gemaakt na versie 0.7.2.
  const [base, build] = u.current.split("+");
  let text = build ? tx`Je hebt testbuild ${build}, gemaakt na versie ${base}.` : tx`Je hebt versie ${base}.`;
  if (u.busy) text += " " + u.busy;
  else if (u.error) text += tx` Mislukt: ${u.error}.`;
  else if (u.restart) text += tx` Versie ${u.latest} staat klaar: start Sterklicht opnieuw om hem te gebruiken.`;
  else if (ready) text += tx` De nieuwe versie (${osVersion(ready)}) staat klaar. Hij wordt gebruikt zodra je de lichttafel opnieuw opstart.`;
  else if (u.newer) text += tx` Versie ${u.latest} is beschikbaar.`;
  else if (u.latest) text += build ? tx(" Er is nog geen nieuwere versie uitgebracht.") : tx(" Dat is de nieuwste versie.");
  $("up-info").textContent = text;
  $("up-info").classList.toggle("bad", !!u.error);
  const notes = $("up-notes");
  notes.hidden = !(u.newer && u.notes && !u.restart);
  notes.textContent = u.notes ? u.notes.slice(0, 600) : "";
  $("up-check").disabled = !!u.busy;
  const inst = $("up-install");
  // Sterklicht OS: deze versie staat al klaar op de andere systeemkopie.
  inst.hidden = !u.newer || u.restart || (!!ready && ready.endsWith("-" + u.latest));
  inst.disabled = !!u.busy;
  inst.textContent = u.how === "page" ? tx("Downloadpagina openen") : tx`Nu bijwerken naar ${u.latest}`;
  $("up-restart").hidden = !u.restart && !ready;
  $("up-restart").disabled = !!u.busy;
  $("up-restart").textContent = ready ? tx("Opnieuw opstarten…") : tx("Opnieuw starten");
  $("up-usb").hidden = $("up-oshelp").hidden = !u.os;
  $("up-usb").disabled = $("up-back").disabled = !!u.busy;
  $("up-back").hidden = !sys.previous;
  $("up-failed").hidden = !sys.failed;
  $("up-failed").textContent = sys.failed ? tx`De update naar ${osVersion(sys.failed)} startte niet goed. De lichttafel is daarom vanzelf teruggegaan naar de versie die je nu gebruikt.` : "";
  $("adminbtn").classList.toggle("newer", !!u.newer && !u.restart);
  document.querySelector('#adminnav [data-group="app"]').classList.toggle("newer", !!u.newer || !!u.restart);
  $("adminbtn").title = u.newer ? tx("Er is een nieuwe versie van Sterklicht") : "";
  // Op Sterklicht OS is er geen "programma afsluiten", wel de computer uitzetten.
  $("quitcard").hidden = !!u.os;
  $("powercard").hidden = !u.os;
  // Daar is het venster altijd al schermvullend; in een browser is de knop wel handig.
  if (u.os && window.__TAURI__) $("fullbtn").hidden = true;
  $("os-info").textContent = u.os ? "Sterklicht OS " + u.os : "";
}
on("update", (m) => {
  UPD = m;
  // Versie in de venstertitel: zo zie je meteen welke versie er draait.
  if (m.current && m.current !== SL_VERSION) {
    SL_VERSION = m.current;
    document.title = document.title.replace(/^Sterklicht( [0-9][^ ]*)?/, "Sterklicht " + SL_VERSION);
  }
  renderUpdate();
});
$("up-check").onclick = () => send({ type: "update_check" });
$("up-install").onclick = async () => {
  if (!UPD) return;
  if (UPD.how === "page") { window.open(UPD.page, "_blank"); return; }
  const text = UPD.how === "installer"
    ? tx("De installer wordt gedownload en gestart. Sterklicht sluit dan af (de show wordt bewaard). Doe dit niet tijdens een voorstelling.")
    : UPD.how === "os"
    ? tx("De nieuwe versie wordt gedownload (een paar honderd MB) en naast de huidige gezet. Het licht blijft aan. Daarna kies je zelf wanneer je opnieuw opstart.")
    : tx("De nieuwe versie wordt gedownload en vervangt deze. Daarna start je Sterklicht opnieuw. Doe dit niet tijdens een voorstelling.");
  if (await ask(tx`Bijwerken naar versie ${UPD.latest}?`, [{ text }], tx("Bijwerken"))) send({ type: "update_install" });
};
$("up-restart").onclick = async () => {
  if (UPD && UPD.system && UPD.system.ready) { $("rebootbtn").onclick(); return; }
  if (await ask(tx("Sterklicht opnieuw starten?"), [{ text: tx("De show wordt bewaard. Schermen en tablets maken daarna vanzelf weer verbinding.") }], tx("Opnieuw starten"))) send({ type: "update_restart" });
};

$("up-usb").onclick = async () => {
  if (await ask(tx("Bijwerken vanaf USB-stick?"), [{ text: tx("Steek de stick met het updatebestand (.update) in de lichttafel. De nieuwste versie op de stick komt naast de huidige te staan. Het licht blijft aan. Daarna kies je zelf wanneer je opnieuw opstart.") }], tx("Bijwerken"))) send({ type: "update_usb" });
};
$("up-back").onclick = async () => {
  if (!UPD || !UPD.system || !UPD.system.previous) return;
  if (await ask(tx`Terug naar ${osVersion(UPD.system.previous)}?`, [{ text: tx("De lichttafel start meteen opnieuw op met de vorige versie. Je shows en instellingen blijven staan. Het licht kan even wegvallen, dus doe dit niet tijdens een voorstelling.") }], tx("Terug en opnieuw opstarten"))) send({ type: "update_back" });
};

// --- Sterklicht OS: IP-adres van de lichttafel zelf ---------------------------------
let osnetKey = "";
/** Subnetmasker als 255.255.255.0 of als aantal bits (24 of /24). */
function readMask(text) {
  const t = text.trim().replace(/^\//, "");
  if (!/^\d{1,2}$/.test(t)) return t;
  const n = Number(t);
  if (n < 1 || n > 32) return t;
  const m = (0xffffffff << (32 - n)) >>> 0;
  return [24, 16, 8, 0].map((s) => (m >>> s) & 255).join(".");
}
function osnetRow(p, single) {
  const f = p.fixed;
  const field = (label, value, hint) => {
    const input = el("input", { type: "text", inputmode: "decimal", autocomplete: "off", spellcheck: "false", placeholder: hint, value: value || "" });
    return [el("label", {}, label + " ", input), input];
  };
  const mode = el("select", {}, el("option", { value: "auto" }, tx("Automatisch")), el("option", { value: "fixed" }, tx("Vast adres")));
  mode.value = f ? "fixed" : "auto";
  const [lip, ip] = field(tx("IP-adres"), f && f.ip, tx("bijv. 2.0.0.1"));
  // Alvast ingevuld: een voorbeeld in grijs lijkt net een echte waarde.
  const [lmask, mask] = field(tx("Subnetmasker"), f ? f.mask : p.mask || "255.0.0.0", "");
  const [lgw, gw] = field(tx("Router (mag leeg)"), f && f.gateway, "");
  const [ldns, dns] = field(tx("DNS (mag leeg)"), f && f.dns, "");
  const fields = el("div", { class: "osnetfields" }, lip, lmask, lgw, ldns);
  // Cijfertoetsen: op een lichttafel met alleen een aanraakscherm is er geen toetsenbord.
  let target = ip;
  for (const i of [ip, mask, gw, dns]) i.onfocus = () => { target = i; };
  const press = (k) => {
    target.focus();
    const a = target.selectionStart, b = target.selectionEnd;
    if (k === "⌫") target.setRangeText("", a === b ? Math.max(0, a - 1) : a, b, "end");
    else target.setRangeText(k, a, b, "end");
  };
  const keys = el("div", { class: "osnetkeys", role: "group", "aria-label": tx("Cijfertoetsen") },
    [..."1234567890.⌫"].map((k) => el("button", { type: "button", "aria-label": k === "⌫" ? tx("Wissen") : k === "." ? tx("Punt") : k,
      onpointerdown: (e) => e.preventDefault(), onclick: () => press(k) }, k)));
  const show = () => { fields.hidden = keys.hidden = mode.value !== "fixed"; };
  mode.onchange = show; show();
  // Fouten hier in de kaart: de meldingsregel onderaan zie je bij deze knop niet.
  const wrong = el("p", { class: "small bad", role: "alert", hidden: true });
  const save = el("button", { type: "button", class: "primary", onclick: async () => {
    let fixed = null;
    wrong.hidden = true;
    if (mode.value === "fixed") {
      // Een komma in plaats van een punt mag ook (cijferblok van een Nederlands toetsenbord).
      const read = (i) => i.value.trim().replace(/,/g, ".");
      fixed = { ip: read(ip), mask: readMask(read(mask)), gateway: read(gw) || null, dns: read(dns) || null };
      const ok = (a) => /^\d{1,3}(\.\d{1,3}){3}$/.test(a) && a.split(".").every((n) => Number(n) <= 255 && String(Number(n)) === n);
      for (const [name, a, input] of [[tx("IP-adres"), fixed.ip, ip], [tx("subnetmasker"), fixed.mask, mask], [tx("adres van de router"), fixed.gateway, gw], [tx("DNS-adres"), fixed.dns, dns]]) {
        if (a === null || ok(a)) continue;
        wrong.textContent = a ? tx`Het ${name} klopt niet. Schrijf het als vier getallen, bijv. 192.168.1.20.` : tx`Vul het ${name} nog in.`;
        wrong.hidden = false;
        input.focus();
        return;
      }
    }
    const text = tx`${fixed ? tx`De lichttafel krijgt het adres ${fixed.ip}.` : tx("De lichttafel vraagt een adres aan de router.")} Het licht kan heel even haperen en tablets moeten misschien opnieuw verbinden. Doe dit niet tijdens een voorstelling.`;
    if (await ask(tx("IP-adres wijzigen?"), [{ text }], tx("Wijzigen"))) send({ type: "osnet_set", mac: p.mac, fixed });
  } }, tx("Bewaren"));
  const now = !p.link ? tx("geen kabel of de andere kant staat uit") : p.addresses.length ? tx`nu ${p.addresses.join(tx(" en "))}` : tx("nog geen adres");
  return el("div", { class: "osnetport" },
    el("div", { class: "osnethead" }, el("b", {}, single ? tx("Netwerkpoort") : tx`Poort ${p.name}`), el("span", { class: "muted small" }, now + " · " + p.mac)),
    el("label", {}, tx("Adres "), mode), fields, keys, wrong, el("div", { class: "actions" }, save));
}
on("osnet", (m) => {
  $("osnetcard").hidden = !m.ports.length;
  const info = $("osnet-info");
  info.hidden = !(m.busy || m.error || m.done);
  info.classList.toggle("bad", !!m.error);
  info.textContent = m.busy ? tx("Bezig met instellen…") : m.error ? tx`Niet gelukt: ${m.error}.` : m.done ? tx("Het adres is ingesteld.") : "";
  // Alleen opnieuw opbouwen als er iets veranderd is: anders verlies je wat je typt.
  const key = JSON.stringify(m.ports);
  if (key !== osnetKey || m.done && !m.error) {
    osnetKey = key;
    $("osnet").replaceChildren(...m.ports.map((p) => osnetRow(p, m.ports.length === 1)));
  }
  for (const b of $("osnet").querySelectorAll("button")) b.disabled = m.busy;
});

// --- Sterklicht OS: internet via wifi ------------------------------------------------
let wifiJoining = "";
const utf8Hex = (text) => [...new TextEncoder().encode(text)].map((b) => b.toString(16).padStart(2, "0")).join("");
const wifiSignal = (dbm) => dbm >= -60 ? tx("goed signaal") : dbm >= -72 ? tx("redelijk signaal") : tx("zwak signaal");

/** Lettertoetsen voor een tekstveld: een lichttafel met alleen een aanraakscherm
 *  heeft geen toetsenbord. `target()` geeft het veld waarin je typt. */
function textKeys(target) {
  const pages = { abc: ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm"], "#+=": ["1234567890", "!@#$%^&*()", "-_=+[]{};:", "'\"\\|,.<>/?`~"] };
  const box = el("div", { class: "textkeys", role: "group", "aria-label": tx("Lettertoetsen") });
  let page = "abc", shift = false;
  const put = (text) => {
    const i = target(), a = i.selectionStart, b = i.selectionEnd;
    i.focus();
    if (text === null) i.setRangeText("", a === b ? Math.max(0, a - 1) : a, b, "end");
    else i.setRangeText(text, a, b, "end");
  };
  const key = (label, click, cls, aria) => el("button", { type: "button", class: cls, "aria-label": aria || label, onpointerdown: (e) => e.preventDefault(), onclick: click }, label);
  const draw = () => {
    const rows = pages[page].map((r) => [...r].map((k) => shift ? k.toUpperCase() : k).map((k) => key(k, () => { put(k); if (shift) { shift = false; draw(); } })));
    if (page === "abc") rows[3].unshift(key("⇧", () => { shift = !shift; draw(); }, "wide" + (shift ? " primary" : ""), tx("Hoofdletter")));
    rows[3].push(key("⌫", () => put(null), "wide", tx("Wissen")));
    const other = page === "abc" ? "#+=" : "abc";
    rows.push([key(other, () => { page = other; shift = false; draw(); }, "wide"), key(tx("spatie"), () => put(" "), "space")]);
    box.replaceChildren(...rows.map((r) => el("div", {}, r)));
  };
  draw();
  return box;
}

/** Wachtwoord vragen; zonder netwerk ook de naam (voor een verborgen netwerk). */
function wifiForm(net) {
  const form = $("wifi-form");
  const input = (type) => el("input", { type, autocomplete: "off", spellcheck: "false", autocapitalize: "off" });
  const name = input("text"), pw = input("password");
  let target = net ? pw : name;
  for (const i of [name, pw]) i.onfocus = () => { target = i; };
  const wrong = el("p", { class: "small bad", role: "alert", hidden: true });
  const show = el("input", { type: "checkbox", onchange: () => { pw.type = show.checked ? "text" : "password"; } });
  const close = () => { form.hidden = true; form.replaceChildren(); };
  const join = () => {
    const id = net ? net.id : utf8Hex(name.value);
    const text = !id ? tx("Vul de naam van het netwerk in.")
      : id.length > 64 ? tx("Deze naam is te lang.")
      : (net || pw.value) && !/^[ -~]{8,63}$/.test(pw.value) ? tx("Een wifi-wachtwoord heeft 8 tot 63 gewone letters, cijfers en leestekens.") : "";
    wrong.textContent = text;
    wrong.hidden = !text;
    if (text) return;
    wifiJoining = net ? net.name : name.value;
    send({ type: "wifi_join", id, password: pw.value || null, hidden: !net });
  };
  for (const i of [name, pw]) i.onkeydown = (e) => { if (e.key === "Enter") join(); };
  form.replaceChildren(
    el("b", {}, net ? tx`Verbinden met ${net.name}` : tx("Ander netwerk")),
    ...(net ? [] : [el("label", {}, tx("Naam van het netwerk") + " ", name)]),
    el("label", {}, (net ? tx("Wachtwoord") : tx("Wachtwoord (leeg bij een open netwerk)")) + " ", pw),
    el("label", { class: "row" }, show, " " + tx("Wachtwoord tonen")),
    textKeys(() => target), wrong, el("p", { class: "small", id: "wifi-forminfo", role: "status", hidden: true }),
    el("div", { class: "actions" }, el("button", { type: "button", onclick: close }, tx("Annuleren")), el("button", { type: "button", class: "primary", onclick: join }, tx("Verbinden"))));
  form.hidden = false;
  target.focus();
  form.scrollIntoView({ block: "nearest" });
}
$("wifi-scan").onclick = () => send({ type: "wifi_scan" });
$("wifi-other").onclick = () => wifiForm(null);

function wifiRow(n, w) {
  const now = w.connected && w.connected.id === n.id;
  const saved = w.known.some((k) => k.id === n.id);
  const join = () => {
    if (n.security === "password" && !saved) { wifiForm(n); return; }
    wifiJoining = n.name;
    send({ type: "wifi_join", id: n.id });
  };
  const kind = n.security === "open" ? tx("open, zonder wachtwoord") : n.security === "unsupported" ? tx("beveiliging wordt niet ondersteund") : saved ? tx("bewaard") : "";
  return el("div", { class: "wifirow" }, el("div", {}, el("b", {}, n.name), el("span", { class: "muted small" }, [wifiSignal(n.signal), kind].filter(Boolean).join(" · "))),
    now ? el("span", { class: "small" }, tx("verbonden")) : n.security === "unsupported" ? null : el("button", { type: "button", onclick: join }, tx("Verbinden")));
}
on("wifi", (m) => {
  const w = m.info;
  $("wificard").hidden = !w.os;
  if (!w.os) return;
  $("wifi-now").textContent = !w.adapter ? tx("Geen wifi gevonden in deze computer. Steek een wifi-stick in een USB-poort en druk op Zoeken.")
    : !w.connected ? tx("Niet verbonden.")
    : tx`Verbonden met ${w.connected.name}` + " · " + (w.address || tx("nog geen adres")) + (w.signal === null ? "" : " · " + wifiSignal(w.signal));
  $("wifi-clash").hidden = !w.clash;
  $("wifi-clash").textContent = w.clash ? tx`Let op: de wifi zit in hetzelfde netwerk als het vaste adres ${w.clash}. Internet werkt dan misschien niet. Geef de netwerkpoort een ander netwerk, bijv. 2.0.0.1 met subnetmasker 255.0.0.0.` : "";
  if (m.done === "join" && !m.error) { $("wifi-form").hidden = true; $("wifi-form").replaceChildren(); }
  // Staat het wachtwoordveld open, dan daar vlak onder: bovenin zie je het dan niet.
  $("wifi-info").hidden = true;
  const info = $("wifi-forminfo") || $("wifi-info");
  info.textContent = m.busy === "scan" ? tx("Zoeken naar netwerken…") : m.busy === "join" ? tx`Bezig: verbinden met ${wifiJoining}` : m.busy ? tx("Bezig met instellen…")
    : m.error && m.done === "scan" && !w.adapter ? "" : m.error ? tx`Niet gelukt: ${m.error}.`
    : m.done === "scan" && !w.found.length ? tx("Geen netwerken gevonden.") : "";
  info.hidden = !info.textContent;
  info.classList.toggle("bad", !!m.error);
  $("wifi-found").replaceChildren(...(w.adapter ? w.found.map((n) => wifiRow(n, w)) : []));
  $("wifi-known").replaceChildren(...(w.known.length ? [el("h3", {}, tx("Bewaarde netwerken"))] : []), ...w.known.map((k) => el("div", { class: "wifirow" }, el("div", {}, el("b", {}, k.name)),
    el("button", { type: "button", "aria-label": tx`${k.name} vergeten`, onclick: async () => {
      if (await ask(tx`${k.name} vergeten?`, [{ text: tx("De lichttafel verbindt niet meer met dit netwerk. Wil je het later weer gebruiken, dan vul je het wachtwoord opnieuw in.") }], tx("Vergeten"))) send({ type: "wifi_forget", id: k.id });
    } }, tx("Vergeten")))));
  $("wifi-other").hidden = !w.adapter;
  for (const b of $("wificard").querySelectorAll("button")) b.disabled = !!m.busy;
});

// --- Kaarten van panelen inklappen ("In gebruik") ---------------------------------
// Onthouden per scherm (localStorage): een paneel dat je niet gebruikt, neemt
// dan geen ruimte meer in. Het paneel zelf blijft gewoon werken als het
// toch wordt aangesloten.
for (const box of document.querySelectorAll("input[data-usecard]")) {
  const key = "sterklicht-kaart-uit-" + box.dataset.usecard;
  const card = box.closest(".card");
  const apply = () => card.classList.toggle("unused", !box.checked);
  box.checked = localStorage.getItem(key) !== "1";
  apply();
  box.onchange = () => {
    if (box.checked) localStorage.removeItem(key); else localStorage.setItem(key, "1");
    apply();
  };
}

// --- Taal --------------------------------------------------------------------
for (const b of document.querySelectorAll("[data-langpick] button")) {
  b.classList.toggle("on", b.dataset.lang === LANG);
  b.setAttribute("aria-pressed", b.dataset.lang === LANG);
  b.onclick = () => { if (b.dataset.lang !== LANG) send({ type: "language", lang: b.dataset.lang }); };
}
on("hello", (m) => langCheck(m.lang));
on("language", (m) => langCheck(m.lang));
