// De profielen die anderen hebben ingestuurd: de bestanden in profielen/, met in
// profielen/lijst.json wie ze maakte en of ze op de echte lamp zijn getest.
// Merk, naam en modi komen uit het bestand zelf.
const fs = require("fs");
const path = require("path");
const zlib = require("zlib");

const MAP = path.join(__dirname, "profielen");

/** Haalt één bestand uit een zip, of null. */
function uitZip(d, naam) {
  let e = d.length - 22;
  while (e >= 0 && d.readUInt32LE(e) !== 0x06054b50) e--;
  if (e < 0) return null;
  let p = d.readUInt32LE(e + 16);
  for (let n = d.readUInt16LE(e + 10); n > 0; n--) {
    const soort = d.readUInt16LE(p + 10), lengte = d.readUInt32LE(p + 20), nl = d.readUInt16LE(p + 28);
    if (d.toString("utf8", p + 46, p + 46 + nl) === naam) {
      const kop = d.readUInt32LE(p + 42), van = kop + 30 + d.readUInt16LE(kop + 26) + d.readUInt16LE(kop + 28);
      const inhoud = d.subarray(van, van + lengte);
      return (soort === 0 ? inhoud : zlib.inflateRawSync(inhoud, { maxOutputLength: 64e6 })).toString("utf8");
    }
    p += 46 + nl + d.readUInt16LE(p + 30) + d.readUInt16LE(p + 32);
  }
  return null;
}
const attr = (tag, naam) => {
  const m = new RegExp(` ${naam}="([^"]*)"`).exec(tag);
  return m ? m[1].replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&amp;/g, "&") : "";
};

/** Leest een profiel dat met Sterklicht is gemaakt. */
function lees(bestand) {
  const fout = (s) => { throw new Error(`profielen/${bestand}: ${s}`); };
  const xml = uitZip(fs.readFileSync(path.join(MAP, bestand)), "description.xml") || fout("geen GDTF-bestand");
  const lamp = (/<FixtureType [^>]*>/.exec(xml) || [""])[0];
  // Profielen van fabrikanten zijn niet van ons; die horen op gdtf-share.com.
  if (attr(lamp, "Description") !== "Sterklicht") fout("niet met Sterklicht gemaakt; alleen zelfgemaakte profielen horen op de site");
  const modi = [...xml.matchAll(/<DMXMode [^>]*>[\s\S]*?<\/DMXMode>/g)].map(([m]) => ({
    naam: attr(m, "Name"),
    kanalen: Math.max(...[...m.matchAll(/<DMXChannel [^>]*>/g)].flatMap(([k]) => attr(k, "Offset").split(",").map(Number))),
  }));
  return { merk: attr(lamp, "Manufacturer"), naam: attr(lamp, "LongName") || attr(lamp, "Name"), modi };
}

module.exports = function profielen() {
  const lijst = JSON.parse(fs.readFileSync(path.join(MAP, "lijst.json"), "utf8"));
  const bestanden = fs.readdirSync(MAP).filter((f) => f !== "lijst.json");
  for (const f of bestanden) if (!lijst[f]) throw new Error(`profielen/${f} staat niet in profielen/lijst.json`);
  for (const f of Object.keys(lijst)) if (!bestanden.includes(f)) throw new Error(`profielen/${f} staat wel in lijst.json, maar het bestand ontbreekt`);
  return bestanden.map((f) => ({ ...lees(f), ...lijst[f], bron: path.join(MAP, f), bestand: f }))
    .sort((a, b) => (a.merk + " " + a.naam).localeCompare(b.merk + " " + b.naam, "nl"));
};
