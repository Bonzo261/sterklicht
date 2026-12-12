"use strict";
// Armatuurbibliotheek (Open Fixture Library): zoeken en toevoegen in Patch, bijwerken in Beheer.

const LIB = { index: null, loading: null, info: null, pending: null };
const LIB_MAX = 150;   // zoveel resultaten tonen we hooguit

function libLoad(force) {
  if (LIB.index && !force) return Promise.resolve(LIB.index);
  if (!LIB.loading || force) {
    LIB.loading = fetch("/bibliotheek.json", { cache: "no-store" })
      .then((r) => { if (!r.ok) throw new Error("HTTP " + r.status); return r.json(); })
      .then((idx) => {
        for (const e of idx.entries) {
          e.hay = (e.manufacturer + " " + e.name + " " + e.key + " " + e.categories.join(" ")).toLowerCase();
          e.counts = [...new Set(e.modes.map((m) => m[1]))];
        }
        LIB.index = idx;
        libFilters();
        return idx;
      })
      .finally(() => { LIB.loading = null; });
  }
  return LIB.loading;
}

function libFilters() {
  const idx = LIB.index;
  if (!idx) return;
  $("lib-ver").textContent = "Open Fixture Library · " + idx.entries.length + " armaturen · versie " + idx.version;
  const cat = $("lib-cat"), keepCat = cat.value;
  const cats = [...new Set(idx.entries.flatMap((e) => e.categories))].sort();
  cat.replaceChildren(new Option("Alle soorten", ""), ...cats.map((c) => new Option(c, c)));
  if (cats.includes(keepCat)) cat.value = keepCat;
  const ch = $("lib-ch"), keepCh = ch.value;
  const counts = [...new Set(idx.entries.flatMap((e) => e.counts))].sort((a, b) => a - b).filter((n) => n <= 64);
  ch.replaceChildren(new Option("Elk aantal kanalen", ""), ...counts.map((n) => new Option(n + (n === 1 ? " kanaal" : " kanalen"), n)));
  if (counts.includes(Number(keepCh))) ch.value = keepCh;
}

/** Profielen die al in de show zitten, op sleutel. */
function libInShow() { return new Set((S.show ? S.show.types : []).map((t) => t.key)); }

function libRender() {
  const ul = $("lib-res");
  if (!LIB.index) { ul.replaceChildren(el("li", { class: "muted" }, "Bibliotheek laden…")); return; }
  const words = $("lib-q").value.toLowerCase().split(/\s+/).filter(Boolean);
  const cat = $("lib-cat").value, ch = Number($("lib-ch").value) || 0;
  const hits = LIB.index.entries.filter((e) =>
    words.every((w) => e.hay.includes(w)) && (!cat || e.categories.includes(cat)) && (!ch || e.counts.includes(ch)));
  const inShow = libInShow();
  $("lib-count").textContent = hits.length === 0 ? "Niets gevonden. Probeer een ander woord, of zoek op aantal kanalen en soort."
    : hits.length > LIB_MAX ? hits.length + " gevonden, de eerste " + LIB_MAX + " staan hieronder. Typ meer om te zoeken."
    : hits.length + (hits.length === 1 ? " armatuur" : " armaturen");
  ul.replaceChildren(...hits.slice(0, LIB_MAX).map((e) => {
    const key = e.same_as || e.key;
    const have = inShow.has(key);
    return el("li", null,
      el("div", { class: "grow" },
        el("div", { class: "lman" }, e.manufacturer, e.same_as ? " · zelfde als " + e.same_as : ""),
        el("div", { class: "lname" }, e.name),
        el("div", { class: "lmodes" },
          e.categories.map((c) => el("span", null, c)),
          e.counts.map((n) => el("span", { class: ch && n === ch ? "hit" : null,
            title: e.modes.filter((m) => m[1] === n).map((m) => m[0]).join(", ") }, n + " kan.")))),
      have ? el("button", { type: "button", onclick: () => libUse(key) }, "Kiezen")
        : el("button", { type: "button", class: "primary", onclick: () => libAdd(key) }, "Toevoegen"));
  }));
}

function libAdd(key) {
  LIB.pending = key;
  send({ type: "library_add", key });
}

/** Zet het profiel klaar in het formulier Armaturen toevoegen. */
function libUse(key) {
  if (!typeByKey(key)) return;
  $("pf-type").value = key;
  fillModes();
  $("libdlg").close();
  $("pf-count").focus();
}

function libOpen() {
  libRender();
  $("libdlg").showModal();
  $("lib-q").focus();
  $("lib-q").select();
  libLoad().then(libRender).catch((e) => { $("lib-count").textContent = "Kon de bibliotheek niet laden: " + e.message; });
}

let libTimer = null;
$("lib-q").oninput = () => { clearTimeout(libTimer); libTimer = setTimeout(libRender, 120); };
$("lib-cat").onchange = libRender;
$("lib-ch").onchange = libRender;
$("lib-close").onclick = () => $("libdlg").close();
$("lib-open").onclick = libOpen;
$("pf-lib").onclick = libOpen;

on("showdata", () => {
  if (LIB.pending && typeByKey(LIB.pending)) {
    const key = LIB.pending; LIB.pending = null;
    libUse(key);
    message("Profiel \"" + typeByKey(key).name + "\" toegevoegd. Kies het aantal en het adres en druk op Toevoegen.");
  } else if ($("libdlg").open) libRender();
});
on("error", () => { LIB.pending = null; });

// ---------- Beheer: bijwerken ----------
function libInfoText(i) {
  if (i.busy) return "Bezig met bijwerken… (dit kan een minuut duren)";
  let t = "Open Fixture Library, versie " + i.version + " (" + (i.updated ? "bijgewerkt" : "ingebouwd") + "): " + i.count + " armaturen.";
  if (i.skipped) t += " " + i.skipped + " profielen kunnen we nog niet lezen.";
  return t;
}
on("library", (m) => {
  const was = LIB.info;
  LIB.info = m;
  $("lib-info").textContent = libInfoText(m);
  $("lib-update").disabled = m.busy;
  $("lib-zip").disabled = m.busy;
  if (m.error && was && was.busy) message("Bijwerken mislukt: " + m.error, true);
  if (was && was.busy && !m.busy && !m.error) {
    message("Bibliotheek bijgewerkt: " + m.count + " armaturen.");
  }
  if (!was || was.version !== m.version || was.count !== m.count) {
    if (LIB.index) libLoad(true).then(() => { if ($("libdlg").open) libRender(); }).catch(() => {});
  }
});
$("lib-update").onclick = () => send({ type: "library_update" });
$("lib-zip").onchange = async (e) => {
  const f = e.target.files[0]; e.target.value = "";
  if (!f) return;
  try {
    const r = await fetch("/bibliotheek", { method: "POST", body: f });
    if (!r.ok) message("Bijwerken mislukt: " + (await r.text()), true);
  } catch (err) { message("Bijwerken mislukt: " + err, true); }
};
