"use strict";
// Scènes: grote knoppen voor wie het licht bedient zonder er iets van te
// hoeven weten. Eén tik is aan, nog een tik is uit; het in- en uitlopen doet
// de lichttafel. Gebruikt de verbinding en de rechten uit remote.js.

const SC_COLORS = { yellow: "#FFED00", orange: "#FFB066", red: "#FF7A6B", pink: "#FF9CCB", purple: "#C79BFF", blue: "#6FA8FF", green: "#7BD67B", white: "#F2F4F8" };
const SC_PER_PAGE = 20;
const SC = { page: 0, masters: null, key: "", linked: true, noNet: false, gmHeld: false };
const scenesOn = () => R.page === "scenes";

/** Rijen en kolommen voor `n` knoppen: zo groot mogelijk, en nooit te klein om te raken. */
function sceneGrid(n, w, h) {
  const gap = 12, minW = 140, minH = 76;
  const maxCols = Math.max(1, Math.floor((w + gap) / (minW + gap)));
  const maxRows = Math.max(1, Math.floor((h + gap) / (minH + gap)));
  const per = Math.min(SC_PER_PAGE, maxCols * maxRows);
  // Op de laatste bladzijde blijven de knoppen even groot als op de andere.
  const show = Math.min(n, per);
  let best = null;
  for (let cols = 1; cols <= maxCols; cols++) {
    const rows = Math.ceil(show / cols);
    if (rows > maxRows) continue;
    const cw = (w - gap * (cols - 1)) / cols, ch = (h - gap * (rows - 1)) / rows;
    // Een knop is prettig als hij ongeveer anderhalf keer zo breed is als hoog.
    const score = Math.min(cw / 1.5, ch) * (1 - 0.3 * (cols * rows - show) / (cols * rows));
    if (!best || score > best.score) best = { cols, rows, score };
  }
  return { per, cols: best.cols, rows: best.rows };
}

function renderScenes() {
  if (!scenesOn() || !R.show) return;
  const box = $("sc-grid"), { buttons } = R.show.scenes;
  const name = (b) => { const s = R.show.submasters.find((x) => x.id === b.sub); return s ? s.name : String(b.sub); };
  // Eerst de balken: die bepalen hoeveel ruimte er voor de knoppen is.
  renderSceneBars();
  const g = sceneGrid(Math.max(1, buttons.length), box.clientWidth, box.clientHeight);
  const pages = Math.max(1, Math.ceil(buttons.length / g.per));
  if ($("sc-pager").hidden !== pages < 2) { $("sc-pager").hidden = pages < 2; return renderScenes(); }
  SC.page = Math.min(SC.page, pages - 1);
  const list = buttons.slice(SC.page * g.per, (SC.page + 1) * g.per);
  $("sc-range").textContent = SC.page + 1 + " / " + pages;
  $("sc-prev").disabled = SC.page === 0;
  $("sc-next").disabled = SC.page === pages - 1;
  box.style.gridTemplate = `repeat(${g.rows}, minmax(0, 1fr)) / repeat(${g.cols}, minmax(0, 1fr))`;
  // Alleen opnieuw opbouwen als er iets veranderd is: anders gaat een tik verloren.
  const key = JSON.stringify(list.map((b) => [b.sub, b.color, name(b)]));
  if (key !== SC.key) {
    SC.key = key;
    box.replaceChildren(...list.map((b) => el("button", { type: "button", class: "scene", "data-sub": b.sub, style: "--c:" + (SC_COLORS[b.color] || SC_COLORS.yellow),
      onclick: () => { buzz(); cmd("scene_tap", { sub: b.sub }); } }, el("i"), el("b", null, name(b)), el("span"))));
    if (!list.length) box.append(el("p", { class: "hint" }, tx("Deze show heeft nog geen scèneknoppen. Maak ze op de lichttafel bij Faders › Scèneknoppen.")));
  }
  updateScenes();
}

/** Alleen de stand op de knoppen. */
function updateScenes() {
  const m = SC.masters;
  if (!m) return;
  for (const b of $("sc-grid").querySelectorAll(".scene")) {
    const on = m.scenes.on.includes(Number(b.dataset.sub));
    b.classList.toggle("on", on);
    b.setAttribute("aria-pressed", on);
    b.lastElementChild.textContent = on ? tx("Aan", "scène") : tx("Uit", "scène");
  }
  for (const b of $("sc-mode").children) b.classList.toggle("on", !!b.dataset.single === m.scenes.single);
  if (!SC.gmHeld) $("sc-gm").value = Math.round(m.grandmaster / FULL * 100);
  showGm();
}
function showGm() { const v = $("sc-gm").value + "%"; $("sc-gmval").textContent = v; $("sc-gm").style.setProperty("--v", v); }

/** Wat er mis is, in gewone taal. */
function renderSceneBars() {
  const text = !SC.linked ? tx("Geen verbinding met de lichttafel. Even geduld…")
    : R.phone && SC.noNet ? tx("Geen verbinding met het netwerk. Staat wifi aan?")
    : SC.masters && SC.masters.blackout ? tx("Blackout staat aan: alle lampen zijn uit.") : "";
  $("sc-warn").hidden = !text;
  $("sc-warn").textContent = text;
}

$("sc-mode").append(el("button", { type: "button", "data-single": "1" }, tx("Eén tegelijk")), el("button", { type: "button", "data-single": "" }, tx("Samen", "scènes")));
$("sc-mode").onclick = (e) => { const b = e.target.closest("button"); if (b) { buzz(); cmd("scene_mode", { single: !!b.dataset.single }); } };
$("sc-off").onclick = () => {
  buzz();
  cmd("scenes_off");
  // Zonder pc speelt er niemand anders: dan gaat ook een cue uit die nog aan staat.
  if (R.phone && !R.school && R.play && R.play.current) cmd("reset");
};
$("sc-prev").onclick = () => { SC.page--; renderScenes(); };
$("sc-next").onclick = () => { SC.page++; renderScenes(); };
let scGmFrame = 0;
$("sc-gm").oninput = () => {
  SC.gmHeld = true;
  showGm();
  scGmFrame = scGmFrame || requestAnimationFrame(() => { scGmFrame = 0; cmd("grandmaster", { level: Math.round($("sc-gm").value / 100 * FULL) }); });
};
$("sc-gm").onchange = () => { SC.gmHeld = false; };
addEventListener("resize", renderScenes);

/** Verbinding met de lichttafel (of de kern in de app) weg of terug. */
function sceneLink(ok) { if (SC.linked !== ok) { SC.linked = ok; renderScenes(); } }

(function listen() {
  // Meeluisteren met de berichten die remote.js al verwerkt.
  const also = (type, fn) => { const f = HANDLERS[type]; HANDLERS[type] = (m) => { if (f) f(m); fn(m); }; };
  also("hello", () => sceneLink(true));
  also("showdata", renderScenes);
  also("phone", renderScenes);
  also("masters", (m) => {
    const dark = SC.masters && SC.masters.blackout;
    SC.masters = m;
    if (dark !== m.blackout) renderScenes(); else if (scenesOn()) updateScenes();
  });
  also("status", (m) => {
    const bad = m.outputs.some((o) => !o.ok && !o.standby);
    if (bad !== SC.noNet) { SC.noNet = bad; renderScenes(); }
  });
  window.SC_READY = true;
  renderScenes();
})();
