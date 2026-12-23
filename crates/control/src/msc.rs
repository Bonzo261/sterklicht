//! MIDI Show Control lezen: `F0 7F <apparaat> 02 <soort> <opdracht> … F7`.

/// Apparaatnummer "iedereen".
pub const ALL: u8 = 0x7F;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MscCmd {
    /// GO, met cuenummer en cuelijst als die erbij staan.
    Go {
        cue: Option<String>,
        list: Option<String>,
    },
    Stop,
    Resume,
    /// Alles uit, met onthouden stand.
    AllOff,
    /// Terug naar de stand van vóór "alles uit".
    Restore,
    /// Terug naar het begin.
    Reset,
    /// Een opdracht die Sterklicht niet gebruikt (het nummer uit de norm).
    Other(u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Msc {
    pub device: u8,
    pub cmd: MscCmd,
}

/// Geeft `None` als dit geen MSC voor licht is.
pub fn parse(msg: &[u8]) -> Option<Msc> {
    let [0xF0, 0x7F, device, 0x02, format, cmd, data @ .., 0xF7] = msg else { return None };
    // Soort 01–0F is licht, 7F is alles; geluid, video en machines slaan we over.
    if !matches!(format, 0x01..=0x0F | 0x7F) {
        return None;
    }
    let go = |data: &[u8]| {
        // Cuenummer, cuelijst en cuepad staan achter elkaar met een 0 ertussen.
        let mut parts = data.split(|b| *b == 0).map(|p| {
            let t = String::from_utf8_lossy(p).trim().to_string();
            (!t.is_empty()).then_some(t)
        });
        MscCmd::Go { cue: parts.next().flatten(), list: parts.next().flatten() }
    };
    let cmd = match cmd {
        0x01 => go(data),
        // TIMED_GO: eerst vijf bytes met een tijd. Sterklicht gebruikt de
        // fadetijden van de cue zelf.
        0x04 => go(data.get(5..)?),
        0x02 => MscCmd::Stop,
        0x03 => MscCmd::Resume,
        0x08 => MscCmd::AllOff,
        0x09 => MscCmd::Restore,
        0x0A => MscCmd::Reset,
        n => MscCmd::Other(*n),
    };
    Some(Msc { device: *device, cmd })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msc(body: &[u8]) -> Option<Msc> {
        let mut m = vec![0xF0, 0x7F];
        m.extend_from_slice(body);
        m.push(0xF7);
        parse(&m)
    }

    #[test]
    fn go_met_en_zonder_cue() {
        let go = |cue: Option<&str>, list: Option<&str>| MscCmd::Go {
            cue: cue.map(Into::into),
            list: list.map(Into::into),
        };
        assert_eq!(msc(&[5, 2, 1, 1]).unwrap(), Msc { device: 5, cmd: go(None, None) });
        assert_eq!(msc(b"\x7f\x02\x01\x0112.5").unwrap().cmd, go(Some("12.5"), None));
        assert_eq!(msc(b"\x7f\x02\x7f\x013\x002\x00").unwrap().cmd, go(Some("3"), Some("2")));
        assert_eq!(msc(b"\x01\x02\x01\x04\x00\x00\x05\x00\x007").unwrap().cmd, go(Some("7"), None));
        assert!(msc(&[1, 2, 1, 4, 0]).is_none(), "te kort");
    }

    #[test]
    fn andere_opdrachten() {
        assert_eq!(msc(&[0, 2, 1, 2]).unwrap().cmd, MscCmd::Stop);
        assert_eq!(msc(&[0, 2, 1, 7, 1]).unwrap().cmd, MscCmd::Other(7));
        assert!(msc(&[0, 2, 0x10, 1]).is_none(), "geluid is niet voor ons");
        assert!(msc(&[0, 1, 1, 0, 0, 0, 0]).is_none(), "tijdcode is geen MSC");
        assert!(parse(&[]).is_none());
    }
}
