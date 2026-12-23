// Bouwt de website van Sterklicht in uit/.
//
//   cd site && npm ci && node bouw.js
//
// De losse pagina's staan in paginas/, de handleiding komt uit
// docs/handleiding.md (zie hoofdstukken.js). De nieuwste versie en de
// downloads komen van GitHub; lukt dat niet, dan wijzen de knoppen naar de
// pagina met releases.
const fs = require("fs");
const path = require("path");
const { execFileSync } = require("child_process");
const { marked } = require("marked");

const HIER = __dirname;
const UIT = path.join(HIER, "uit");
const REPO = "https://github.com/Bonzo261/sterklicht";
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
      const win = f(/-setup\.exe$/), app = f(/\.AppImage$/), deb = f(/\.deb$/), os = f(/\.img\.xz$/);
      if (win.name && app.name && deb.name) {
        return { versie: r.tag_name.replace(/^v/, ""), datum: r.published_at, win, app, deb, os };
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
const LABEL = '<span class="straks">vanaf de volgende versie</span>';
const mb = (a) => (a && a.size ? Math.round(a.size / 1e6) + " MB" : "");
const url = (a) => (a && a.browser_download_url) || REPO + "/releases/latest";
const waarden = {
  repo: REPO,
  versie: REL ? REL.versie : "",
  versieregel: REL ? `Versie ${REL.versie}, ${new Date(REL.datum).toLocaleDateString("nl-NL", { day: "numeric", month: "long", year: "numeric", timeZone: "Europe/Amsterdam" })}` : "De nieuwste versie staat op GitHub",
  win: url(REL && REL.win), app: url(REL && REL.app), deb: url(REL && REL.deb),
  winmb: mb(REL && REL.win), appmb: mb(REL && REL.app), debmb: mb(REL && REL.deb),
};

// ---- Sjabloon ---------------------------------------------------------------
const MENU = [
  ["functies.html", "Wat het kan"],
  ["apparatuur.html", "Apparatuur"],
  ["node.html", "Node"],
  ["eerste-show.html", "Eerste show"],
  ["handleiding/index.html", "Handleiding"],
];
function pagina({ bestand, titel, uitleg, inhoud, klas = "", script = "" }) {
  const diep = bestand.includes("/") ? "../" : "";
  const hier = bestand.startsWith("handleiding/") ? "handleiding/index.html" : bestand;
  const kop = bestand === "index.html" ? "Sterklicht: lichttafel-software voor kleine theaters" : `${titel} · Sterklicht`;
  const html = `<!DOCTYPE html>
<html lang="nl">
<head>
<meta charset="utf-8">
<title>${esc(kop)}</title>
<meta name="description" content="${esc(uitleg)}">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta property="og:title" content="${esc(kop)}">
<meta property="og:description" content="${esc(uitleg)}">
<meta property="og:type" content="website">
<meta property="og:locale" content="nl_NL">
<link rel="icon" type="image/png" href="${diep}img/icoon.png">
<link rel="preload" href="${diep}lettertypen/cabin-latin-wght-normal.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="${diep}stijl.css">
</head>
<body class="${klas}">
<a class="sla-over" href="#inhoud">Naar de inhoud</a>
<header class="top">
  <a class="merk" href="${diep}index.html"><img src="${diep}img/woordmerk.png" alt="Sterklicht" width="567" height="159"></a>
  <nav aria-label="Hoofdmenu">${MENU.map(([h, t]) => `<a href="${diep}${h}"${h === hier ? ' aria-current="page"' : ""}>${t}</a>`).join("")}</nav>
  <a class="knop geel klein" href="${diep}downloaden.html"${hier === "downloaden.html" ? ' aria-current="page"' : ""}>Downloaden</a>
</header>
<main id="inhoud">
${inhoud}
</main>
<footer class="voet">
  <div>
    <p>Sterklicht is vrije software onder de <a href="${REPO}/blob/main/LICENSE">GNU GPL 3</a>. De armatuurprofielen komen uit de <a href="https://open-fixture-library.org">Open Fixture Library</a> (MIT).</p>
    <p><a href="${REPO}">Broncode op GitHub</a> <a href="${REPO}/blob/main/CHANGELOG.md">Wat is er nieuw</a> <a href="${REPO}/issues">Fout melden of iets vragen</a></p>
  </div>
</footer>${script ? `\n<script src="${diep}${script}"></script>` : ""}
</body>
</html>
`;
  const doel = path.join(UIT, bestand);
  fs.mkdirSync(path.dirname(doel), { recursive: true });
  fs.writeFileSync(doel, html);
}
/** Vult {{naam}} in, en {{straks 0.7.2}} met het label zolang dat klopt. */
const vul = (s) => s.replace(/\{\{straks ([\d.]+)\}\}/g, (_, v) => (komtNog(v) ? LABEL : ""))
  .replace(/\{\{(\w+)\}\}/g, (_, k) => { if (!(k in waarden)) throw new Error("Onbekend veld: " + k); return esc(waarden[k]); });

// ---- Handleiding ------------------------------------------------------------
const BRON = fs.readFileSync(path.join(HIER, "../docs/handleiding.md"), "utf8");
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
const delen = koppen(BRON);
const groepen = require("./hoofdstukken.js").map((g) => ({ groep: g.groep, lijst: g.lijst.map((p) => ({ ...p })) }));
const gebruikt = new Set();
for (const g of groepen) for (const p of g.lijst) for (const k of p.koppen) {
  if (!delen.has(k)) throw new Error(`Kop "${k}" staat niet (meer) in docs/handleiding.md; pas hoofdstukken.js aan.`);
  gebruikt.add(k);
}
const over = [...delen].filter(([k, t]) => !gebruikt.has(k) && t);
if (over.length) {
  console.warn("Nieuw in de handleiding, staat nu onder Meer: " + over.map(([k]) => k).join(", "));
  groepen.push({ groep: "Meer", lijst: over.map(([k]) => ({ slug: slug(k), titel: k, koppen: [k] })) });
}
const alle = groepen.flatMap((g) => g.lijst);
const zoek = [];
const SITE = "https://bonzo261.github.io/sterklicht/";
/** Kop in de handleiding -> pagina op de site, met een anker als het niet de eerste kop is. */
const kopLink = new Map(alle.flatMap((p) => p.koppen.map((k, n) => [slug(k), `${p.slug}.html${n ? "#" + slug(k) : ""}`])));

const render = new marked.Renderer();
const standaard = new marked.Renderer();
render.table = function (t) { standaard.parser = this.parser; return `<div class="scroll">${standaard.table.call(this, t)}</div>`; };
render.link = function ({ href, tokens }) {
  // Een link naar een andere kop in de handleiding, of naar een pagina van deze site.
  if (href[0] === "#") href = kopLink.get(href.slice(1)) || href;
  else if (href.startsWith(SITE)) href = "../" + href.slice(SITE.length);
  else if (!/^(https?:|mailto:)/.test(href)) href = `${REPO}/blob/main/docs/${href}`.replace("/docs/../", "/");
  return `<a href="${esc(href)}">${this.parser.parseInline(tokens)}</a>`;
};
const beeld = (naam, alt, smal, diep) => {
  const [b, h] = webpMaat(path.join(HIER, "img", naam + ".webp"));
  return `<figure${smal ? ' class="smal"' : ""}><a href="${diep}img/${naam}.webp"><img src="${diep}img/${naam}.webp" alt="${esc(alt)}" width="${b}" height="${h}" loading="lazy"></a></figure>`;
};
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

function bouwHandleiding() {
  const zij = (nu) => `<nav class="zij" aria-label="Handleiding">
<form class="zoek" role="search"><label for="zoek">Zoeken in de handleiding</label><input id="zoek" type="search" autocomplete="off" placeholder="bijv. blackout"></form>
<div id="zoekuit" hidden></div>
<details id="inhoudsopgave" open><summary>Hoofdstukken</summary>
${groepen.map((g) => `<h2>${g.groep}</h2><ul>${g.lijst.map((p) => `<li><a href="${p.slug}.html"${p.slug === nu ? ' aria-current="page"' : ""}>${esc(p.titel)}</a></li>`).join("")}</ul>`).join("\n")}
</details></nav>`;
  alle.forEach((p, i) => {
    let html = p.koppen.map((k, n) => {
      const md = delen.get(k).replace(/!\[[^\]]*\]\(img\/[^)]*\)\n*/g, "");
      return (n ? `<h2 id="${slug(k)}">${esc(k)}</h2>\n` : "") + marked.parse(md, { renderer: render });
    }).join("\n");
    const a = ankers(html, p); html = a.html;
    if (p.slug === "scherm") html = beeld("programmeren", "Het scherm Programmeren van Sterklicht", false, "../") + html;
    if (p.beeld) {
      // Het beeld komt na de eerste alinea.
      const eind = html.indexOf("</p>") + 4;
      html = html.slice(0, eind) + beeld(p.beeld, p.alt, p.smal, "../") + html.slice(eind);
    }
    const vorige = alle[i - 1], volgende = alle[i + 1];
    const opPagina = a.rij.length > 2 ? `<nav class="oppagina" aria-label="Op deze pagina">${a.rij.map((x) => `<a href="#${x.id}">${x.naam}</a>`).join("")}</nav>` : "";
    pagina({
      bestand: `handleiding/${p.slug}.html`, titel: p.titel, klas: "boek", script: "zoek.js",
      uitleg: `Handleiding van Sterklicht: ${p.titel}.`,
      inhoud: `<div class="boekgrid">${zij(p.slug)}
<article class="tekst"><h1>${esc(p.titel)}</h1>${komtNog(p.na) ? `<p class="let">Dit zit in de volgende versie van Sterklicht. In versie ${esc(REL ? REL.versie : p.na)} vind je het nog niet.</p>` : ""}
${opPagina}${html}
<nav class="bladeren" aria-label="Bladeren">${vorige ? `<a href="${vorige.slug}.html"><small>Vorige</small>${esc(vorige.titel)}</a>` : "<span></span>"}${volgende ? `<a href="${volgende.slug}.html"><small>Volgende</small>${esc(volgende.titel)}</a>` : ""}</nav>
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
    bestand: "handleiding/index.html", titel: "Handleiding", klas: "boek", script: "zoek.js",
    uitleg: "De handleiding van Sterklicht: installeren, DMX aansluiten, een show maken en spelen.",
    inhoud: `<div class="boekgrid begin">${zij("")}
<article class="tekst"><h1>Handleiding</h1>
<p class="inleiding">Nieuw met Sterklicht? Begin met <a href="../eerste-show.html">je eerste show</a>: van een leeg scherm tot twee cues, stap voor stap. Hieronder staat alles per onderdeel.</p>
<div class="kaartjes">${groepen.map((g) => `<section><h2>${g.groep}</h2><ul>${g.lijst.map((p) => `<li><a href="${p.slug}.html">${esc(p.titel)}</a></li>`).join("")}</ul></section>`).join("")}</div>
<p>In het programma zelf zit ook hulp: tik op <strong>?</strong> bovenin en daarna op een knop, dan zie je wat hij doet.</p>
</article></div>`,
  });
  fs.writeFileSync(path.join(UIT, "handleiding/zoek.json"), JSON.stringify(zoek));
}

// ---- Bouwen -----------------------------------------------------------------
fs.rmSync(UIT, { recursive: true, force: true });
fs.mkdirSync(UIT);
for (const m of ["img", "lettertypen"]) fs.cpSync(path.join(HIER, m), path.join(UIT, m), { recursive: true });
for (const f of ["stijl.css", "toneel.js", "zoek.js"]) fs.copyFileSync(path.join(HIER, f), path.join(UIT, f));
for (const f of fs.readdirSync(path.join(HIER, "paginas"))) {
  // Eerste regels: "titel: …", "uitleg: …" en eventueel "klas:" en "script:", dan een lege regel.
  const [kop, ...rest] = lees("paginas/" + f).split("\n\n");
  const meta = Object.fromEntries(kop.split("\n").map((r) => [r.slice(0, r.indexOf(":")), r.slice(r.indexOf(":") + 1).trim()]));
  const inhoud = vul(rest.join("\n\n")).replace(/<beeld naam="([^"]+)" alt="([^"]+)"( smal)?>/g, (_, n, a, s) => beeld(n, a, !!s, ""));
  pagina({ bestand: f, ...meta, inhoud });
}
bouwHandleiding();

// ---- Nakijken: elke link binnen de site moet bestaan --------------------------
const alleHtml = fs.readdirSync(UIT, { recursive: true }).map(String).filter((f) => f.endsWith(".html"));
const ids = new Map(alleHtml.map((f) => [f, new Set([...fs.readFileSync(path.join(UIT, f), "utf8").matchAll(/ id="([^"]+)"/g)].map((m) => m[1]))]));
let fout = 0;
for (const f of alleHtml) {
  for (const [, l] of fs.readFileSync(path.join(UIT, f), "utf8").matchAll(/(?:href|src)="([^"]+)"/g)) {
    if (/^(https?:|mailto:)/.test(l)) continue;
    const [bestand, anker] = l.split("#");
    const doel = bestand ? path.normalize(path.join(path.dirname(f), bestand)) : f;
    if (!fs.existsSync(path.join(UIT, doel)) || (anker && !(ids.get(doel) || new Set()).has(anker))) { console.error(`Kapotte link in ${f}: ${l}`); fout++; }
  }
}
if (fout) process.exit(1);
console.log(`Klaar: ${alleHtml.length} pagina's in ${UIT}${REL ? `, downloads van versie ${REL.versie}` : ""}`);
