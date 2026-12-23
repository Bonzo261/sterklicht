"use strict";
// Tabblad Kanalen: losse DMX-kanalen en de bank van de BCF2000.

const PAGE = 24;
const chan = { universes: 0, values: [], universe: 1, page: 0, dragging: new Set() };

function pct(v) { return v === 0 ? "–" : Math.round(v / 2.55) + "%"; }

function renderNav() {
  const u = $("universes"); u.replaceChildren();
  for (let i = 1; i <= chan.universes; i++) {
    u.append(el("button", { type: "button", class: i === chan.universe ? "on" : "",
      onclick: () => { chan.universe = i; renderNav(); renderFaders(); } }, "U" + i));
  }
  const p = $("pages"); p.replaceChildren();
  for (let i = 0; i < 512 / PAGE; i++) {
    const first = i * PAGE + 1, last = Math.min(first + PAGE - 1, 512);
    p.append(el("button", { type: "button", class: i === chan.page ? "on" : "",
      onclick: () => { chan.page = i; renderNav(); renderFaders(); } }, first + "–" + last));
  }
}

function faderEl(ch) { return document.querySelector('.fader[data-ch="' + ch + '"]'); }

function updateFader(ch) {
  const f = faderEl(ch); if (!f) return;
  const v = chan.values[chan.universe - 1][ch - 1];
  if (!chan.dragging.has(ch)) f.querySelector("input").value = v;
  f.querySelector(".val").textContent = pct(v);
  f.classList.toggle("lit", v > 0);
}

function inBank(ch) {
  const p = S.panel;
  return !!p && p.universe === chan.universe && ch >= p.first_channel && ch < p.first_channel + p.size;
}

function renderBank() {
  const p = S.panel; if (!p) return;
  $("bankinfo").textContent = p.mode === "masters"
    ? tx("Paneel staat op Masters (zie Faders)")
    : "U" + p.universe + " · " + p.first_channel + "–" + (p.first_channel + p.size - 1);
  document.querySelectorAll(".fader").forEach((f) => f.classList.toggle("bank", inBank(Number(f.dataset.ch))));
}

function renderFaders() {
  const box = $("faders"); box.replaceChildren();
  if (!chan.values.length) return;
  const first = chan.page * PAGE + 1, last = Math.min(first + PAGE - 1, 512);
  for (let ch = first; ch <= last; ch++) {
    const input = el("input", { type: "range", min: 0, max: 255, "aria-label": tx`Kanaal ${ch}` });
    input.addEventListener("pointerdown", () => chan.dragging.add(ch));
    const release = () => chan.dragging.delete(ch);
    input.addEventListener("pointerup", release);
    input.addEventListener("pointercancel", release);
    input.addEventListener("input", () => setChannel(ch, Number(input.value)));
    box.append(el("div", { class: "fader", dataset: { ch } },
      el("span", { class: "num" }, String(ch)),
      el("span", { class: "val" }),
      el("div", { class: "vslot" }, input),
      el("button", { type: "button", onclick: () => setChannel(ch, 255) }, "Full"),
      el("button", { type: "button", onclick: () => setChannel(ch, 0) }, "0")));
    updateFader(ch);
  }
  renderBank();
}

// Stuur hooguit één waarde per kanaal per beeldverversing.
const pendingChannels = new Map();
let channelsScheduled = false;
function setChannel(ch, value) {
  chan.values[chan.universe - 1][ch - 1] = value;
  updateFader(ch);
  pendingChannels.set(chan.universe + ":" + ch, { universe: chan.universe, channel: ch, value });
  if (!channelsScheduled) {
    channelsScheduled = true;
    requestAnimationFrame(() => {
      channelsScheduled = false;
      for (const m of pendingChannels.values()) send({ type: "set", ...m });
      pendingChannels.clear();
    });
  }
}

on("hello", (m) => {
  chan.universes = m.universes; chan.values = m.values;
  if (chan.universe > chan.universes) chan.universe = 1;
  renderNav(); renderFaders();
});
on("set", (m) => {
  chan.values[m.universe - 1][m.channel - 1] = m.value;
  if (m.universe === chan.universe) updateFader(m.channel);
});
on("clear", () => { chan.values = chan.values.map((u) => u.map(() => 0)); renderFaders(); });
on("surface", renderBank);

function moveBank(universe, first) {
  if (!S.panel) return;
  first = Math.max(1, Math.min(512 - S.panel.size + 1, first));
  send({ type: "bank", universe, first_channel: first });
}
$("bankprev").onclick = () => S.panel && moveBank(S.panel.universe, S.panel.first_channel - S.panel.size);
$("banknext").onclick = () => S.panel && moveBank(S.panel.universe, S.panel.first_channel + S.panel.size);
$("bankhere").onclick = () => moveBank(chan.universe, chan.page * PAGE + 1);
$("blackout").onclick = () => send({ type: "clear" });
