//! Lichtplannen inlezen uit MVR (My Virtual Rig, DIN SPEC 15801).
//!
//! Een `.mvr` komt uit een tekenprogramma (Vectorworks, Capture) of een andere
//! tafel (grandMA3). Het is een zip met `GeneralSceneDescription.xml` en de
//! GDTF-profielen van de lampen. We halen er de lampen uit: type, modus,
//! nummer, adres en plek, en de ophangpunten waar ze aan hangen. Decor, truss
//! en 3D-modellen slaan we over.
//!
//! [`parse`] leest het bestand, [`Plan::import`] zet het in een show. Voor een
//! voorproef doe je dat laatste op een kopie van de show.

use std::collections::{BTreeMap, HashMap};
use std::io::Read;

use roxmltree::Node;
use serde::{Deserialize, Serialize};
use sterklicht_lang::tr;

use crate::file::Show;
use crate::fixture::Mode;
use crate::gdtf::{self, address, attr, child, children, Gdtf};
use crate::patch::{Patch, PatchedFixture, MAX_UNIVERSES};
use crate::stage::{project, Place, RigKind, RigPosition, Stage, MAX_SIZE};

/// Hoe groot een profiel in het lichtplan mag zijn (beveiliging tegen rare bestanden).
const MAX_PROFILE: u64 = 200 * 1024 * 1024;
const MAX_LAMPS: usize = 5000;
const MAX_DEPTH: usize = 64;

type Vec3 = [f64; 3];

/// Plek en stand: de assen van het voorwerp en zijn plek in meters.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pose {
    axes: [Vec3; 3],
    at: Vec3,
}

const ORIGIN: Pose =
    Pose { axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], at: [0.0; 3] };

impl Pose {
    /// "{u}{v}{w}{o}" met de plek in millimeters.
    fn parse(s: &str) -> Option<Pose> {
        let v: Vec<f64> = s
            .split(|c: char| matches!(c, '{' | '}' | ',') || c.is_whitespace())
            .filter_map(|x| x.parse().ok())
            .filter(|x: &f64| x.is_finite())
            .collect();
        // Vier rijen van drie; sommige programma's schrijven er een kolom bij.
        let width = match v.len() {
            12 => 3,
            16 => 4,
            _ => return None,
        };
        let row = |i: usize| [v[i * width], v[i * width + 1], v[i * width + 2]];
        Some(Pose { axes: [row(0), row(1), row(2)], at: row(3).map(|x| x / 1000.0) })
    }

    fn turn(&self, p: Vec3) -> Vec3 {
        let a = &self.axes;
        [0, 1, 2].map(|k| p[0] * a[0][k] + p[1] * a[1][k] + p[2] * a[2][k])
    }

    /// Een voorwerp dat in dit voorwerp zit, gezien vanuit het plan.
    fn then(&self, inner: &Pose) -> Pose {
        let at = self.turn(inner.at);
        Pose { axes: inner.axes.map(|x| self.turn(x)), at: [0, 1, 2].map(|k| at[k] + self.at[k]) }
    }
}

/// Een lamp uit het lichtplan.
#[derive(Debug, Clone, PartialEq)]
struct Lamp {
    name: String,
    /// Nummer in het plan (0 = geen).
    number: u32,
    /// Bestandsnaam van het profiel, bijv. "Robe@Robin 600.gdtf".
    spec: String,
    mode: String,
    /// Startadres per break, doorgeteld over de universes (513 = 2.1).
    addresses: Vec<u32>,
    pose: Option<Pose>,
    /// Punt waar de lamp op gericht is.
    focus: Option<Vec3>,
    /// Naam van het ophangpunt.
    position: Option<String>,
}

/// Een ingelezen lichtplan.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    lamps: Vec<Lamp>,
    /// Profielen op bestandsnaam, of waarom het niet te lezen is.
    profiles: HashMap<String, Result<Gdtf, String>>,
}

/// Waar het nulpunt van het plan op het toneel ligt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    /// Midden van de voorrand.
    Centre,
    /// Linkerhoek van de voorrand.
    Corner,
    /// Onbekend: de lampen komen midden op het toneel.
    Fit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Options {
    /// Lampen met een nummer dat al bestaat bijwerken; anders komen ze erbij
    /// met een nieuw nummer.
    #[serde(default)]
    pub update: bool,
    /// Ook de plek op het toneel en de ophangpunten.
    #[serde(default)]
    pub places: bool,
    /// Leeg = zelf bepalen.
    #[serde(default)]
    pub origin: Option<Origin>,
}

/// Wat er is ingelezen, en wat niet lukte.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Report {
    /// Lampen in het plan, en hoeveel daarvan in de show staan.
    pub lamps: usize,
    pub done: usize,
    /// Lampen waarvan het nummer al bestond.
    pub known: usize,
    pub origin: Option<Origin>,
    /// Wat er gebeurd is, en wat er niet kon: regels voor op het scherm.
    pub lines: Vec<String>,
    pub problems: Vec<String>,
    /// Bijgewerkte lampen met hun oude modus: hun waarden moeten nog mee.
    #[serde(skip)]
    pub swapped: Vec<(u32, Mode)>,
}

// ---------- Lezen ----------

/// Lees een `.mvr`-bestand.
pub fn parse(bytes: &[u8]) -> Result<Plan, String> {
    let xml = gdtf::unzip_xml(bytes, "GeneralSceneDescription.xml")?;
    let lamps = read_scene(&xml)?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(
        |e| tr!("dit bestand is niet te openen: {e}" => "this file cannot be opened: {e}"),
    )?;
    let mut profiles = HashMap::new();
    for l in &lamps {
        if l.spec.is_empty() || profiles.contains_key(&l.spec) {
            continue;
        }
        let wanted = file_name(&l.spec);
        let index =
            (0..zip.len()).find(|i| zip.name_for_index(*i).is_some_and(|n| file_name(n) == wanted));
        let Some(index) = index else { continue };
        let mut data = Vec::new();
        let read = zip
            .by_index(index)
            .map_err(|e| e.to_string())
            .and_then(|f| f.take(MAX_PROFILE).read_to_end(&mut data).map_err(|e| e.to_string()));
        profiles.insert(l.spec.clone(), read.and_then(|_| gdtf::parse(&data)));
    }
    Ok(Plan { lamps, profiles })
}

/// Bestandsnaam zonder map en `.gdtf`, in kleine letters.
fn file_name(s: &str) -> String {
    let s = s.trim().to_lowercase().replace('\\', "/");
    let s = s.rsplit('/').next().unwrap_or("");
    s.strip_suffix(".gdtf").unwrap_or(s).to_string()
}

fn text<'a>(n: Node<'a, '_>, tag: &str) -> &'a str {
    child(n, tag).and_then(|c| c.text()).unwrap_or("").trim()
}

fn read_scene(xml: &str) -> Result<Vec<Lamp>, String> {
    let doc = roxmltree::Document::parse(xml.trim_start_matches('\u{feff}').trim_end_matches('\0'))
        .map_err(|e| tr!("geen geldig MVR-bestand: {e}" => "not a valid MVR file: {e}"))?;
    let scene = child(doc.root_element(), "Scene").ok_or(tr(
        "dit is geen MVR-lichtplan (Scene ontbreekt)",
        "this is not an MVR lighting plan (Scene missing)",
    ))?;
    let names: HashMap<String, &str> = scene
        .descendants()
        .filter(|n| n.has_tag_name("Position") && n.has_attribute("uuid"))
        .map(|n| (attr(n, "uuid").to_lowercase(), attr(n, "name").trim()))
        .collect();
    let mut found = Vec::new();
    for layer in child(scene, "Layers").into_iter().flat_map(|l| children(l, "Layer")) {
        walk(layer, &ORIGIN, 0, &mut found);
    }
    let focus: HashMap<String, Vec3> = found
        .iter()
        .filter(|(n, _)| n.has_tag_name("FocusPoint"))
        .filter_map(|(n, p)| Some((attr(*n, "uuid").to_lowercase(), p.as_ref()?.at)))
        .collect();
    let lamps: Vec<Lamp> = found
        .into_iter()
        .filter(|(n, _)| n.has_tag_name("Fixture"))
        .take(MAX_LAMPS)
        .map(|(n, pose)| {
            let mut addresses: Vec<(u32, u32)> = child(n, "Addresses")
                .into_iter()
                .flat_map(|a| children(a, "Address"))
                .filter_map(|a| {
                    let b = attr(a, "break").trim().parse().unwrap_or(0);
                    Some((b, address(a.text()?)?))
                })
                .filter(|(_, a)| *a > 0)
                .collect();
            addresses.sort();
            // Sinds versie 1.6 is het nummer een los getal; daarvoor stond het
            // alleen in FixtureID, waar ook letters in mogen.
            let number = [text(n, "FixtureIDNumeric"), text(n, "FixtureID")]
                .iter()
                .find_map(|s| s.parse().ok().filter(|v: &u32| (1..=999_999).contains(v)));
            let position = names.get(&text(n, "Position").to_lowercase()).copied();
            Lamp {
                name: attr(n, "name").trim().to_string(),
                number: number.unwrap_or(0),
                spec: text(n, "GDTFSpec").to_string(),
                mode: text(n, "GDTFMode").to_string(),
                addresses: addresses.into_iter().map(|(_, a)| a).collect(),
                pose,
                focus: focus.get(&text(n, "Focus").to_lowercase()).copied(),
                position: position.filter(|s| !s.is_empty()).map(str::to_string),
            }
        })
        .collect();
    if lamps.is_empty() {
        return Err(tr(
            "er staan geen lampen in dit lichtplan",
            "there are no fixtures in this lighting plan",
        )
        .into());
    }
    Ok(lamps)
}

/// Lampen en richtpunten in een laag, ook in groepen en in andere voorwerpen.
fn walk<'a, 'i>(
    n: Node<'a, 'i>,
    parent: &Pose,
    depth: usize,
    out: &mut Vec<(Node<'a, 'i>, Option<Pose>)>,
) {
    let own = Pose::parse(text(n, "Matrix")).map(|m| parent.then(&m));
    if n.has_tag_name("Fixture") || n.has_tag_name("FocusPoint") {
        out.push((n, own));
    }
    if depth < MAX_DEPTH {
        let here = own.unwrap_or(*parent);
        for c in n.children().filter(|c| c.has_tag_name("ChildList")) {
            for x in c.children().filter(Node::is_element) {
                walk(x, &here, depth + 1, out);
            }
        }
    }
}

// ---------- In de show zetten ----------

/// Lampen die iets gemeen hebben, op volgorde: "1, 2, 3 en nog 4".
fn list(who: &[String]) -> String {
    const MAX: usize = 12;
    // Lampen zonder nummer staan er op naam in, en die is vaak voor allemaal gelijk.
    let mut names: Vec<(&String, usize)> = Vec::new();
    for w in who {
        match names.iter_mut().find(|n| n.0 == w) {
            Some(n) => n.1 += 1,
            None => names.push((w, 1)),
        }
    }
    let shown: Vec<String> = names
        .iter()
        .take(MAX)
        .map(|(w, n)| if *n > 1 { format!("{n}× {w}") } else { w.to_string() })
        .collect();
    let s = shown.join(", ");
    match names.iter().skip(MAX).map(|n| n.1).sum::<usize>() {
        0 => s,
        n => tr!("{s} en nog {n}" => "{s} and {n} more"),
    }
}

/// Een lamp die gepatcht is: nummer, plaats in het plan en of hij beweegt.
struct Done {
    number: u32,
    lamp: usize,
    moving: bool,
    tilt_back: bool,
}

impl Plan {
    /// Zet de lampen in de show. Wat niet past, slaan we over en staat in het
    /// verslag. `Err` = er is niets veranderd.
    pub fn import(
        &self,
        show: &mut Show,
        options: Options,
        universes: u16,
    ) -> Result<Report, String> {
        let mut report = Report { lamps: self.lamps.len(), ..Default::default() };
        // Lampen met dezelfde reden bij elkaar, op volgorde van het plan.
        let limit = universes.max(MAX_UNIVERSES);
        let mut problems: Vec<(String, Vec<String>)> = Vec::new();
        let mut problem = |why: String, who: String| match problems.iter_mut().find(|p| p.0 == why)
        {
            Some(p) => p.1.push(who),
            None => problems.push((why, vec![who])),
        };
        let mut patch = show.patch.clone();
        let known = |n: u32| show.patch.fixtures.iter().find(|f| f.number == n);

        // Wie werkt welke bestaande lamp bij? Elk nummer maar één keer.
        let mut taken: Vec<u32> = Vec::new();
        let mut updates: Vec<Option<PatchedFixture>> = Vec::new();
        for l in &self.lamps {
            let old = known(l.number).filter(|_| !taken.contains(&l.number)).cloned();
            report.known += old.is_some() as usize;
            if old.is_some() {
                taken.push(l.number);
            }
            updates.push(old.filter(|_| options.update));
        }
        // Eerst de oude adressen vrijmaken: lampen mogen onderling geruild zijn.
        for old in updates.iter().flatten() {
            patch.remove(old.number);
        }

        let mut done: Vec<Done> = Vec::new();
        let mut added = 0;
        let mut highest = 0;
        let mut renumbered: Vec<String> = Vec::new();
        let mut addressed: Vec<String> = Vec::new();
        let before = patch.types.len();
        // Lampen met een adres eerst, dan pas de vrije plekken verdelen.
        let mut order: Vec<usize> = (0..self.lamps.len()).collect();
        order.sort_by_key(|i| self.lamps[*i].addresses.is_empty());
        let reserved: Vec<u32> = self.lamps.iter().map(|l| l.number).collect();
        let mut next = patch.next_free_number().max(reserved.iter().max().unwrap_or(&0) + 1);
        for i in order {
            let (l, old) = (&self.lamps[i], &updates[i]);
            highest = l.addresses.iter().map(|a| (a - 1) / 512 + 1).fold(highest, u32::max);
            let who = match (l.number, l.name.is_empty()) {
                (0, true) => format!("#{}", i + 1),
                (0, false) => l.name.clone(),
                (n, _) => n.to_string(),
            };
            let result = self.fixture(l, &mut patch, limit, old.is_some()).and_then(|p| {
                let (mut f, lookup) = p;
                f.number = l.number;
                if let Some(old) = old {
                    f.options = old.options;
                    if !old.label.is_empty() {
                        f.label = old.label.clone();
                    }
                    // Zonder adres in het plan blijft het oude staan.
                    if l.addresses.is_empty() {
                        (f.universe, f.address) = (old.universe, old.address);
                    }
                } else if l.number == 0 || patch.fixtures.iter().any(|x| x.number == l.number) {
                    f.number = next;
                }
                patch.add(f.clone(), limit)?;
                Ok((f, lookup))
            });
            match (result, old) {
                (Ok((f, tilt_back)), _) => {
                    if f.number == next {
                        next += 1;
                        if l.number > 0 {
                            renumbered.push(format!("{} → {}", l.number, f.number));
                        }
                    }
                    if l.addresses.is_empty() && old.is_none() {
                        addressed.push(f.number.to_string());
                    }
                    let kind = patch.kind(&f.type_key);
                    if let Some(old) = old {
                        if (&old.type_key, &old.mode) != (&f.type_key, &f.mode) {
                            report.swapped.extend(
                                show.patch.get(old.number).map(|r| (f.number, r.mode.clone())),
                            );
                        }
                    } else {
                        added += 1;
                    }
                    done.push(Done {
                        number: f.number,
                        lamp: i,
                        moving: kind.is_some_and(|k| k.is_moving_head()),
                        tilt_back,
                    });
                }
                (Err(e), None) => problem(e, who),
                (Err(e), Some(old)) => {
                    // De lamp houdt wat hij had; kan dat niet meer, dan liever niets.
                    patch.add(old.clone(), limit).map_err(|_| {
                        tr!(
                            "lamp {who} kan niet worden bijgewerkt ({e}), en zijn oude adres is dan al in gebruik. Er is niets veranderd." => "fixture {who} cannot be updated ({e}), and its old address is then already in use. Nothing has changed."
                        )
                    })?;
                    problem(e, who);
                }
            }
        }
        report.done = done.len();
        let new_types = patch.types.len() - before;

        let mut stage = show.stage.clone();
        let mut bars = 0;
        let origin = options.origin.unwrap_or_else(|| self.guess_origin());
        report.origin = Some(origin);
        let mut placed = 0;
        if options.places {
            (placed, bars) = self.place(&mut stage, &done, origin)?;
        }

        let updated = report.done - added;
        let mut say = |n: usize, s: String| {
            if n > 0 {
                report.lines.push(s)
            }
        };
        say(
            added,
            if added == 1 {
                tr("1 lamp erbij", "1 fixture added").into()
            } else {
                tr!("{added} lampen erbij" => "{added} fixtures added")
            },
        );
        say(
            updated,
            if updated == 1 {
                tr("1 lamp bijgewerkt", "1 fixture updated").into()
            } else {
                tr!("{updated} lampen bijgewerkt" => "{updated} fixtures updated")
            },
        );
        say(
            new_types,
            if new_types == 1 {
                tr("1 nieuw profiel", "1 new profile").into()
            } else {
                tr!("{new_types} nieuwe profielen" => "{new_types} new profiles")
            },
        );
        say(
            placed,
            if placed == 1 {
                tr("1 lamp op zijn plek op het toneel", "1 fixture in position on the stage").into()
            } else {
                tr!("{placed} lampen op hun plek op het toneel" => "{placed} fixtures in position on the stage")
            },
        );
        say(
            bars,
            if bars == 1 {
                tr("1 ophangpunt", "1 hanging position").into()
            } else {
                tr!("{bars} ophangpunten" => "{bars} hanging positions")
            },
        );
        say(
            renumbered.len(),
            tr!("nieuw nummer, omdat het oude al bestaat: {}" => "new number, because the old one already exists: {}", list(&renumbered)),
        );
        say(
            addressed.len(),
            tr!("geen adres in het plan, dus het eerste vrije gekregen: {}" => "no address in the plan, so given the first free one: {}", list(&addressed)),
        );
        const MAX: usize = 15;
        let more: usize = problems.iter().skip(MAX).map(|p| p.1.len()).sum();
        for (why, who) in problems.into_iter().take(MAX) {
            report.problems.push(format!("{}: {why}", list(&who)));
        }
        if more > 0 {
            report.problems.push(
                tr!("en nog meer dat niet past ({more})" => "and more that does not fit ({more})"),
            );
        }
        let mut vague: Vec<String> = Vec::new();
        for l in done.iter().map(|d| &self.lamps[d.lamp]) {
            if let Some(Ok(p)) = self.profiles.get(&l.spec) {
                if p.placeholder && !vague.contains(&p.fixture_type.name) {
                    vague.push(p.fixture_type.name.clone());
                }
            }
        }
        if !vague.is_empty() {
            report.problems.push(tr!(
                "{}: het profiel in dit plan zegt niet wat de kanalen doen. De lampen komen wel op hun plek; kies daarna met Wisselen… een profiel uit de bibliotheek of van de fabrikant" => "{}: the profile in this plan does not say what the channels do. The fixtures do get their place; then use Swap… to choose a profile from the library or the manufacturer",
                list(&vague)
            ));
        }
        if highest > limit as u32 {
            report.problems.push(tr!(
                "dit plan gebruikt universe {highest}; Sterklicht gaat tot en met {limit}" => "this plan uses universe {highest}; Sterklicht goes up to {limit}"
            ));
        }
        let needed = patch.highest_universe();
        if needed > universes {
            report.lines.push(
                tr!("Sterklicht gaat van {universes} naar {needed} universes" => "Sterklicht goes from {universes} to {needed} universes"),
            );
        }
        show.patch = patch;
        show.stage = stage;
        Ok(report)
    }

    /// Type, modus en adres van een lamp; het profiel komt zo nodig in de show.
    /// Het nummer moet nog. Geeft ook of de kop bij hogere waarden naar achteren gaat.
    fn fixture(
        &self,
        l: &Lamp,
        patch: &mut Patch,
        universes: u16,
        keeps_address: bool,
    ) -> Result<(PatchedFixture, bool), String> {
        let profile = match self.profiles.get(&l.spec) {
            Some(Ok(p)) => Some(p),
            Some(Err(e)) => {
                return Err(
                    tr!("profiel \"{}\" is niet te lezen ({e})" => "profile \"{}\" cannot be read ({e})", l.spec),
                )
            }
            None => None,
        };
        // Staat het profiel niet in het plan, dan misschien al wel in de show.
        let key = match profile {
            Some(p) => p.fixture_type.key.clone(),
            None if l.spec.is_empty() => {
                return Err(tr("geen lampprofiel in het plan", "no fixture profile in the plan").into())
            }
            None => find_type(patch, &l.spec).ok_or_else(|| {
                tr!("profiel \"{}\" zit niet in het bestand; lees het eerst los in als GDTF" => "profile \"{}\" is not in the file; import it separately as GDTF first", l.spec)
            })?,
        };
        let pick = |modes: &[Mode]| -> Option<Mode> {
            let same = |m: &&Mode| m.name.trim().eq_ignore_ascii_case(l.mode.trim());
            modes.iter().find(same).or(modes.first().filter(|_| modes.len() == 1)).cloned()
        };
        let mode = match patch.kind(&key).and_then(|k| pick(&k.modes)) {
            Some(m) => m,
            None => {
                let mode = profile.and_then(|p| pick(&p.fixture_type.modes)).ok_or_else(|| {
                    tr!("modus \"{}\" staat niet in het profiel van {}" => "mode \"{}\" is not in the profile of {}", l.mode, file_name(&l.spec))
                })?;
                let mut trial = patch.clone();
                trial.add_type(profile.expect("heeft deze modus").fixture_type.clone())?;
                for f in trial.fixtures.iter().filter(|f| f.type_key == key) {
                    trial.check(f, universes, Some(f.number))?;
                }
                *patch = trial;
                mode
            }
        };
        let kind = patch.kind(&key).expect("net toegevoegd");
        let (universe, address) = match l.addresses[..] {
            [] if keeps_address => (1, 1),
            [] => (1..=universes)
                .find_map(|u| Some((u, patch.next_free_address(u, mode.footprint())?)))
                .ok_or(tr("er is geen vrij adres meer", "there is no free address left"))?,
            [first, ..] => {
                let lengths = profile.and_then(|p| p.breaks.get(&mode.name));
                let mut expect = first;
                for (i, a) in l.addresses.iter().enumerate() {
                    if *a != expect {
                        return Err(tr(
                            "de lamp heeft meer startadressen die niet op elkaar aansluiten",
                            "the fixture has several start addresses that do not follow on from each other",
                        )
                        .into());
                    }
                    expect += lengths.and_then(|l| l.get(i)).copied().unwrap_or(0) as u32;
                }
                let universe = u16::try_from((first - 1) / 512 + 1).unwrap_or(u16::MAX);
                if universe > universes {
                    return Err(
                        tr!("zit op een universe boven {universes}" => "is on a universe above {universes}"),
                    );
                }
                (universe, ((first - 1) % 512 + 1) as u16)
            }
        };
        let label = if l.name.eq_ignore_ascii_case(&kind.name) { "" } else { &l.name };
        let f = PatchedFixture {
            number: 0,
            label: label.to_string(),
            type_key: key,
            mode: mode.name.clone(),
            universe,
            address,
            options: Default::default(),
        };
        Ok((f, profile.is_some_and(|p| p.tilt_back)))
    }

    /// Ligt x = 0 tussen de lampen, dan is dat vrijwel altijd de middellijn.
    /// Maar hangt meer dan de helft ruim vóór de voorrand, dan ligt het nulpunt
    /// ergens anders, bijvoorbeeld achter op het podium.
    fn guess_origin(&self) -> Origin {
        let at: Vec<Vec3> = self.lamps.iter().filter_map(|l| l.pose).map(|p| p.at).collect();
        let low = |k: usize| at.iter().map(|p| p[k]).fold(f64::MAX, f64::min);
        let high = |k: usize| at.iter().map(|p| p[k]).fold(f64::MIN, f64::max);
        let max = MAX_SIZE as f64;
        let in_front = at.iter().filter(|p| p[1] < -1.0).count();
        if in_front * 2 > at.len()
            || low(1) < -max
            || high(1) > max
            || low(0) < -max
            || high(0) > max
        {
            Origin::Fit
        } else if low(0) < 0.0 && high(0) > 0.0 {
            Origin::Centre
        } else if low(0) >= 0.0 {
            Origin::Corner
        } else {
            Origin::Fit
        }
    }

    /// Zet de lampen en hun ophangpunten op het toneel, en maakt dat zo nodig
    /// groter. Geeft hoeveel lampen en ophangpunten.
    fn place(
        &self,
        stage: &mut Stage,
        done: &[Done],
        origin: Origin,
    ) -> Result<(usize, usize), String> {
        let lamps: Vec<(&Done, &Lamp, Pose)> = done
            .iter()
            .filter_map(|d| Some((d, &self.lamps[d.lamp], self.lamps[d.lamp].pose?)))
            .collect();
        if lamps.is_empty() {
            return Ok((0, 0));
        }
        let low = |k: usize| lamps.iter().map(|(.., p)| p.at[k]).fold(f64::MAX, f64::min);
        let high = |k: usize| lamps.iter().map(|(.., p)| p.at[k]).fold(f64::MIN, f64::max);
        let (x0, x1, y0, y1) = (low(0), high(0), low(1), high(1));
        // Een leeg toneel mag breder worden; anders groeien alleen de coulissen,
        // zodat wat er al staat op zijn plek blijft.
        let empty = stage.places.is_empty() && stage.positions.is_empty() && stage.decor.is_empty();
        let needed = match origin {
            Origin::Centre => 2.0 * x0.abs().max(x1.abs()),
            Origin::Corner => x1,
            Origin::Fit => x1 - x0,
        } as f32;
        let mut width = stage.width;
        if empty && needed > width {
            width = needed.ceil().min(MAX_SIZE);
        }
        let dx = match origin {
            Origin::Centre => width / 2.0,
            Origin::Corner => 0.0,
            Origin::Fit => width / 2.0 - ((x0 + x1) / 2.0) as f32,
        };
        let dy = match origin {
            Origin::Fit => stage.depth / 2.0 - ((y0 + y1) / 2.0) as f32,
            _ => 0.0,
        };
        let (left, right) = (x0 as f32 + dx, x1 as f32 + dx);
        let (front, back) = (y0 as f32 + dy, y1 as f32 + dy);
        let grow = |now: f32, need: f32| if need > now { need.ceil().min(MAX_SIZE) } else { now };
        stage.resize(
            width,
            grow(stage.depth, back - 1.0),
            Some(grow(stage.audience, -front)),
            Some(grow(stage.wings, (-left).max(right - width))),
        )?;

        let round = |v: f64| (v * 100.0).round() as f32 / 100.0;
        let spot = |p: &Pose| [round(p.at[0]) + dx, round(p.at[1]) + dy, round(p.at[2])];
        let mut rigs: BTreeMap<&str, Vec<[f32; 3]>> = BTreeMap::new();
        for (_, l, p) in &lamps {
            if let Some(name) = &l.position {
                rigs.entry(name).or_default().push(spot(p));
            }
        }
        let mut ids: HashMap<&str, RigPosition> = HashMap::new();
        for (name, at) in rigs {
            let Some(mut r) = rig(name, &at) else { continue };
            r.id = match stage.positions.iter().find(|p| p.name == name) {
                // Hangen er ook lampen die niet in het plan staan, dan blijft het
                // ophangpunt zoals het was.
                Some(old)
                    if stage.places.iter().any(|(n, p)| {
                        p.on == Some(old.id) && !done.iter().any(|d| d.number == *n)
                    }) =>
                {
                    old.id
                }
                Some(old) => {
                    r.id = old.id;
                    stage.update_position(r.clone())?;
                    r.id
                }
                None => stage.add_position(r.clone())?,
            };
            ids.insert(name, stage.position(r.id).cloned().unwrap_or(r));
        }
        for (d, l, p) in &lamps {
            let [x, y, height] = spot(p);
            let on = l.position.as_deref().and_then(|n| ids.get(n)).filter(|r| {
                let (px, py) = project(r, x, y);
                (px - x).hypot(py - y) < 0.5
            });
            let (rotation, tilt) = direction(p, l.focus, d);
            stage.place(d.number, Place { x, y, height, rotation, tilt, on: on.map(|r| r.id) })?;
        }
        Ok((lamps.len(), ids.len()))
    }
}

/// Een profiel uit de show dat bij "Merk@Naam@versie.gdtf" hoort.
fn find_type(patch: &Patch, spec: &str) -> Option<String> {
    let plain = |s: &str| -> String {
        s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
    };
    let file = file_name(spec);
    let mut parts = file.split('@');
    let (maker, name) = (plain(parts.next()?), plain(parts.next()?));
    let found =
        patch.types.iter().find(|t| plain(&t.manufacturer) == maker && plain(&t.name) == name)?;
    Some(found.key.clone())
}

/// Draaiing en kanteling zoals het toneel ze kent (zie [`Place`]).
fn direction(p: &Pose, focus: Option<Vec3>, d: &Done) -> (f32, Option<f32>) {
    let turn = |v: Vec3| {
        let a = v[0].atan2(-v[1]).to_degrees();
        // Hele graden; -0 en 360 worden 0.
        (a.round().rem_euclid(360.0) + 0.0) as f32
    };
    // De voorkant van een lamp is -Y; de bundel gaat naar -Z.
    let front = p.turn([0.0, -1.0, 0.0]);
    if d.moving {
        // Bij ons gaat de kop met een hogere waarde naar waar de lamp heen wijst.
        let v = if d.tilt_back { front.map(|x| -x) } else { front };
        return (turn(v), None);
    }
    let beam = match focus {
        Some(f) => [0, 1, 2].map(|k| f[k] - p.at[k]),
        None => p.turn([0.0, 0.0, -1.0]),
    };
    let flat = beam[0].hypot(beam[1]);
    let tilt = flat.atan2(-beam[2]).to_degrees().round() as f32;
    if (1.0..=179.0).contains(&tilt) {
        (turn(beam), Some(tilt))
    } else {
        (turn(front), Some(tilt))
    }
}

/// Een ophangpunt door de lampen die eraan hangen. `None` als er geen rechte
/// lijn van te maken is (een ronde truss, de vloer).
fn rig(name: &str, at: &[[f32; 3]]) -> Option<RigPosition> {
    let n = at.len() as f32;
    let mean = |k: usize| at.iter().map(|p| p[k]).sum::<f32>() / n;
    let spread = |k: usize| {
        at.iter().map(|p| p[k]).fold(f32::MIN, f32::max)
            - at.iter().map(|p| p[k]).fold(f32::MAX, f32::min)
    };
    let top = at.iter().map(|p| p[2]).fold(f32::MIN, f32::max);
    if top < 0.5 {
        return None;
    }
    let (dx, dy, dz) = (spread(0), spread(1), spread(2));
    let mut out = RigPosition {
        id: 0,
        name: name.to_string(),
        kind: RigKind::Bar,
        x1: mean(0),
        y1: mean(1),
        x2: mean(0),
        y2: mean(1),
        height: (mean(2) * 100.0).round() / 100.0,
    };
    if dx < 0.5 && dy < 0.5 && dz > 0.5 {
        (out.kind, out.height) = (RigKind::Tower, top);
        return Some(out);
    }
    if dz > 0.5 {
        return None;
    }
    // De twee uiterste lampen, langs de langste kant.
    let k = if dx >= dy { 0 } else { 1 };
    let by = |a: &&[f32; 3], b: &&[f32; 3]| a[k].total_cmp(&b[k]);
    let (a, b) = (at.iter().min_by(by)?, at.iter().max_by(by)?);
    let length = (b[0] - a[0]).hypot(b[1] - a[1]);
    let along =
        if length > 0.01 { [(b[0] - a[0]) / length, (b[1] - a[1]) / length] } else { [1.0, 0.0] };
    let off = |p: &[f32; 3]| ((p[0] - a[0]) * along[1] - (p[1] - a[1]) * along[0]).abs();
    if at.iter().any(|p| off(p) > 0.4) {
        return None;
    }
    if k == 1 && length > 0.01 {
        out.kind = RigKind::Bridge;
    }
    // Een halve meter speling aan beide kanten.
    let cm = |v: f32| (v * 100.0).round() / 100.0;
    (out.x1, out.y1) = (cm(a[0] - along[0] * 0.5), cm(a[1] - along[1] * 0.5));
    (out.x2, out.y2) = (cm(b[0] + along[0] * 0.5), cm(b[1] + along[1] * 0.5));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gdtf::tests::{BAR, SPOT};
    use std::io::Write;

    const I: &str = "{1,0,0}{0,1,0}{0,0,1}";

    fn lamp(name: &str, id: &str, spec: &str, mode: &str, address: &str, matrix: &str) -> String {
        format!(
            r#"<Fixture name="{name}" uuid="{name}"><Matrix>{matrix}</Matrix><GDTFSpec>{spec}</GDTFSpec><GDTFMode>{mode}</GDTFMode><Position>P1</Position><Addresses>{address}</Addresses><FixtureID>{id}</FixtureID></Fixture>"#
        )
    }

    fn at(break_: u32, address: &str) -> String {
        format!(r#"<Address break="{break_}">{address}</Address>"#)
    }

    fn mvr(lamps: &str) -> Vec<u8> {
        let xml = format!(
            r#"<?xml version="1.0"?><GeneralSceneDescription verMajor="1" verMinor="6"><Scene>
            <AUXData><Position uuid="p1" name="LX1"/></AUXData>
            <Layers><Layer name="Licht" uuid="l"><Matrix>{I}{{0,0,1000}}</Matrix><ChildList>
            <GroupObject name="g"><Matrix>{I}{{0,2000,0}}</Matrix><ChildList>{lamps}</ChildList></GroupObject>
            </ChildList></Layer></Layers></Scene></GeneralSceneDescription>"#
        );
        let pack = |files: &[(&str, &[u8])]| {
            let mut out = std::io::Cursor::new(Vec::new());
            let mut z = zip::ZipWriter::new(&mut out);
            for (n, d) in files {
                z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(d).unwrap();
            }
            z.finish().unwrap();
            out.into_inner()
        };
        let (bar, spot) = (
            pack(&[("description.xml", BAR.as_bytes())]),
            pack(&[("description.xml", SPOT.as_bytes())]),
        );
        pack(&[
            ("GeneralSceneDescription.xml", xml.as_bytes()),
            ("ACME@Bar 4.gdtf", &bar),
            ("ACME@Spot.gdtf", &spot),
        ])
    }

    fn run(show: &mut Show, lamps: &str, update: bool) -> Report {
        let plan = parse(&mvr(lamps)).unwrap();
        plan.import(show, Options { update, places: true, origin: None }, 2).unwrap()
    }

    #[test]
    fn lampen_met_adres_en_plek() {
        let mut show = Show::default();
        let lamps = lamp("Links", "11", "ACME@Spot.gdtf", "Basic", &at(0, "513"), &format!("{I}{{-3000,0,4000}}"))
            + &lamp("Spot", "12", "ACME@Spot", "Basic", &at(0, "2.21"), &format!("{I}{{3000,0,4000}}"))
            // Twee breaks die op elkaar aansluiten, en een lamp zonder adres.
            + &lamp("Bar", "13", "ACME@Bar 4.gdtf", "Pixels", &(at(2, "104") + &at(1, "101")), &format!("{I}{{0,0,4000}}"))
            + &lamp("", "", "ACME@Bar 4.gdtf", "Pixels", "", &format!("{I}{{1000,0,4000}}"));
        let r = run(&mut show, &lamps, true);
        assert_eq!((r.lamps, r.done, r.known), (4, 4, 0));
        assert!(r.problems.is_empty(), "{:?}", r.problems);
        assert_eq!(r.origin, Some(Origin::Centre));
        let f = |n: u32| show.patch.get(n).unwrap().fixture.clone();
        assert_eq!((f(11).universe, f(11).address, f(11).label.as_str()), (2, 1, "Links"));
        assert_eq!((f(12).universe, f(12).address, f(12).label.as_str()), (2, 21, ""));
        assert_eq!((f(13).universe, f(13).address), (1, 101));
        assert_eq!((f(14).universe, f(14).address), (1, 1), "eerste vrije nummer en adres");
        // Laag en groep tellen mee: 1 m hoger en 2 m naar achteren.
        let p = show.stage.places[&11];
        assert_eq!((p.x, p.y, p.height), (2.0, 2.0, 5.0));
        assert_eq!(p.rotation, 180.0, "deze kop gaat met hogere waarden naar achteren");
        let bar = &show.stage.positions[0];
        assert_eq!((bar.name.as_str(), bar.kind, bar.x1, bar.x2), ("LX1", RigKind::Bar, 1.5, 8.5));
        assert_eq!(p.on, Some(bar.id));
        assert_eq!(show.stage.places[&13].tilt, Some(0.0), "recht naar beneden");
    }

    #[test]
    fn opnieuw_inlezen_werkt_bij() {
        let mut show = Show::default();
        let spot = |id: &str, a: &str, x: i32| {
            lamp("S", id, "ACME@Spot.gdtf", "Basic", &at(0, a), &format!("{I}{{{x},0,4000}}"))
        };
        run(&mut show, &(spot("1", "1", -1000) + &spot("2", "11", 1000)), true);
        show.patch.fixtures[0].label = "Eigen naam".into();
        show.patch.fixtures[0].options.invert_pan = true;
        // Adressen geruild: dat mag onderling.
        let swapped = spot("1", "11", -2000) + &spot("2", "1", 2000);
        let r = run(&mut show, &swapped, true);
        assert_eq!((r.done, r.known, show.patch.fixtures.len()), (2, 2, 2));
        let f = &show.patch.fixtures[0];
        assert_eq!((f.address, f.label.as_str(), f.options.invert_pan), (11, "Eigen naam", true));
        assert_eq!(show.stage.places[&1].x, 3.0);
        assert_eq!(show.stage.positions.len(), 1, "zelfde ophangpunt");
        // Als nieuwe lampen: het adres is al bezet, dus dat lukt niet.
        let before = show.clone();
        let r = run(&mut show, &swapped, false);
        assert_eq!((r.done, r.problems.len()), (0, 2), "{:?}", r.problems);
        assert_eq!(show.patch, before.patch);
        // Een ander adres kan wel, met een nieuw nummer.
        let r = run(&mut show, &spot("1", "101", 0), false);
        assert_eq!(r.done, 1);
        assert_eq!(show.patch.get(3).unwrap().fixture.address, 101);
        assert_eq!(show.stage.positions[0].x1, 2.5, "er hangen nog andere lampen: niet korter");
    }

    #[test]
    fn nulpunt_achter_op_het_podium() {
        let at_y = |n: u32, x: i32, y: i32| {
            let place = format!("{I}{{{x},{y},4000}}");
            lamp(
                "S",
                &n.to_string(),
                "ACME@Spot.gdtf",
                "Basic",
                &at(0, &(n * 20).to_string()),
                &place,
            )
        };
        let rig = at_y(1, -2000, -6000) + &at_y(2, 2000, -6000) + &at_y(3, 0, -2000);
        let mut show = Show::default();
        assert_eq!(run(&mut show, &rig, false).origin, Some(Origin::Fit));
        let y = |n: u32| show.stage.places[&n].y;
        assert_eq!((y(1), y(3)), (show.stage.depth / 2.0 - 2.0, show.stage.depth / 2.0 + 2.0));
        // Eén lamp in de zaal is gewoon frontlicht.
        let rig = at_y(1, -2000, 3000) + &at_y(2, 2000, 3000) + &at_y(3, 0, -5000);
        assert_eq!(run(&mut Show::default(), &rig, false).origin, Some(Origin::Centre));
    }

    #[test]
    fn wat_niet_past_staat_in_het_verslag() {
        let mut show = Show::default();
        let i = format!("{I}{{0,0,4000}}");
        let lamps = lamp("A", "1", "Weg@Lamp.gdtf", "x", &at(0, "1"), &i)
            + &lamp("B", "2", "ACME@Bar 4.gdtf", "Onzin", &at(0, "1"), &i)
            + &lamp("C", "3", "ACME@Bar 4.gdtf", "Pixels", &(at(1, "1") + &at(2, "200")), &i)
            + &lamp("D", "4", "ACME@Spot.gdtf", "Bestaat niet", &at(0, "9000"), &i)
            + &lamp("E", "5", "", "", &at(0, "1"), &i);
        let r = run(&mut show, &lamps, true);
        // B heeft maar één modus: dan is de naam niet belangrijk.
        assert_eq!((r.lamps, r.done), (5, 1), "{:?}", r.problems);
        assert_eq!(r.problems.len(), 5, "{:?}", r.problems);
        assert!(r.problems.last().unwrap().contains("universe 18"));
        assert!(parse(&mvr("")).unwrap_err().contains("geen lampen"));
        assert!(parse(b"niets").is_err());
    }

    #[test]
    fn richting_van_lampen() {
        let done = |moving, tilt_back| Done { number: 1, lamp: 0, moving, tilt_back };
        let pose = Pose { at: [0.0, 0.0, 5.0], ..ORIGIN };
        assert_eq!(direction(&pose, None, &done(true, false)), (0.0, None));
        assert_eq!(direction(&pose, None, &done(true, true)), (180.0, None));
        // Gericht op een punt 5 m naar achteren op de vloer: 45° naar achteren.
        let f = Some([0.0, 5.0, 0.0]);
        assert_eq!(direction(&pose, f, &done(false, false)), (180.0, Some(45.0)));
        // Naar rechts (vanuit de zaal) is 90°.
        let f = Some([5.0, 0.0, 0.0]);
        assert_eq!(direction(&pose, f, &done(false, false)), (90.0, Some(45.0)));
        // Een kwartslag gedraaid om de hoogte-as: de voorkant (-Y) wijst naar +X.
        let turned = Pose { axes: [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]], ..pose };
        assert_eq!(direction(&turned, None, &done(true, false)).0, 90.0);
    }

    #[test]
    fn soorten_ophangpunten() {
        let kind = |at: &[[f32; 3]]| rig("X", at).map(|r| r.kind);
        assert_eq!(kind(&[[1.0, 2.0, 5.0], [4.0, 2.0, 5.0]]), Some(RigKind::Bar));
        assert_eq!(kind(&[[1.0, 2.0, 5.0], [1.0, 6.0, 5.0]]), Some(RigKind::Bridge));
        assert_eq!(kind(&[[1.0, 2.0, 2.0], [1.0, 2.0, 4.0]]), Some(RigKind::Tower));
        assert_eq!(kind(&[[1.0, 2.0, 0.0], [4.0, 2.0, 0.0]]), None, "de vloer");
        let round = [[0.0, 0.0, 5.0], [2.0, 2.0, 5.0], [4.0, 0.0, 5.0]];
        assert_eq!(kind(&round), None, "ronde truss");
    }
}
