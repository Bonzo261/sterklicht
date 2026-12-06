//! Show-gegevens van Sterklicht.
//!
//! - [`fixture`]: armatuurtypen en attributen (intensiteit, kleur, positie, …);
//! - [`ofl`]: profielen importeren uit de Open Fixture Library;
//! - [`patch`]: welke armatuur op welk adres zit;
//! - [`palette`]: groepen en presets;
//! - [`programmer`] en [`command`]: armaturen klaarzetten, ook via de commandoregel;
//! - [`cue`] en [`playback`]: de cuelijst met tracking, en afspelen met fades;
//! - [`render`]: van attributen naar DMX-kanalen;
//! - [`file`]: het show-bestand opslaan en openen.

pub mod command;
pub mod cue;
pub mod file;
pub mod fixture;
pub mod ofl;
pub mod palette;
pub mod patch;
pub mod playback;
pub mod programmer;
pub mod render;
pub mod values;

pub use cue::{Cue, CueList, CueNumber, RecordMode};
pub use file::Show;
pub use fixture::{builtin_types, Attribute, Channel, FixtureType, Group, Mode, Range, FULL};
pub use palette::{FixtureGroup, Palettes, Preset, PresetKind};
pub use patch::{Patch, PatchedFixture, Resolved};
pub use playback::{Playback, PlaybackStatus};
pub use programmer::Programmer;
pub use values::{Levels, Value, Values};
