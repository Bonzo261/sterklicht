//! Show-gegevens van Sterklicht.
//!
//! - [`fixture`]: armatuurtypen en attributen (intensiteit, kleur, positie, …);
//! - [`ofl`]: profielen importeren uit de Open Fixture Library;
//! - [`gdtf`] en [`mvr`]: profielen van fabrikanten en complete lichtplannen inlezen;
//! - [`library`]: de ingebouwde kopie van de Open Fixture Library, om in te zoeken;
//! - [`patch`]: welke armatuur op welk adres zit;
//! - [`palette`]: groepen en presets;
//! - [`pools`]: de vaste plekken in de rasters op het tabblad Presets;
//! - [`programmer`] en [`command`]: armaturen klaarzetten, ook via de commandoregel;
//! - [`cue`] en [`playback`]: de cuelijst met tracking, en afspelen met fades;
//! - [`effect`]: effecten (golven over een rij lampen);
//! - [`macros`]: meerdere handelingen onder één knop;
//! - [`master`]: submasters, grandmaster en blackout;
//! - [`render`]: van attributen naar DMX-kanalen;
//! - [`stage`]: het toneel van bovenaf, met de plek van elke lamp;
//! - [`tape`]: virtuele tape met namen onder de faders op de tablet;
//! - [`timecode`]: cues op tijdcode of op een tijdstip;
//! - [`file`]: het show-bestand opslaan en openen.

pub mod ago;
pub mod command;
pub mod cue;
pub mod effect;
pub mod file;
pub mod fixture;
pub mod gdtf;
pub mod gdtf_write;
pub mod library;
pub mod macros;
pub mod master;
pub mod media;
pub mod mvr;
pub mod mvr_write;
pub mod ofl;
pub mod palette;
pub mod patch;
pub mod playback;
pub mod pools;
pub mod programmer;
pub mod render;
pub mod scene;
pub mod smoke;
pub mod stage;
pub mod swap;
pub mod tape;
pub mod timecode;
pub mod values;
pub mod video;

pub use cue::{Cue, CueList, CueNumber, GroupTimes, Part, RecordMode, Timing, Trigger};
pub use effect::{Effect, Order, Wave};
pub use file::Show;
pub use fixture::{
    builtin_types, Attribute, Channel, FixtureType, Group, Mode, Optics, Range, SmokeKind, Zone,
    ZoneKind, FULL,
};
pub use macros::{Macro, MacroAction, MacroStep, Macros};
pub use master::{Submaster, Submasters};
pub use media::Media;
pub use palette::{FixtureGroup, Palettes, Preset, PresetKind};
pub use patch::{FixtureOptions, Patch, PatchedFixture, Resolved, MAX_UNIVERSES};
pub use playback::{ListPlayback, ListStatus, MoveInBlack, Playback, PlaybackStatus};
pub use pools::{Places, Pool};
pub use programmer::Programmer;
pub use scene::{SceneButton, Scenes};
pub use stage::{Decor, DecorKind, Place, RigKind, RigPosition, Stage};
pub use swap::SwapStats;
pub use tape::{Tape, Tapes};
pub use timecode::{Chase, ClockChase, DayTime, Rate, TimeCode};
pub use values::{Levels, Value, Values};
