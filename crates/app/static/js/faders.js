"use strict";
// Tabblad Faders (submasters, grandmaster, blackout, stand van de BCF2000)
// en de balk onderaan met GO en Back die op elk scherm staat.

const subInputs = new Map();   // id -> input
const dragging = new Set();    // faders die je nu vasthoudt

function subLevel(id) { return (S.masters && S.masters.subs[id]) || 0; }

function renderSubs() {
  if (!S.show) return;
  const list = S.show.submasters || [];
  $("subsempty").hidden = list.length > 0;
  const box = $("subs");
  const ids = list.map((x) => x.id).join(",");
  const fxKey = list.map((x) => x.effects.map((e) => e.id).join("+")).join(",");
  if (box.dataset.ids !== ids || box.dataset.fx !== fxKey || list.some((x) => box.querySelector('[data-id="' + x.id + '"] .vname').textContent !== x.name)) {
    box.dataset.ids = ids;
    box.dataset.fx = fxKey;
    box.replaceChildren();
    subInputs.clear();
    for (const sub of list) {
      const input = el("input", { type: "range", min: 0, max: FULL, step: 257, "aria-label": "Submaster " + sub.id });
      input.value = subLevel(sub.id);
      input.addEventListener("pointerdown", () => dragging.add(input));
      input.addEventListener("pointerup", () => dragging.delete(input));
      input.addEventListener("pointercancel", () => dragging.delete(input));
      input.oninput = () => {
        cmdThrottled("sub" + sub.id, "sub_level", { id: sub.id, level: Number(input.value) });
        input.closest(".vfader").querySelector(".v").textContent = pctLabel(Number(input.value));
      };
      subInputs.set(sub.id, input);
      const flash = el("button", { type: "button", class: "flash",
        onclick: () => cmd("sub_level", { id: sub.id, level: subLevel(sub.id) > 0 ? 0 : FULL }) }, "Vol / uit");
      const del = el("button", { type: "button", class: "x", title: "Verwijderen", "aria-label": "Submaster " + sub.id + " verwijderen",
        onclick: async () => {
          if (await ask("Submaster " + sub.id + " verwijderen?", [{ text: "“" + sub.name + "” wordt verwijderd. Cues blijven zoals ze zijn." }], "Verwijderen")) cmd("delete_sub", { id: sub.id });
        } }, "×");
      box.append(el("div", { class: "vfader", dataset: { id: sub.id } },
        el("div", { class: "vnum" }, String(sub.id), del),
        el("div", { class: "vname", title: sub.fixtures.length + " armaturen" }, sub.name),
        sub.effects.length ? el("div", { class: "vfx", title: "Effecten op deze fader: de fader is de sterkte" },
          sub.effects.map((e) => el("span", null, e.name,
            el("button", { type: "button", title: "Effect van de fader halen", "aria-label": e.name + " van de fader halen",
              onclick: () => cmd("sub_remove_effect", { id: sub.id, effect: e.id }) }, "×"))),
          el("button", { type: "button", class: "vspeed", title: "Snelheid van de effecten op deze fader (BCF2000: draaiknop erboven). Tik = weer normaal.",
            onclick: () => cmd("sub_speed", { id: sub.id, speed: 1 }) }, "Snelheid 1×")) : null,
        el("div", { class: "vslot" }, input),
        el("div", { class: "v" }, pctLabel(subLevel(sub.id))),
        flash));
    }
  }
  renderMasters();
  renderFxSpeed();
}

function renderMasters() {
  const m = S.masters; if (!m) return;
  for (const [id, input] of subInputs) {
    const v = subLevel(id);
    if (!dragging.has(input)) input.value = v;
    const f = input.closest(".vfader");
    f.querySelector(".v").textContent = pctLabel(dragging.has(input) ? Number(input.value) : v);
    f.classList.toggle("up", v > 0);
  }
  if (!dragging.has($("gm"))) $("gm").value = m.grandmaster;
  $("gm-v").textContent = pctLabel(m.grandmaster);
  for (const b of [$("bo"), $("q-bo")]) {
    b.classList.toggle("active", m.blackout);
    b.textContent = m.blackout ? "BLACKOUT" : "Blackout";
  }
  $("q-gm").textContent = m.grandmaster < FULL ? "GM " + pctLabel(m.grandmaster) : "";
  document.body.classList.toggle("blackout", m.blackout);
}

$("gm").addEventListener("pointerdown", () => dragging.add($("gm")));
$("gm").addEventListener("pointerup", () => dragging.delete($("gm")));
$("gm").oninput = () => {
  cmdThrottled("gm", "grandmaster", { level: Number($("gm").value) });
  $("gm-v").textContent = pctLabel(Number($("gm").value));
};
$("bo").onclick = $("q-bo").onclick = () => cmd("blackout", { on: null });

$("sub-store").onclick = async () => {
  if (!S.prog || !(Object.keys(S.prog.values).length + (S.prog.effects || []).length)) {
    message("De programmer is leeg. Zet eerst iets klaar op Programmeren.", true);
    return;
  }
  const list = (S.show && S.show.submasters) || [];
  const next = list.reduce((a, x) => Math.max(a, x.id), 0) + 1;
  const r = await ask("Programmer opslaan op submaster", [
    { id: "id", label: "Submaster (1–99)", value: String(next), type: "number" },
    { id: "name", label: "Naam", value: "" },
    { id: "merge", label: "Toevoegen aan wat er al op staat (anders vervangen)", type: "checkbox", value: false },
  ], "Opslaan");
  if (!r) return;
  const id = Number(r.id);
  const name = r.name.trim() || (list.find((x) => x.id === id) || {}).name || "Submaster " + id;
  cmd("store_sub", { id, name, merge: r.merge });
};

// --- Effectsnelheid ----------------------------------------------------------
// Schuif 0..255: ¼× tot 4×, midden = normaal (zoals de draaiknoppen van de BCF2000).
const speedOf = (l) => (l >= 125 && l <= 131) ? 1 : 0.25 * Math.pow(16, l / 255);
const levelOf = (s) => Math.abs(s - 1) < 0.02 ? 128 : Math.round(Math.log(Math.max(1, s / 0.25)) / Math.log(16) * 255);
const speedLabel2 = (s) => (Math.round(s * 100) / 100).toString().replace(".", ",") + "×";
let fxSpeedDrag = false;
$("fxspeed").addEventListener("pointerdown", () => { fxSpeedDrag = true; });
$("fxspeed").addEventListener("change", () => { fxSpeedDrag = false; });
$("fxspeed").oninput = () => {
  const s = speedOf(Number($("fxspeed").value));
  $("fxspeed-v").textContent = speedLabel2(s);
  cmdThrottled("fxspeed", "fx_speed", { speed: s });
};
$("fxspeed").ondblclick = () => cmd("fx_speed", { speed: 1 });
function renderFxSpeed() {
  const m = S.masters; if (!m) return;
  if (!fxSpeedDrag) $("fxspeed").value = levelOf(m.fx_speed);
  $("fxspeed-v").textContent = speedLabel2(m.fx_speed);
  for (const [id, input] of subInputs) {
    const box = input.closest(".vfader").querySelector(".vspeed");
    if (box) box.textContent = "Snelheid " + speedLabel2(m.sub_speed[id] || 1);
  }
}
on("masters", renderFxSpeed);

// --- BCF2000-stand ------------------------------------------------------------
function renderPanelMode() {
  const p = S.panel; if (!p) return;
  for (const b of document.querySelectorAll(".panelmode .seg button")) b.classList.toggle("on", b.dataset.mode === p.mode);
  const first = p.sub_page * 7 + 1;
  $("panelhint").textContent = p.mode === "masters"
    ? "Faders 1–7 = submasters " + first + "–" + (first + 6) + ", fader 8 = grandmaster. Bovenste knop 8 = blackout. Onderste knoppen 5/6 = andere submasters. Draaiknoppen 1–7 = snelheid van de effecten op die submaster, draaiknop 8 = alle effecten (midden = normaal)."
    : "Faders = losse kanalen (zie Kanalen). Achtste draaiknop indrukken wisselt de stand.";
}
for (const b of document.querySelectorAll(".panelmode .seg button")) {
  b.onclick = () => send({ type: "panel", mode: b.dataset.mode });
}

// --- Balk onderaan ------------------------------------------------------------
function renderQuick() {
  const p = S.play; if (!p) return;
  $("q-cur").textContent = p.current || "–";
  const lab = (n) => { const c = S.show && n ? S.show.cues.find((x) => x.number === n) : null; return c && c.label ? " " + c.label : ""; };
  $("q-cur").title = lab(p.current);
  $("q-next").textContent = p.next ? "volgende: " + p.next + lab(p.next) : "einde van de lijst";
  $("q-progress").style.width = Math.round(p.progress * 100) + "%";
  $("q-go").disabled = !p.next && !p.paused;
  $("q-go").textContent = p.paused ? "GO (verder)" : "GO";
}
$("q-go").onclick = () => cmd("go");
$("q-back").onclick = () => cmd("back");

on("showdata", () => { renderSubs(); renderQuick(); });
on("masters", renderMasters);
on("surface", renderPanelMode);
on("playback", renderQuick);
