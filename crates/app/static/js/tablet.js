"use strict";
// Tablets koppelen: goedkeuren op de lichttafel, en de lijst in Beheer.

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

const ACCESS = [["full", tx("Alles")], ["play", tx("Alleen afspelen")], ["view", tx("Meekijken")]];

/** Keuzelijst met de rechten van een tablet. */
function accessSelect(d) {
  const sel = el("select", { "aria-label": tx`Rechten van ${d.name}`, title: tx("Wat deze tablet mag") });
  for (const [v, l] of ACCESS) sel.append(new Option(l, v));
  sel.value = d.access || "full";
  sel.onchange = () => send({ type: "pair_access", id: d.id, access: sel.value });
  return sel;
}

on("pairing", (m) => {
  // Beheer: gekoppelde tablets.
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

  // Lichttafel: wachtende verzoeken.
  if (S.tablet) return;
  const dlg = $("pairdlg"), list = $("pair-list");
  list.replaceChildren(...m.requests.map((r) => el("div", { class: "pairreq" },
    el("div", null, el("b", null, r.name), el("span", { class: "muted" }, " · " + r.ip)),
    el("div", { class: "muted small" }, tx("Staat deze code op de tablet? Alleen dan toestaan.")),
    el("div", { class: "pcode" }, r.code),
    el("div", { class: "actions" },
      el("button", { type: "button", class: "danger", onclick: () => send({ type: "pair_deny", id: r.id }) }, tx("Weigeren")),
      el("button", { type: "button", class: "primary", onclick: () => send({ type: "pair_approve", id: r.id }) }, tx("Toestaan"))))));
  $("pair-title").textContent = m.requests.length > 1 ? tx`${m.requests.length} tablets willen koppelen` : tx("Tablet wil koppelen");
  if (m.requests.length && !dlg.open) dlg.showModal();
  if (!m.requests.length && dlg.open) dlg.close();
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
