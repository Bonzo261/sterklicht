//! Knopbeelden voor de Stream Deck: tekst op een gekleurde achtergrond.
//!
//! Sterklicht tekent elk beeld zelf (geen plaatjes nodig). Een knop heeft een
//! titel (groot, tot 3 regels) en eventueel een onderschrift (klein, 1 regel),
//! bijvoorbeeld "GO" met daaronder de volgende cue. De letter is Inter Bold
//! (SIL Open Font License, zie `fonts/OFL.txt`).

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use image::{Rgb, RgbImage};

static FONT_DATA: &[u8] = include_bytes!("../fonts/Inter-Bold.otf");

/// Wat er op één knop staat.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeyFace {
    pub title: String,
    pub sub: String,
    pub bg: [u8; 3],
    pub fg: [u8; 3],
    /// Gekleurde rand (bijv. geel = deze knop is "aan").
    pub border: Option<[u8; 3]>,
}

impl KeyFace {
    /// Een zwarte knop zonder tekst.
    pub fn blank() -> Self {
        Self { fg: [255, 255, 255], ..Default::default() }
    }
}

fn font() -> FontRef<'static> {
    FontRef::try_from_slice(FONT_DATA).expect("ingebouwde letter is leesbaar")
}

/// Breedte van een regel tekst in pixels.
fn width(font: &FontRef<'_>, scale: PxScale, text: &str) -> f32 {
    let f = font.as_scaled(scale);
    let mut w = 0.0;
    let mut prev = None;
    for c in text.chars() {
        let id = f.glyph_id(c);
        if let Some(p) = prev {
            w += f.kern(p, id);
        }
        w += f.h_advance(id);
        prev = Some(id);
    }
    w
}

/// Verdeelt tekst over regels die binnen `max` pixels passen. Een `\n` in de
/// tekst begint altijd een nieuwe regel. Een woord dat te lang is, blijft heel
/// (dan past deze lettergrootte niet).
fn wrap(font: &FontRef<'_>, scale: PxScale, text: &str, max: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for part in text.split('\n') {
        let mut line = String::new();
        for word in part.split_whitespace() {
            let candidate =
                if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if line.is_empty() || width(font, scale, &candidate) <= max {
                line = candidate;
            } else {
                lines.push(std::mem::take(&mut line));
                line = word.to_string();
            }
        }
        lines.push(line);
    }
    while lines.len() > 1 && lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines
}

/// Kiest de grootste lettergrootte waarbij de titel in `max_lines` regels past.
fn fit(
    font: &FontRef<'_>,
    text: &str,
    max_w: f32,
    max_h: f32,
    max_lines: usize,
    sizes: &[f32],
) -> (PxScale, Vec<String>) {
    for &px in sizes {
        let scale = PxScale::from(px);
        let lines = wrap(font, scale, text, max_w);
        let fits_w = lines.iter().all(|l| width(font, scale, l) <= max_w);
        let h = lines.len() as f32 * px * 1.1;
        if lines.len() <= max_lines && fits_w && h <= max_h {
            return (scale, lines);
        }
    }
    // Past nergens: kleinste maat, afgekapt.
    let px = *sizes.last().unwrap_or(&10.0);
    let scale = PxScale::from(px);
    let mut lines = wrap(font, scale, text, max_w);
    lines.truncate(max_lines);
    for l in &mut lines {
        while !l.is_empty() && width(font, scale, l) > max_w {
            l.pop();
        }
    }
    (scale, lines)
}

fn blend(img: &mut RgbImage, x: i32, y: i32, color: [u8; 3], alpha: f32) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let a = alpha.clamp(0.0, 1.0);
    let p = img.get_pixel_mut(x as u32, y as u32);
    for (c, new) in p.0.iter_mut().zip(color) {
        *c = (*c as f32 * (1.0 - a) + new as f32 * a).round() as u8;
    }
}

/// Tekent één regel, horizontaal gecentreerd, met de basislijn op `baseline`.
fn draw_line(
    img: &mut RgbImage,
    font: &FontRef<'_>,
    scale: PxScale,
    text: &str,
    baseline: f32,
    color: [u8; 3],
) {
    let f = font.as_scaled(scale);
    let mut x = (img.width() as f32 - width(font, scale, text)) / 2.0;
    let mut prev = None;
    for c in text.chars() {
        let id = f.glyph_id(c);
        if let Some(p) = prev {
            x += f.kern(p, id);
        }
        let glyph = id.with_scale_and_position(scale, ab_glyph::point(x, baseline));
        if let Some(outline) = font.outline_glyph(glyph) {
            let b = outline.px_bounds();
            outline.draw(|gx, gy, cov| {
                blend(img, b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32, color, cov);
            });
        }
        x += f.h_advance(id);
        prev = Some(id);
    }
}

/// Tekent een knopbeeld van `size` x `size` pixels.
pub fn render(face: &KeyFace, size: u32) -> RgbImage {
    let mut img = RgbImage::from_pixel(size, size, Rgb(face.bg));
    let s = size as f32 / 72.0;
    if let Some(c) = face.border {
        let t = (4.0 * s).round().max(2.0) as u32;
        for y in 0..size {
            for x in 0..size {
                if x < t || y < t || x >= size - t || y >= size - t {
                    img.put_pixel(x, y, Rgb(c));
                }
            }
        }
    }
    let font = font();
    let pad = 6.0 * s;
    let max_w = size as f32 - 2.0 * pad;
    let sub_px = 12.0 * s;
    let has_sub = !face.sub.trim().is_empty();
    let sub_h = if has_sub { sub_px * 1.25 } else { 0.0 };
    let title_sizes: Vec<f32> =
        [24.0, 21.0, 18.0, 16.0, 14.0, 12.0, 11.0].iter().map(|p| p * s).collect();
    let (scale, lines) =
        fit(&font, face.title.trim(), max_w, size as f32 - 2.0 * pad - sub_h, 3, &title_sizes);
    let line_h = scale.y * 1.1;
    let block = lines.len() as f32 * line_h + sub_h;
    let top = (size as f32 - block) / 2.0;
    let ascent = font.as_scaled(scale).ascent();
    // Hoofdletters staan optisch iets te hoog: kleine correctie omlaag.
    let nudge = scale.y * 0.06;
    for (i, l) in lines.iter().enumerate() {
        let baseline = top + i as f32 * line_h + ascent * 0.92 + nudge;
        draw_line(&mut img, &font, scale, l, baseline, face.fg);
    }
    if has_sub {
        let sub_scale = PxScale::from(sub_px);
        let (_, sub_lines) =
            fit(&font, face.sub.trim(), max_w, sub_h, 1, &[sub_px, 11.0 * s, 10.0 * s]);
        let sub_ascent = font.as_scaled(sub_scale).ascent();
        let baseline = top + lines.len() as f32 * line_h + sub_ascent * 0.95 + 2.0 * s;
        if let Some(l) = sub_lines.first() {
            draw_line(&mut img, &font, sub_scale, l, baseline, face.fg);
        }
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(title: &str) -> KeyFace {
        KeyFace { title: title.into(), bg: [0, 0, 0], fg: [255, 255, 255], ..Default::default() }
    }

    /// Aantal pixels waar tekst staat (niet de achtergrond).
    fn ink(img: &RgbImage, bg: [u8; 3]) -> usize {
        img.pixels().filter(|p| p.0 != bg).count()
    }

    #[test]
    fn beeld_heeft_de_juiste_maat_en_achtergrond() {
        let f = KeyFace { bg: [26, 44, 103], ..KeyFace::blank() };
        let img = render(&f, 72);
        assert_eq!(img.dimensions(), (72, 72));
        assert_eq!(img.get_pixel(0, 0).0, [26, 44, 103]);
        assert_eq!(ink(&img, [26, 44, 103]), 0, "lege knop heeft geen tekst");
    }

    #[test]
    fn tekst_komt_op_het_beeld_en_blijft_binnen_de_rand() {
        let img = render(&face("GO"), 72);
        assert!(ink(&img, [0, 0, 0]) > 50);
        for x in 0..72 {
            assert_eq!(img.get_pixel(x, 0).0, [0, 0, 0]);
            assert_eq!(img.get_pixel(x, 71).0, [0, 0, 0]);
        }
    }

    #[test]
    fn lange_tekst_gaat_over_meerdere_regels() {
        let font = font();
        let (scale, lines) = fit(&font, "Effecten stoppen nu", 60.0, 60.0, 3, &[24.0, 18.0, 12.0]);
        assert!(lines.len() >= 2, "{lines:?}");
        for l in &lines {
            assert!(width(&font, scale, l) <= 60.0, "{l} past niet");
        }
    }

    #[test]
    fn nieuwe_regel_in_de_tekst_telt() {
        let font = font();
        let lines = wrap(&font, PxScale::from(12.0), "Sub 1\nVoorlicht", 60.0);
        assert_eq!(lines, vec!["Sub 1", "Voorlicht"]);
    }

    #[test]
    fn rand_en_onderschrift() {
        let f = KeyFace { sub: "Cue 12".into(), border: Some([255, 237, 0]), ..face("GO") };
        let img = render(&f, 72);
        assert_eq!(img.get_pixel(0, 0).0, [255, 237, 0]);
        let without = render(&face("GO"), 72);
        assert!(ink(&img, [0, 0, 0]) > ink(&without, [0, 0, 0]), "onderschrift staat erop");
    }
}
