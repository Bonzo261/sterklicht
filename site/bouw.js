// Bouwt de website van Sterklicht in uit/.
//
//   cd site && npm ci && node bouw.js
//
// De losse pagina's staan in paginas/, de handleiding komt uit
// docs/handleiding.md (zie hoofdstukken.js). De Engelse site komt in uit/en/,
// uit paginas/en/ en docs/manual.en.md (zie talen.js en hoofdstukken.en.js). De nieuwste versie en de
// downloads komen van GitHub; lukt dat niet, dan wijzen de knoppen naar de
// pagina met releases.
const fs = require("fs");
const path = require("path");
const { execFileSync } = require("child_process");
const { marked } = require("marked");
const TALEN = require("./talen.js");
const KAARTEN = require("./kaarten.js");
const FILTERS = require("./filters.js");
const PROFIELEN = require("./profielen.js")();

const HIER = __dirname;
const UIT = path.join(HIER, "uit");
const REPO = "https://github.com/Bonzo261/sterklicht";
const SITE = "https://bonzo261.github.io/sterklicht/";
const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const lees = (f) => fs.readFileSync(path.join(HIER, f), "utf8");
const slug = (s) => s.toLowerCase().normalize("NFD").replace(/['’]/g, "").replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");

// ---- Nieuwste release -------------------------------------------------------
function release() {
  try {
    const lijst = JSON.parse(execFileSync("gh", ["api", "repos/Bonzo261/sterklicht/releases?per_page=10"], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }));
    // De bestanden komen pas een kwartier na het uitbrengen bij een release.
    for (const r of lijst) {
      if (r.draft || r.prerelease) continue;
      const f = (re) => (r.assets.find((a) => re.test(a.name)) || {});
      const win = f(/-setup\.exe$/), app = f(/\.AppImage$/), deb = f(/\.deb$/), os = f(/\.img\.xz$/), apk = f(/_android\.apk$/);
      if (win.name && app.name && deb.name) {
        return { versie: r.tag_name.replace(/^v/, ""), datum: r.published_at, win, app, deb, os, apk };
      }
    }
  } catch { /* zonder GitHub: zie hieronder */ }
  console.warn("Let op: geen release gevonden op GitHub; de downloadknoppen wijzen naar de releases-pagina.");
  return null;
}
const REL = release();
const nieuwer = (a, b) => {
  const [x, y] = [a, b].map((v) => v.split(".").map(Number));
  for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i] > y[i];
  return false;
};
/** Zit iets dat na versie `na` kwam nog niet in de nieuwste release? */
const komtNog = (na) => !!na && !(REL && nieuwer(REL.versie, na));
const mb = (a) => (a && a.size ? Math.round(a.size / 1e6) + " MB" : "");
const url = (a) => (a && a.browser_download_url) || REPO + "/releases/latest";
/** De velden voor {{naam}} in de pagina's. */
const waarden = (T) => ({
  repo: REPO,
  versie: REL ? REL.versie : "",
  versieregel: REL ? T.versieregel(REL.versie, new Date(REL.datum).toLocaleDateString(T.datum, { day: "numeric", month: "long", year: "numeric", timeZone: "Europe/Amsterdam" })) : T.geenversie,
  win: url(REL && REL.win), app: url(REL && REL.app), deb: url(REL && REL.deb), apk: url(REL && REL.apk),
  winmb: mb(REL && REL.win), appmb: mb(REL && REL.app), debmb: mb(REL && REL.deb), apkmb: mb(REL && REL.apk),
});
/** Laat een alinea met data-als="apk" weg zolang dat bestand niet bij de release zit.
 * Vult {{naam}} in, en {{straks 0.7.2}} met het label zolang dat klopt.
 * Daarna valt ook de spatie ervoor weg, anders staat er "twee .". */
const vul = (T, s) => s.replace(/<p data-als="(\w+)">(.*?)<\/p>\n?/g, (_, k, p) => (REL && REL[k] && REL[k].name ? `<p>${p}</p>\n` : ""))
  .replace(/( ?)\{\{straks ([\d.]+)\}\}/g, (_, spatie, v) => (komtNog(v) ? `${spatie}<span class="straks">${T.straks}</span>` : ""))
  .replace(/\{\{(\w+)\}\}/g, (_, k) => { const w = waarden(T); if (!(k in w)) throw new Error("Onbekend veld: " + k); return esc(w[k]); });

// ---- Taal -------------------------------------------------------------------
/** Dezelfde pagina in de andere taal, bijv. "functies.html" <-> "en/features.html". */
const ander = new Map();
const koppel = (nl, en) => { ander.set(nl, en); ander.set(en, nl); };
/**
 * Staat op de Nederlandse pagina's. Wie voor het eerst komt met een browser in
 * een andere taal, gaat naar het Engels. Wie op de taalknop drukt, houdt die
 * keuze, en een link naar een Engelse pagina blijft altijd Engels. Zoekmachines
 * sturen we niet door, anders vinden ze de Nederlandse pagina's niet.
 */
const TAALKEUZE = (doel) => `<script>(() => { try {
  const binnen = document.referrer.startsWith(location.origin + "/") && document.referrer.includes("/sterklicht/");
  const wil = localStorage.getItem("sterklicht-taal") || (binnen || /^(nl|fy)\\b/i.test(navigator.language) ? "nl" : "en");
  if (wil === "en" && !/bot|crawl|spider|google|bing|preview/i.test(navigator.userAgent)) location.replace("${doel}");
} catch { /* zonder opslag blijft de taal van de link */ } })();</script>`;

// ---- Sjabloon ---------------------------------------------------------------
/** Zet een kenmerk van de inhoud achter een bestand, zodat een browser na een wijziging niet zijn oude, bewaarde versie gebruikt bij een nieuwe pagina. */
const versie = (f) => `${f}?v=${require("crypto").createHash("sha256").update(fs.readFileSync(path.join(HIER, f))).digest("hex").slice(0, 8)}`;
function pagina({ taal, bestand, titel, uitleg, inhoud, klas = "", script = "" }) {
  const T = TALEN[taal], vol = T.map + bestand;
  const thuis = "../".repeat(bestand.split("/").length - 1), diep = "../".repeat(vol.split("/").length - 1);
  const hier = bestand.startsWith(T.boek + "/") ? T.boek + "/index.html" : bestand;
  const kop = bestand === "index.html" ? T.thuis : `${titel} · Sterklicht`;
  // Bestaat een hoofdstuk nog niet in de andere taal, ga dan naar die handleiding.
  const overzicht = taal === "nl" ? TALEN.en.map + TALEN.en.boek : TALEN.nl.boek;
  const zelfde = ander.get(vol), doel = diep + (zelfde || overzicht + "/index.html");
  const adres = (f) => SITE + f.replace(/(^|\/)index\.html$/, "$1");
  const [nl, en] = taal === "nl" ? [vol, zelfde] : [zelfde, vol];
  const html = `<!DOCTYPE html>
<html lang="${taal}">
<head>
<meta charset="utf-8">
<title>${esc(kop)}</title>
<meta name="description" content="${esc(uitleg)}">
<meta name="viewport" content="width=device-width, initial-scale=1">
${zelfde ? (taal === "nl" ? TAALKEUZE(doel) + "\n" : "") + `<link rel="alternate" hreflang="nl" href="${adres(nl)}">
<link rel="alternate" hreflang="en" href="${adres(en)}">
<link rel="alternate" hreflang="x-default" href="${adres(en)}">
` : ""}<meta property="og:title" content="${esc(kop)}">
<meta property="og:description" content="${esc(uitleg)}">
<meta property="og:type" content="website">
<meta property="og:locale" content="${T.locale}">
<link rel="icon" type="image/png" href="${diep}img/icoon.png">
<link rel="preload" href="${diep}lettertypen/cabin-latin-wght-normal.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="${diep}${versie("stijl.css")}">
</head>
<body class="${klas}">
<a class="sla-over" href="#inhoud">${T.overslaan}</a>
<header class="top">
  <a class="merk" href="${thuis}index.html"><img src="${diep}img/woordmerk.png" alt="Sterklicht" width="567" height="159"></a>
  <nav aria-label="${T.hoofdmenu}">${T.menu.map(([h, t]) => `<a href="${thuis}${h}"${h === hier ? ' aria-current="page"' : ""}>${t}</a>`).join("")}</nav>
  <a class="taal" href="${doel}" lang="${taal === "nl" ? "en" : "nl"}" hreflang="${taal === "nl" ? "en" : "nl"}" title="${T.anders.uitleg}" onclick="try { localStorage.setItem('sterklicht-taal', this.lang); } catch {}"><span class="lang">${T.anders.lang}</span><span class="kort" aria-hidden="true">${T.anders.kort}</span></a>
  <a class="knop geel klein" href="${thuis}${T.download[0]}"${hier === T.download[0] ? ' aria-current="page"' : ""}>${T.download[1]}</a>
</header>
<main id="inhoud">
${inhoud}
</main>
<footer class="voet">
  <div>
    ${T.voet}
  </div>
</footer>${script ? `\n<script src="${diep}${versie(script)}"></script>` : ""}
</body>
</html>
`;
  const uit = path.join(UIT, vol);
  fs.mkdirSync(path.dirname(uit), { recursive: true });
  fs.writeFileSync(uit, html);
}

// ---- Handleiding ------------------------------------------------------------
function koppen(md) {
  const uit = [];
  let code = false, nu = null;
  for (const regel of md.split("\n")) {
    if (/^```/.test(regel)) code = !code;
    const m = !code && /^(#{2,3}) (.+)$/.exec(regel);
    if (m) uit.push((nu = { kop: m[2].trim(), regels: [] }));
    else if (nu) nu.regels.push(regel);
  }
  return new Map(uit.map((k) => [k.kop, k.regels.join("\n").trim()]));
}
/** Leest de handleiding in één taal en verdeelt hem over de pagina's. */
function boek(taal) {
  const T = TALEN[taal], bron = `docs/${T.bron}`;
  const delen = koppen(fs.readFileSync(path.join(HIER, "..", bron), "utf8"));
  const groepen = require(T.hoofdstukken).map((g) => ({ groep: g.groep, lijst: g.lijst.map((p) => ({ ...p })) }));
  // Een filmpje hoort bij de Nederlandse slug; zolang het er in deze taal niet is, staat het er niet bij.
  for (const g of groepen) for (const p of g.lijst) if (p.film) {
    const bron = p.nl || p.slug;
    p.film = fs.existsSync(path.join(HIER, "video", T.map, `les-${bron}.mp4`)) ? { ...p.film, bron } : null;
  }
  const gebruikt = new Set();
  for (const g of groepen) for (const p of g.lijst) for (const k of p.koppen) {
    if (!delen.has(k)) throw new Error(`Kop "${k}" staat niet (meer) in ${bron}; pas ${T.hoofdstukken} aan.`);
    gebruikt.add(k);
  }
  const over = [...delen].filter(([k, t]) => !gebruikt.has(k) && t);
  if (over.length) {
    console.warn(`Nieuw in ${bron}, staat nu onder ${T.meer}: ${over.map(([k]) => k).join(", ")}`);
    groepen.push({ groep: T.meer, lijst: over.map(([k]) => ({ slug: slug(k), titel: k, koppen: [k] })) });
  }
  const alle = groepen.flatMap((g) => g.lijst);
  /** Kop in de handleiding -> pagina op de site, met een anker als het niet de eerste kop is. */
  const kopLink = new Map(alle.flatMap((p) => p.koppen.map((k, n) => [slug(k), `${p.slug}.html${n ? "#" + slug(k) : ""}`])));
  return { taal, T, delen, groepen, alle, kopLink };
}
const standaard = new marked.Renderer();
/** Zet markdown om; links naar de handleiding en deze site worden links binnen de site. */
function tekenaar({ T, kopLink }) {
  const render = new marked.Renderer();
  render.table = function (t) { standaard.parser = this.parser; return `<div class="scroll">${standaard.table.call(this, t)}</div>`; };
  render.link = function ({ href, tokens }) {
    if (href[0] === "#") href = kopLink.get(href.slice(1)) || href;
    else if (href.startsWith(SITE)) href = path.posix.relative(T.map + T.boek, href.slice(SITE.length));
    else if (!/^(https?:|mailto:)/.test(href)) href = `${REPO}/blob/main/docs/${href}`.replace("/docs/../", "/");
    return `<a href="${esc(href)}">${this.parser.parseInline(tokens)}</a>`;
  };
  return render;
}
/** Een beeld uit img/; op de Engelse site uit img/en/, als het daar staat. */
const beeld = (T, naam, alt, smal, diep) => {
  if (fs.existsSync(path.join(HIER, "img", T.map, naam + ".webp"))) naam = T.map + naam;
  const [b, h] = webpMaat(path.join(HIER, "img", naam + ".webp"));
  return `<figure${smal ? ' class="smal"' : ""}><a href="${diep}img/${naam}.webp"><img src="${diep}img/${naam}.webp" alt="${esc(alt)}" width="${b}" height="${h}" loading="lazy"></a></figure>`;
};
/** Een filmpje uit video/ (Engels: video/en/), met een stilstaand beeld van dezelfde naam. Laadt pas als je op afspelen drukt. */
const film = (T, naam, alt, diep) => `<video class="film" controls playsinline preload="none" width="1280" height="720" poster="${diep}video/${T.map}${naam}.webp" src="${diep}video/${T.map}${naam}.mp4" aria-label="${esc(alt)}"></video>`;
/** Een tekening uit tekeningen/, met de teksten erin als [[Nederlands|Engels]]. */
const tekening = (taal, naam) => lees(`tekeningen/${naam}.svg`).trim().replace(/\[\[(.+?)\|(.+?)\]\]/g, (_, nl, en) => (taal === "nl" ? nl : en));
/** Breedte en hoogte uit een (lossy) webp-bestand. */
function webpMaat(f) {
  const d = fs.readFileSync(f), i = d.indexOf(Buffer.from([0x9d, 0x01, 0x2a]));
  return [d.readUInt16LE(i + 3) & 0x3fff, d.readUInt16LE(i + 5) & 0x3fff];
}
/**
 * Een alinea die begint met **Vette tekst.** is in de handleiding een
 * tussenkopje: geef hem een anker, dan kun je ernaar linken en zoeken.
 */
function ankers(html, p) {
  const gezien = new Set(), rij = [];
  html = html.replace(/<p><strong>([^<]{3,60}?)([.:]?)<\/strong>/g, (heel, naam, punt, plek) => {
    const na = html.slice(plek + heel.length, plek + heel.length + 1);
    if (!punt && na !== ":") return heel;
    let id = slug(naam); while (gezien.has(id)) id += "-2";
    gezien.add(id); rij.push({ id, naam });
    return `<p id="${id}"><strong>${naam}${punt}</strong>`;
  });
  return { html, rij };
}
const plat = (h) => h.replace(/<[^>]+>/g, " ").replace(/&amp;/g, "&").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/\s+/g, " ").trim();

/** Kop van de pagina die met een beeld van het hele scherm begint. */
const SCHERM = { nl: "De indeling van het scherm", en: "The screen layout" };
/** Op de Engelse site, zolang het programma in de nieuwste release nog Nederlands is. */
const taalnoot = (T, metBeeld) => {
  if (!T.programmaNa || !komtNog(T.programmaNa)) return "";
  return `<p class="noot">${T.nederlands}${metBeeld ? " " + T.beelden : ""}</p>`;
};
/** De filmpjes op het begin van de handleiding: een kaartje per hoofdstuk dat er een heeft. */
const films = ({ T, alle }, diep) => {
  const l = alle.filter((p) => p.film);
  return l.length ? `<section class="filmpjes" id="filmpjes"><h2>${T.filmpjes[0]}</h2><p>${T.filmpjes[1]}</p>
<div>${l.map((p) => `<a href="${p.slug}.html#film"><img src="${diep}video/${T.map}les-${p.film.bron}.webp" alt="" width="1280" height="720" loading="lazy"><strong>${esc(p.film.naam)}</strong><small>${T.seconden(p.film.duur)}</small></a>`).join("")}</div></section>\n` : "";
};
function bouwHandleiding(b) {
  const { taal, T, delen, groepen, alle } = b, render = tekenaar(b), diep = "../" + (T.map ? "../" : ""), zoek = [];
  const zij = (nu) => `<nav class="zij" aria-label="${T.handleiding}">
<form class="zoek" role="search"><label for="zoek">${T.zoeken}</label><input id="zoek" type="search" autocomplete="off" placeholder="${T.zoekvoorbeeld}"></form>
<div id="zoekuit" hidden></div>
<details id="inhoudsopgave" open><summary>${T.inhoud}</summary>
${groepen.map((g) => `<h2>${g.groep}</h2><ul>${g.lijst.map((p) => `<li><a href="${p.slug}.html"${p.slug === nu ? ' aria-current="page"' : ""}>${esc(p.titel)}</a></li>`).join("")}</ul>`).join("\n")}
</details></nav>`;
  alle.forEach((p, i) => {
    let html = p.koppen.map((k, n) => {
      const md = delen.get(k).replace(/!\[[^\]]*\]\(img\/[^)]*\)\n*/g, "");
      return (n ? `<h2 id="${slug(k)}">${esc(k)}</h2>\n` : "") + marked.parse(md, { renderer: render });
    }).join("\n");
    const a = ankers(html, p); html = a.html;
    if (p.koppen[0] === SCHERM[taal]) html = beeld(T, "programmeren", T.schermbeeld, false, diep) + html;
    if (p.beeld) {
      // Het beeld komt na de eerste alinea.
      const eind = html.indexOf("</p>") + 4;
      html = html.slice(0, eind) + beeld(T, p.beeld, p.alt, p.smal, diep) + html.slice(eind);
    }
    if (p.film) html = `<figure class="lesfilm" id="film">${film(T, "les-" + p.film.bron, T.filmpje(p.film.naam, p.film.duur), diep)}<figcaption>${T.filmpje(p.film.naam, p.film.duur)}</figcaption></figure>\n` + html;
    const vorige = alle[i - 1], volgende = alle[i + 1];
    const opPagina = a.rij.length > 2 ? `<nav class="oppagina" aria-label="${T.oppagina}">${a.rij.map((x) => `<a href="#${x.id}">${x.naam}</a>`).join("")}</nav>` : "";
    pagina({
      taal, bestand: `${T.boek}/${p.slug}.html`, titel: p.titel, klas: "boek", script: "zoek.js",
      uitleg: T.hoofdstuk(p.titel),
      inhoud: `<div class="boekgrid">${zij(p.slug)}
<article class="tekst"><h1>${esc(p.titel)}</h1>${komtNog(p.na) ? `<p class="let">${T.volgendeversie(esc(REL ? REL.versie : p.na))}</p>` : ""}${taalnoot(T, !!p.beeld)}
${opPagina}${html}
<nav class="bladeren" aria-label="${T.bladeren}">${vorige ? `<a href="${vorige.slug}.html"><small>${T.vorige}</small>${esc(vorige.titel)}</a>` : "<span></span>"}${volgende ? `<a href="${volgende.slug}.html"><small>${T.volgende}</small>${esc(volgende.titel)}</a>` : ""}</nav>
</article></div>`,
    });
    // Zoeken: per tussenkopje een stukje, zodat je op de goede plek uitkomt.
    const stukken = html.split(/(?=<p id="|<h2 id=")/);
    for (const s of stukken) {
      const m = /^<(?:p|h2) id="([^"]+)">(?:<strong>)?([^<]+)/.exec(s);
      const t = plat(s);
      if (t) zoek.push({ p: p.titel, k: m ? plat(m[2]).replace(/[.:]$/, "") : "", u: `${p.slug}.html${m ? "#" + m[1] : ""}`, t });
    }
  });
  pagina({
    taal, bestand: `${T.boek}/index.html`, titel: T.handleiding, klas: "boek", script: "zoek.js",
    uitleg: T.boekuitleg,
    inhoud: `<div class="boekgrid begin">${zij("")}
<article class="tekst"><h1>${T.handleiding}</h1>${taalnoot(T, false)}
${T.inleiding}
${films(b, diep)}<div class="kaartjes">${groepen.map((g) => `<section><h2>${g.groep}</h2><ul>${g.lijst.map((p) => `<li><a href="${p.slug}.html">${esc(p.titel)}</a></li>`).join("")}</ul></section>`).join("")}</div>
${T.hulp}
</article></div>`,
  });
  fs.writeFileSync(path.join(UIT, T.map + T.boek, "zoek.json"), JSON.stringify(zoek));
}

// ---- Bouwen -----------------------------------------------------------------
fs.rmSync(UIT, { recursive: true, force: true });
fs.mkdirSync(UIT);
for (const m of ["img", "lettertypen", "video", "layouts"]) fs.cpSync(path.join(HIER, m), path.join(UIT, m), { recursive: true });
fs.copyFileSync(path.join(HIER, "..", "huisstijl", "woordmerk-origineel.svg"), path.join(UIT, "img", "woordmerk.svg")); // naslagkaarten
for (const f of ["stijl.css", "toneel.js", "zoek.js", "les.js", "test.js", "naslagkaarten.pdf", "reference-cards.pdf"]) fs.copyFileSync(path.join(HIER, f), path.join(UIT, f));

// De ingestuurde profielen, onder een naam die in elke link werkt.
fs.mkdirSync(path.join(UIT, "profielen"));
for (const p of PROFIELEN) {
  p.link = `profielen/${slug(p.merk + " " + p.naam)}.gdtf`;
  if (fs.existsSync(path.join(UIT, p.link))) throw new Error(`Twee profielen heten ${p.link}`);
  fs.copyFileSync(p.bron, path.join(UIT, p.link));
}
/** De tabel op de pagina met profielen. */
function profielen(T, diep) {
  const P = T.profielen;
  if (!PROFIELEN.length) return `<p class="noot">${P.leeg}</p>`;
  return `<div class="scroll"><table class="apparaat"><thead><tr>${P.kop.map((k) => `<th>${k}</th>`).join("")}</tr></thead><tbody>${PROFIELEN.map((p) =>
    `<tr><th scope="row">${esc(p.merk)} ${esc(p.naam)}</th><td><span class="staat ${p.getest ? "ja" : "nee"}">${p.getest ? P.getest : P.ongetest}</span></td><td><a href="${diep}${p.link}" download="${esc(p.bestand)}">${P.download}</a><br>${P.modi(p.modi.map((m) => esc(P.modus(m))))}${p.door ? `<br>${P.door(esc(p.door))}` : ""}</td></tr>`).join("")}</tbody></table></div>
<p>${P.let}</p>`;
}

/** De lijst met Lee-filters en de knoppen met kleuren per scène, bij "Kleur en sfeer". */
function filters(taal) {
  const f = FILTERS(taal);
  return {
    filterlijst: `<div class="filters">${f.groepen.map(([kop, l]) => `<div><h3>${kop}</h3><dl>${l.map(([nr, naam, wat]) => `<div><dt>${f.staal(nr)}${nr} ${naam}</dt><dd>${wat}<br>${taal === "nl" ? `laat ${f.DOOR[nr]}% licht door` : `lets ${f.DOOR[nr]}% of the light through`}</dd></div>`).join("")}</dl></div>`).join("")}</div>`,
    filterscenes: `<div class="schakel" id="filterscenes">${f.scenes.map(([naam, ...nrs], i) => `<button type="button" aria-pressed="${!i}" data-kleur="${nrs.map((n) => f.KLEUR[n]).join()}" data-naam="${nrs.map((n) => `${n} ${f.naam[n]}`).join()}">${naam}</button>`).join("")}</div>`,
  };
}

/** Menu, kaarten en bladerknoppen van de lichtuitleg. */
const les = (taal, bestand) => {
  const { les: l } = TALEN[taal], T = TALEN[taal], i = l.lijst.findIndex(([h]) => h === bestand);
  const link = ([h, t]) => `<a href="${h}"${h === bestand ? ' aria-current="page"' : ""}>${t}</a>`;
  const stap = (p, woord) => (p ? `<a href="${p[0]}"><small>${woord}</small>${p[1]}</a>` : "<span></span>");
  return {
    lesmenu: `<nav class="leslinks" aria-label="${l.naam}">${[[l.start, l.begin], ...l.lijst].map(link).join("")}</nav>`,
    leskaarten: `<div class="leskaarten">${l.lijst.map(([h, t, u, p]) => `<a href="${h}">${tekening(taal, "les-" + p)}<strong>${t}</strong><span>${u}</span></a>`).join("")}</div>`,
    lesbladeren: `<div class="lesvoet"><nav class="bladeren" aria-label="${T.bladeren}">${stap(l.lijst[i - 1] || [l.start, l.begin], T.vorige)}${stap(l.lijst[i + 1], T.volgende)}</nav></div>`,
  };
};

/** De losse pagina's van een taal. Eerste regels: "titel: …", "uitleg: …" en eventueel "klas:" en "script:", dan een lege regel. */
const losse = (taal) => fs.readdirSync(path.join(HIER, TALEN[taal].paginas)).filter((f) => f.endsWith(".html")).map((f) => {
  const [kop, ...rest] = lees(`${TALEN[taal].paginas}/${f}`).split("\n\n");
  const meta = Object.fromEntries(kop.split("\n").map((r) => [r.slice(0, r.indexOf(":")), r.slice(r.indexOf(":") + 1).trim()]));
  return { taal, bestand: f, meta, inhoud: rest.join("\n\n") };
});
const paginas = [...losse("nl"), ...losse("en")], boeken = { nl: boek("nl"), en: boek("en") };
// Engelse pagina's en hoofdstukken noemen met "nl" hun Nederlandse versie.
for (const p of paginas) if (p.meta.nl) koppel(p.meta.nl, TALEN.en.map + p.bestand);
koppel("handleiding/index.html", "en/manual/index.html");
for (const p of boeken.en.alle) if (p.nl) koppel(`handleiding/${p.nl}.html`, `en/manual/${p.slug}.html`);
for (const [f] of [...paginas.map((p) => [TALEN[p.taal].map + p.bestand]), ...boeken.nl.alle.map((p) => [`handleiding/${p.slug}.html`])]) {
  if (!ander.has(f)) console.warn(`Nog niet in de andere taal: ${f}`);
}
for (const { taal, bestand, meta, inhoud } of paginas) {
  const { nl, ...rest } = meta, T = TALEN[taal], diep = T.map ? "../" : "";
  pagina({ taal, bestand, ...rest, inhoud: vul(T, inhoud.replace("{{taalnoot}}", () => taalnoot(T, true)).replace("{{profielen}}", () => profielen(T, diep)).replace("{{kaarten}}", () => KAARTEN(taal, diep)).replace(/\{\{(filter\w+)\}\}/g, (_, k) => filters(taal)[k]).replace(/\{\{(les\w+)\}\}/g, (_, k) => les(taal, bestand)[k])).replace(/<beeld naam="([^"]+)" alt="([^"]+)"( smal)?>/g, (_, n, a, s) => beeld(T, n, a, !!s, diep)).replace(/<film naam="([^"]+)" alt="([^"]+)">/g, (_, n, a) => film(T, n, a, diep)).replace(/<tekening naam="([^"]+)">/g, (_, n) => tekening(taal, n)) });
}
bouwHandleiding(boeken.nl);
bouwHandleiding(boeken.en);

// ---- Nakijken: elke link binnen de site moet bestaan --------------------------
const alleHtml = fs.readdirSync(UIT, { recursive: true }).map(String).filter((f) => f.endsWith(".html"));
const ids = new Map(alleHtml.map((f) => [f, new Set([...fs.readFileSync(path.join(UIT, f), "utf8").matchAll(/ id="([^"]+)"/g)].map((m) => m[1]))]));
let fout = 0;
for (const f of alleHtml) {
  for (const [, l] of fs.readFileSync(path.join(UIT, f), "utf8").matchAll(/(?:href|src|poster)="([^"]+)"/g)) {
    if (/^(https?:|mailto:)/.test(l)) continue;
    const [heel, anker] = l.split("#"), bestand = heel.split("?")[0];
    const doel = bestand ? path.normalize(path.join(path.dirname(f), bestand)) : f;
    if (!fs.existsSync(path.join(UIT, doel)) || (anker && !(ids.get(doel) || new Set()).has(anker))) { console.error(`Kapotte link in ${f}: ${l}`); fout++; }
  }
}
if (fout) process.exit(1);
console.log(`Klaar: ${alleHtml.length} pagina's in ${UIT}${REL ? `, downloads van versie ${REL.versie}` : ""}`);
