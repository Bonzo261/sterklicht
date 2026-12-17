// Elation MIDIcon in Beheer > Bediening: tekening met wat elk element doet.
// Gebruikt MIDI_FNS, MIDI_WITH_ID en bcfFnLabel uit admin.js.
// Wat elk element doet, rekent de server uit (zie crates/app/src/midicon.rs).

// Stickers die op Bonne's MIDIcon zitten (van de vorige eigenaar).
const MC_STICKERS = {
  "shortcut:0": "RECORD", "shortcut:1": "DELETE", "shortcut:2": "COPY", "shortcut:3": "MOVE",
  "shortcut:4": "PATCH", "shortcut:5": "DISK",
  "pad:0": "BLINDER", "pad:1": "BLIND L/R", "pad:2": "STROBE F", "pad:3": "STROBE M",
  "pad:4": "STROBE S", "pad:5": "STROBE LED", "pad:6": "STROBE MH",
};
const MC_LEVEL_FNS = ["grandmaster", "sub", "fxspeed", "subspeed", "smokehold"];
const MC_WHEEL_FNS = ["grandmaster", "sub", "fxspeed", "subspeed"];
const MC_BUTTON_SKIP = ["grandmaster", "fxspeed", "subspeed"];

let mcSel = null;          // element dat bewerkt wordt: { kind, index }
let mcLastPressed;         // undefined = nog geen bericht gehad

const mcKey = (e) => e.kind + ":" + (e.index ?? "");
const mcSame = (a, b) => !!a && !!b && a.kind === b.kind && (a.index ?? null) === (b.index ?? null);

function mcName(e) {
  const n = (e.index ?? 0) + 1;
  switch (e.kind) {
    case "fader": return `Fader ${n}`;
    case "master": return "Masterfader";
    case "a": return `Knop a ${n}`;
    case "b": return `Knop b ${n}`;
    case "c": return `Knop c ${n}`;
    case "memory": return `Knop ${n} (rechts)`;
    case "pad": return `Pad ${n}`;
    case "shortcut": return `Knop S${n}`;
    case "wheel": return `Wiel ${n} (draaien)`;
    case "wheelpush": return `Wiel ${n} (indrukken)`;
    case "blackout": return "Blackout";
  }
  return e.kind;
}
function mcFnsFor(e) {
  if (e.kind === "wheel") return MIDI_FNS.filter(([v]) => MC_WHEEL_FNS.includes(v));
  if (e.kind === "fader" || e.kind === "master") return MIDI_FNS.filter(([v]) => MC_LEVEL_FNS.includes(v));
  return MIDI_FNS.filter(([v]) => !MC_BUTTON_SKIP.includes(v));
}
function mcFn(info, e) {
  return (info.functions || []).find((f) => mcSame(f.element, e));
}
function mcLabel(a, e) {
  if (!a) return "–";
  if (a.fn === "sub" && !["fader", "master", "wheel"].includes(e.kind)) return bcfFnLabel(a) + " (flash)";
  return bcfFnLabel(a);
}

function renderMidicon() {
  const info = S.midicon;
  if (!info) return;
  // Een element op de MIDIcon zelf gebruikt: dat selecteren (alleen als Beheer open is).
  const pk = info.pressed ? mcKey(info.pressed) : null;
  if (mcLastPressed === undefined) mcLastPressed = pk;
  else if (pk && pk !== mcLastPressed) {
    if (!$("mc").closest("[hidden]")) mcSel = info.pressed;
    mcLastPressed = pk;
  }
  $("mc-status").textContent = info.name
    ? `Aangesloten: ${info.name}. Playbackpagina ${info.page + 1}, geheugenpagina ${info.memory_page + 1}.`
    : "Niet aangesloten. Sluit de MIDIcon aan met USB; Sterklicht ziet hem binnen een paar seconden. Je kunt de indeling toch al aanpassen.";
  const port = $("mc-port");
  if (document.activeElement !== port) port.value = info.port || "";
  $("mc-ports").replaceChildren(...((S.midi && S.midi.ports) || []).map((p) => new Option(p)));

  const item = (e, cls, ...shape) => {
    const f = mcFn(info, e) || {};
    const label = mcLabel(f.action, e);
    const sticker = MC_STICKERS[mcKey(e)];
    const sel = mcSame(mcSel, e);
    return el("button", {
      type: "button", class: `bcf-el mc-el ${cls}${f.custom ? " custom" : ""}${sel ? " sel" : ""}`,
      title: mcName(e) + (sticker ? ` (sticker ${sticker})` : "") + ": " + (f.action ? mcLabel(f.action, e) : "niets")
        + (f.custom ? ` (standaard: ${f.default ? mcLabel(f.default, e) : "niets"})` : ""),
      onclick: () => { mcSel = e; renderMidicon(); },
    }, sticker ? el("span", { class: "stk" }, sticker) : null, ...shape, el("span", { class: "lbl" }, label));
  };
  const fixed = (sticker, label) => el("button", { type: "button", class: "bcf-el mc-el key fixed", disabled: true, title: label + " (ligt vast)" },
    el("span", { class: "stk" }, sticker), el("span", { class: "lbl" }, label));
  const display = (n) => el("div", { class: "mc-disp", "aria-hidden": "true" }, el("small", null, "page"), el("b", null, String(n + 1).padStart(2, "0")));
  const E = (kind, index) => (index === undefined ? { kind } : { kind, index });

  // Links: pagina, S1–S6, knoppen a/b/c, faders.
  const top = el("div", { class: "mc-top" },
    el("div", { class: "mc-pg" }, fixed("PAGE UP", "Pagina +"), fixed("PAGE DOWN", "Pagina −")),
    display(info.page),
    ...[0, 1, 2, 3, 4, 5].map((i) => item(E("shortcut", i), "key")),
    el("div", { class: "mc-pg" }, fixed("EXIT", "Pagina + (rechts)"), fixed("CLEAR", "Pagina − (rechts)")));
  const rows = el("div", { class: "mc-grid8" });
  for (const r of ["a", "b", "c"]) for (let i = 0; i < 8; i++) rows.append(item(E(r, i), "key"));
  const faders = el("div", { class: "mc-faders" });
  for (let i = 0; i < 8; i++) faders.append(item(E("fader", i), "fader", el("span", { class: "slot" }, el("span", { class: "cap" }))));
  faders.append(el("div", { class: "mc-mastercol" },
    item(E("blackout"), "key"),
    item(E("master"), "fader", el("span", { class: "slot short" }, el("span", { class: "cap" })))));
  const left = el("div", { class: "mc-half" }, top, rows, faders);

  // Rechts: geheugenpagina, knoppen 1–32, wielen, pads.
  const mem = el("div", { class: "mc-grid8" });
  for (let i = 0; i < 32; i++) mem.append(item(E("memory", i), "key"));
  const wheels = el("div", { class: "mc-wheels" });
  for (let i = 0; i < 3; i++) {
    wheels.append(el("div", { class: "bcf-col" },
      item(E("wheel", i), "knob", el("span", { class: "dial" })),
      item(E("wheelpush", i), "push", el("span", { class: "tag" }, "druk"))));
  }
  const pads = el("div", { class: "mc-pads" });
  for (let i = 0; i < 12; i++) pads.append(item(E("pad", i), "pad"));
  const right = el("div", { class: "mc-half" },
    el("div", { class: "mc-top" }, display(info.memory_page), el("div", { class: "mc-name" }, "MIDICON")),
    mem, wheels, pads);
  $("mc").replaceChildren(left, right);
  renderMidiconEdit(info);
}

function renderMidiconEdit(info) {
  const box = $("mc-edit");
  box.hidden = !mcSel;
  if (!mcSel) return;
  const f = mcFn(info, mcSel) || {};
  const sticker = MC_STICKERS[mcKey(mcSel)];
  $("mc-edit-name").textContent = mcName(mcSel) + (sticker ? ` · ${sticker}` : "");
  const defText = f.default ? mcLabel(f.default, mcSel) : "niets";
  const paged = ["fader", "a", "b", "c", "memory"].includes(mcSel.kind);
  $("mc-edit-default").textContent = "Standaardfunctie: " + defText + (paged ? " (op deze pagina)" : "");
  const sel = $("mc-fn");
  const isButton = !["fader", "master", "wheel"].includes(mcSel.kind);
  sel.replaceChildren(new Option("Standaard (" + defText + ")", "default"), new Option("Niets", "none"),
    ...mcFnsFor(mcSel).map(([v, l]) => new Option(isButton && v === "sub" ? "Submaster (vol zolang ingedrukt)" : l, v)));
  sel.value = !f.custom ? "default" : !f.action ? "none" : f.action.fn;
  if (f.custom && f.action && f.action.id) $("mc-id").value = f.action.id;
  syncMcId();
}
const syncMcId = () => { $("mc-id").hidden = !MIDI_WITH_ID.includes($("mc-fn").value); };
$("mc-fn").onchange = syncMcId;
$("mc-apply").onclick = () => {
  if (!mcSel) return;
  const f = $("mc-fn").value;
  const msg = { type: "midicon_assign", element: mcSel };
  if (f === "default") msg.reset = true;
  else if (f === "none") msg.action = null;
  else msg.action = MIDI_WITH_ID.includes(f) ? { fn: f, id: Math.max(1, Math.min(999, Number($("mc-id").value) || 1)) } : { fn: f };
  send(msg);
};
$("mc-close").onclick = () => { mcSel = null; renderMidicon(); };
$("mc-port-save").onclick = () => send({ type: "midicon_port", port: $("mc-port").value });
$("mc-reset").onclick = async () => {
  if (await ask("MIDIcon terug naar standaard?", [{ text: "Alle eigen functies op de knoppen, faders, pads en wielen gaan weg." }], "Terugzetten")) {
    mcSel = null; send({ type: "midicon_reset" });
  }
};
on("midicon", (m) => { S.midicon = m; renderMidicon(); });
on("showdata", renderMidicon);
on("midi", renderMidicon);
