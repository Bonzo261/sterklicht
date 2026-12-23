//! Het toneel van bovenaf: hoe groot het is, de ophangpunten (trekken,
//! zaalbruggen, torens) en waar elke lamp hangt.
//!
//! Afstanden in meters. `x` loopt van links naar rechts zoals het publiek
//! kijkt, `y` van de voorrand (0) naar achteren; negatief is de zaal. Links
//! van 0 en rechts van `width` liggen de coulissen. `height` is de hanghoogte
//! en `rotation` de draaiing in graden (0 = naar het publiek); die zijn er voor
//! de richting van de bundel en de 3D-weergave.

use std::collections::BTreeMap;
use sterklicht_lang::tr;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    #[serde(default = "default_height")]
    pub height: f32,
    #[serde(default)]
    pub rotation: f32,
    /// Kanteling van een gewone lamp in graden: 0 = recht naar beneden,
    /// 90 = horizontaal, 180 = recht omhoog. Leeg = schuin naar beneden (40°).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tilt: Option<f32>,
    /// Het ophangpunt waar de lamp aan hangt (schuift mee als dat verplaatst).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<u32>,
}

impl Place {
    /// Plek op het toneel van een punt in het armatuur (naar rechts en naar
    /// boven, zie `Mode::pixel_offsets`), met de draaiing meegerekend.
    pub fn at_offset(&self, o: [f32; 2]) -> (f32, f32) {
        let (sin, cos) = self.rotation.to_radians().sin_cos();
        (self.x + o[0] * cos - o[1] * sin, self.y + o[0] * sin + o[1] * cos)
    }
}

fn default_height() -> f32 {
    5.0
}

/// Soort ophangpunt. Een trek en een brug zijn lijnen (een trek dwars over
/// het toneel of door de zaal, een brug langs de zijkant), een toren is een punt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RigKind {
    Bar,
    Bridge,
    Tower,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RigPosition {
    #[serde(default)]
    pub id: u32,
    pub name: String,
    pub kind: RigKind,
    pub x1: f32,
    pub y1: f32,
    /// Eindpunt (bij een toren gelijk aan het beginpunt).
    #[serde(default)]
    pub x2: f32,
    #[serde(default)]
    pub y2: f32,
    /// Hoogte van de trek of brug; bij een toren de bovenkant.
    #[serde(default = "default_height")]
    pub height: f32,
}

/// Soort decorstuk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DecorKind {
    /// Blok: praktikabel, wand, tafel.
    Block,
    /// Zuil: rond, `width` en `depth` zijn de doorsneden.
    Column,
    /// Een poppetje; alleen `height` telt.
    Person,
}

/// Een decorstuk op het toneel, voor de 3D-weergave (vangt licht, geeft schaduw).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Decor {
    #[serde(default)]
    pub id: u32,
    pub name: String,
    pub kind: DecorKind,
    /// Het midden van het stuk.
    pub x: f32,
    pub y: f32,
    /// Hoogte van de onderkant boven de vloer.
    #[serde(default)]
    pub z: f32,
    pub width: f32,
    pub depth: f32,
    pub height: f32,
    #[serde(default)]
    pub rotation: f32,
    /// Kleur als "#rrggbb".
    #[serde(default = "default_color")]
    pub color: String,
}

fn default_color() -> String {
    "#9a9a9a".into()
}

/// Meer stukken decor kan de 3D-weergave niet vlot tekenen.
pub const MAX_DECOR: usize = 100;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stage {
    pub width: f32,
    pub depth: f32,
    /// Diepte van de zaal vóór het toneel (voor zaalbruggen en FOH).
    #[serde(default = "default_audience")]
    pub audience: f32,
    /// Breedte van de coulissen links en rechts.
    #[serde(default = "default_wings")]
    pub wings: f32,
    #[serde(default)]
    pub positions: Vec<RigPosition>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decor: Vec<Decor>,
    /// Plek per armatuurnummer. Armaturen zonder plek staan nog niet op het toneel.
    #[serde(default)]
    pub places: BTreeMap<u32, Place>,
}

fn default_audience() -> f32 {
    8.0
}
fn default_wings() -> f32 {
    3.0
}

impl Default for Stage {
    fn default() -> Self {
        Stage {
            width: 10.0,
            depth: 8.0,
            audience: default_audience(),
            wings: default_wings(),
            positions: Vec::new(),
            decor: Vec::new(),
            places: BTreeMap::new(),
        }
    }
}

/// Grootste toneel dat je kunt opgeven (meters).
pub const MAX_SIZE: f32 = 100.0;

fn finite(vals: &[f32]) -> Result<(), String> {
    if vals.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(tr("ongeldige plek", "invalid position").into())
    }
}

impl Stage {
    /// Het hele gebied waar iets mag hangen: toneel, coulissen, zaal en een
    /// meter achter het toneel.
    fn clamp_xy(&self, x: f32, y: f32) -> (f32, f32) {
        (x.clamp(-self.wings, self.width + self.wings), y.clamp(-self.audience, self.depth + 1.0))
    }

    pub fn resize(
        &mut self,
        width: f32,
        depth: f32,
        audience: Option<f32>,
        wings: Option<f32>,
    ) -> Result<(), String> {
        for v in [width, depth] {
            if !v.is_finite() || !(1.0..=MAX_SIZE).contains(&v) {
                return Err(
                    tr!("het toneel moet tussen 1 en {MAX_SIZE} meter zijn" => "the stage must be between 1 and {MAX_SIZE} metres"),
                );
            }
        }
        for v in [audience, wings].into_iter().flatten() {
            if !v.is_finite() || !(0.0..=MAX_SIZE).contains(&v) {
                return Err(
                    tr!("zaal en coulissen moeten tussen 0 en {MAX_SIZE} meter zijn" => "house and wings must be between 0 and {MAX_SIZE} metres"),
                );
            }
        }
        self.width = width;
        self.depth = depth;
        if let Some(a) = audience {
            self.audience = a;
        }
        if let Some(w) = wings {
            self.wings = w;
        }
        // Wat nu buiten het gebied valt, blijft waar het was, maar binnen de rand.
        let places: Vec<u32> = self.places.keys().copied().collect();
        for n in places {
            let p = self.places[&n];
            let (x, y) = self.clamp_xy(p.x, p.y);
            self.places.insert(n, Place { x, y, ..p });
        }
        for i in 0..self.positions.len() {
            let r = self.positions[i].clone();
            let (x1, y1) = self.clamp_xy(r.x1, r.y1);
            let (x2, y2) = self.clamp_xy(r.x2, r.y2);
            self.positions[i] = RigPosition { x1, y1, x2, y2, ..r };
        }
        for i in 0..self.decor.len() {
            (self.decor[i].x, self.decor[i].y) = self.clamp_xy(self.decor[i].x, self.decor[i].y);
        }
        Ok(())
    }

    /// Zet een lamp op een plek (op het toneel, in de coulissen of in de zaal).
    pub fn place(&mut self, number: u32, mut p: Place) -> Result<(), String> {
        finite(&[p.x, p.y, p.height, p.rotation])?;
        (p.x, p.y) = self.clamp_xy(p.x, p.y);
        p.height = p.height.clamp(0.0, 30.0);
        p.rotation = p.rotation.rem_euclid(360.0);
        p.tilt = p.tilt.filter(|t| t.is_finite()).map(|t| t.clamp(0.0, 180.0));
        if p.on.is_some_and(|id| self.position(id).is_none()) {
            p.on = None;
        }
        self.places.insert(number, p);
        Ok(())
    }

    pub fn remove(&mut self, number: u32) {
        self.places.remove(&number);
    }

    pub fn renumber(&mut self, from: u32, to: u32) {
        if let Some(p) = self.places.remove(&from) {
            self.places.insert(to, p);
        }
    }

    pub fn position(&self, id: u32) -> Option<&RigPosition> {
        self.positions.iter().find(|r| r.id == id)
    }

    fn check_position(&self, r: &mut RigPosition) -> Result<(), String> {
        finite(&[r.x1, r.y1, r.x2, r.y2, r.height])?;
        r.name = r.name.trim().to_string();
        if r.name.is_empty() {
            return Err(
                tr("geef het ophangpunt een naam", "give the hanging position a name").into()
            );
        }
        (r.x1, r.y1) = self.clamp_xy(r.x1, r.y1);
        (r.x2, r.y2) = self.clamp_xy(r.x2, r.y2);
        if r.kind == RigKind::Tower {
            (r.x2, r.y2) = (r.x1, r.y1);
        }
        r.height = r.height.clamp(0.0, 30.0);
        Ok(())
    }

    /// Voegt een ophangpunt toe en geeft het nummer.
    pub fn add_position(&mut self, mut r: RigPosition) -> Result<u32, String> {
        self.check_position(&mut r)?;
        r.id = self.positions.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        let id = r.id;
        self.positions.push(r);
        Ok(id)
    }

    /// Wijzigt een ophangpunt. Lampen die eraan hangen schuiven mee, en hangen
    /// op de nieuwe hoogte (bij een toren houden ze hun eigen hoogte).
    pub fn update_position(&mut self, mut r: RigPosition) -> Result<(), String> {
        self.check_position(&mut r)?;
        let Some(i) = self.positions.iter().position(|p| p.id == r.id) else {
            return Err(
                tr!("ophangpunt {} bestaat niet" => "hanging position {} does not exist", r.id),
            );
        };
        let old = self.positions[i].clone();
        let (dx, dy) = (r.x1 - old.x1, r.y1 - old.y1);
        let ids: Vec<u32> =
            self.places.iter().filter(|(_, p)| p.on == Some(r.id)).map(|(n, _)| *n).collect();
        for n in ids {
            let p = self.places[&n];
            // Op de lijn houden als hij korter of gedraaid is.
            let (x, y) = project(&r, p.x + dx, p.y + dy);
            let height = if r.kind == RigKind::Tower { p.height } else { r.height };
            self.places.insert(n, Place { x, y, height, ..p });
        }
        self.positions[i] = r;
        Ok(())
    }

    fn check_decor(&self, d: &mut Decor) -> Result<(), String> {
        finite(&[d.x, d.y, d.z, d.width, d.depth, d.height, d.rotation])?;
        d.name = d.name.trim().to_string();
        if d.name.is_empty() {
            return Err(tr("geef het decorstuk een naam", "give the scenery piece a name").into());
        }
        let hex = d.color.strip_prefix('#').unwrap_or("");
        if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(tr("ongeldige kleur", "invalid colour").into());
        }
        (d.x, d.y) = self.clamp_xy(d.x, d.y);
        d.z = d.z.clamp(0.0, 30.0);
        d.rotation = d.rotation.rem_euclid(360.0);
        for v in [&mut d.width, &mut d.depth, &mut d.height] {
            *v = v.clamp(0.02, MAX_SIZE);
        }
        Ok(())
    }

    /// Voegt een decorstuk toe en geeft het nummer.
    pub fn add_decor(&mut self, mut d: Decor) -> Result<u32, String> {
        if self.decor.len() >= MAX_DECOR {
            return Err(
                tr!("er kunnen hooguit {MAX_DECOR} decorstukken op het toneel" => "there can be at most {MAX_DECOR} scenery pieces on the stage"),
            );
        }
        self.check_decor(&mut d)?;
        d.id = self.decor.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        let id = d.id;
        self.decor.push(d);
        Ok(id)
    }

    pub fn update_decor(&mut self, mut d: Decor) -> Result<(), String> {
        self.check_decor(&mut d)?;
        let Some(old) = self.decor.iter_mut().find(|p| p.id == d.id) else {
            return Err(
                tr!("decorstuk {} bestaat niet" => "scenery piece {} does not exist", d.id),
            );
        };
        *old = d;
        Ok(())
    }

    pub fn remove_decor(&mut self, id: u32) {
        self.decor.retain(|d| d.id != id);
    }

    /// Haalt een ophangpunt weg; de lampen blijven op hun plek, los.
    pub fn remove_position(&mut self, id: u32) {
        self.positions.retain(|p| p.id != id);
        for p in self.places.values_mut() {
            if p.on == Some(id) {
                p.on = None;
            }
        }
    }
}

/// Dichtstbijzijnde punt op het ophangpunt (lijnstuk of punt).
pub fn project(r: &RigPosition, x: f32, y: f32) -> (f32, f32) {
    let (vx, vy) = (r.x2 - r.x1, r.y2 - r.y1);
    let len2 = vx * vx + vy * vy;
    if len2 < 1e-6 {
        return (r.x1, r.y1);
    }
    let t = (((x - r.x1) * vx + (y - r.y1) * vy) / len2).clamp(0.0, 1.0);
    (r.x1 + t * vx, r.y1 + t * vy)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32) -> Place {
        Place { x, y, height: 5.0, rotation: 0.0, tilt: None, on: None }
    }

    #[test]
    fn plekken_blijven_binnen_zaal_en_coulissen() {
        let mut s = Stage::default();
        s.place(1, Place { rotation: -90.0, ..at(20.0, -20.0) }).unwrap();
        let p = s.places[&1];
        assert_eq!((p.x, p.y, p.rotation), (13.0, -8.0, 270.0), "coulisse 3 m, zaal 8 m");
        s.place(2, at(-1.5, 2.0)).unwrap();
        assert_eq!(s.places[&2].x, -1.5, "in de linker coulisse mag");
        s.resize(6.0, 4.0, Some(5.0), Some(1.0)).unwrap();
        assert_eq!((s.places[&1].x, s.places[&1].y), (7.0, -5.0));
        assert!(s.resize(0.5, 4.0, None, None).is_err());
        assert!(s.resize(6.0, 4.0, Some(-1.0), None).is_err());
        assert!(s.place(3, at(f32::NAN, 0.0)).is_err());
        s.renumber(1, 7);
        assert!(s.places.contains_key(&7));
        s.remove(7);
        assert_eq!(s.places.len(), 1);
    }

    #[test]
    fn lampen_schuiven_mee_met_hun_ophangpunt() {
        let mut s = Stage::default();
        let bar = RigPosition {
            id: 0,
            name: "Zaalbrug".into(),
            kind: RigKind::Bar,
            x1: 0.0,
            y1: -4.0,
            x2: 10.0,
            y2: -4.0,
            height: 7.0,
        };
        let id = s.add_position(bar.clone()).unwrap();
        assert_eq!(id, 1);
        s.place(5, Place { on: Some(id), ..at(3.0, -4.0) }).unwrap();
        s.place(6, Place { on: Some(99), ..at(4.0, 1.0) }).unwrap();
        assert_eq!(s.places[&6].on, None, "onbekend ophangpunt valt weg");
        // Brug 1 m naar achteren en hoger: lamp 5 gaat mee.
        s.update_position(RigPosition { id, y1: -3.0, y2: -3.0, height: 8.0, ..bar.clone() })
            .unwrap();
        let p = s.places[&5];
        assert_eq!((p.x, p.y, p.height), (3.0, -3.0, 8.0));
        // Korter gemaakt: lamp blijft op de lijn.
        s.update_position(RigPosition { id, x2: 2.0, y1: -3.0, y2: -3.0, ..bar.clone() }).unwrap();
        assert_eq!(s.places[&5].x, 2.0);
        assert!(s.update_position(RigPosition { id: 9, ..bar.clone() }).is_err());
        assert!(s.add_position(RigPosition { name: "  ".into(), ..bar }).is_err());
        s.remove_position(id);
        assert_eq!(s.places[&5].on, None);
        assert!(s.positions.is_empty());
    }

    #[test]
    fn decor_toevoegen_wijzigen_en_weghalen() {
        let mut s = Stage::default();
        assert!(
            !serde_json::to_string(&s).unwrap().contains("decor"),
            "leeg = niet in het bestand"
        );
        let d = Decor {
            id: 0,
            name: " Praktikabel ".into(),
            kind: DecorKind::Block,
            x: 50.0,
            y: 2.0,
            z: -1.0,
            width: 2.0,
            depth: 1.0,
            height: 0.0,
            rotation: -90.0,
            color: "#a08060".into(),
        };
        let id = s.add_decor(d.clone()).unwrap();
        let p = &s.decor[0];
        assert_eq!((p.name.as_str(), p.x, p.z, p.rotation), ("Praktikabel", 13.0, 0.0, 270.0));
        assert!(p.height > 0.0, "nooit plat");
        s.update_decor(Decor { id, x: 3.0, height: 0.4, ..d.clone() }).unwrap();
        assert_eq!((s.decor[0].x, s.decor[0].height), (3.0, 0.4));
        assert!(s.update_decor(Decor { id: 9, ..d.clone() }).is_err());
        assert!(s.add_decor(Decor { color: "rood".into(), ..d.clone() }).is_err());
        assert!(s.add_decor(Decor { width: f32::NAN, ..d }).is_err());
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Stage>(&json).unwrap(), s);
        s.remove_decor(id);
        assert!(s.decor.is_empty());
    }

    #[test]
    fn kanteling_blijft_bewaard() {
        let mut s = Stage::default();
        s.place(1, Place { tilt: Some(120.0), ..at(1.0, 1.0) }).unwrap();
        s.place(2, Place { tilt: Some(-20.0), ..at(1.0, 1.0) }).unwrap();
        s.place(3, at(1.0, 1.0)).unwrap();
        s.resize(6.0, 4.0, None, None).unwrap();
        assert_eq!(s.places[&1].tilt, Some(120.0));
        assert_eq!(s.places[&2].tilt, Some(0.0));
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(
            json.matches("tilt").count(),
            2,
            "zonder kanteling staat hij niet in het bestand"
        );
        assert_eq!(serde_json::from_str::<Stage>(&json).unwrap(), s);
    }

    #[test]
    fn toren_is_een_punt() {
        let mut s = Stage::default();
        let id = s
            .add_position(RigPosition {
                id: 0,
                name: "Toren L1".into(),
                kind: RigKind::Tower,
                x1: -1.0,
                y1: 2.0,
                x2: 5.0,
                y2: 5.0,
                height: 4.0,
            })
            .unwrap();
        let t = s.position(id).unwrap();
        assert_eq!((t.x2, t.y2), (-1.0, 2.0));
        assert_eq!(project(t, 3.0, 3.0), (-1.0, 2.0));
    }

    #[test]
    fn oude_shows_krijgen_een_standaardtoneel() {
        let s: Stage =
            serde_json::from_str(r#"{"width":12,"depth":6,"places":{"3":{"x":1,"y":2}}}"#).unwrap();
        assert_eq!(s.places[&3].height, 5.0);
        assert_eq!((s.audience, s.wings), (8.0, 3.0));
        assert!(s.positions.is_empty());
    }
}
