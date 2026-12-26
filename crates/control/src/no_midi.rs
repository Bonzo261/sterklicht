//! Android: nog geen MIDI-apparaten. Dezelfde namen als de bibliotheek
//! `midir`, zodat de drivers niets hoeven te weten; er is alleen nooit een poort.

/// Er is geen MIDI. Van dit type bestaat nooit een waarde.
#[derive(Debug, Clone, Copy)]
pub enum Never {}

/// Reden dat er geen MIDI is.
#[derive(Debug)]
pub struct NoMidi;

impl std::fmt::Display for NoMidi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("niet beschikbaar op Android")
    }
}

#[derive(Clone)]
pub struct MidiInputPort(Never);
#[derive(Clone)]
pub struct MidiOutputPort(Never);
pub struct MidiInput(Never);
pub struct MidiOutput(Never);
pub struct MidiInputConnection<T>(Never, std::marker::PhantomData<T>);
pub struct MidiOutputConnection(Never);

impl MidiInput {
    pub fn new(_name: &str) -> Result<Self, NoMidi> {
        Err(NoMidi)
    }

    pub fn ports(&self) -> Vec<MidiInputPort> {
        match self.0 {}
    }

    pub fn port_name(&self, port: &MidiInputPort) -> Result<String, NoMidi> {
        match port.0 {}
    }

    pub fn connect<T, F: FnMut(u64, &[u8], &mut T) + Send + 'static>(
        self,
        port: &MidiInputPort,
        _name: &str,
        _callback: F,
        _data: T,
    ) -> Result<MidiInputConnection<T>, NoMidi> {
        match port.0 {}
    }
}

impl MidiOutput {
    pub fn new(_name: &str) -> Result<Self, NoMidi> {
        Err(NoMidi)
    }

    pub fn ports(&self) -> Vec<MidiOutputPort> {
        match self.0 {}
    }

    pub fn port_name(&self, port: &MidiOutputPort) -> Result<String, NoMidi> {
        match port.0 {}
    }

    pub fn connect(
        self,
        port: &MidiOutputPort,
        _name: &str,
    ) -> Result<MidiOutputConnection, NoMidi> {
        match port.0 {}
    }
}

impl MidiOutputConnection {
    pub fn send(&mut self, _message: &[u8]) -> Result<(), NoMidi> {
        match self.0 {}
    }
}
