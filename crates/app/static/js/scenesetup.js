"use strict";
// Faders › Scèneknoppen: welke submasters een knop zijn op het scherm Scènes
// van een tablet of de Android-app. Gebruikt numIn en subName uit admin.js.

const SCENE_COLORS = [
  ["yellow", tx("Geel"), "#FFED00"], ["orange", tx("Oranje"), "#FFB066"], ["red", tx("Rood"), "#FF7A6B"], ["pink", tx("Roze"), "#FF9CCB"],
  ["purple", tx("Paars"), "#C79BFF"], ["blue", tx("Blauw"), "#6FA8FF"], ["green", tx("Groen"), "#7BD67B"], ["white", tx("Wit"), "#F2F4F8"],
];
const SCENE_MAX_FADE = 60;
let sceneRows = [];

$("sub-scenes").onclick = () => {
  const { scenes, submasters } = S.show;
  const subs = submasters.filter((s) => !s.group);
  if (!subs.length) { message(tx("Er zijn nog geen submasters. Zet een scène klaar op Programmeren en sla hem op een submaster op."), true); return; }
  const used = scenes.buttons.map((b) => ({ ...b, use: true }));
  const rest = subs.filter((s) => !used.some((b) => b.sub === s.id));
  sceneRows = [...used, ...rest.map((s, i) => ({ sub: s.id, color: SCENE_COLORS[(used.length + i) % SCENE_COLORS.length][0], fade: 2, free: false, use: false }))];
  $("scd-single").value = scenes.single ? "1" : "";
  $("scd-err").textContent = "";
  renderSceneRows();
  $("scenedlg").showModal();
};

function renderSceneRows() {
  $("scd-rows").replaceChildren(...sceneRows.map((r, i) => {
    const name = subName(r.sub);
    const check = (key, label) => {
      const c = el("input", { type: "checkbox", "aria-label": label + ": " + name });
      c.checked = r[key];
      c.onchange = () => { r[key] = c.checked; if (key === "use") renderSceneRows(); };
      return c;
    };
    const dot = el("span", { class: "scd-dot" });
    const color = el("select", { "aria-label": tx("Kleur") + ": " + name }, ...SCENE_COLORS.map(([k, l]) => new Option(l, k)));
    color.value = r.color;
    color.onchange = () => { r.color = color.value; paint(); };
    const paint = () => { dot.style.background = SCENE_COLORS.find(([k]) => k === r.color)[2]; };
    paint();
    const fade = el("input", { type: "text", inputmode: "decimal", "aria-label": tx("In en uit") + ": " + name, value: String(r.fade).replace(".", DEC) });
    fade.oninput = () => { r.fade = numIn(fade.value.trim() || "0"); };
    const move = (d) => () => { const [x] = sceneRows.splice(i, 1); sceneRows.splice(i + d, 0, x); renderSceneRows(); };
    return el("tr", { class: r.use ? null : "off" },
      el("td", null, check("use", tx("Knop"))),
      el("td", null, name),
      el("td", null, el("label", { class: "mac-f" }, dot, color)),
      el("td", null, el("label", { class: "mac-f" }, fade, el("span", null, "s"))),
      el("td", null, check("free", tx("Altijd los"))),
      el("td", { class: "act" },
        el("button", { type: "button", disabled: i === 0, onclick: move(-1), title: tx("Omhoog"), "aria-label": tx("Omhoog") }, "▲"),
        el("button", { type: "button", disabled: i === sceneRows.length - 1, onclick: move(1), title: tx("Omlaag"), "aria-label": tx("Omlaag") }, "▼")));
  }));
}

$("scd-cancel").onclick = () => $("scenedlg").close();
$("scd-save").onclick = () => {
  const list = sceneRows.filter((r) => r.use);
  const bad = list.find((r) => !Number.isFinite(r.fade) || r.fade < 0 || r.fade > SCENE_MAX_FADE);
  if (bad) { $("scd-err").textContent = tx`${subName(bad.sub)}: de looptijd gaat van 0 tot ${SCENE_MAX_FADE} seconden.`; return; }
  const buttons = list.map(({ sub, color, fade, free }) => ({ sub, color, fade, free }));
  cmd("scenes_store", { scenes: { buttons, single: !!$("scd-single").value } });
  $("scenedlg").close();
};
