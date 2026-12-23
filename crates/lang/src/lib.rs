//! De taal van meldingen en namen die het programma zelf maakt.
//!
//! De schermen hebben hun eigen vertaling (`crates/app/static/js/en.js`). Voor
//! tekst uit Rust staan beide talen naast elkaar in de code:
//!
//! ```
//! use sterklicht_lang::tr;
//! let n = 5;
//! let vast: &str = tr("interne fout", "internal error");
//! let met_waarde: String = tr!("cue {n} bestaat niet" => "cue {n} does not exist");
//! # assert_eq!((vast, met_waarde.as_str()), ("interne fout", "cue 5 bestaat niet"));
//! ```
//!
//! De compiler controleert zo ook de Engelse tekst op de juiste waarden.
//! Regels in het logboek blijven Nederlands.

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

/// Kiest de taal voor het hele programma.
pub fn set_english(on: bool) {
    ENGLISH.store(on, Ordering::Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// Vaste tekst in de gekozen taal.
pub fn tr(nl: &'static str, en: &'static str) -> &'static str {
    pick(english(), nl, en)
}

fn pick(english: bool, nl: &'static str, en: &'static str) -> &'static str {
    if english {
        en
    } else {
        nl
    }
}

/// Tekst met waarden, zoals `format!`, in de gekozen taal.
#[macro_export]
macro_rules! tr {
    ($nl:literal => $en:literal $(, $($arg:tt)*)?) => {
        if $crate::english() {
            format!($en $(, $($arg)*)?)
        } else {
            format!($nl $(, $($arg)*)?)
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    // Eén test: de taal geldt voor het hele programma, dus ook voor alle tests.
    #[test]
    fn beide_talen() {
        let n = 3;
        assert_eq!(tr("leeg", "empty"), "leeg");
        assert_eq!(tr!("lamp {n} van {}" => "fixture {n} of {}", 8), "lamp 3 van 8");
        set_english(true);
        assert_eq!(tr("leeg", "empty"), "empty");
        assert_eq!(tr!("lamp {n} van {}" => "fixture {n} of {}", 8), "fixture 3 of 8");
        set_english(false);
    }
}
