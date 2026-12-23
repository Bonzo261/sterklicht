"use strict";
// Fixture builder: zelf een armatuurtype maken of aanpassen.

const FUNCS = [
  ["dimmer", "Intensiteit (dimmer)"], ["red", "Rood"], ["green", "Groen"], ["blue", "Blauw"], ["white", "Wit"],
  ["amber", "Amber"], ["uv", "UV"], ["cyan", "Cyaan"], ["magenta", "Magenta"], ["yellow", "Geel"],
  ["color_wheel", "Kleurenwiel"], ["pan", "Pan"], ["tilt", "Tilt"], ["gobo", "Gobo"], ["gobo_rotation", "Gobo draaien"],
  ["shutter", "Shutter/strobe"], ["zoom", "Zoom"], ["focus", "Focus"], ["iris", "Iris"], ["prism", "Prisma"],
  ["speed", "Snelheid"], ["other", "Anders (eigen naam)…"],
];
const FUNC_NAME = Object.fromEntries(FUNCS);
const CATS = [["Dimmer", "Dimmer"], ["Color Changer", "LED / kleur"], ["Moving Head", "Moving head"], ["Scanner", "Scanner"], ["Effect", "Effect"], ["Strobe", "Strobe"], ["Other", "Overig"]];

const fb = { key: null, type: null, mode: 0, waiting: null };

function blankType() {
  return { key: "", manufacturer: "", name: "", categories: ["Color Changer"],
    modes: [{ name: "", channels: [{ name: "Dimmer", attribute: "dimmer", fine: false, default: 0, ranges: [] }] }] };
}

function openBuilder(type, key) {
  fb.type = JSON.parse(JSON.stringify(type));
  for (const m of fb.type.modes) for (const c of m.channels) { c.ranges = c.ranges || []; c.fine = !!c.fine; c.default = c.default || 0; }
  fb.key = key; fb.mode = 0;
  $("fb-title").textContent = key ? "Armatuur bewerken" : "Eigen armatuur maken";
  const base = $("fb-base"); base.replaceChildren(new Option("—", ""));
  for (const t of types()) base.append(new Option(t.manufacturer + " · " + t.name, t.key));
  base.value = "";
  base.parentElement.hidden = !!key;
  const cat = $("fb-cat"); cat.replaceChildren();
  for (const [v, l] of CATS) cat.append(new Option(l, v));
  $("fb-maker").value = fb.type.manufacturer;
  $("fb-name").value = fb.type.name;
  cat.value = (fb.type.categories && fb.type.categories[0]) || "Other";
  if (!cat.value) cat.value = "Other";
  $("fb-err").textContent = "";
  renderBuilder();
  if (!$("fbdlg").open) $("fbdlg").showModal();
}

function curMode() { return fb.type.modes[fb.mode]; }

function renderBuilder() {
  const modes = $("fb-modes"); modes.replaceChildren();
  fb.type.modes.forEach((m, i) => {
    modes.append(el("button", { type: "button", class: i === fb.mode ? "on" : "", onclick: () => { fb.mode = i; renderBuilder(); } },
      (m.name || "Modus " + (i + 1)) + " (" + m.channels.length + ")"));
  });
  $("fb-delmode").disabled = fb.type.modes.length < 2;
  const m = curMode();
  $("fb-mname").value = m.name;
  $("fb-mname").placeholder = m.channels.length + "-kanaals";
  const body = $("fb-rows"); body.replaceChildren();
  m.channels.forEach((c, i) => {
    const name = el("input", { type: "text", value: c.name, "aria-label": "Naam kanaal " + (i + 1) });
    name.oninput = () => { c.name = name.value; };
    // Pixel van een bar of strip: "px3:red" = functie rood op pixel 3.
    const px = /^px(\d+):(.*)$/.exec(c.attribute), base = px ? px[2] : c.attribute;
    const isOther = base.startsWith("other:");
    const func = el("select", { "aria-label": "Functie kanaal " + (i + 1) });
    for (const [v, l] of FUNCS) func.append(new Option(l, v));
    func.value = isOther ? "other" : base;
    const pixel = el("input", { type: "number", min: 0, max: 512, value: px ? px[1] : "", placeholder: "–", "aria-label": "Pixel van kanaal " + (i + 1), title: "Pixelnummer, bij een bar of strip met losse pixels" });
    const canPixel = () => func.value === "dimmer" || COLOR_MIX.includes(func.value);
    pixel.disabled = !canPixel();
    const setPixel = () => { if (func.value === "other") return; const n = Math.round(Number(pixel.value)); c.attribute = (canPixel() && n > 0 ? "px" + n + ":" : "") + func.value; };
    pixel.oninput = setPixel;
    const other = el("input", { type: "text", class: "other", placeholder: "bijv. Macro", value: isOther ? c.attribute.slice(6) : "", "aria-label": "Eigen functienaam" });
    other.hidden = !isOther;
    other.oninput = () => { c.attribute = "other:" + other.value; };
    func.onchange = () => {
      const was = c.attribute.startsWith("other:") ? c.attribute.slice(6) : FUNC_NAME[baseAttr(c.attribute)];
      pixel.disabled = !canPixel();
      if (func.value === "other") { c.attribute = "other:" + (other.value || name.value); other.value = c.attribute.slice(6); other.hidden = false; }
      else {
        setPixel(); other.hidden = true;
        // Kleurkanalen staan standaard vol: dan geeft de dimmer wit licht.
        if (COLOR_MIX.includes(func.value) && c.default === 0 && !c.fine) { c.default = 255 * 257; def.value = 255; }
        // Naam volgt de functie zolang je hem niet zelf hebt veranderd.
        if (!c.name || c.name === was || c.name === was + " fijn") { c.name = FUNC_NAME[func.value].replace(/ \(.*\)$/, "") + (c.fine ? " fijn" : ""); name.value = c.name; }
      }
    };
    const fine = el("input", { type: "checkbox", "aria-label": "Fijn-kanaal" });
    fine.checked = c.fine;
    fine.onchange = () => { c.fine = fine.checked; };
    const def = el("input", { type: "number", min: 0, max: 255, value: Math.round(c.default / 257), "aria-label": "Beginwaarde" });
    def.oninput = () => { c.default = Math.max(0, Math.min(255, Number(def.value) || 0)) * 257; };
    const ranges = el("input", { type: "text", class: "fbranges", value: c.ranges.map((r) => r.name + "=" + r.value).join(", "), placeholder: "–" });
    ranges.onchange = () => {
      c.ranges = ranges.value.split(",").map((x) => x.trim()).filter(Boolean).map((x) => {
        const k = x.lastIndexOf("=");
        return k < 0 ? null : { name: x.slice(0, k).trim(), value: Math.max(0, Math.min(255, Number(x.slice(k + 1)) || 0)) };
      }).filter(Boolean);
    };
    const btn = (label, title, fn, dis) => el("button", { type: "button", class: "mini", title, "aria-label": title, disabled: dis, onclick: fn }, label);
    body.append(el("tr", null,
      el("td", { class: "num" }, String(i + 1)),
      el("td", null, name),
      el("td", null, el("div", { class: "row" }, func, other)),
      el("td", null, pixel),
      el("td", null, fine),
      el("td", null, def),
      el("td", null, ranges),
      el("td", { class: "act" },
        btn("↑", "Omhoog", () => { m.channels.splice(i - 1, 0, m.channels.splice(i, 1)[0]); renderBuilder(); }, i === 0),
        btn("↓", "Omlaag", () => { m.channels.splice(i + 1, 0, m.channels.splice(i, 1)[0]); renderBuilder(); }, i === m.channels.length - 1),
        btn("✕", "Kanaal weg", () => { m.channels.splice(i, 1); renderBuilder(); }, m.channels.length < 2))));
  });
}

$("fb-mname").oninput = () => { curMode().name = $("fb-mname").value; };
$("fb-mname").onchange = renderBuilder;
$("fb-addch").onclick = () => {
  const m = curMode();
  m.channels.push({ name: "Kanaal " + (m.channels.length + 1), attribute: "other:Kanaal " + (m.channels.length + 1), fine: false, default: 0, ranges: [] });
  renderBuilder();
  const rows = $("fb-rows").children; rows[rows.length - 1].querySelector("input").focus();
};
$("fb-addmode").onclick = () => { fb.type.modes.push({ name: "", channels: [{ name: "Dimmer", attribute: "dimmer", fine: false, default: 0, ranges: [] }] }); fb.mode = fb.type.modes.length - 1; renderBuilder(); };
$("fb-copymode").onclick = () => { const c = JSON.parse(JSON.stringify(curMode())); c.name = ""; fb.type.modes.push(c); fb.mode = fb.type.modes.length - 1; renderBuilder(); };
$("fb-delmode").onclick = () => { fb.type.modes.splice(fb.mode, 1); fb.mode = 0; renderBuilder(); };
$("fb-base").onchange = () => { const k = $("fb-base").value; if (k) { fb.waiting = { key: k, copy: true }; send({ type: "get_type", key: k }); } };
$("fb-cancel").onclick = () => $("fbdlg").close();
$("fb-save").onclick = () => {
  const t = fb.type;
  t.manufacturer = $("fb-maker").value; t.name = $("fb-name").value; t.categories = [$("fb-cat").value];
  const used = new Set(fixtures().filter((f) => f.type_key === fb.key).map((f) => f.mode));
  for (const m of t.modes) {
    // Automatische naam ("5-kanaals") laten meetellen, behalve als de modus al gepatcht is.
    if (!m.name.trim() || (/^\d+-kanaals$/.test(m.name) && !used.has(m.name))) m.name = m.channels.length + "-kanaals";
  }
  fb.saving = true;
  $("fb-err").textContent = "";
  cmd("save_type", { key: fb.key, fixture_type: t });
};

on("fixturetype", (m) => {
  if (!fb.waiting || m.fixture_type.key !== fb.waiting.key) return;
  const w = fb.waiting; fb.waiting = null;
  const t = m.fixture_type;
  if (w.copy) {
    t.name = t.name + (fb.key === null && !w.edit ? " (kopie)" : "");
    openBuilder(t, null);
    $("fb-base").value = "";
  } else openBuilder(t, t.key);
});
on("programmer", (m) => {
  if (fb.saving && m.message && /opgeslagen/.test(m.message)) { fb.saving = false; $("fbdlg").close(); message(m.message); }
});
on("error", (m) => { if (fb.saving && $("fbdlg").open) { fb.saving = false; $("fb-err").textContent = m.message; } });

$("fb-new").onclick = () => openBuilder(blankType(), null);
function editType(key) { fb.waiting = { key, copy: false }; send({ type: "get_type", key }); }
function copyType(key) { fb.waiting = { key, copy: true }; fb.key = null; send({ type: "get_type", key }); }
