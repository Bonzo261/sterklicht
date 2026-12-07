//! Het toneel van bovenaf: hoe groot het is en waar elke lamp hangt.
//!
//! Afstanden in meters. `x` loopt van links naar rechts zoals het publiek
//! kijkt, `y` van de voorrand (0) naar achteren. `height` is de hanghoogte en
//! `rotation` de draaiing in graden (0 = naar het publiek); die zijn er voor een
//! latere 3D-weergave en voor de richting van moving heads.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    #[serde(default = "default_height")]
    pub height: f32,
    #[serde(default)]
    pub rotation: f32,
}

fn default_height() -> f32 {
    5.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stage {
    pub width: f32,
    pub depth: f32,
    /// Plek per armatuurnummer. Armaturen zonder plek staan nog niet op het toneel.
    #[serde(default)]
    pub places: BTreeMap<u32, Place>,
}

impl Default for Stage {
    fn default() -> Self {
        Stage { width: 10.0, depth: 8.0, places: BTreeMap::new() }
    }
}

/// Grootste toneel dat je kunt opgeven (meters).
pub const MAX_SIZE: f32 = 100.0;

impl Stage {
    pub fn resize(&mut self, width: f32, depth: f32) -> Result<(), String> {
        for v in [width, depth] {
            if !v.is_finite() || !(1.0..=MAX_SIZE).contains(&v) {
                return Err(format!("het toneel moet tussen 1 en {MAX_SIZE} meter zijn"));
            }
        }
        self.width = width;
        self.depth = depth;
        // Lampen die nu buiten het toneel vallen, blijven waar ze waren, maar binnen de rand.
        for p in self.places.values_mut() {
            p.x = p.x.clamp(0.0, width);
            p.y = p.y.clamp(-2.0, depth);
        }
        Ok(())
    }

    /// Zet een lamp op een plek. Een beetje vóór het toneel (zaalbrug) mag ook.
    pub fn place(&mut self, number: u32, mut p: Place) -> Result<(), String> {
        if ![p.x, p.y, p.height, p.rotation].iter().all(|v| v.is_finite()) {
            return Err("ongeldige plek".into());
        }
        p.x = p.x.clamp(0.0, self.width);
        p.y = p.y.clamp(-2.0, self.depth);
        p.height = p.height.clamp(0.0, 30.0);
        p.rotation = p.rotation.rem_euclid(360.0);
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plekken_blijven_op_het_toneel() {
        let mut s = Stage::default();
        s.place(1, Place { x: 12.0, y: -5.0, height: 5.0, rotation: -90.0 }).unwrap();
        let p = s.places[&1];
        assert_eq!((p.x, p.y, p.rotation), (10.0, -2.0, 270.0));
        s.resize(6.0, 4.0).unwrap();
        assert_eq!(s.places[&1].x, 6.0);
        assert!(s.resize(0.5, 4.0).is_err());
        assert!(s.place(2, Place { x: f32::NAN, y: 0.0, height: 0.0, rotation: 0.0 }).is_err());
        s.renumber(1, 7);
        assert!(s.places.contains_key(&7));
        s.remove(7);
        assert!(s.places.is_empty());
    }

    #[test]
    fn oude_shows_krijgen_een_standaardtoneel() {
        let s: Stage =
            serde_json::from_str(r#"{"width":12,"depth":6,"places":{"3":{"x":1,"y":2}}}"#).unwrap();
        assert_eq!(s.places[&3].height, 5.0);
    }
}
