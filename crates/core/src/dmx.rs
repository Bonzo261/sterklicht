//! DMX-gegevens: universes van 512 kanalen.
//!
//! Kanalen en universes zijn in Sterklicht altijd 1-gebaseerd, net als op
//! een lichttafel: kanaal 1 t/m 512, universe 1 en hoger. De vertaling naar
//! de nummering van Art-Net of sACN gebeurt pas in de uitvoerlaag.

use std::fmt;
use sterklicht_lang::tr;

/// Aantal kanalen in één DMX-universe.
pub const CHANNELS: usize = 512;

/// Fout bij een ongeldig kanaal- of universenummer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DmxError {
    /// Kanaal buiten 1..=512.
    InvalidChannel(u16),
    /// Universe bestaat niet in deze show.
    UnknownUniverse(u16),
}

impl fmt::Display for DmxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DmxError::InvalidChannel(c) => {
                f.write_str(&tr!("kanaal {c} bestaat niet (1 t/m 512)" => "channel {c} does not exist (1 to 512)"))
            },
            DmxError::UnknownUniverse(u) => {
                f.write_str(&tr!("universe {u} bestaat niet" => "universe {u} does not exist"))
            },
        }
    }
}

impl std::error::Error for DmxError {}

/// Eén DMX-universe: 512 kanaalwaarden van 0 t/m 255.
#[derive(Clone, PartialEq, Eq)]
pub struct Universe {
    values: [u8; CHANNELS],
}

impl Default for Universe {
    fn default() -> Self {
        Self { values: [0; CHANNELS] }
    }
}

impl fmt::Debug for Universe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let active = self.values.iter().filter(|v| **v > 0).count();
        write!(f, "Universe({active} kanalen aan)")
    }
}

impl Universe {
    /// Waarde van een kanaal (1-gebaseerd).
    pub fn get(&self, channel: u16) -> Result<u8, DmxError> {
        Ok(self.values[Self::index(channel)?])
    }

    /// Zet een kanaal (1-gebaseerd) op een waarde.
    pub fn set(&mut self, channel: u16, value: u8) -> Result<(), DmxError> {
        self.values[Self::index(channel)?] = value;
        Ok(())
    }

    /// Alle kanalen op 0.
    pub fn clear(&mut self) {
        self.values = [0; CHANNELS];
    }

    /// De ruwe 512 bytes, zoals ze over de lijn gaan.
    pub fn as_slice(&self) -> &[u8; CHANNELS] {
        &self.values
    }

    fn index(channel: u16) -> Result<usize, DmxError> {
        if (1..=CHANNELS as u16).contains(&channel) {
            Ok(channel as usize - 1)
        } else {
            Err(DmxError::InvalidChannel(channel))
        }
    }
}

/// Alle universes van een show, genummerd vanaf 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmxState {
    universes: Vec<Universe>,
}

impl DmxState {
    /// Een show met `count` lege universes (1 t/m `count`).
    pub fn new(count: u16) -> Self {
        Self { universes: vec![Universe::default(); count as usize] }
    }

    /// Meer of minder universes; wat blijft, houdt zijn waarden.
    pub fn resize(&mut self, count: u16) {
        self.universes.resize(count as usize, Universe::default());
    }

    /// Aantal universes.
    pub fn len(&self) -> u16 {
        self.universes.len() as u16
    }

    /// Of er geen universes zijn.
    pub fn is_empty(&self) -> bool {
        self.universes.is_empty()
    }

    /// Een universe op nummer (1-gebaseerd).
    pub fn universe(&self, number: u16) -> Result<&Universe, DmxError> {
        number
            .checked_sub(1)
            .and_then(|i| self.universes.get(i as usize))
            .ok_or(DmxError::UnknownUniverse(number))
    }

    /// Een universe op nummer (1-gebaseerd), om te wijzigen.
    pub fn universe_mut(&mut self, number: u16) -> Result<&mut Universe, DmxError> {
        number
            .checked_sub(1)
            .and_then(|i| self.universes.get_mut(i as usize))
            .ok_or(DmxError::UnknownUniverse(number))
    }

    /// Zet één kanaal in één universe.
    pub fn set(&mut self, universe: u16, channel: u16, value: u8) -> Result<(), DmxError> {
        self.universe_mut(universe)?.set(channel, value)
    }

    /// Alle universes op 0.
    pub fn clear(&mut self) {
        self.universes.iter_mut().for_each(Universe::clear);
    }

    /// Loopt langs alle universes met hun nummer (1-gebaseerd).
    pub fn iter(&self) -> impl Iterator<Item = (u16, &Universe)> {
        self.universes.iter().enumerate().map(|(i, u)| (i as u16 + 1, u))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kanalen_zijn_een_gebaseerd() {
        let mut u = Universe::default();
        u.set(1, 255).unwrap();
        u.set(512, 10).unwrap();
        assert_eq!(u.as_slice()[0], 255);
        assert_eq!(u.as_slice()[511], 10);
        assert_eq!(u.get(1), Ok(255));
    }

    #[test]
    fn ongeldige_kanalen_worden_geweigerd() {
        let mut u = Universe::default();
        assert_eq!(u.set(0, 1), Err(DmxError::InvalidChannel(0)));
        assert_eq!(u.set(513, 1), Err(DmxError::InvalidChannel(513)));
        assert_eq!(u.get(600), Err(DmxError::InvalidChannel(600)));
    }

    #[test]
    fn universes_zijn_een_gebaseerd() {
        let mut s = DmxState::new(2);
        s.set(2, 5, 128).unwrap();
        assert_eq!(s.universe(2).unwrap().get(5), Ok(128));
        assert_eq!(s.universe(1).unwrap().get(5), Ok(0));
        assert_eq!(s.set(0, 1, 1), Err(DmxError::UnknownUniverse(0)));
        assert_eq!(s.set(3, 1, 1), Err(DmxError::UnknownUniverse(3)));
    }

    #[test]
    fn clear_zet_alles_op_nul() {
        let mut s = DmxState::new(2);
        s.set(1, 1, 255).unwrap();
        s.set(2, 512, 255).unwrap();
        s.clear();
        assert!(s.iter().all(|(_, u)| u.as_slice().iter().all(|v| *v == 0)));
    }
}
