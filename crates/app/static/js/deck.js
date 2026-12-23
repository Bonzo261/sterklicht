// Stream Deck in Beheer > Bediening: pagina's en wat elke knop doet.
// Gebruikt MIDI_FNS, MIDI_WITH_ID, bcfFnLabel en de namen uit admin.js.

const DECK_COLORS = {
  navy: "#1a2c67", geel: "#ffed00", rood: "#be1919", groen: "#127837", blauw: "#1e5abe",
  oranje: "#d76e00", paars: "#6e2da0", grijs: "#404046", wit: "#ebebeb", zwart: "#000000",
};
const DECK_COLOR_NAMES = [["", tx("Standaardkleur")], ["navy", "Navy"], ["geel", tx("Geel")], ["rood", tx("Rood")], ["groen", tx("Groen")],
  ["blauw", tx("Blauw")], ["oranje", tx("Oranje")], ["paars", tx("Paars")], ["grijs", tx("Grijs")], ["wit", tx("Wit")], ["zwart", tx("Zwart")]];
// Functies die alleen een stand hebben (fader) passen niet op een knop.
const DECK_SKIP = ["grandmaster", "fxspeed", "subspeed"];
const DECK_PAGE_FNS = [["pagenext", tx("Volgende pagina")], ["pageprev", tx("Vorige pagina")]];

let deckEditPage = null; // pagina die Beheer toont (null = die op de Stream Deck)
let deckSel = null;      // knopnummer dat bewerkt wordt
let deckLastPressed;      // undefined = nog geen bericht gehad

function deckDefaultColor(f) {
  switch (f.fn) {
    case "go": case "subgo": case "cue": return "groen";
    case "pause": return "oranje";
    case "blackout": case "smokestop": return "rood";
    case "grandmaster": case "sub": case "subtoggle": case "subspeed": return "navy";
    case "group": return "blauw";
    case "preset": return "paars";
    case "macro": return "wit";
    default: return "grijs";
  }
}
function deckTitle(k, info, page) {
  if (!k) return ["", ""];
  const f = k.do;
  let title, sub = "";
  switch (f.fn) {
    case "pagenext": title = tx("Pagina"); sub = `${page + 1} / ${info.pages.length} ›`; break;
    case "pageprev": title = tx("Pagina"); sub = `‹ ${page + 1} / ${info.pages.length}`; break;
    case "go": title = "GO"; break;
    case "back": title = "BACK"; break;
    case "pause": title = "PAUSE"; break;
    case "blackout": title = tx("Black-out"); break;
    case "sub": {
      const s = ((S.show && S.show.submasters) || []).find((x) => x.id === f.id);
      title = s && s.name ? s.name : `Sub ${f.id}`; if (s && s.name) sub = `Sub ${f.id}`; break;
    }
    case "subgo": {
      const s = ((S.show && S.show.submasters) || []).find((x) => x.id === f.id);
      title = "GO " + (s && s.name ? s.name : f.id); sub = tx`Cuelijst-fader ${f.id}`; break;
    }
    case "group": title = groupName(f.id); if (title !== tx`Groep ${f.id}`) sub = tx`Groep ${f.id}`; break;
    case "preset": title = presetName(f.id); if (title !== `Preset ${f.id}`) sub = `Preset ${f.id}`; break;
    case "macro": title = macroName(f.id); if (title !== `Macro ${f.id}`) sub = `Macro ${f.id}`; break;
    case "clear": title = tx("Wissen"); sub = "Programmer"; break;
    case "cue": title = "GO " + f.id; sub = cueLabel(String(f.id)); break;
    default: title = bcfFnLabel(f);
  }
  if (k.label) title = k.label.replace(/\\n/g, "\n");
  return [title, sub];
}
function deckFg(hex) {
  const n = parseInt(hex.slice(1), 16), r = n >> 16, g = (n >> 8) & 255, b = n & 255;
  return (r * 299 + g * 587 + b * 114) / 1000 > 150 ? "#000" : "#fff";
}

function renderDeck() {
  const info = S.deck;
  if (!info) return;
  const page = Math.min(deckEditPage ?? info.page, info.pages.length - 1);
  // Een knop op de Stream Deck zelf ingedrukt: die selecteren (alleen als Beheer open is).
  if (deckLastPressed === undefined) deckLastPressed = info.pressed;
  else if (info.pressed != null && info.pressed !== deckLastPressed) {
    if (!$("deck").closest("[hidden]")) { deckSel = info.pressed; deckEditPage = null; }
    deckLastPressed = info.pressed;
  }
  let status;
  if (info.name) status = tx`Verbonden: ${info.name} (${info.keys} knoppen). Op de Stream Deck staat pagina ${info.page + 1}.`;
  else if (info.problem) status = info.problem;
  else status = tx("Geen Stream Deck gevonden. Sluit hem aan met USB; Sterklicht ziet hem binnen een paar seconden.");
  $("deck-status").textContent = status;
  $("deck-status").classList.toggle("warn", !info.name && !!info.problem);

  const tabs = info.pages.map((_, i) => el("button", {
    type: "button", class: i === page ? "on" : "", role: "tab",
    onclick: () => { deckEditPage = i; deckSel = null; send({ type: "deck_page", page: i }); },
  }, tx`Pagina ${i + 1}${i === info.page && info.name ? " ●" : ""}`));
  tabs.push(el("button", { type: "button", class: "add", onclick: () => { deckEditPage = info.pages.length; deckSel = null; send({ type: "deck_add_page" }); } }, tx("+ Pagina")));
  $("deck-pages").replaceChildren(...tabs);

  const keys = info.pages[page] || [];
  const grid = $("deck");
  grid.style.gridTemplateColumns = `repeat(${info.cols}, 78px)`;
  const btns = [];
  for (let i = 0; i < info.keys; i++) {
    const k = keys[i] || null;
    const [title, sub] = deckTitle(k, info, page);
    const bg = k ? DECK_COLORS[k.color || deckDefaultColor(k.do)] : null;
    btns.push(el("button", {
      type: "button", class: `deck-key${k ? "" : " empty"}${deckSel === i ? " sel" : ""}`,
      style: bg ? `background:${bg};color:${deckFg(bg)}` : "",
      title: tx`Knop ${i + 1}: ${k ? title.replace("\n", " ") : tx("leeg")}`,
      onclick: () => { deckSel = i; renderDeck(); },
    }, title, sub ? el("small", null, sub) : null));
  }
  grid.replaceChildren(...btns);
  $("deck-remove-page").disabled = info.pages.length <= 1;
  const b = $("deck-bright");
  if (document.activeElement !== b) b.value = info.brightness;
  $("deck-bright-val").textContent = info.brightness + "%";
  renderDeckEdit(info, page, keys);
}

function renderDeckEdit(info, page, keys) {
  const box = $("deck-edit");
  box.hidden = deckSel === null || deckSel >= info.keys;
  if (box.hidden) return;
  const k = keys[deckSel] || null;
  const row = Math.floor(deckSel / info.cols) + 1, col = (deckSel % info.cols) + 1;
  $("deck-edit-name").textContent = tx`Pagina ${page + 1}, knop ${deckSel + 1} (rij ${row}, kolom ${col})`;
  const sel = $("deck-fn");
  sel.replaceChildren(new Option(tx("Leeg (doet niets)"), "none"),
    ...DECK_PAGE_FNS.map(([v, l]) => new Option(l, v)),
    ...MIDI_FNS.filter(([v]) => !DECK_SKIP.includes(v)).map(([v, l]) => new Option(v === "sub" ? tx("Submaster (vol zolang ingedrukt)") : l, v)));
  sel.value = k ? k.do.fn : "none";
  if (k && k.do.id) $("deck-id").value = k.do.id;
  $("deck-label").value = k && k.label ? k.label : "";
  const cs = $("deck-color");
  if (!cs.options.length) for (const [v, l] of DECK_COLOR_NAMES) cs.append(new Option(l, v));
  cs.value = k && k.color ? k.color : "";
  syncDeckId();
}
const syncDeckId = () => {
  const f = $("deck-fn").value;
  syncFnId($("deck-id"), f, 99);
  for (const id of ["deck-label", "deck-color"]) $(id).disabled = f === "none";
};
$("deck-fn").onchange = syncDeckId;
$("deck-apply").onclick = () => {
  const info = S.deck;
  if (!info || deckSel === null) return;
  const page = Math.min(deckEditPage ?? info.page, info.pages.length - 1);
  const f = $("deck-fn").value;
  let key = null;
  if (f !== "none") {
    key = { do: fnAction(f, $("deck-id"), 99) };
    const label = $("deck-label").value.trim();
    if (label) key.label = label;
    if ($("deck-color").value) key.color = $("deck-color").value;
  }
  send({ type: "deck_key", page, index: deckSel, key });
};
$("deck-close").onclick = () => { deckSel = null; renderDeck(); };
$("deck-bright").oninput = (e) => { $("deck-bright-val").textContent = e.target.value + "%"; };
$("deck-bright").onchange = (e) => send({ type: "deck_brightness", value: Number(e.target.value) });
$("deck-remove-page").onclick = async () => {
  const info = S.deck;
  if (!info || info.pages.length <= 1) return;
  const page = Math.min(deckEditPage ?? info.page, info.pages.length - 1);
  if (await ask(tx`Pagina ${page + 1} weghalen?`, [{ text: tx("Alle knoppen op deze pagina gaan weg. De pagina's erna schuiven op.") }], tx("Weghalen"))) {
    deckSel = null; deckEditPage = null;
    send({ type: "deck_remove_page", page });
  }
};
$("deck-reset").onclick = async () => {
  if (await ask(tx("Stream Deck terug naar standaard?"), [{ text: tx("Alle pagina's en eigen knoppen gaan weg; de standaardindeling komt terug.") }], tx("Terugzetten"))) {
    deckSel = null; deckEditPage = null; send({ type: "deck_reset" });
  }
};
on("deck", (m) => { S.deck = m; renderDeck(); });
on("showdata", renderDeck);
