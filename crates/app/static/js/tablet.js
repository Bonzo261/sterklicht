"use strict";
// Tablets en OSC-apps koppelen: goedkeuren op de lichttafel, en de lijst in Beheer.

S.tablet = undefined;   // null = de lichttafel zelf, anders de naam van deze tablet

on("you", (m) => {
  S.tablet = m.tablet;
  document.body.classList.toggle("is-tablet", !!m.tablet);
  // Op een tablet kun je geen tablets goedkeuren of de toegang uitzetten.
  $("remote").disabled = !!m.tablet;
  if (m.tablet && $("pairdlg").open) $("pairdlg").close();
});

function fmtAdded(t) {
  const m = /^(\d{4})-(\d\d)-(\d\d)_(\d\d)-(\d\d)/.exec(t || "");
  if (!m) return "";
  const d = new Date(Date.UTC(+m[1], +m[2] - 1, +m[3], +m[4], +m[5]));
  return d.toLocaleDateString(LOCALE, { day: "numeric", month: "short", year: "numeric" });
}

const ACCESS = [["full", tx("Alles")], ["play", tx("Alleen afspelen")], ["scenes", tx("Alleen scènes")], ["view", tx("Meekijken")]];

/** Keuzelijst met de rechten van een tablet. */
function accessSelect(d) {
  const sel = el("select", { "aria-label": tx`Rechten van ${d.name}`, title: tx("Wat deze tablet mag") });
  for (const [v, l] of ACCESS) sel.append(new Option(l, v));
  sel.value = d.access || "full";
  sel.onchange = () => send({ type: "pair_access", id: d.id, access: sel.value });
  return sel;
}

/** Beheer: gekoppelde tablets. */
function renderDevices(m) {
  const ul = $("devices"); ul.replaceChildren();
  for (const d of m.devices) {
    ul.append(el("li", null,
      el("div", { class: "grow" }, el("div", null, d.name),
        el("div", { class: "muted small" }, el("span", { class: d.online ? "on" : null }, d.online ? tx("verbonden") : tx("niet verbonden")),
          tx` · gekoppeld ${fmtAdded(d.added)}`)),
      S.tablet ? null : accessSelect(d),
      S.tablet ? null : el("button", { type: "button", class: "danger", onclick: async () => {
        if (await ask(tx`Koppeling met "${d.name}" intrekken?`, [{ text: tx("Deze tablet kan dan niet meer bedienen. Wil je hem later weer gebruiken, dan koppel je hem opnieuw.") }], tx("Intrekken")))
          send({ type: "pair_revoke", id: d.id });
      } }, tx("Intrekken"))));
  }
  if (!m.devices.length) ul.append(el("li", { class: "muted small" }, tx("Nog geen tablets gekoppeld.")));
}

/** Beheer: gekoppelde OSC-apps. */
function renderOscDevices(devices) {
  $("osc-devices").replaceChildren(...devices.map((d) => el("li", null,
    el("div", { class: "grow" }, el("div", null, d.ip), el("div", { class: "muted small" }, tx`Gekoppeld op ${fmtAdded(d.added)}`)),
    S.tablet ? null : el("button", { type: "button", class: "danger", onclick: async () => {
      if (await ask(tx`Koppeling met "${d.ip}" intrekken?`, [{ text: tx("Dit apparaat kan dan niet meer bedienen via OSC. Stuurt het weer iets, dan vraagt Sterklicht opnieuw of het mag.") }], tx("Intrekken")))
        send({ type: "osc_revoke", ip: d.ip });
    } }, tx("Intrekken")))));
  if (!devices.length) $("osc-devices").append(el("li", { class: "muted small" }, tx("Nog geen OSC-apps gekoppeld.")));
}

/** Lichttafel: wachtende verzoeken van tablets en OSC-apps. */
const asking = { tablets: [], osc: [] };
function renderRequests() {
  if (S.tablet) return;
  const dlg = $("pairdlg"), n = asking.tablets.length + asking.osc.length;
  const card = (r, name, hint, answer) => el("div", { class: "pairreq" },
    el("div", null, el("b", null, name), el("span", { class: "muted" }, " · " + r.ip)),
    el("div", { class: "muted small" }, hint),
    el("div", { class: "pcode" }, r.code),
    el("div", { class: "actions" },
      el("button", { type: "button", class: "danger", onclick: () => answer(false) }, tx("Weigeren")),
      el("button", { type: "button", class: "primary", onclick: () => answer(true) }, tx("Toestaan"))));
  $("pair-list").replaceChildren(
    ...asking.tablets.map((r) => card(r, r.name, tx("Staat deze code op de tablet? Alleen dan toestaan."),
      (ok) => send({ type: ok ? "pair_approve" : "pair_deny", id: r.id }))),
    ...asking.osc.map((r) => card(r, tx("OSC-app"), tx("Staat deze code in de app? Alleen dan toestaan. Toont de app geen code, kijk dan of dit het IP-adres van je tablet is."),
      (ok) => send({ type: "osc_pair", id: r.id, ok }))));
  $("pair-title").textContent = n > 1 ? tx`${n} apparaten willen koppelen`
    : asking.osc.length ? tx("OSC-app wil koppelen") : tx("Tablet wil koppelen");
  if (n && !dlg.open) dlg.showModal();
  if (!n && dlg.open) dlg.close();
}
on("pairing", (m) => {
  renderDevices(m);
  asking.tablets = m.requests;
  renderRequests();
});
// De tijd komt vaak langs: alleen opnieuw tekenen als hier iets verandert,
// anders verdwijnt een knop onder je vinger.
let oscSeen = "";
on("time", (m) => {
  const key = JSON.stringify([m.osc_requests, m.osc_devices, S.tablet]);
  if (key === oscSeen) return;
  oscSeen = key;
  renderOscDevices(m.osc_devices);
  asking.osc = m.osc_requests;
  renderRequests();
});

// Stellen (vaak vanaf een tablet): laat op de lichttafel zien dat het aan staat.
on("programmer", (m) => {
  const list = (m.check && m.check.fixtures) || [];
  const b = $("checkbtn");
  b.hidden = !list.length;
  if (list.length) b.textContent = tx`Stellen: ${list.length === 1 ? tx`lamp ${list[0]}` : tx`${list.length} lampen`} · stoppen`;
});
$("checkbtn").onclick = () => cmd("check", { fixtures: [] });

// Esc sluit de vraag niet stilletjes: kies Toestaan of Weigeren.
$("pairdlg").addEventListener("cancel", (e) => e.preventDefault());
