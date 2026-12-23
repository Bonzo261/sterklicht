//! Foto's en GIF's die een effect over de lampen legt.
//!
//! Een beeld wordt bij het inlezen meteen klein gemaakt: lampen en pixels zijn
//! veel grover dan een foto, en zo past alles in het show-bestand. Dat bestand
//! wordt bij elke GO bewaard, dus het moet klein blijven.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;
use sterklicht_lang::tr;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use image::{AnimationDecoder, DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbaImage};
use serde::{Deserialize, Serialize};

/// Langste zijde van een beeld in de show (beeldpunten).
pub const MAX_SIDE: u32 = 64;
/// Meeste beelden van een GIF; een langere GIF krijgt minder beelden per seconde.
pub const MAX_FRAMES: usize = 150;
/// Meeste beelden die uit een bestand gelezen worden.
const MAX_READ: usize = 3000;
/// Grootste bestand om in te lezen.
pub const MAX_FILE: usize = 40 * 1024 * 1024;
/// Hoeveel alle beelden samen in het show-bestand mogen innemen (tekens).
pub const MAX_TOTAL: usize = 4 * 1024 * 1024;
/// Grootste foto (beeldpunten per zijde) en geheugen bij het inlezen.
const MAX_SOURCE_SIDE: u32 = 12_000;
const MAX_ALLOC: u64 = 512 * 1024 * 1024;

/// De beeldpunten: één of meer beelden achter elkaar.
#[derive(Debug, PartialEq)]
pub struct Frames {
    pub width: u32,
    pub height: u32,
    /// Hoe lang elk beeld duurt (ms). Een foto heeft één beeld.
    pub delays: Vec<u16>,
    /// Rood, groen, blauw per punt, per beeld van linksboven naar rechtsonder.
    rgb: Vec<u8>,
    /// Hetzelfde, ingepakt voor het show-bestand (één keer uitgerekend).
    packed: String,
}

/// Een foto of GIF in de show. Kopiëren is goedkoop (Ongedaan maken bewaart
/// kopieën van de hele show).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Stored", into = "Stored")]
pub struct Media {
    pub id: u32,
    pub name: String,
    pub frames: Arc<Frames>,
}

/// Zoals het in het show-bestand staat.
#[derive(Serialize, Deserialize)]
struct Stored {
    id: u32,
    #[serde(default)]
    name: String,
    width: u32,
    height: u32,
    frames: usize,
    data: String,
}

impl From<Media> for Stored {
    fn from(m: Media) -> Self {
        Stored {
            id: m.id,
            name: m.name,
            width: m.frames.width,
            height: m.frames.height,
            frames: m.frames.delays.len(),
            data: m.frames.packed.clone(),
        }
    }
}

impl TryFrom<Stored> for Media {
    type Error = String;
    fn try_from(s: Stored) -> Result<Self, String> {
        let bad = || tr!("beeld \"{}\" is beschadigd" => "image \"{}\" is damaged", s.name);
        if !(1..=MAX_SIDE).contains(&s.width)
            || !(1..=MAX_SIDE).contains(&s.height)
            || !(1..=MAX_FRAMES).contains(&s.frames)
        {
            return Err(bad());
        }
        let want = s.frames * 2 + s.frames * (s.width * s.height * 3) as usize;
        let zipped = BASE64.decode(&s.data).map_err(|_| bad())?;
        let mut raw = Vec::with_capacity(want);
        flate2::read::ZlibDecoder::new(&zipped[..])
            .take(want as u64 + 1)
            .read_to_end(&mut raw)
            .map_err(|_| bad())?;
        if raw.len() != want {
            return Err(bad());
        }
        let rgb = raw.split_off(s.frames * 2);
        let delays = raw.chunks(2).map(|b| u16::from_le_bytes([b[0], b[1]]).max(1)).collect();
        let frames = Frames { width: s.width, height: s.height, delays, rgb, packed: s.data };
        Ok(Media { id: s.id, name: s.name, frames: Arc::new(frames) })
    }
}

impl Frames {
    fn new(width: u32, height: u32, delays: Vec<u16>, rgb: Vec<u8>) -> Frames {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        let head: Vec<u8> = delays.iter().flat_map(|d| d.to_le_bytes()).collect();
        // Schrijven naar geheugen mislukt niet.
        let _ = z.write_all(&head).and_then(|_| z.write_all(&rgb));
        let packed = BASE64.encode(z.finish().unwrap_or_default());
        Frames { width, height, delays, rgb, packed }
    }

    /// Hoe lang één keer afspelen duurt (seconden).
    pub fn seconds(&self) -> f64 {
        self.delays.iter().map(|d| *d as f64).sum::<f64>() / 1000.0
    }

    /// Hoeveel ruimte het beeld in het show-bestand inneemt.
    pub fn size(&self) -> usize {
        self.packed.len()
    }

    /// Welk beeld er op plek `p` (0..1) van het afspelen te zien is.
    pub fn at(&self, p: f64) -> usize {
        let mut t = p.rem_euclid(1.0) * self.seconds() * 1000.0;
        for (i, d) in self.delays.iter().enumerate() {
            t -= *d as f64;
            if t < 0.0 {
                return i;
            }
        }
        self.delays.len() - 1
    }

    fn dot(&self, frame: usize, x: u32, y: u32) -> [f64; 3] {
        let i = (frame * (self.width * self.height) as usize + (y * self.width + x) as usize) * 3;
        [self.rgb[i] as f64, self.rgb[i + 1] as f64, self.rgb[i + 2] as f64]
    }

    /// Kleur (0..=1) rond een plek: `u` van links naar rechts en `v` van boven
    /// naar beneden (0..1), gemiddeld over een vakje van `du` bij `dv`. Met
    /// `wrap` sluit de rechterkant van het beeld aan op de linkerkant, enzovoort.
    pub fn color(
        &self,
        frame: usize,
        (u, v): (f64, f64),
        (du, dv): (f64, f64),
        wrap: bool,
    ) -> [f64; 3] {
        let (w, h) = (self.width as f64, self.height as f64);
        let steps = |d: f64, n: f64| (d * n).ceil().clamp(1.0, 16.0) as u32;
        let (nx, ny) = (steps(du, w), steps(dv, h));
        let index = |i: f64, n: u32| {
            let i = i as i64;
            (if wrap { i.rem_euclid(n as i64) } else { i.clamp(0, n as i64 - 1) }) as u32
        };
        let mut sum = [0.0; 3];
        for iy in 0..ny {
            let y = (v + dv * ((iy as f64 + 0.5) / ny as f64 - 0.5)) * h - 0.5;
            let (y0, fy) = (y.floor(), y - y.floor());
            for ix in 0..nx {
                let x = (u + du * ((ix as f64 + 0.5) / nx as f64 - 0.5)) * w - 0.5;
                let (x0, fx) = (x.floor(), x - x.floor());
                for (yy, wy) in [(y0, 1.0 - fy), (y0 + 1.0, fy)] {
                    for (xx, wx) in [(x0, 1.0 - fx), (x0 + 1.0, fx)] {
                        let c = self.dot(frame, index(xx, self.width), index(yy, self.height));
                        for (s, c) in sum.iter_mut().zip(c) {
                            *s += c * wx * wy;
                        }
                    }
                }
            }
        }
        sum.map(|s| (s / (nx * ny) as f64 / 255.0).clamp(0.0, 1.0))
    }

    /// Het eerste beeld als PNG, voor de knop op het scherm.
    pub fn png(&self) -> Vec<u8> {
        let len = (self.width * self.height * 3) as usize;
        let mut out = Cursor::new(Vec::new());
        let _ = image::write_buffer_with_format(
            &mut out,
            &self.rgb[..len],
            self.width,
            self.height,
            image::ExtendedColorType::Rgb8,
            ImageFormat::Png,
        );
        out.into_inner()
    }
}

/// Een beeld verkleinen tot in de show; doorzichtig wordt zwart.
fn shrink(img: &RgbaImage) -> (u32, u32, Vec<u8>) {
    let (w, h) = img.dimensions();
    let k = (MAX_SIDE as f64 / w.max(h) as f64).min(1.0);
    let side = |n: u32| ((n as f64 * k).round() as u32).clamp(1, MAX_SIDE);
    let mut img = img.clone();
    for p in img.pixels_mut() {
        let a = p[3] as u32;
        for c in &mut p.0[..3] {
            *c = (*c as u32 * a / 255) as u8;
        }
    }
    let small = if k < 1.0 { image::imageops::thumbnail(&img, side(w), side(h)) } else { img };
    let rgb = small.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect();
    (small.width(), small.height(), rgb)
}

/// Leest een foto (JPG, PNG, WebP, BMP) of een bewegend beeld (GIF, WebP).
pub fn decode(bytes: &[u8]) -> Result<Frames, String> {
    if bytes.len() > MAX_FILE {
        return Err(
            tr!("het bestand is te groot (hooguit {} MB)" => "the file is too large (at most {} MB)", MAX_FILE / 1024 / 1024),
        );
    }
    let fail = |e: image::ImageError| match e {
        image::ImageError::Limits(_) => tr(
            "de foto is te groot; maak hem eerst kleiner",
            "the photo is too large; make it smaller first",
        )
        .to_string(),
        _ => tr(
            "dit bestand is niet te lezen als foto of GIF",
            "this file cannot be read as a photo or GIF",
        )
        .to_string(),
    };
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SOURCE_SIDE);
    limits.max_image_height = Some(MAX_SOURCE_SIDE);
    limits.max_alloc = Some(MAX_ALLOC);
    let format = image::guess_format(bytes).map_err(|_| {
        tr(
            "kies een foto (JPG, PNG, WebP of BMP) of een GIF",
            "choose a photo (JPG, PNG, WebP or BMP) or a GIF",
        )
        .to_string()
    })?;

    let animation = match format {
        ImageFormat::Gif => {
            let mut d = image::codecs::gif::GifDecoder::new(Cursor::new(bytes)).map_err(fail)?;
            d.set_limits(limits.clone()).map_err(fail)?;
            Some(d.into_frames())
        }
        ImageFormat::WebP => {
            let mut d = image::codecs::webp::WebPDecoder::new(Cursor::new(bytes)).map_err(fail)?;
            d.set_limits(limits.clone()).map_err(fail)?;
            d.has_animation().then(|| d.into_frames())
        }
        _ => None,
    };
    if let Some(frames) = animation {
        let mut size = (0, 0);
        let mut list: Vec<(f64, Vec<u8>)> = Vec::new();
        for f in frames.take(MAX_READ) {
            // Een GIF met een beschadigd einde: gebruik wat er wel te lezen is.
            let Ok(f) = f else { break };
            let (num, den) = f.delay().numer_denom_ms();
            let ms = num as f64 / den.max(1) as f64;
            // Net als browsers: heel korte tijden betekenen "gewoon" 10 per seconde.
            let ms = if ms < 11.0 { 100.0 } else { ms.min(60_000.0) };
            let (w, h, rgb) = shrink(f.buffer());
            size = (w, h);
            list.push((ms, rgb));
        }
        if list.is_empty() {
            return Err(tr(
                "dit bestand is niet te lezen als foto of GIF",
                "this file cannot be read as a photo or GIF",
            )
            .into());
        }
        let (delays, rgb) = thin(list);
        return Ok(Frames::new(size.0, size.1, delays, rgb));
    }

    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(fail)?;
    // Foto's van een telefoon staan vaak op hun kant, met een aantekening.
    let turn = decoder.orientation().ok();
    let mut img = DynamicImage::from_decoder(decoder).map_err(fail)?;
    if let Some(t) = turn {
        img.apply_orientation(t);
    }
    let (w, h, rgb) = shrink(&img.into_rgba8());
    Ok(Frames::new(w, h, vec![1000], rgb))
}

/// Hooguit [`MAX_FRAMES`] beelden, gelijk over de tijd verdeeld; de totale
/// duur blijft gelijk.
fn thin(list: Vec<(f64, Vec<u8>)>) -> (Vec<u16>, Vec<u8>) {
    let whole = |ms: f64| ms.round().clamp(1.0, u16::MAX as f64) as u16;
    if list.len() <= MAX_FRAMES {
        let delays = list.iter().map(|(d, _)| whole(*d)).collect();
        return (delays, list.into_iter().flat_map(|(_, p)| p).collect());
    }
    let total: f64 = list.iter().map(|(d, _)| d).sum();
    let step = total / MAX_FRAMES as f64;
    let (mut i, mut end) = (0, list[0].0);
    let mut rgb = Vec::new();
    for k in 0..MAX_FRAMES {
        let t = (k as f64 + 0.5) * step;
        while t >= end && i + 1 < list.len() {
            i += 1;
            end += list[i].0;
        }
        rgb.extend_from_slice(&list[i].1);
    }
    (vec![whole(step); MAX_FRAMES], rgb)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use image::{codecs::gif::GifEncoder, Delay, Frame, Rgba};

    /// Links rood, rechts blauw.
    pub fn half_half() -> Frames {
        let rgb = (0..8 * 4).flat_map(|i| if i % 8 < 4 { [255, 0, 0] } else { [0, 0, 255] });
        Frames::new(8, 4, vec![1000], rgb.collect())
    }

    fn encode(img: &RgbaImage, format: ImageFormat) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        img.write_to(&mut out, format).unwrap();
        out.into_inner()
    }

    fn gif(frames: u32, ms: u32) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut e = GifEncoder::new(&mut out);
            for i in 0..frames {
                let c = if i % 2 == 0 { Rgba([255, 0, 0, 255]) } else { Rgba([0, 255, 0, 255]) };
                let img = RgbaImage::from_pixel(20, 10, c);
                let delay = Delay::from_numer_denom_ms(ms, 1);
                e.encode_frame(Frame::from_parts(img, 0, 0, delay)).unwrap();
            }
        }
        out
    }

    #[test]
    fn foto_wordt_klein_en_houdt_zijn_kleuren() {
        let img = RgbaImage::from_fn(400, 200, |x, _| {
            if x < 200 {
                Rgba([255, 0, 0, 255])
            } else {
                Rgba([0, 0, 255, 0]) // doorzichtig: zwart
            }
        });
        let f = decode(&encode(&img, ImageFormat::Png)).unwrap();
        assert_eq!((f.width, f.height, f.delays.len()), (64, 32, 1));
        assert_eq!(f.color(0, (0.25, 0.5), (0.2, 0.2), false), [1.0, 0.0, 0.0]);
        assert_eq!(f.color(0, (0.75, 0.5), (0.2, 0.2), false), [0.0, 0.0, 0.0]);
        assert!(decode(b"geen beeld").is_err());
        assert!(decode(b"GIF89a en dan onzin").is_err());
        assert!(decode(&f.png()).is_ok());
    }

    #[test]
    fn gif_speelt_op_zijn_eigen_tijd() {
        let f = decode(&gif(4, 250)).unwrap();
        assert_eq!(f.delays, [250; 4]);
        assert_eq!(f.seconds(), 1.0);
        assert_eq!([f.at(0.0), f.at(0.3), f.at(0.99), f.at(1.3)], [0, 1, 3, 1]);
        assert!(f.color(1, (0.5, 0.5), (0.1, 0.1), false)[1] > 0.9);
        // Een lange GIF: minder beelden, zelfde duur.
        let f = decode(&gif(400, 50)).unwrap();
        assert_eq!(f.delays.len(), MAX_FRAMES);
        assert!((f.seconds() - 20.0).abs() < 0.2, "{}", f.seconds());
    }

    #[test]
    fn aan_de_rand_loopt_het_beeld_door_of_niet() {
        let f = half_half();
        let edge = |wrap| f.color(0, (1.0, 0.5), (0.02, 0.02), wrap);
        assert_eq!(edge(false), [0.0, 0.0, 1.0]);
        let e = edge(true);
        assert!((e[0] - 0.5).abs() < 0.01 && (e[2] - 0.5).abs() < 0.01, "{e:?}");
    }

    #[test]
    fn bewaren_en_teruglezen() {
        let m =
            Media { id: 3, name: "Zee".into(), frames: Arc::new(decode(&gif(3, 100)).unwrap()) };
        let text = serde_json::to_string(&m).unwrap();
        assert_eq!(serde_json::from_str::<Media>(&text).unwrap(), m);
        // Beschadigd of met een verkeerde maat: een nette fout, geen crash.
        assert!(
            serde_json::from_str::<Media>(&text.replace("\"frames\":3", "\"frames\":4")).is_err()
        );
        assert!(
            serde_json::from_str::<Media>(&text.replace("\"width\":20", "\"width\":0")).is_err()
        );
    }
}
