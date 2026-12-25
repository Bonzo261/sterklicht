// Maakt de pdf's met naslagkaarten van de gebouwde website (site/kaarten.js).
//
//   cd site && node bouw.js && node ../tools/naslagkaarten.js && node bouw.js
//
// Nodig: playwright met Chromium. Draai dit na elke wijziging aan de kaarten.
const path = require("path");
const { pathToFileURL } = require("url");
const { chromium } = require("playwright");

const SITE = path.join(__dirname, "..", "site");
(async () => {
  const browser = await chromium.launch();
  for (const [taal, bron, doel] of [["nl-NL", "uitleg-kaarten.html", "naslagkaarten.pdf"], ["en-GB", "en/stage-lighting-cards.html", "reference-cards.pdf"]]) {
    const pagina = await (await browser.newContext({ locale: taal })).newPage();
    await pagina.goto(pathToFileURL(path.join(SITE, "uit", bron)).href, { waitUntil: "networkidle" });
    await pagina.emulateMedia({ media: "print" });
    const vol = await pagina.evaluate(() => [...document.querySelectorAll(".kaart")].filter((k) => k.scrollHeight > k.clientHeight + 1 || k.scrollWidth > k.clientWidth + 1).map((k) => k.id));
    if (vol.length) throw new Error(`Past niet op A5 (${bron}): ${vol.join(", ")}`);
    await pagina.pdf({ path: path.join(SITE, doel), preferCSSPageSize: true });
  }
  await browser.close();
})();
