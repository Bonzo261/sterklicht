// De teksten rond de pagina's (menu, knoppen, voet) per taal. De pagina's zelf
// staan in paginas/ (Nederlands) en paginas/en/ (Engels), de handleiding in
// docs/handleiding.md en docs/manual.en.md.
const REPO = "https://github.com/Bonzo261/sterklicht";
module.exports = {
  nl: {
    map: "", paginas: "paginas", boek: "handleiding", bron: "handleiding.md", hoofdstukken: "./hoofdstukken.js",
    locale: "nl_NL", datum: "nl-NL",
    thuis: "Sterklicht: lichttafel-software voor kleine theaters",
    menu: [["functies.html", "Wat het kan"], ["apparatuur.html", "Apparatuur"], ["node.html", "Node"], ["eerste-show.html", "Eerste show"], ["handleiding/index.html", "Handleiding"]],
    download: ["downloaden.html", "Downloaden"],
    anders: { kort: "EN", lang: "English", uitleg: "This page in English" },
    overslaan: "Naar de inhoud", hoofdmenu: "Hoofdmenu",
    voet: `<p>Sterklicht is vrije software onder de <a href="${REPO}/blob/main/LICENSE">GNU GPL 3</a>. De armatuurprofielen komen uit de <a href="https://open-fixture-library.org">Open Fixture Library</a> (MIT).</p>
    <p><a href="${REPO}">Broncode op GitHub</a> <a href="${REPO}/blob/main/CHANGELOG.md">Wat is er nieuw</a> <a href="${REPO}/issues">Fout melden of iets vragen</a></p>`,
    straks: "vanaf de volgende versie",
    versieregel: (v, d) => `Versie ${v}, ${d}`, geenversie: "De nieuwste versie staat op GitHub",
    handleiding: "Handleiding", hoofdstuk: (t) => `Handleiding van Sterklicht: ${t}.`,
    boekuitleg: "De handleiding van Sterklicht: installeren, DMX aansluiten, een show maken en spelen.",
    inleiding: `<p class="inleiding">Nieuw met Sterklicht? Begin met <a href="../eerste-show.html">je eerste show</a>: van een leeg scherm tot twee cues, stap voor stap. Hieronder staat alles per onderdeel.</p>`,
    hulp: "<p>In het programma zelf zit ook hulp: tik op <strong>?</strong> bovenin en daarna op een knop, dan zie je wat hij doet.</p>",
    volgendeversie: (v) => `Dit zit in de volgende versie van Sterklicht. In versie ${v} vind je het nog niet.`,
    zoeken: "Zoeken in de handleiding", zoekvoorbeeld: "bijv. blackout", inhoud: "Hoofdstukken", meer: "Meer",
    oppagina: "Op deze pagina", bladeren: "Bladeren", vorige: "Vorige", volgende: "Volgende",
    schermbeeld: "Het scherm Programmeren van Sterklicht",
  },
  en: {
    map: "en/", paginas: "paginas/en", boek: "manual", bron: "manual.en.md", hoofdstukken: "./hoofdstukken.en.js",
    locale: "en_GB", datum: "en-GB",
    thuis: "Sterklicht: lighting control software for small theatres",
    menu: [["features.html", "Features"], ["hardware.html", "Hardware"], ["node.html", "Node"], ["first-show.html", "First show"], ["manual/index.html", "Manual"]],
    download: ["download.html", "Download"],
    anders: { kort: "NL", lang: "Nederlands", uitleg: "Deze pagina in het Nederlands" },
    overslaan: "Skip to content", hoofdmenu: "Main menu",
    voet: `<p>Sterklicht is free software under the <a href="${REPO}/blob/main/LICENSE">GNU GPL 3</a>. The fixture profiles come from the <a href="https://open-fixture-library.org">Open Fixture Library</a> (MIT).</p>
    <p><a href="${REPO}">Source code on GitHub</a> <a href="${REPO}/blob/main/CHANGELOG.md">Changelog (in Dutch)</a> <a href="${REPO}/issues">Report a problem or ask a question</a></p>`,
    straks: "from the next version",
    versieregel: (v, d) => `Version ${v}, ${d}`, geenversie: "The latest version is on GitHub",
    handleiding: "Manual", hoofdstuk: (t) => `Sterklicht manual: ${t}.`,
    boekuitleg: "The Sterklicht manual: installing, connecting DMX, building a show and playing it back.",
    inleiding: `<p class="inleiding">New to Sterklicht? Start with <a href="../first-show.html">your first show</a>: from an empty screen to two cues, step by step. Everything is listed by topic below.</p>`,
    hulp: "<p>The program has built-in help too: tap <strong>?</strong> at the top and then a button to see what it does.</p>",
    volgendeversie: (v) => `This is part of the next version of Sterklicht. You won't find it in version ${v} yet.`,
    zoeken: "Search the manual", zoekvoorbeeld: "e.g. blackout", inhoud: "Chapters", meer: "More",
    oppagina: "On this page", bladeren: "Previous and next", vorige: "Previous", volgende: "Next",
    schermbeeld: "The Programming screen in Sterklicht",
    // Zolang het programma zelf nog Nederlands is (na deze versie komt Engels erin).
    programmaNa: "0.8.0",
    nederlands: `Sterklicht itself is still in Dutch. The next version lets you switch it to English. This site already uses the English names.`,
    beelden: `The screenshots show the Dutch version.`,
  },
};
