"use strict";
// Tabblad Patch: armaturen toevoegen, wijzigen en verwijderen; profielen en show-bestand.

const patchSel = new Set();
let editing = null;        // nummer van de armatuur die wordt gewijzigd
let addressTouched = false;
let numberTouched = false;

function types() { return S.show ? S.show.types : []; }
function typeByKey(k) { return types().find((t) => t.key === k); }

function footprint() {
  const t = typeByKey($("pf-type").value);
  const m = t && t.modes.find((x) => x.name === $("pf-mode").value);
  return m ? Math.max(1, m.footprint) : 1;
}

/** Eerste vrije adres in een universe voor `count` armaturen van `fp` kanalen (zonder de armatuur die wordt gewijzigd). */
function freeAddress(universe, fp, count) {
  const need = fp * count;
  const used = fixtures()
    .filter((f) => f.universe === universe && f.number !== editing)
    .map((f) => [f.address, f.address + Math.max(1, f.footprint) - 1])
    .sort((a, b) => a[0] - b[0]);
  let cand = 1;
  for (const [s, e] of used) {
    if (cand + need - 1 < s) break;
    cand = Math.max(cand, e + 1);
  }
  return cand + need - 1 <= 512 ? cand : null;
}

function nextNumber() { return fixtures().reduce((m, f) => Math.max(m, f.number), 0) + 1; }

function fillTypes() {
  const sel = $("pf-type"), keep = sel.value;
  sel.replaceChildren();
  const groups = new Map();
  for (const t of types()) {
    const g = t.builtin ? tx("Ingebouwd") : (t.manufacturer || tx("Overig"));
    if (!groups.has(g)) groups.set(g, []);
    groups.get(g).push(t);
  }
  for (const [g, list] of groups) {
    const og = el("optgroup", { label: g });
    for (const t of list) og.append(new Option(t.name + (t.moving_head ? " (moving head)" : ""), t.key));
    sel.append(og);
  }
  if (keep && typeByKey(keep)) sel.value = keep;
  fillModes();
}

function fillModes() {
  const t = typeByKey($("pf-type").value);
  const sel = $("pf-mode"), keep = sel.value;
  sel.replaceChildren();
  for (const m of t ? t.modes : []) sel.append(new Option(tx`${txMode(m.name)} (${m.footprint} kan.)`, m.name));
  if (t && t.modes.some((m) => m.name === keep)) sel.value = keep;
  autoFill();
}

function fillUniverses() {
  const sel = $("pf-universe"), keep = sel.value || "1";
  sel.replaceChildren();
  for (let u = 1; u <= Math.max(1, chan.universes); u++) sel.append(new Option("U" + u, String(u)));
  sel.value = keep;
}

function autoFill() {
  const count = editing ? 1 : Math.max(1, Number($("pf-count").value) || 1);
  if (!numberTouched && !editing) $("pf-number").value = nextNumber();
  if (!addressTouched) {
    const a = freeAddress(Number($("pf-universe").value) || 1, footprint(), count);
    $("pf-address").value = a || "";
  }
  const addr = Number($("pf-address").value) || 0;
  const last = addr + footprint() * count - 1;
  $("pf-info").textContent = addr
    ? tx`${count} × ${footprint()} kanalen: adres ${addr} t/m ${last}${last > 512 ? tx(" (past niet!)") : ""}`
    : tx("Er is geen ruimte meer in deze universe.");
}

function resetForm() {
  editing = null; addressTouched = false; numberTouched = false;
  $("pf-title").textContent = tx("Armaturen toevoegen");
  $("pf-submit").textContent = tx("Toevoegen");
  $("pf-cancel").hidden = true;
  $("pf-count").disabled = false;
  $("pf-count").value = 1;
  $("pf-label").value = "";
  autoFill();
}

function renderPatch() {
  if (!S.show) return;
  const list = fixtures();
  for (const n of [...patchSel]) if (!list.some((f) => f.number === n)) patchSel.delete(n);
  $("patchempty").hidden = list.length > 0;
  $("patchcount").textContent = list.length === 1 ? tx("1 armatuur") : tx`${list.length} armaturen`;
  const body = $("patchrows"); body.replaceChildren();
  for (const f of list) {
    const box = el("input", { type: "checkbox", "aria-label": tx`Selecteer ${f.number}` });
    box.checked = patchSel.has(f.number);
    const toggle = () => { if (patchSel.has(f.number)) patchSel.delete(f.number); else patchSel.add(f.number); renderPatch(); };
    box.addEventListener("click", (e) => { e.stopPropagation(); toggle(); });
    body.append(el("tr", { class: patchSel.has(f.number) ? "sel" : "", onclick: toggle },
      el("td", null, box),
      el("td", null, el("b", null, String(f.number))),
      el("td", null, f.label || el("span", { class: "muted" }, "–")),
      el("td", null, f.type_name),
      el("td", { class: "muted" }, txMode(f.mode)),
      el("td", null, f.universe + "." + f.address),
      el("td", { class: "muted" }, String(f.footprint)),
      el("td", { class: "opts" }, optsLabel(f.options)),
      el("td", { class: "rdmcol" }, typeof rdmCellForFixture === "function" ? rdmCellForFixture(f) : "")));
  }
  // RDM-kolom alleen als er RDM-lampen zijn gezocht.
  document.querySelector("#page-patch table.patch").classList.toggle("withrdm", typeof rdm !== "undefined" && rdm.devices.length > 0);
  $("patch-edit").disabled = patchSel.size !== 1;
  $("patch-opts").disabled = patchSel.size === 0;
  $("patch-swap").disabled = patchSel.size === 0;
  $("patch-remove").disabled = patchSel.size === 0;
}

/** Korte tekst voor omkeren, wisselen en grenzen. */
function optsLabel(o) {
  if (!o) return "";
  const p = [];
  if (o.swap_pan_tilt) p.push("P⇄T");
  if (o.invert_pan) p.push(tx("P omgekeerd"));
  if (o.invert_tilt) p.push(tx("T omgekeerd"));
  if (o.max_level !== undefined && o.max_level < 100) p.push("max " + o.max_level + "%");
  return p.join(" · ");
}

$("patch-opts").onclick = async () => {
  const nums = [...patchSel].sort((a, b) => a - b);
  if (!nums.length) return;
  const first = (fixtures().find((x) => x.number === nums[0]) || {}).options || {};
  const r = await ask(nums.length === 1 ? tx`Armatuur ${nums[0]}: omkeren en grenzen` : tx`${nums.length} armaturen: omkeren en grenzen`, [
    { text: tx("Dit geldt pas bij de DMX-uitvoer. Cues, presets en de schermen blijven zoals ze zijn, dus een lamp die andersom hangt beweegt gewoon dezelfde kant op als de rest.") },
    { id: "invert_pan", label: tx("Pan omkeren"), type: "checkbox", value: !!first.invert_pan },
    { id: "invert_tilt", label: tx("Tilt omkeren"), type: "checkbox", value: !!first.invert_tilt },
    { id: "swap_pan_tilt", label: tx("Pan en tilt wisselen"), type: "checkbox", value: !!first.swap_pan_tilt },
    { id: "max_level", label: tx("Hoogste intensiteit (%)"), value: String(first.max_level ?? 100), inputmode: "numeric" },
  ], tx("Toepassen"));
  if (!r) return;
  const max = Math.round(Number(String(r.max_level).replace(",", ".")));
  if (!(max >= 1 && max <= 100)) { message(tx("De hoogste intensiteit gaat van 1 tot 100%."), true); return; }
  cmd("patch_options", { fixtures: nums, options: { invert_pan: r.invert_pan, invert_tilt: r.invert_tilt, swap_pan_tilt: r.swap_pan_tilt, max_level: max } });
};

$("patch-swap").onclick = async () => {
  const nums = [...patchSel].sort((a, b) => a - b);
  if (!nums.length) return;
  const first = fixtures().find((x) => x.number === nums[0]);
  if (!first) return;
  const opts = types().map((t) => [t.key, (t.builtin ? "" : (t.manufacturer || tx("Overig")) + " · ") + t.name]);
  const modesOf = (k) => { const t = typeByKey(k); return t ? t.modes : []; };
  const pending = ask(nums.length === 1 ? tx`Armatuur ${nums[0]} wisselen` : tx`${nums.length} armaturen wisselen`, [
    { text: tx("Kies het nieuwe type. Nummers, namen, plek op het toneel en groepen blijven. Cues, presets en submasters gaan mee: RGB en CMY worden omgerekend, wit gaat op in de kleur, en gobo's en kleurvakken gaan naar het vak met dezelfde naam. Een ander profiel staat hier pas als je het eerst in Patch hebt ingelezen of uit de bibliotheek hebt gehaald.") },
    { id: "type", label: tx("Nieuw type"), options: opts, value: first.type_key, wide: true },
    { id: "mode", label: tx("Modus"), options: [], wide: true },
    { id: "readdress", label: tx`Adressen opnieuw achter elkaar, vanaf ${first.universe}.${first.address}`, type: "checkbox", value: false },
    { text: "" },
  ], tx("Wisselen"));
  const tsel = $("ask-type"), msel = $("ask-mode"), info = $("askbody").lastElementChild;
  const fill = () => {
    const keep = msel.value;
    msel.replaceChildren();
    for (const m of modesOf(tsel.value)) msel.append(new Option(tx`${txMode(m.name)} (${m.footprint} kan.)`, m.name));
    if (modesOf(tsel.value).some((m) => m.name === keep)) msel.value = keep;
    note();
  };
  const note = () => {
    const m = modesOf(tsel.value).find((x) => x.name === msel.value);
    const grow = m && nums.some((n) => { const f = fixtures().find((x) => x.number === n); return f && m.footprint > f.footprint; });
    info.textContent = grow && !$("ask-readdress").checked ? tx("Let op: de nieuwe modus heeft meer kanalen. Past het niet, kies dan Adressen opnieuw.") : "";
  };
  tsel.onchange = fill; msel.onchange = note; $("ask-readdress").onchange = note;
  fill();
  if (modesOf(first.type_key).some((m) => m.name === first.mode)) { msel.value = first.mode; note(); }
  const r = await pending;
  if (!r || !r.mode) return;
  cmd("patch_swap", { fixtures: nums, type_key: r.type, mode: r.mode, readdress: r.readdress });
};

$("strip-new").onclick = async () => {
  const orders = ["RGB", "GRB", "BRG", "RBG", "GBR", "BGR", "RGBW", "GRBW"];
  const r = await ask(tx("Ledstrip of pixelbar maken"), [
    { text: tx("Voor strips en bars waarvan elke pixel een eigen kleur krijgt, via een controller die Art-Net, sACN of DMX begrijpt. In één universe passen 170 pixels RGB of 128 pixels RGBW. Is de strip langer, maak dan stukken en patch die achter elkaar.") },
    { id: "pixels", label: tx("Aantal pixels"), value: "60", inputmode: "numeric" },
    { id: "length", label: tx("Lengte (m)"), value: "1", inputmode: "decimal" },
    { id: "order", label: tx("Volgorde van de kleuren"), options: orders.map((o) => [o, o]), value: "RGB" },
  ], tx("Maken"));
  if (!r) return;
  const pixels = Math.round(Number(r.pixels)), cm = Math.round(Number(r.length.replace(",", ".")) * 100);
  if (!(pixels > 0 && pixels <= 512) || !(cm > 0 && cm <= 10000)) { message(tx("Vul een aantal pixels en een lengte in meters in."), true); return; }
  newStrip = "strip/" + pixels + "-" + r.order.toLowerCase() + "-" + cm;
  cmd("add_strip", { pixels, order: r.order, length_cm: cm });
};
let newStrip = null;

function renderTypes() {
  $("mvr-save").hidden = !fixtures().length;
  const ul = $("types"); ul.replaceChildren();
  const used = new Set(fixtures().map((f) => f.type_key));
  for (const t of types()) {
    if (t.builtin) continue;
    ul.append(el("li", null,
      el("div", { class: "grow" }, el("div", null, t.name), el("div", { class: "muted small" }, tx`${t.manufacturer} · ${t.modes.length} modus/modi`)),
      el("button", { type: "button", onclick: () => editType(t.key) }, tx("Bewerken")),
      el("button", { type: "button", onclick: () => copyType(t.key) }, tx("Kopie")),
      el("a", { class: "btn", href: "/gdtf?key=" + encodeURIComponent(t.key), download: "", title: tx("Opslaan als GDTF-bestand, om te delen of in andere lichtsoftware te openen") }, "GDTF"),
      // Alleen wat je zelf hebt gemaakt: de rest is van de fabrikant of staat al in de bibliotheek.
      t.key.startsWith("eigen/") ? el("button", { type: "button", title: tx("Insturen voor de website van Sterklicht, zodat anderen het kunnen gebruiken"), onclick: () => shareType(t) }, tx("Delen…", "profiel")) : null,
      used.has(t.key) ? el("span", { class: "muted small" }, tx("in gebruik"))
        : el("button", { type: "button", class: "danger", onclick: () => cmd("remove_type", { key: t.key }) }, tx("Weg"))));
  }
  if (!ul.children.length) ul.append(el("li", { class: "muted small" }, tx("Nog geen eigen profielen. Ingebouwd: dimmer, LED RGB, RGBW en dimmer + RGB. Lees een profiel in (GDTF of OFL) of maak er zelf een.")));
}

/** Een eigen profiel insturen voor de website: zip opslaan en het formulier op GitHub openen. */
async function shareType(t) {
  const [form, site] = LANG === "en" ? ["profile.yml", "bonzo261.github.io/sterklicht/en/profiles.html"] : ["profiel.yml", "bonzo261.github.io/sterklicht/profielen.html"];
  const name = t.manufacturer + " " + t.name;
  if (!await ask(tx`"${name}" delen`, [
    { text: tx("Anderen kunnen je profiel dan downloaden op de website van Sterklicht. Je stuurt het zelf in op GitHub (een gratis account is nodig) en het wordt eerst nagekeken.") },
    { text: tx("Met Doorgaan wordt het profiel als zip-bestand opgeslagen en opent het formulier in je browser. Sleep het zip-bestand daar in het vak Profiel.") },
    { text: tx`Geen internet op deze computer? Neem het zip-bestand mee naar een andere computer. De uitleg staat op ${site}` },
  ], tx("Doorgaan"))) return;
  const save = el("a", { href: "/gdtf?zip=true&key=" + encodeURIComponent(t.key), download: "" });
  document.body.append(save); save.click(); save.remove();
  window.open("https://github.com/Bonzo261/sterklicht/issues/new?" + new URLSearchParams({ template: form, title: tx`Profiel: ${name}`, lamp: name }), "_blank", "noopener");
}

on("hello", () => { fillUniverses(); autoFill(); });
on("showdata", () => {
  fillTypes(); renderPatch(); renderTypes();
  if (document.activeElement !== $("show-name")) $("show-name").value = S.show.name;
});

$("pf-type").onchange = () => { fillModes(); };
$("pf-mode").onchange = autoFill;
$("pf-universe").onchange = () => { addressTouched = false; autoFill(); };
$("pf-count").oninput = autoFill;
$("pf-address").oninput = () => { addressTouched = true; autoFill(); };
$("pf-number").oninput = () => { numberTouched = true; };
$("pf-cancel").onclick = resetForm;
$("pf-submit").onclick = () => {
  const fixture = {
    number: Number($("pf-number").value),
    label: $("pf-label").value.trim(),
    type_key: $("pf-type").value,
    mode: $("pf-mode").value,
    universe: Number($("pf-universe").value),
    address: Number($("pf-address").value),
  };
  // Bij wijzigen blijven omkeren en grenzen staan.
  const old = editing && fixtures().find((x) => x.number === editing);
  if (old && old.options) fixture.options = old.options;
  if (!fixture.number || !fixture.address) { message(tx("Vul een nummer en adres in."), true); return; }
  if (editing) cmd("patch_update", { number: editing, fixture });
  else cmd("patch_add", { fixture, count: Math.max(1, Number($("pf-count").value) || 1) });
  numberTouched = false; addressTouched = false;
  if (editing) resetForm(); else $("pf-label").value = "";
};
on("showdata", () => { if (!editing) autoFill(); });

$("patch-edit").onclick = () => {
  const n = [...patchSel][0], f = fixtures().find((x) => x.number === n);
  if (!f) return;
  editing = n; addressTouched = true; numberTouched = true;
  $("pf-title").textContent = tx`Armatuur ${n} wijzigen`;
  $("pf-submit").textContent = tx("Opslaan");
  $("pf-cancel").hidden = false;
  $("pf-type").value = f.type_key; fillModes();
  $("pf-mode").value = f.mode;
  $("pf-count").value = 1; $("pf-count").disabled = true;
  $("pf-number").value = f.number;
  $("pf-universe").value = String(f.universe);
  $("pf-address").value = f.address;
  $("pf-label").value = f.label;
  autoFill();
};
$("patch-remove").onclick = async () => {
  const list = [...patchSel].sort((a, b) => a - b);
  if (!list.length) return;
  const ok = await ask(list.length === 1 ? tx`Armatuur ${list[0]} verwijderen?` : tx`${list.length} armaturen verwijderen?`,
    [{ text: tx("Hun waarden blijven in de cues staan, maar doen niets meer tot je weer een armatuur met dat nummer patcht.") }], tx("Verwijderen"));
  if (ok) { cmd("patch_remove", { numbers: list }); patchSel.clear(); }
};

function readFile(file) {
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => resolve(r.result);
    r.onerror = () => reject(r.error);
    r.readAsText(file);
  });
}

$("ofl-file").onchange = async (e) => {
  for (const f of e.target.files) {
    try {
      if (!/\.(gdtf|zip)$/i.test(f.name)) { cmd("import_ofl", { filename: f.name, text: await readFile(f) }); continue; }
      const r = await fetch("/gdtf", { method: "POST", body: f });
      const text = await r.text();
      if (!r.ok) throw text;
      newStrip = text;   // staat zo meteen klaar bij Armaturen toevoegen
      pickNew();
    } catch (err) { message(tx`Kon ${f.name} niet lezen: ${err}`, true); }
  }
  e.target.value = "";
};
$("show-name").onchange = () => cmd("rename", { name: $("show-name").value });
$("show-file").onchange = async (e) => {
  const f = e.target.files[0]; e.target.value = "";
  if (!f) return;
  if (!await ask(tx`Show "${f.name}" openen?`, [{ text: tx("De huidige show wordt vervangen. Download hem eerst als je hem wilt bewaren.") }], tx("Openen"))) return;
  cmd("open_show", { text: await readFile(f) });
};
$("show-new").onclick = async () => {
  if (await ask(tx("Nieuwe, lege show beginnen?"), [{ text: tx("Patch, groepen, presets en cues van de huidige show worden gewist. Download hem eerst als je hem wilt bewaren.") }], tx("Nieuwe show"))) cmd("new_show");
};

$("show-test").onclick = async () => {
  if (await ask(tx("Testshow laden?"), [{ text: tx("De huidige show wordt vervangen door de testshow. Er wordt eerst een back-up van gemaakt.") }], tx("Testshow laden"))) send({ type: "test_show" });
};
$("show-demo").onclick = async () => {
  if (await ask(tx("Demoshow laden?"), [{ text: tx("De huidige show wordt vervangen door de demoshow. Er wordt eerst een back-up van gemaakt.") }], tx("Demoshow laden"))) send({ type: "demo_show" });
};

on("programmer", (m) => { if (m.message && /Profiel|gewisseld/.test(m.message)) message(m.message); });

// Een nieuwe strip of een ingelezen GDTF-profiel staat meteen klaar bij Armaturen toevoegen.
function pickNew() {
  if (!newStrip || editing || !typeByKey(newStrip)) return;
  $("pf-type").value = newStrip; newStrip = null; fillModes();
}
on("showdata", pickNew);

// ---------- Lichtplan (MVR) ----------
$("mvr-file").onchange = async (e) => {
  const f = e.target.files[0]; e.target.value = "";
  if (!f) return;
  const post = async (opts) => {
    const q = new URLSearchParams(Object.entries(opts).filter(([, v]) => v !== null && v !== ""));
    const r = await fetch("/lichtplan?" + q, { method: "POST", body: f });
    if (!r.ok) throw await r.text();
    return r.json();
  };
  try {
    message(tx`${f.name} lezen…`);
    // Eerst kijken wat erin zit; het verslag volgt de keuzes in het venster.
    let rep = await post({ proef: true, update: true, places: true });
    message("");
    const pending = ask(tx`Lichtplan "${f.name}" inlezen`, [
      { text: rep.lamps === 1 ? tx("1 lamp in het plan.") : tx`${rep.lamps} lampen in het plan.` },
      ...(rep.known ? [{ id: "update", label: tx`${rep.known} nummers bestaan al in je show`, value: "true", wide: true, options: [
        ["true", tx("Die lampen bijwerken (cues blijven)")], ["false", tx("Erbij zetten met een nieuw nummer")]] }] : []),
      { id: "places", label: tx("Ook de plek op het toneel en de ophangpunten"), type: "checkbox", value: true },
      { id: "origin", label: tx("Nulpunt van het plan"), value: rep.origin, wide: true, options: [
        ["centre", tx("Midden van de voorrand")], ["corner", tx("Linkerhoek van de voorrand")], ["fit", tx("Onbekend: lampen midden op het toneel")]] },
    ], tx("Inlezen"));
    const box = el("div", { class: "planreport" }), ok = $("askok");
    $("askbody").append(box);
    const upd = $("ask-update"), places = $("ask-places"), origin = $("ask-origin");
    const chosen = () => ({ update: !upd || upd.value === "true", places: places.checked, origin: origin.value });
    const show = () => {
      box.replaceChildren(
        el("ul", null, ...rep.lines.map((l) => el("li", null, l))),
        ...(rep.problems.length ? [el("b", null, tx("Dit lukt niet:")), el("ul", { class: "bad" }, ...rep.problems.map((l) => el("li", null, l)))] : []));
      ok.disabled = !rep.done;
      origin.disabled = !places.checked;
    };
    let turn = 0;
    const again = async () => {
      const mine = ++turn;
      ok.disabled = true;
      try { const r = await post({ proef: true, ...chosen() }); if (mine !== turn) return; rep = r; show(); }
      catch (err) { if (mine === turn) { box.textContent = String(err); ok.disabled = true; } }
    };
    for (const i of [upd, places, origin]) if (i) i.onchange = again;
    show();
    const r = await pending;
    turn++; ok.disabled = false;
    if (!r) return;
    await post({ update: r.update !== "false", places: r.places, origin: r.origin });
    message(tx`Lichtplan ingelezen: ${rep.done} lampen.`);
  } catch (err) { message(tx`Kon ${f.name} niet lezen: ${err}`, true); }
};
