//! Video's die een effect over de lampen legt.
//!
//! Een video is te groot voor het show-bestand: dat wordt bij elke GO bewaard.
//! De beelden staan daarom, klein gemaakt, in een eigen bestand in de map
//! `videos` naast de show. In de show staat alleen het kenmerk: de
//! vingerafdruk (SHA-256) van dat bestand. Bij **Downloaden** gaat de video wel
//! mee in het show-bestand, zodat de show op een andere computer compleet is.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use sterklicht_lang::tr;

use sha2::{Digest, Sha256};

use crate::media::MAX_SIDE;

/// Beelden per seconde: elke video wordt hiernaar omgezet.
pub const FPS: u32 = 25;
/// Langste video (seconden); van een langere wordt het begin gebruikt.
pub const MAX_SECONDS: u32 = 600;
pub const MAX_FRAMES: usize = (FPS * MAX_SECONDS) as usize;
/// Hoeveel alle video's van een show samen mogen innemen (bytes).
pub const MAX_TOTAL: usize = 80 * 1024 * 1024;

const MAGIC: &[u8; 4] = b"SLV1";
/// Kenteken, breedte, hoogte en aantal beelden; daarna per beeld de lengte.
const HEAD: usize = 4 + 2 + 2 + 4;

/// De beelden, elk apart ingepakt zodat elk beeld snel te vinden is.
#[derive(Debug)]
struct Blob {
    bytes: Vec<u8>,
    /// Waar elk beeld begint, en als laatste waar het bestand eindigt.
    starts: Vec<usize>,
}

/// Een video. Kan (nog) leeg zijn als het bestand op deze computer ontbreekt.
#[derive(Debug)]
pub struct Clip {
    pub hash: String,
    pub width: u32,
    pub height: u32,
    pub count: usize,
    blob: OnceLock<Blob>,
}

impl PartialEq for Clip {
    fn eq(&self, other: &Self) -> bool {
        self.hash == other.hash
    }
}

#[derive(Default)]
struct Store {
    dir: Option<PathBuf>,
    /// Alle video's in gebruik: elke kopie van de show deelt dezelfde beelden.
    clips: HashMap<String, Weak<Clip>>,
}

fn store() -> MutexGuard<'static, Store> {
    static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
    STORE.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner)
}

/// De map voor videobestanden; zonder map blijven ze alleen in het geheugen.
pub fn set_dir(dir: PathBuf) {
    // Half ingelezen bestanden van een vorige keer.
    for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        if f.path().extension().is_some_and(|e| e == "tmp") {
            let _ = std::fs::remove_file(f.path());
        }
    }
    store().dir = Some(dir);
}

/// Een plek voor een tijdelijk bestand, op de schijf waar de video's komen.
pub fn temp_file() -> std::io::Result<PathBuf> {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = store().dir.clone().unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&dir)?;
    let n = N.fetch_add(1, Ordering::Relaxed);
    Ok(dir.join(format!("inlezen-{}-{n}.tmp", std::process::id())))
}

fn file(dir: &Path, hash: &str) -> PathBuf {
    dir.join(format!("{hash}.slvideo"))
}

fn damaged() -> String {
    tr("de video is beschadigd", "the video is damaged").into()
}

fn fingerprint(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Het verschil met het punt links ervan pakt een kwart kleiner in.
fn differ(rgb: &[u8], width: u32) -> Vec<u8> {
    let row = width as usize * 3;
    let left = |i: usize| if i % row < 3 { 0 } else { rgb[i - 3] };
    (0..rgb.len()).map(|i| rgb[i].wrapping_sub(left(i))).collect()
}

fn undiffer(d: &mut [u8], width: u32) {
    let row = width as usize * 3;
    for i in 0..d.len() {
        if i % row >= 3 {
            d[i] = d[i].wrapping_add(d[i - 3]);
        }
    }
}

/// Zet een video in elkaar, beeld voor beeld.
pub struct Builder {
    width: u32,
    height: u32,
    lengths: Vec<u32>,
    data: Vec<u8>,
}

impl Builder {
    pub fn new(width: u32, height: u32) -> Result<Builder, String> {
        if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
            return Err(damaged());
        }
        Ok(Builder { width, height, lengths: Vec::new(), data: Vec::new() })
    }

    pub fn full(&self) -> bool {
        self.lengths.len() >= MAX_FRAMES
    }

    /// Eén beeld: rood, groen, blauw per punt.
    pub fn push(&mut self, rgb: &[u8]) -> Result<(), String> {
        if rgb.len() != (self.width * self.height * 3) as usize || self.full() {
            return Err(damaged());
        }
        let from = self.data.len();
        let mut z = flate2::write::ZlibEncoder::new(&mut self.data, Default::default());
        // Schrijven naar geheugen mislukt niet.
        let _ = z.write_all(&differ(rgb, self.width)).and_then(|_| z.finish().map(|_| ()));
        self.lengths.push((self.data.len() - from) as u32);
        if self.data.len() > MAX_TOTAL {
            return Err(too_big());
        }
        Ok(())
    }

    /// Klaar: bewaart het videobestand.
    pub fn finish(self) -> Result<Arc<Clip>, String> {
        let mut bytes = MAGIC.to_vec();
        bytes.extend((self.width as u16).to_le_bytes());
        bytes.extend((self.height as u16).to_le_bytes());
        bytes.extend((self.lengths.len() as u32).to_le_bytes());
        bytes.extend(self.lengths.iter().flat_map(|l| l.to_le_bytes()));
        bytes.extend(self.data);
        add(bytes)
    }
}

pub fn too_big() -> String {
    tr!(
        "de video's in de show worden samen te groot (hooguit {} MB, ongeveer tien minuten); neem een kortere video of haal er eerst een weg" => "the videos in the show together become too large (at most {} MB, about ten minutes); use a shorter video or remove one first",
        MAX_TOTAL / 1024 / 1024
    )
}

/// Maat en aantal beelden, en waar elk beeld staat.
fn parse(bytes: Vec<u8>) -> Option<(u32, u32, Blob)> {
    if bytes.len() < HEAD || &bytes[..4] != MAGIC {
        return None;
    }
    let u16_at = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]) as u32;
    let u32_at = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap_or_default());
    let (w, h, n) = (u16_at(4), u16_at(6), u32_at(8) as usize);
    if !(1..=MAX_SIDE).contains(&w)
        || !(1..=MAX_SIDE).contains(&h)
        || !(1..=MAX_FRAMES).contains(&n)
    {
        return None;
    }
    let mut at = HEAD + n * 4;
    if bytes.len() < at {
        return None;
    }
    let mut starts = Vec::with_capacity(n + 1);
    for i in 0..n {
        starts.push(at);
        at = at.checked_add(u32_at(HEAD + i * 4) as usize)?;
    }
    starts.push(at);
    (at == bytes.len()).then_some((w, h, Blob { bytes, starts }))
}

/// Neemt een videobestand op (van deze computer, uit een show of van de
/// reservecomputer) en bewaart het in de map.
pub fn add(bytes: Vec<u8>) -> Result<Arc<Clip>, String> {
    let hash = fingerprint(&bytes);
    let (width, height, blob) = parse(bytes).ok_or_else(damaged)?;
    let dir = store().dir.clone();
    if let Some(dir) = dir {
        let path = file(&dir, &hash);
        if !path.exists() {
            let tmp = temp_file().and_then(|tmp| {
                crate::file::write_synced(&tmp, &blob.bytes)?;
                std::fs::rename(&tmp, &path)
            });
            tmp.map_err(|e| tr!("de video kan niet worden bewaard: {e}" => "the video cannot be saved: {e}"))?;
            crate::file::sync_dir(&path);
        }
    }
    let clip = get(&hash, width, height, blob.starts.len() - 1);
    // Was hij er al, dan zijn het dezelfde beelden.
    let _ = clip.blob.set(blob);
    Ok(clip)
}

/// De video met dit kenmerk: uit het geheugen, anders uit de map, en anders
/// een lege die zich vult zodra [`add`] het bestand krijgt.
pub fn find(hash: &str, width: u32, height: u32, count: usize) -> Result<Arc<Clip>, String> {
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(damaged());
    }
    let clip = get(hash, width, height, count);
    let dir = store().dir.clone().filter(|_| clip.missing());
    if let Some(dir) = dir {
        if let Ok(bytes) = std::fs::read(file(&dir, hash)) {
            let ok = fingerprint(&bytes) == hash;
            match parse(bytes).filter(|(w, h, b)| {
                ok && (*w, *h, b.starts.len() - 1) == (clip.width, clip.height, clip.count)
            }) {
                Some((_, _, blob)) => drop(clip.blob.set(blob)),
                None => log::warn!("Videobestand {hash} is beschadigd"),
            }
        }
    }
    Ok(clip)
}

fn get(hash: &str, width: u32, height: u32, count: usize) -> Arc<Clip> {
    let mut s = store();
    s.clips.retain(|_, c| c.strong_count() > 0);
    // Zelfde kenmerk maar een andere maat: dan klopt de show niet, en wint
    // het bestand zelf niet van wat er al is.
    if let Some(c) = s.clips.get(hash).and_then(Weak::upgrade) {
        if (c.width, c.height, c.count) == (width, height, count) {
            return c;
        }
    }
    let c = Arc::new(Clip { hash: hash.into(), width, height, count, blob: OnceLock::new() });
    s.clips.insert(hash.into(), Arc::downgrade(&c));
    c
}

impl Clip {
    /// Ontbreekt het bestand op deze computer?
    pub fn missing(&self) -> bool {
        self.blob.get().is_none()
    }

    /// Het hele bestand, om door te geven.
    pub fn bytes(&self) -> Option<&[u8]> {
        self.blob.get().map(|b| &b.bytes[..])
    }

    /// Eén beeld: rood, groen, blauw per punt.
    pub fn frame(&self, i: usize) -> Option<Vec<u8>> {
        let blob = self.blob.get()?;
        let zipped = &blob.bytes[*blob.starts.get(i)?..*blob.starts.get(i + 1)?];
        let want = (self.width * self.height * 3) as usize;
        let mut rgb = Vec::with_capacity(want);
        flate2::read::ZlibDecoder::new(zipped)
            .take(want as u64 + 1)
            .read_to_end(&mut rgb)
            .ok()
            .filter(|n| *n == want)?;
        undiffer(&mut rgb, self.width);
        Some(rgb)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Eerst rood, dan steeds blauwer; `tag` maakt elke testvideo anders.
    pub fn clip_bytes(frames: usize, tag: u8) -> Vec<u8> {
        let mut b = Builder::new(8, 4).unwrap();
        for i in 0..frames {
            let k = (i * 255 / frames.max(2)) as u8;
            b.push(&[255 - k, tag, k].repeat(32)).unwrap();
        }
        b.finish().unwrap().bytes().unwrap().to_vec()
    }

    #[test]
    fn beelden_komen_precies_terug() {
        let img = |i: u32| -> Vec<u8> {
            (0..16 * 9 * 3).map(|n| (n * 7 + i * 31 + n * n * i) as u8).collect()
        };
        let mut b = Builder::new(16, 9).unwrap();
        (0..5).for_each(|i| b.push(&img(i)).unwrap());
        assert!(b.push(&[0; 5]).is_err());
        let c = b.finish().unwrap();
        assert_eq!(c.count, 5);
        for i in 0..5 {
            assert_eq!(c.frame(i as usize).unwrap(), img(i));
        }
        assert!(c.frame(5).is_none());
    }

    #[test]
    fn beschadigd_bestand_geeft_een_fout() {
        let good = clip_bytes(4, 1);
        assert!(add(good[..good.len() - 1].to_vec()).is_err());
        assert!(add(good[..20].to_vec()).is_err());
        assert!(add(b"onzin".to_vec()).is_err());
        let mut long = good.clone();
        long[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(add(long).is_err());
        assert!(find("../../etc/passwd", 8, 4, 4).is_err());
        assert!(Builder::new(0, 4).is_err() && Builder::new(8, 5000).is_err());
    }

    #[test]
    fn ontbrekende_video_vult_zich_later() {
        let bytes = clip_bytes(3, 2);
        let hash = fingerprint(&bytes);
        let c = find(&hash, 8, 4, 3).unwrap();
        assert!(c.missing() && c.frame(0).is_none());
        add(bytes).unwrap();
        assert_eq!(c.frame(0).unwrap()[..3], [255, 2, 0]);
    }
}
