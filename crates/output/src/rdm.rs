//! RDM (ANSI E1.20): lampen op afstand vinden, uitlezen en instellen over
//! dezelfde DMX-kabel.
//!
//! Dit bestand kent alleen het RDM-protocol zelf: pakketten bouwen en lezen,
//! het zoeken van lampen (discovery, binair zoeken met "mute") en de
//! gewone vragen (adres, modus, naam, identify). Hoe een pakket bij de lamp
//! komt, regelt een [`Transport`]: via een Art-Net-node ([`crate::artrdm`])
//! of via een Enttec RDM USB Pro ([`crate::usb`]).

use std::fmt;
use std::time::Duration;
use sterklicht_lang::tr;

use serde::{Deserialize, Serialize};

/// Startcode van een RDM-pakket (in plaats van 0 bij gewone DMX).
pub const START_CODE: u8 = 0xcc;
const SUB_START_CODE: u8 = 0x01;

// Commandoklassen.
pub const DISCOVERY: u8 = 0x10;
pub const DISCOVERY_RESPONSE: u8 = 0x11;
pub const GET: u8 = 0x20;
pub const GET_RESPONSE: u8 = 0x21;
pub const SET: u8 = 0x30;
pub const SET_RESPONSE: u8 = 0x31;

// Parameters (PID's) die Sterklicht gebruikt.
pub const DISC_UNIQUE_BRANCH: u16 = 0x0001;
pub const DISC_MUTE: u16 = 0x0002;
pub const DISC_UN_MUTE: u16 = 0x0003;
pub const DEVICE_INFO: u16 = 0x0060;
pub const DEVICE_MODEL_DESCRIPTION: u16 = 0x0080;
pub const MANUFACTURER_LABEL: u16 = 0x0081;
pub const DEVICE_LABEL: u16 = 0x0082;
pub const SOFTWARE_VERSION_LABEL: u16 = 0x00c0;
pub const DMX_PERSONALITY: u16 = 0x00e0;
pub const DMX_PERSONALITY_DESCRIPTION: u16 = 0x00e1;
pub const DMX_START_ADDRESS: u16 = 0x00f0;
pub const IDENTIFY_DEVICE: u16 = 0x1000;

// --- UID -----------------------------------------------------------------------

/// Uniek nummer van een RDM-apparaat: fabrikant (ESTA-code) en apparaat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Uid {
    pub manufacturer: u16,
    pub device: u32,
}

impl Uid {
    pub const BROADCAST: Uid = Uid { manufacturer: 0xffff, device: 0xffff_ffff };
    /// Hoogste UID die een lamp kan hebben (alles daarboven is broadcast).
    pub const MAX: Uid = Uid { manufacturer: 0x7fff, device: 0xffff_fffe };

    pub fn new(manufacturer: u16, device: u32) -> Self {
        Self { manufacturer, device }
    }

    pub fn from_u64(v: u64) -> Self {
        Self { manufacturer: (v >> 32) as u16, device: v as u32 }
    }

    pub fn to_u64(self) -> u64 {
        (self.manufacturer as u64) << 32 | self.device as u64
    }

    pub fn from_bytes(b: &[u8]) -> Self {
        Self {
            manufacturer: u16::from_be_bytes([b[0], b[1]]),
            device: u32::from_be_bytes([b[2], b[3], b[4], b[5]]),
        }
    }

    pub fn bytes(self) -> [u8; 6] {
        let mut b = [0u8; 6];
        b[0..2].copy_from_slice(&self.manufacturer.to_be_bytes());
        b[2..6].copy_from_slice(&self.device.to_be_bytes());
        b
    }
}

impl fmt::Display for Uid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04X}:{:08X}", self.manufacturer, self.device)
    }
}

impl std::str::FromStr for Uid {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let (m, d) = s.split_once(':').ok_or_else(|| tr!("geen UID: {s}" => "not a UID: {s}"))?;
        Ok(Uid {
            manufacturer: u16::from_str_radix(m, 16)
                .map_err(|_| tr!("geen UID: {s}" => "not a UID: {s}"))?,
            device: u32::from_str_radix(d, 16)
                .map_err(|_| tr!("geen UID: {s}" => "not a UID: {s}"))?,
        })
    }
}

impl Serialize for Uid {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Uid {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// De naam van deze computer (leeg als die niet te vinden is).
pub fn host_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok())
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// UID waarmee Sterklicht zich meldt. 0x7FF0 is door ESTA gereserveerd voor
/// eigen en proefapparatuur; het apparaatdeel komt uit de computernaam, zodat
/// twee lichttafels in één netwerk elkaar niet in de weg zitten.
pub fn controller_uid() -> Uid {
    let name = host_name();
    // FNV-1a: klein en altijd hetzelfde.
    let mut h: u32 = 0x811c_9dc5;
    for b in name.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    Uid::new(0x7ff0, h.max(1))
}

// --- Pakketten -----------------------------------------------------------------

/// Een RDM-vraag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub dest: Uid,
    pub source: Uid,
    pub transaction: u8,
    pub command_class: u8,
    pub pid: u16,
    pub data: Vec<u8>,
}

impl Request {
    /// De bytes van het pakket, met startcode en controlegetal.
    pub fn to_bytes(&self) -> Vec<u8> {
        let pdl = self.data.len().min(231);
        let mut p = Vec::with_capacity(26 + pdl);
        p.push(START_CODE);
        p.push(SUB_START_CODE);
        p.push((24 + pdl) as u8);
        p.extend_from_slice(&self.dest.bytes());
        p.extend_from_slice(&self.source.bytes());
        p.push(self.transaction);
        p.push(1); // poort 1
        p.push(0); // berichtenteller
        p.extend_from_slice(&0u16.to_be_bytes()); // hoofdapparaat
        p.push(self.command_class);
        p.extend_from_slice(&self.pid.to_be_bytes());
        p.push(pdl as u8);
        p.extend_from_slice(&self.data[..pdl]);
        let sum = checksum(&p);
        p.extend_from_slice(&sum.to_be_bytes());
        p
    }

    /// Verwacht de vraag een antwoord? Niet bij broadcast (en niet bij
    /// DISC_UNIQUE_BRANCH, dat een eigen soort antwoord heeft).
    pub fn wants_response(&self) -> bool {
        self.dest.device != 0xffff_ffff
    }
}

fn checksum(b: &[u8]) -> u16 {
    b.iter().fold(0u16, |s, x| s.wrapping_add(*x as u16))
}

/// Soort antwoord.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseType {
    Ack,
    /// "Even geduld": de lamp is bezig; opnieuw vragen na deze tijd.
    AckTimer(Duration),
    /// Geweigerd, met de reden (NACK).
    Nack(u16),
    /// Antwoord past niet in één pakket; er komt meer.
    AckOverflow,
}

/// Een RDM-antwoord.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub source: Uid,
    pub dest: Uid,
    pub transaction: u8,
    pub kind: ResponseType,
    pub command_class: u8,
    pub pid: u16,
    pub data: Vec<u8>,
}

/// Leest een antwoord (met of zonder startcode). Een fout controlegetal of
/// een te kort pakket geeft een melding.
pub fn parse_response(b: &[u8]) -> Result<Response, String> {
    if b.first() == Some(&START_CODE) {
        return parse_with_start(b);
    }
    // Zonder startcode (zo zit het in een ArtRdm-pakket): ervoor zetten.
    let mut v = Vec::with_capacity(b.len() + 1);
    v.push(START_CODE);
    v.extend_from_slice(b);
    parse_with_start(&v)
}

fn parse_with_start(b: &[u8]) -> Result<Response, String> {
    if b.len() < 26 || b[1] != SUB_START_CODE {
        return Err(tr("onleesbaar RDM-antwoord", "unreadable RDM response").into());
    }
    let len = b[2] as usize;
    if len < 24 || b.len() < len + 2 {
        return Err(tr("RDM-antwoord is te kort", "RDM response is too short").into());
    }
    let sum = u16::from_be_bytes([b[len], b[len + 1]]);
    if checksum(&b[..len]) != sum {
        return Err(tr(
            "RDM-antwoord met fout controlegetal (storing op de kabel?)",
            "RDM response with a wrong checksum (interference on the cable?)",
        )
        .into());
    }
    let pdl = b[23] as usize;
    if 24 + pdl > len {
        return Err(tr("RDM-antwoord is te kort", "RDM response is too short").into());
    }
    let data = b[24..24 + pdl].to_vec();
    let kind = match b[16] {
        0 => ResponseType::Ack,
        1 => {
            let t = if data.len() >= 2 { u16::from_be_bytes([data[0], data[1]]) } else { 1 };
            ResponseType::AckTimer(Duration::from_millis(t as u64 * 100))
        }
        2 => ResponseType::Nack(if data.len() >= 2 {
            u16::from_be_bytes([data[0], data[1]])
        } else {
            0xffff
        }),
        3 => ResponseType::AckOverflow,
        x => {
            return Err(
                tr!("onbekend soort RDM-antwoord ({x})" => "unknown kind of RDM response ({x})"),
            )
        }
    };
    Ok(Response {
        dest: Uid::from_bytes(&b[3..9]),
        source: Uid::from_bytes(&b[9..15]),
        transaction: b[15],
        kind,
        command_class: b[20],
        pid: u16::from_be_bytes([b[21], b[22]]),
        data,
    })
}

/// Uitleg bij een NACK-reden.
pub fn nack_text(reason: u16) -> String {
    match reason {
        0 => {
            tr("de lamp kent deze instelling niet", "the fixture does not know this setting").into()
        }
        1 => {
            tr("de lamp begreep de vraag niet", "the fixture did not understand the request").into()
        }
        2 => tr("de lamp meldt een storing", "the fixture reports a fault").into(),
        3 => tr("geweigerd door de tussenschakel (proxy)", "refused by the proxy").into(),
        4 => {
            tr("deze instelling is op de lamp vergrendeld", "this setting is locked on the fixture")
                .into()
        }
        5 => tr(
            "de lamp laat dit alleen lezen, niet instellen",
            "the fixture only lets you read this, not set it",
        )
        .into(),
        6 => {
            tr("waarde buiten bereik voor deze lamp", "value out of range for this fixture").into()
        }
        7 | 10 => tr(
            "de lamp heeft het te druk, probeer het zo nog eens",
            "the fixture is too busy, try again in a moment",
        )
        .into(),
        8 => tr("de vraag is te lang voor deze lamp", "the request is too long for this fixture")
            .into(),
        9 => {
            tr("dit onderdeel van de lamp bestaat niet", "this part of the fixture does not exist")
                .into()
        }
        r => tr!("geweigerd (reden {r})" => "refused (reason {r})"),
    }
}

/// Antwoord op DISC_UNIQUE_BRANCH, zoals het over de kabel komt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dub {
    /// Niemand in dit bereik.
    None,
    /// Precies één lamp heeft geantwoord.
    One(Uid),
    /// Meerdere lampen tegelijk: het antwoord is verminkt.
    Collision,
}

/// Maakt het speciale antwoord op DISC_UNIQUE_BRANCH (voor tests en nep-lampen).
pub fn encode_dub(uid: Uid) -> Vec<u8> {
    let mut out = vec![0xfe; 7];
    out.push(0xaa);
    let mut sum: u16 = 0;
    for b in uid.bytes() {
        for e in [b | 0xaa, b | 0x55] {
            sum = sum.wrapping_add(e as u16);
            out.push(e);
        }
    }
    let [hi, lo] = sum.to_be_bytes();
    out.extend_from_slice(&[hi | 0xaa, hi | 0x55, lo | 0xaa, lo | 0x55]);
    out
}

/// Leest het antwoord op DISC_UNIQUE_BRANCH. Leeg = niemand; onleesbaar of
/// fout controlegetal = botsing.
pub fn decode_dub(b: &[u8]) -> Dub {
    if b.is_empty() {
        return Dub::None;
    }
    // Voorloop: 0 tot 7 keer 0xFE, dan 0xAA.
    let Some(start) = b.iter().take(8).position(|x| *x == 0xaa) else {
        return Dub::Collision;
    };
    if b[..start].iter().any(|x| *x != 0xfe) {
        return Dub::Collision;
    }
    let e = &b[start + 1..];
    if e.len() < 16 {
        return Dub::Collision;
    }
    let mut uid = [0u8; 6];
    let mut sum: u16 = 0;
    for i in 0..6 {
        uid[i] = e[2 * i] & e[2 * i + 1];
        sum = sum.wrapping_add(e[2 * i] as u16).wrapping_add(e[2 * i + 1] as u16);
    }
    let got = u16::from_be_bytes([e[12] & e[13], e[14] & e[15]]);
    if got != sum {
        return Dub::Collision;
    }
    Dub::One(Uid::from_bytes(&uid))
}

// --- Transport -----------------------------------------------------------------

/// Hoe een RDM-pakket bij de lampen komt.
pub trait Transport {
    /// Stuurt een vraag (bytes met startcode) en geeft het antwoord terug
    /// (ook met startcode), of `None` als er binnen de tijd niets kwam.
    /// `accept` zegt of een binnenkomend antwoord bij deze vraag hoort.
    fn request(
        &mut self,
        packet: &[u8],
        accept: &dyn Fn(&[u8]) -> bool,
    ) -> Result<Option<Vec<u8>>, String>;

    /// Stuurt DISC_UNIQUE_BRANCH en geeft de ruwe bytes die terugkwamen
    /// (leeg = niemand). Alleen nodig als de verbinding zelf zoekt.
    fn discovery(&mut self, _packet: &[u8]) -> Result<Vec<u8>, String> {
        Err(tr(
            "deze verbinding zoekt zelf geen lampen",
            "this connection does not search for fixtures itself",
        )
        .into())
    }

    /// Stuurt een pakket zonder op antwoord te wachten (broadcast).
    fn broadcast(&mut self, packet: &[u8]) -> Result<(), String> {
        self.request(packet, &|_| false).map(|_| ())
    }
}

impl<T: Transport + ?Sized> Transport for Box<T> {
    fn request(
        &mut self,
        packet: &[u8],
        accept: &dyn Fn(&[u8]) -> bool,
    ) -> Result<Option<Vec<u8>>, String> {
        (**self).request(packet, accept)
    }

    fn discovery(&mut self, packet: &[u8]) -> Result<Vec<u8>, String> {
        (**self).discovery(packet)
    }

    fn broadcast(&mut self, packet: &[u8]) -> Result<(), String> {
        (**self).broadcast(packet)
    }
}

/// Een RDM-controller: houdt het transactienummer bij en vertaalt vragen en
/// antwoorden.
pub struct Controller<T: Transport> {
    pub transport: T,
    pub source: Uid,
    transaction: u8,
}

/// Hoe vaak een vraag opnieuw gaat als er niets terugkomt.
const RETRIES: usize = 2;

impl<T: Transport> Controller<T> {
    pub fn new(transport: T, source: Uid) -> Self {
        Self { transport, source, transaction: 0 }
    }

    fn next_request(&mut self, dest: Uid, cc: u8, pid: u16, data: Vec<u8>) -> Request {
        self.transaction = self.transaction.wrapping_add(1);
        Request {
            dest,
            source: self.source,
            transaction: self.transaction,
            command_class: cc,
            pid,
            data,
        }
    }

    /// Eén vraag aan één lamp, met herhalen bij geen antwoord en wachten bij
    /// ACK_TIMER. Een NACK wordt een foutmelding.
    pub fn call(&mut self, dest: Uid, cc: u8, pid: u16, data: &[u8]) -> Result<Vec<u8>, String> {
        let mut waited = Duration::ZERO;
        let mut tries = 0;
        loop {
            let req = self.next_request(dest, cc, pid, data.to_vec());
            let tn = req.transaction;
            let accept = move |b: &[u8]| {
                parse_response(b).is_ok_and(|r| r.source == dest && r.transaction == tn)
            };
            let bytes = req.to_bytes();
            let reply = match self.transport.request(&bytes, &accept)? {
                Some(r) => r,
                None if tries < RETRIES => {
                    tries += 1;
                    continue;
                }
                None => {
                    return Err(tr("de lamp antwoordt niet", "the fixture does not respond").into())
                }
            };
            let r = match parse_response(&reply) {
                Ok(r) => r,
                Err(_) if tries < RETRIES => {
                    tries += 1;
                    continue;
                }
                Err(e) => return Err(e),
            };
            if r.pid != pid || r.command_class != cc + 1 {
                if tries < RETRIES {
                    tries += 1;
                    continue;
                }
                return Err(tr(
                    "de lamp gaf een antwoord op een andere vraag",
                    "the fixture answered a different request",
                )
                .into());
            }
            match r.kind {
                ResponseType::Ack | ResponseType::AckOverflow => return Ok(r.data),
                ResponseType::Nack(reason) => return Err(nack_text(reason)),
                ResponseType::AckTimer(t) => {
                    // Lamp is bezig. Een SET is dan wel aangekomen; een GET
                    // vragen we na de wachttijd opnieuw.
                    if cc == SET {
                        return Ok(Vec::new());
                    }
                    let t = t.clamp(Duration::from_millis(50), Duration::from_secs(2));
                    waited += t;
                    if waited > Duration::from_secs(5) {
                        return Err(tr("de lamp blijft bezig", "the fixture stays busy").into());
                    }
                    std::thread::sleep(t);
                }
            }
        }
    }

    pub fn get(&mut self, dest: Uid, pid: u16, data: &[u8]) -> Result<Vec<u8>, String> {
        self.call(dest, GET, pid, data)
    }

    pub fn set(&mut self, dest: Uid, pid: u16, data: &[u8]) -> Result<(), String> {
        self.call(dest, SET, pid, data).map(|_| ())
    }

    // --- Zoeken ----------------------------------------------------------------

    fn unmute_all(&mut self) -> Result<(), String> {
        let req = self.next_request(Uid::BROADCAST, DISCOVERY, DISC_UN_MUTE, Vec::new());
        self.transport.broadcast(&req.to_bytes())
    }

    fn mute(&mut self, uid: Uid) -> Result<bool, String> {
        for _ in 0..=RETRIES {
            let req = self.next_request(uid, DISCOVERY, DISC_MUTE, Vec::new());
            let tn = req.transaction;
            let accept = move |b: &[u8]| {
                parse_response(b).is_ok_and(|r| r.source == uid && r.transaction == tn)
            };
            if let Some(b) = self.transport.request(&req.to_bytes(), &accept)? {
                if parse_response(&b).is_ok_and(|r| r.pid == DISC_MUTE) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    fn branch(&mut self, lo: Uid, hi: Uid) -> Result<Dub, String> {
        let mut pd = lo.bytes().to_vec();
        pd.extend_from_slice(&hi.bytes());
        let req = self.next_request(Uid::BROADCAST, DISCOVERY, DISC_UNIQUE_BRANCH, pd);
        Ok(decode_dub(&self.transport.discovery(&req.to_bytes())?))
    }

    /// Zoekt alle lampen op deze lijn (binair zoeken). Alleen voor een
    /// verbinding die zelf zoekt (USB); een Art-Net-node zoekt zelf.
    pub fn discover(&mut self) -> Result<Vec<Uid>, String> {
        for _ in 0..3 {
            self.unmute_all()?;
        }
        let mut found = Vec::new();
        // Werklijst in plaats van recursie: geen diepe stapel, en een grens
        // zodat een rare lamp het zoeken nooit eindeloos laat duren.
        let mut todo = vec![(0u64, Uid::MAX.to_u64())];
        let mut steps = 0;
        while let Some((lo, hi)) = todo.pop() {
            steps += 1;
            if steps > 5000 {
                break;
            }
            match self.branch(Uid::from_u64(lo), Uid::from_u64(hi))? {
                Dub::None => {}
                Dub::One(uid) if (lo..=hi).contains(&uid.to_u64()) && !found.contains(&uid) => {
                    if self.mute(uid)? {
                        found.push(uid);
                        // In hetzelfde bereik kunnen er meer zijn.
                        todo.push((lo, hi));
                    } else if lo < hi {
                        let mid = lo + (hi - lo) / 2;
                        todo.push((mid + 1, hi));
                        todo.push((lo, mid));
                    }
                }
                _ if lo < hi => {
                    let mid = lo + (hi - lo) / 2;
                    todo.push((mid + 1, hi));
                    todo.push((lo, mid));
                }
                _ => {}
            }
        }
        found.sort();
        Ok(found)
    }

    // --- Gegevens van een lamp ------------------------------------------------

    /// Leest alles wat Sterklicht laat zien. Wat de lamp niet kent, blijft leeg.
    pub fn read_device(&mut self, uid: Uid) -> Result<DeviceDetails, String> {
        let info = DeviceInfo::parse(&self.get(uid, DEVICE_INFO, &[])?)?;
        let text = |c: &mut Self, pid| c.get(uid, pid, &[]).ok().map(|b| label_text(&b));
        let label = text(self, DEVICE_LABEL);
        let manufacturer = text(self, MANUFACTURER_LABEL);
        let model = text(self, DEVICE_MODEL_DESCRIPTION);
        let software = text(self, SOFTWARE_VERSION_LABEL);
        let mut personalities = Vec::new();
        for i in 1..=info.personality_count.min(32) {
            match self.get(uid, DMX_PERSONALITY_DESCRIPTION, &[i]) {
                Ok(b) if b.len() >= 3 => personalities.push(Personality {
                    index: i,
                    footprint: u16::from_be_bytes([b[1], b[2]]),
                    name: label_text(&b[3..]),
                }),
                _ => {
                    personalities.push(Personality { index: i, footprint: 0, name: String::new() })
                }
            }
        }
        Ok(DeviceDetails { uid, info, label, manufacturer, model, software, personalities })
    }

    pub fn set_start_address(&mut self, uid: Uid, address: u16) -> Result<(), String> {
        if !(1..=512).contains(&address) {
            return Err(
                tr("een DMX-adres gaat van 1 tot 512", "a DMX address goes from 1 to 512").into()
            );
        }
        self.set(uid, DMX_START_ADDRESS, &address.to_be_bytes())
    }

    pub fn set_label(&mut self, uid: Uid, label: &str) -> Result<(), String> {
        let bytes: Vec<u8> = label
            .chars()
            .filter(|c| c.is_ascii() && !c.is_control())
            .map(|c| c as u8)
            .take(32)
            .collect();
        self.set(uid, DEVICE_LABEL, &bytes)
    }

    pub fn set_personality(&mut self, uid: Uid, personality: u8) -> Result<(), String> {
        self.set(uid, DMX_PERSONALITY, &[personality])
    }

    pub fn identify(&mut self, uid: Uid, on: bool) -> Result<(), String> {
        self.set(uid, IDENTIFY_DEVICE, &[on as u8])
    }
}

fn label_text(b: &[u8]) -> String {
    let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).trim().to_string()
}

/// DEVICE_INFO: de vaste gegevens van een lamp.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeviceInfo {
    pub model_id: u16,
    pub category: u16,
    pub software_id: u32,
    /// Aantal DMX-kanalen in de huidige modus.
    pub footprint: u16,
    /// Huidige modus (1 = de eerste).
    pub personality: u8,
    pub personality_count: u8,
    /// DMX-startadres; `None` als de lamp geen kanalen gebruikt.
    pub start_address: Option<u16>,
    pub sub_devices: u16,
    pub sensors: u8,
}

impl DeviceInfo {
    pub fn parse(b: &[u8]) -> Result<Self, String> {
        if b.len() < 19 {
            return Err(tr("DEVICE_INFO is te kort", "DEVICE_INFO is too short").into());
        }
        let u16_at = |i: usize| u16::from_be_bytes([b[i], b[i + 1]]);
        let start = u16_at(14);
        Ok(Self {
            model_id: u16_at(2),
            category: u16_at(4),
            software_id: u32::from_be_bytes([b[6], b[7], b[8], b[9]]),
            footprint: u16_at(10),
            personality: b[12],
            personality_count: b[13],
            start_address: (1..=512).contains(&start).then_some(start),
            sub_devices: u16_at(16),
            sensors: b[18],
        })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut b = vec![0x01, 0x00];
        b.extend_from_slice(&self.model_id.to_be_bytes());
        b.extend_from_slice(&self.category.to_be_bytes());
        b.extend_from_slice(&self.software_id.to_be_bytes());
        b.extend_from_slice(&self.footprint.to_be_bytes());
        b.push(self.personality);
        b.push(self.personality_count);
        b.extend_from_slice(&self.start_address.unwrap_or(0xffff).to_be_bytes());
        b.extend_from_slice(&self.sub_devices.to_be_bytes());
        b.push(self.sensors);
        b
    }
}

/// Een modus (personality) van een lamp.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Personality {
    pub index: u8,
    pub footprint: u16,
    pub name: String,
}

/// Alles wat Sterklicht van een lamp uitleest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeviceDetails {
    pub uid: Uid,
    pub info: DeviceInfo,
    pub label: Option<String>,
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub software: Option<String>,
    pub personalities: Vec<Personality>,
}

/// Korte naam voor een productcategorie (DEVICE_INFO).
pub fn category_name(c: u16) -> &'static str {
    match c >> 8 {
        0x01 => "armatuur",
        0x02 => "armatuuraccessoire",
        0x03 => "projector",
        0x04 => tr("atmosfeer (rook/haze)", "atmospheric (smoke/haze)"),
        0x05 => "dimmer",
        0x06 => "stroom",
        0x07 => "scenisch",
        0x08 => "data (splitter/node)",
        0x09 => "audio-video",
        0x0a => "monitor",
        0x70 => "regelaar",
        0x71 => "test",
        _ => "overig",
    }
}

// --- Nep-lampen (tests en proefopstelling) --------------------------------------

/// Een gesimuleerde RDM-lamp. Gebruikt in tests, en door de nep-node die
/// Sterklicht zonder echte lampen laat proberen.
#[derive(Debug, Clone)]
pub struct FakeDevice {
    pub uid: Uid,
    pub info: DeviceInfo,
    pub label: String,
    pub manufacturer: String,
    pub model: String,
    pub personalities: Vec<(u16, String)>,
    pub identify: bool,
    pub muted: bool,
}

impl FakeDevice {
    pub fn new(uid: Uid, model: &str, start: u16, modes: &[(u16, &str)]) -> Self {
        let personalities: Vec<(u16, String)> =
            modes.iter().map(|(f, n)| (*f, n.to_string())).collect();
        Self {
            uid,
            info: DeviceInfo {
                model_id: 1,
                category: 0x0101,
                software_id: 0x0102_0304,
                footprint: personalities.first().map(|p| p.0).unwrap_or(1),
                personality: 1,
                personality_count: personalities.len() as u8,
                start_address: Some(start),
                sub_devices: 0,
                sensors: 0,
            },
            label: String::new(),
            manufacturer: "Sterklicht".into(),
            model: model.into(),
            personalities,
            identify: false,
            muted: false,
        }
    }

    fn in_range(&self, lo: Uid, hi: Uid) -> bool {
        (lo.to_u64()..=hi.to_u64()).contains(&self.uid.to_u64())
    }

    /// Antwoord op een DISC_UNIQUE_BRANCH, als deze lamp meedoet.
    pub fn dub(&self, req: &Request) -> Option<Vec<u8>> {
        if req.pid != DISC_UNIQUE_BRANCH || self.muted || req.data.len() < 12 {
            return None;
        }
        let (lo, hi) = (Uid::from_bytes(&req.data[0..6]), Uid::from_bytes(&req.data[6..12]));
        self.in_range(lo, hi).then(|| encode_dub(self.uid))
    }

    /// Verwerkt een gewone vraag; geeft het antwoord (met startcode) terug.
    pub fn handle(&mut self, req: &Request) -> Option<Vec<u8>> {
        let to_me = req.dest == self.uid
            || req.dest == Uid::BROADCAST
            || (req.dest.device == 0xffff_ffff && req.dest.manufacturer == self.uid.manufacturer);
        if !to_me {
            return None;
        }
        let reply = |kind: u8, data: Vec<u8>| {
            let mut r = Request {
                dest: req.source,
                source: self.uid,
                transaction: req.transaction,
                command_class: req.command_class + 1,
                pid: req.pid,
                data,
            }
            .to_bytes();
            r[16] = kind;
            // Controlegetal opnieuw na het aanpassen van het antwoordtype.
            let n = r.len() - 2;
            let sum = checksum(&r[..n]);
            r[n..].copy_from_slice(&sum.to_be_bytes());
            r
        };
        let nack = |reason: u16| reply(2, reason.to_be_bytes().to_vec());
        let out = match (req.command_class, req.pid) {
            (DISCOVERY, DISC_MUTE) => {
                self.muted = true;
                reply(0, vec![0, 0])
            }
            (DISCOVERY, DISC_UN_MUTE) => {
                self.muted = false;
                reply(0, vec![0, 0])
            }
            (GET, DEVICE_INFO) => reply(0, self.info.to_bytes()),
            (GET, DEVICE_LABEL) => reply(0, self.label.as_bytes().to_vec()),
            (SET, DEVICE_LABEL) => {
                self.label = label_text(&req.data);
                reply(0, Vec::new())
            }
            (GET, MANUFACTURER_LABEL) => reply(0, self.manufacturer.as_bytes().to_vec()),
            (GET, DEVICE_MODEL_DESCRIPTION) => reply(0, self.model.as_bytes().to_vec()),
            (GET, SOFTWARE_VERSION_LABEL) => reply(0, b"1.2.3".to_vec()),
            (GET, DMX_START_ADDRESS) => {
                reply(0, self.info.start_address.unwrap_or(0xffff).to_be_bytes().to_vec())
            }
            (SET, DMX_START_ADDRESS) if req.data.len() == 2 => {
                let a = u16::from_be_bytes([req.data[0], req.data[1]]);
                if (1..=512).contains(&a) {
                    self.info.start_address = Some(a);
                    reply(0, Vec::new())
                } else {
                    nack(6)
                }
            }
            (GET, DMX_PERSONALITY) => {
                reply(0, vec![self.info.personality, self.info.personality_count])
            }
            (SET, DMX_PERSONALITY) if req.data.len() == 1 => {
                let p = req.data[0];
                match self.personalities.get((p as usize).wrapping_sub(1)) {
                    Some((fp, _)) => {
                        self.info.personality = p;
                        self.info.footprint = *fp;
                        reply(0, Vec::new())
                    }
                    None => nack(6),
                }
            }
            (GET, DMX_PERSONALITY_DESCRIPTION) if req.data.len() == 1 => {
                let p = req.data[0];
                match self.personalities.get((p as usize).wrapping_sub(1)) {
                    Some((fp, name)) => {
                        let mut d = vec![p];
                        d.extend_from_slice(&fp.to_be_bytes());
                        d.extend_from_slice(name.as_bytes());
                        reply(0, d)
                    }
                    None => nack(6),
                }
            }
            (GET, IDENTIFY_DEVICE) => reply(0, vec![self.identify as u8]),
            (SET, IDENTIFY_DEVICE) if req.data.len() == 1 => {
                self.identify = req.data[0] != 0;
                reply(0, Vec::new())
            }
            (GET | SET, _) => nack(0),
            _ => return None,
        };
        // Op broadcast antwoordt een lamp nooit.
        (req.dest == self.uid).then_some(out)
    }
}

/// Leest een vraag terug uit bytes (met startcode). Voor nep-lampen.
pub fn parse_request(b: &[u8]) -> Option<Request> {
    if b.len() < 26 || b[0] != START_CODE || b[1] != SUB_START_CODE {
        return None;
    }
    let len = b[2] as usize;
    if b.len() < len + 2 || checksum(&b[..len]) != u16::from_be_bytes([b[len], b[len + 1]]) {
        return None;
    }
    let pdl = b[23] as usize;
    Some(Request {
        dest: Uid::from_bytes(&b[3..9]),
        source: Uid::from_bytes(&b[9..15]),
        transaction: b[15],
        command_class: b[20],
        pid: u16::from_be_bytes([b[21], b[22]]),
        data: b.get(24..24 + pdl)?.to_vec(),
    })
}

/// Een DMX-lijn met nep-lampen, als [`Transport`] (zoekt ook zelf).
#[derive(Debug, Clone, Default)]
pub struct FakeLine {
    pub devices: Vec<FakeDevice>,
}

impl Transport for FakeLine {
    fn request(
        &mut self,
        packet: &[u8],
        accept: &dyn Fn(&[u8]) -> bool,
    ) -> Result<Option<Vec<u8>>, String> {
        let Some(req) = parse_request(packet) else { return Ok(None) };
        let mut answer = None;
        for d in &mut self.devices {
            if let Some(r) = d.handle(&req) {
                if accept(&r) {
                    answer = Some(r);
                }
            }
        }
        Ok(answer)
    }

    fn discovery(&mut self, packet: &[u8]) -> Result<Vec<u8>, String> {
        let Some(req) = parse_request(packet) else { return Ok(Vec::new()) };
        let answers: Vec<Vec<u8>> = self.devices.iter().filter_map(|d| d.dub(&req)).collect();
        Ok(match answers.len() {
            0 => Vec::new(),
            1 => answers[0].clone(),
            // Twee lampen tegelijk: de bytes lopen door elkaar.
            _ => answers.iter().fold(vec![0u8; 24], |acc, a| {
                acc.iter().zip(a.iter().chain(std::iter::repeat(&0))).map(|(x, y)| x | y).collect()
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src() -> Uid {
        Uid::new(0x7ff0, 1)
    }

    #[test]
    fn uid_als_tekst() {
        let u = Uid::new(0x454e, 0x0001_e240);
        assert_eq!(u.to_string(), "454E:0001E240");
        assert_eq!("454E:0001E240".parse::<Uid>().unwrap(), u);
        assert_eq!(Uid::from_u64(u.to_u64()), u);
        assert!("onzin".parse::<Uid>().is_err());
        assert_eq!(controller_uid().manufacturer, 0x7ff0);
    }

    #[test]
    fn vraag_bytes_kloppen() {
        // GET DMX_START_ADDRESS aan 1234:56789ABC.
        let r = Request {
            dest: Uid::new(0x1234, 0x5678_9abc),
            source: Uid::new(0xcba9, 0x8765_4321),
            transaction: 0,
            command_class: GET,
            pid: DMX_START_ADDRESS,
            data: vec![],
        };
        let b = r.to_bytes();
        assert_eq!(b.len(), 26);
        assert_eq!(&b[0..3], &[0xcc, 0x01, 0x18]);
        assert_eq!(&b[3..9], &[0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc]);
        assert_eq!(&b[20..24], &[0x20, 0x00, 0xf0, 0x00]);
        // Controlegetal = som van alle bytes ervoor.
        let sum: u16 = b[..24].iter().map(|x| *x as u16).sum();
        assert_eq!(u16::from_be_bytes([b[24], b[25]]), sum);
        assert_eq!(parse_request(&b).unwrap(), r);
    }

    #[test]
    fn dub_coderen_en_lezen() {
        let u = Uid::new(0x1234, 0x5678_9abc);
        let e = encode_dub(u);
        assert_eq!(e.len(), 7 + 1 + 12 + 4);
        assert_eq!(decode_dub(&e), Dub::One(u));
        // Zonder voorloop mag ook.
        assert_eq!(decode_dub(&e[7..]), Dub::One(u));
        assert_eq!(decode_dub(&[]), Dub::None);
        let mut bad = e.clone();
        bad[10] ^= 0x01;
        assert_eq!(decode_dub(&bad), Dub::Collision);
        assert_eq!(decode_dub(&[0x12, 0x34]), Dub::Collision);
    }

    fn line() -> FakeLine {
        FakeLine {
            devices: vec![
                FakeDevice::new(
                    Uid::new(0x4d41, 7),
                    "Spot 1",
                    1,
                    &[(16, "Standaard"), (24, "Uitgebreid")],
                ),
                FakeDevice::new(Uid::new(0x4d41, 8), "Spot 2", 17, &[(16, "Standaard")]),
                FakeDevice::new(Uid::new(0x0101, 0xdead_beef), "Par", 100, &[(4, "RGBW")]),
                FakeDevice::new(Uid::new(0x7fff, 0xffff_fff0), "Hazer", 200, &[(2, "2 kanalen")]),
            ],
        }
    }

    #[test]
    fn zoeken_vindt_alle_lampen() {
        let mut c = Controller::new(line(), src());
        let found = c.discover().unwrap();
        assert_eq!(
            found,
            vec![
                Uid::new(0x0101, 0xdead_beef),
                Uid::new(0x4d41, 7),
                Uid::new(0x4d41, 8),
                Uid::new(0x7fff, 0xffff_fff0)
            ]
        );
        // Lege lijn: niets, en snel klaar.
        let mut c = Controller::new(FakeLine::default(), src());
        assert!(c.discover().unwrap().is_empty());
    }

    #[test]
    fn uitlezen_en_instellen() {
        let mut c = Controller::new(line(), src());
        let uid = Uid::new(0x4d41, 7);
        let d = c.read_device(uid).unwrap();
        assert_eq!(d.info.start_address, Some(1));
        assert_eq!(d.info.footprint, 16);
        assert_eq!(d.model.as_deref(), Some("Spot 1"));
        assert_eq!(d.personalities.len(), 2);
        assert_eq!(d.personalities[1].name, "Uitgebreid");
        assert_eq!(d.personalities[1].footprint, 24);

        c.set_start_address(uid, 33).unwrap();
        c.set_personality(uid, 2).unwrap();
        c.set_label(uid, "Spot links").unwrap();
        c.identify(uid, true).unwrap();
        let d = c.read_device(uid).unwrap();
        assert_eq!(d.info.start_address, Some(33));
        assert_eq!((d.info.personality, d.info.footprint), (2, 24));
        assert_eq!(d.label.as_deref(), Some("Spot links"));
        assert!(c.transport.devices[0].identify);

        // Fout adres en onbekende modus: nette melding.
        assert!(c.set_start_address(uid, 600).unwrap_err().contains("1 tot 512"));
        assert!(c.set_personality(uid, 9).unwrap_err().contains("buiten bereik"));
        // Lamp die er niet is.
        assert!(c.read_device(Uid::new(1, 1)).unwrap_err().contains("antwoordt niet"));
    }

    #[test]
    fn antwoord_met_fout_controlegetal() {
        let mut d = FakeDevice::new(Uid::new(1, 2), "X", 1, &[(1, "a")]);
        let req = Request {
            dest: d.uid,
            source: src(),
            transaction: 5,
            command_class: GET,
            pid: DEVICE_INFO,
            data: vec![],
        };
        let mut r = d.handle(&req).unwrap();
        assert_eq!(parse_response(&r).unwrap().transaction, 5);
        // Zonder startcode (Art-Net) kan ook.
        assert_eq!(parse_response(&r[1..]).unwrap().pid, DEVICE_INFO);
        let n = r.len();
        r[n - 1] ^= 1;
        assert!(parse_response(&r).unwrap_err().contains("controlegetal"));
    }

    #[test]
    fn device_info_heen_en_terug() {
        let d = FakeDevice::new(Uid::new(1, 2), "X", 5, &[(12, "a")]);
        assert_eq!(DeviceInfo::parse(&d.info.to_bytes()).unwrap(), d.info);
        let mut none = d.info.clone();
        none.start_address = None;
        assert_eq!(DeviceInfo::parse(&none.to_bytes()).unwrap().start_address, None);
    }
}
