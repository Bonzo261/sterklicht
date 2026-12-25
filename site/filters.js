// Veelgebruikte Lee-filters voor "Kleur en sfeer" en de naslagkaarten.
// De kleuren zijn een benadering, zoals in het palet van Sterklicht (programmer.js).
module.exports = (taal) => {
  const t = (nl, en) => (taal === "nl" ? nl : en);
  const KLEUR = { L053: "#e2daf6", L103: "#fff0c8", L134: "#ff9048", L147: "#ffb07e", L152: "#ffdab0", L154: "#ffd0c8", L161: "#70a8ff", L180: "#7a4cff", L181: "#3000a0", L195: "#0048c0", L201: "#a8c8ff", L202: "#d2e2ff" };
  // Hoeveel licht het filter doorlaat, in procenten (Y uit de folder van Lee).
  const DOOR = { L053: 62, L103: 82, L134: 38, L147: 53, L152: 71, L154: 73, L161: 25, L180: 7, L181: 1, L195: 3, L201: 34, L202: 55 };
  const groepen = [
    [t("Front, warm", "Front, warm"), [
      ["L152", "Pale Gold", t("maakt huid warm, fijn voor binnen", "warms the skin, good for interiors")],
      ["L103", "Straw", t("bleek zonlicht", "pale sunlight")],
      ["L154", "Pale Rose", t("zacht roze, vriendelijk voor gezichten", "soft pink, kind to faces")]]],
    [t("Front, koel", "Front, cool"), [
      ["L201", "Full CT Blue", t("koel als daglicht", "cool as daylight")],
      ["L202", "Half CT Blue", t("half zo koel, laat meer licht door", "half as cool, lets more light through")],
      ["L053", "Paler Lavender", t("tussen warm en koel in", "between warm and cool")]]],
    [t("Tegenlicht en zijlicht", "Back and side light"), [
      ["L180", "Dark Lavender", t("paars, past bij warm en koel front", "purple, goes with warm and cool front light")],
      ["L195", "Zenith Blue", t("diepe nacht", "deep night")],
      ["L161", "Slate Blue", t("maanlicht en schemer", "moonlight and dusk")],
      ["L147", "Apricot", t("lamplicht, vroege of late zon", "lamplight, early or late sun")],
      ["L134", "Golden Amber", t("zonsondergang en vuur", "sunset and fire")],
      ["L181", "Congo Blue", t("bijna uv, heel donker", "almost UV, very dark")]]],
  ];
  // Scène, linkerfront, rechterfront, tegenlicht.
  const scenes = [
    [t("Basis", "Basic"), "L152", "L201", "L180"],
    [t("Kamer, avond", "Room, evening"), "L152", "L103", "L147"],
    [t("Buiten, overdag", "Outdoors, day"), "L103", "L202", "L201"],
    [t("Zonsondergang", "Sunset"), "L152", "L154", "L134"],
    [t("Nacht", "Night"), "L201", "L201", "L195"],
    [t("Droom of musical", "Dream or musical"), "L154", "L053", "L180"],
  ];
  const staal = (nr) => `<i class="staal" style="background:${KLEUR[nr]}"></i>`;
  const naam = Object.fromEntries(groepen.flatMap(([, l]) => l.map(([nr, n]) => [nr, n])));
  return { KLEUR, DOOR, groepen, scenes, staal, naam };
};
