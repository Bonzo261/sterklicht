//! De patch: welke armatuur op welk DMX-adres zit.

use serde::{Deserialize, Serialize};
use sterklicht_lang::tr;

use crate::fixture::{FixtureType, Mode};

/// Zoveel universes kun je in Sterklicht instellen.
pub const MAX_UNIVERSES: u16 = 16;

/// Eén gepatchte armatuur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchedFixture {
    /// Armatuurnummer zoals je het op de commandoregel typt (vanaf 1).
    pub number: u32,
    /// Vrije naam, bijv. "Front links".
    #[serde(default)]
    pub label: String,
    /// Sleutel van het armatuurtype.
    pub type_key: String,
    pub mode: String,
    /// Universe (vanaf 1).
    pub universe: u16,
    /// Startadres (1 t/m 512).
    pub address: u16,
    /// Omkeren, wisselen en grenzen voor deze lamp.
    #[serde(default, skip_serializing_if = "FixtureOptions::is_default")]
    pub options: FixtureOptions,
}

/// Instellingen per lamp die pas bij de DMX-uitvoer gelden: zo blijven cues en
/// presets gewoon kloppen, ook als een moving head andersom hangt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixtureOptions {
    #[serde(default)]
    pub invert_pan: bool,
    #[serde(default)]
    pub invert_tilt: bool,
    /// Pan en tilt wisselen (lamp ligt een kwartslag gedraaid).
    #[serde(default)]
    pub swap_pan_tilt: bool,
    /// Hoogste intensiteit in procent (100 = geen grens).
    #[serde(default = "full_percent")]
    pub max_level: u8,
}

fn full_percent() -> u8 {
    100
}

impl Default for FixtureOptions {
    fn default() -> Self {
        FixtureOptions {
            invert_pan: false,
            invert_tilt: false,
            swap_pan_tilt: false,
            max_level: 100,
        }
    }
}

impl FixtureOptions {
    pub fn is_default(&self) -> bool {
        *self == FixtureOptions::default()
    }

    pub fn check(&self) -> Result<(), String> {
        if !(1..=100).contains(&self.max_level) {
            return Err(tr(
                "de grens voor intensiteit gaat van 1 tot 100%",
                "the intensity limit goes from 1 to 100%",
            )
            .into());
        }
        Ok(())
    }

    /// Past de instellingen toe op de waarden van één lamp, vlak voor DMX:
    /// eerst wisselen, dan omkeren, dan de grens.
    pub fn apply(
        &self,
        attrs: &std::collections::BTreeMap<crate::fixture::Attribute, u16>,
    ) -> std::collections::BTreeMap<crate::fixture::Attribute, u16> {
        use crate::fixture::{Attribute, FULL};
        let mut out = attrs.clone();
        if self.swap_pan_tilt {
            let pan = attrs.get(&Attribute::Pan).copied();
            let tilt = attrs.get(&Attribute::Tilt).copied();
            match tilt {
                Some(v) => out.insert(Attribute::Pan, v),
                None => out.remove(&Attribute::Pan),
            };
            match pan {
                Some(v) => out.insert(Attribute::Tilt, v),
                None => out.remove(&Attribute::Tilt),
            };
        }
        for (on, a) in [(self.invert_pan, Attribute::Pan), (self.invert_tilt, Attribute::Tilt)] {
            if on {
                if let Some(v) = out.get_mut(&a) {
                    *v = FULL - *v;
                }
            }
        }
        if self.max_level < 100 {
            if let Some(d) = out.get_mut(&Attribute::Dimmer) {
                *d = (*d as u32 * self.max_level as u32 / 100) as u16;
            }
        }
        out
    }
}

/// Het armatuurtype en de modus van een gepatchte armatuur.
pub struct Resolved<'a> {
    pub fixture: &'a PatchedFixture,
    pub kind: &'a FixtureType,
    pub mode: &'a Mode,
}

impl Resolved<'_> {
    /// Laatste kanaal dat de armatuur gebruikt.
    pub fn last_address(&self) -> u16 {
        self.fixture.address + self.mode.footprint().max(1) - 1
    }
}

/// Patch en armatuurtypen samen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Patch {
    /// Alle armatuurtypen die in deze show gebruikt (kunnen) worden. Ze zitten in
    /// het show-bestand zelf, zodat een show op elke computer werkt.
    #[serde(default)]
    pub types: Vec<FixtureType>,
    #[serde(default)]
    pub fixtures: Vec<PatchedFixture>,
}

impl Patch {
    pub fn kind(&self, key: &str) -> Option<&FixtureType> {
        self.types.iter().find(|t| t.key == key)
    }

    /// Voegt een type toe, of vervangt het als de sleutel al bestaat.
    /// Gepatchte armaturen waarvan de modus verdwijnt, geven een fout.
    pub fn add_type(&mut self, t: FixtureType) -> Result<(), String> {
        for f in self.fixtures.iter().filter(|f| f.type_key == t.key) {
            if t.mode(&f.mode).is_none() {
                return Err(tr!(
                    "armatuur {} gebruikt modus \"{}\", die niet in het nieuwe profiel staat" => "fixture {} uses mode \"{}\", which is not in the new profile",
                    f.number, f.mode
                ));
            }
        }
        match self.types.iter_mut().find(|x| x.key == t.key) {
            Some(x) => *x = t,
            None => self.types.push(t),
        }
        Ok(())
    }

    pub fn remove_type(&mut self, key: &str) -> Result<(), String> {
        if let Some(f) = self.fixtures.iter().find(|f| f.type_key == key) {
            return Err(
                tr!("type is nog in gebruik door armatuur {}" => "type is still used by fixture {}", f.number),
            );
        }
        self.types.retain(|t| t.key != key);
        Ok(())
    }

    pub fn resolve<'a>(&'a self, f: &'a PatchedFixture) -> Option<Resolved<'a>> {
        let kind = self.kind(&f.type_key)?;
        let mode = kind.mode(&f.mode)?;
        Some(Resolved { fixture: f, kind, mode })
    }

    pub fn get(&self, number: u32) -> Option<Resolved<'_>> {
        // De lijst staat op nummer. Een bewerkt bestand misschien niet: dan toch
        // alles langs.
        let f = match self.fixtures.binary_search_by_key(&number, |f| f.number) {
            Ok(i) => &self.fixtures[i],
            Err(_) => self.fixtures.iter().find(|f| f.number == number)?,
        };
        self.resolve(f)
    }

    /// Alle armaturen met type en modus, op nummer gesorteerd.
    pub fn resolved(&self) -> impl Iterator<Item = Resolved<'_>> {
        self.fixtures.iter().filter_map(|f| self.resolve(f))
    }

    /// Controleert een (nieuwe of gewijzigde) armatuur tegen de rest.
    /// Hoogste universe waar een lamp op zit; 0 als er geen lampen zijn.
    pub fn highest_universe(&self) -> u16 {
        self.fixtures.iter().map(|f| f.universe).max().unwrap_or(0)
    }

    /// `replacing` is het nummer van de armatuur die wordt aangepast.
    pub fn check(
        &self,
        f: &PatchedFixture,
        universes: u16,
        replacing: Option<u32>,
    ) -> Result<(), String> {
        if f.number == 0 {
            return Err(tr("armatuurnummers beginnen bij 1", "fixture numbers start at 1").into());
        }
        let kind = self
            .kind(&f.type_key)
            .ok_or_else(|| tr!("onbekend type \"{}\"" => "unknown type \"{}\"", f.type_key))?;
        let mode = kind.mode(&f.mode).ok_or_else(
            || tr!("{} heeft geen modus \"{}\"" => "{} has no mode \"{}\"", kind.name, f.mode),
        )?;
        if f.universe < 1 || f.universe > universes {
            return Err(
                tr!("universe {} bestaat niet" => "universe {} does not exist", f.universe),
            );
        }
        let last = f.address as u32 + mode.footprint().max(1) as u32 - 1;
        if f.address < 1 || last > 512 {
            return Err(tr!(
                "adres {} met {} kanalen past niet in de universe (1 t/m 512)" => "address {} with {} channels does not fit in the universe (1 to 512)",
                f.address,
                mode.footprint()
            ));
        }
        for other in self.resolved() {
            let o = other.fixture;
            if Some(o.number) == replacing {
                continue;
            }
            if o.number == f.number {
                return Err(
                    tr!("armatuurnummer {} bestaat al" => "fixture number {} already exists", f.number),
                );
            }
            if o.universe == f.universe
                && (f.address as u32) <= other.last_address() as u32
                && o.address as u32 <= last
            {
                return Err(tr!(
                    "adres {}.{} overlapt met armatuur {} ({}.{}–{})" => "address {}.{} overlaps with fixture {} ({}.{}–{})",
                    f.universe,
                    f.address,
                    o.number,
                    o.universe,
                    o.address,
                    other.last_address()
                ));
            }
        }
        Ok(())
    }

    pub fn add(&mut self, f: PatchedFixture, universes: u16) -> Result<(), String> {
        self.check(&f, universes, None)?;
        self.fixtures.push(f);
        self.fixtures.sort_by_key(|f| f.number);
        Ok(())
    }

    /// Patcht `count` armaturen achter elkaar, vanaf nummer en adres van `first`.
    /// Alles of niets: bij een fout wordt niets toegevoegd.
    pub fn add_many(
        &mut self,
        first: PatchedFixture,
        count: u32,
        universes: u16,
    ) -> Result<(), String> {
        let footprint = self
            .kind(&first.type_key)
            .and_then(|k| k.mode(&first.mode))
            .map(|m| m.footprint().max(1))
            .ok_or(tr("onbekend type of modus", "unknown type or mode"))?;
        let mut trial = self.clone();
        for i in 0..count.max(1) {
            let mut f = first.clone();
            f.number = first.number + i;
            let addr = first.address as u32 + i * footprint as u32;
            if addr > 512 {
                return Err(tr!(
                    "armatuur {} past niet meer in universe {}" => "fixture {} no longer fits in universe {}",
                    f.number, f.universe
                ));
            }
            f.address = addr as u16;
            if count > 1 && !first.label.is_empty() {
                f.label = format!("{} {}", first.label, i + 1);
            }
            trial.add(f, universes)?;
        }
        *self = trial;
        Ok(())
    }

    pub fn update(&mut self, number: u32, f: PatchedFixture, universes: u16) -> Result<(), String> {
        if !self.fixtures.iter().any(|x| x.number == number) {
            return Err(tr!("armatuur {number} bestaat niet" => "fixture {number} does not exist"));
        }
        self.check(&f, universes, Some(number))?;
        self.fixtures.retain(|x| x.number != number);
        self.fixtures.push(f);
        self.fixtures.sort_by_key(|f| f.number);
        Ok(())
    }

    pub fn remove(&mut self, number: u32) -> bool {
        let before = self.fixtures.len();
        self.fixtures.retain(|f| f.number != number);
        before != self.fixtures.len()
    }

    /// Eerste vrije adres in een universe waar `footprint` kanalen passen.
    pub fn next_free_address(&self, universe: u16, footprint: u16) -> Option<u16> {
        let mut used: Vec<(u16, u16)> = self
            .resolved()
            .filter(|r| r.fixture.universe == universe)
            .map(|r| (r.fixture.address, r.last_address()))
            .collect();
        used.sort();
        let mut candidate: u16 = 1;
        for (start, end) in used {
            if candidate + footprint.max(1) - 1 < start {
                break;
            }
            candidate = candidate.max(end + 1);
        }
        (candidate as u32 + footprint.max(1) as u32 - 1 <= 512).then_some(candidate)
    }

    /// Eerste vrije armatuurnummer.
    pub fn next_free_number(&self) -> u32 {
        self.fixtures.iter().map(|f| f.number).max().unwrap_or(0) + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::builtin_types;

    fn patch() -> Patch {
        Patch { types: builtin_types(), fixtures: Vec::new() }
    }

    fn rgb(number: u32, address: u16) -> PatchedFixture {
        PatchedFixture {
            options: FixtureOptions::default(),
            number,
            label: String::new(),
            type_key: "sterklicht/rgb".into(),
            mode: "3-kanaals".into(),
            universe: 1,
            address,
        }
    }

    #[test]
    fn overlap_wordt_geweigerd() {
        let mut p = patch();
        p.add(rgb(1, 1), 2).unwrap();
        assert!(p.add(rgb(2, 3), 2).unwrap_err().contains("overlapt met armatuur 1"));
        assert!(p.add(rgb(1, 10), 2).unwrap_err().contains("bestaat al"));
        p.add(rgb(2, 4), 2).unwrap();
        assert!(p.add(rgb(3, 511), 2).unwrap_err().contains("past niet"));
        let mut other_universe = rgb(3, 1);
        other_universe.universe = 2;
        p.add(other_universe, 2).unwrap();
        assert!(p.add(rgb(4, 1), 1).is_err(), "universe 1 bestaat wel, adres overlapt");
    }

    #[test]
    fn meerdere_tegelijk_patchen() {
        let mut p = patch();
        let mut first = rgb(11, 10);
        first.label = "Par".into();
        p.add_many(first, 4, 2).unwrap();
        let addrs: Vec<_> =
            p.fixtures.iter().map(|f| (f.number, f.address, f.label.clone())).collect();
        assert_eq!(addrs[0], (11, 10, "Par 1".into()));
        assert_eq!(addrs[3], (14, 19, "Par 4".into()));
        // Alles of niets.
        assert!(p.add_many(rgb(20, 18), 3, 2).is_err());
        assert_eq!(p.fixtures.len(), 4);
    }

    #[test]
    fn volgend_vrij_adres() {
        let mut p = patch();
        assert_eq!(p.next_free_address(1, 3), Some(1));
        p.add(rgb(1, 1), 1).unwrap();
        p.add(rgb(2, 8), 1).unwrap();
        assert_eq!(p.next_free_address(1, 3), Some(4));
        assert_eq!(p.next_free_address(1, 5), Some(11));
        assert_eq!(p.next_free_number(), 3);
    }

    #[test]
    fn wijzigen_mag_over_het_eigen_adres() {
        let mut p = patch();
        p.add(rgb(1, 1), 1).unwrap();
        p.update(1, rgb(1, 2), 1).unwrap();
        assert_eq!(p.fixtures[0].address, 2);
        assert!(p.remove_type("sterklicht/rgb").is_err());
        assert!(p.remove(1));
        p.remove_type("sterklicht/rgb").unwrap();
    }
}
