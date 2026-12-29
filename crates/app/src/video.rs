//! Video's inlezen voor een effect over de lampen.
//!
//! Staat ffmpeg op de lichttafel, dan zet dat de video om: snel, en het kent
//! vrijwel elk formaat. Anders speelt de browser (of het programmavenster) de
//! video af en stuurt die de verkleinde beelden, zie `static/js/video.js`.

use std::io::{BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use sterklicht_lang::tr;

use sterklicht_show::media::{Frames, MAX_SIDE};
use sterklicht_show::video::{Builder, FPS, MAX_FRAMES, MAX_SECONDS};

/// Grootste videobestand dat naar ffmpeg gaat.
pub const MAX_FILE: u64 = 4 * 1024 * 1024 * 1024;
/// Grootste lijst beelden die een browser stuurt.
pub const MAX_RAW: usize = MAX_FRAMES * (MAX_SIDE * MAX_SIDE * 3) as usize;

fn ffmpeg() -> Command {
    let mut c = Command::new("ffmpeg");
    // De AppImage wijst naar zijn eigen bibliotheken; ffmpeg is van het systeem.
    c.env_remove("LD_LIBRARY_PATH");
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

/// Staat ffmpeg op deze computer?
pub fn has_ffmpeg() -> bool {
    ffmpeg().arg("-version").status().is_ok_and(|s| s.success())
}

fn unreadable() -> String {
    tr("dit bestand is niet te lezen als video", "this file cannot be read as a video").into()
}

/// Zet een videobestand om met ffmpeg.
pub fn convert(path: &Path) -> Result<Frames, String> {
    // Eerst vierkante beeldpunten, dan verkleinen met de juiste verhouding.
    let filter = format!(
        "fps={FPS},scale=trunc(iw*sar/2)*2:ih,setsar=1,\
         scale={MAX_SIDE}:{MAX_SIDE}:force_original_aspect_ratio=decrease:flags=area"
    );
    let mut child = ffmpeg()
        .args(["-v", "error", "-nostdin", "-protocol_whitelist", "file", "-i"])
        .arg(path)
        .args(["-map", "0:v:0", "-t", &MAX_SECONDS.to_string(), "-vf", &filter])
        .args(["-pix_fmt", "rgb24", "-c:v", "ppm", "-f", "image2pipe", "-"])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| tr!("ffmpeg start niet: {e}" => "ffmpeg does not start: {e}"))?;
    let out = child.stdout.take().ok_or_else(unreadable)?;
    let result = read_ppm(BufReader::new(out));
    // Bij een fout of een te lange video leest niemand meer verder.
    let _ = child.kill();
    let _ = child.wait();
    result
}

/// Beelden achter elkaar als PPM: "P6", breedte, hoogte, 255 en de punten.
fn read_ppm(mut r: impl Read) -> Result<Frames, String> {
    let mut build: Option<(u32, u32, Builder)> = None;
    while let Some((w, h)) = ppm_head(&mut r) {
        let (bw, bh, b) = match &mut build {
            Some(b) => b,
            None => build.insert((w, h, Builder::new(w, h)?)),
        };
        if (*bw, *bh) != (w, h) || b.full() {
            break;
        }
        let mut rgb = vec![0; (w * h * 3) as usize];
        // Een beschadigd einde: gebruik wat er wel te lezen is.
        if r.read_exact(&mut rgb).is_err() {
            break;
        }
        b.push(&rgb)?;
    }
    let (_, _, b) = build.ok_or_else(unreadable)?;
    Ok(Frames::video(b.finish().map_err(|_| unreadable())?))
}

fn ppm_head(r: &mut impl Read) -> Option<(u32, u32)> {
    let mut word = || {
        let mut s = String::new();
        let mut b = [0];
        while s.len() < 12 {
            r.read_exact(&mut b).ok()?;
            if b[0].is_ascii_whitespace() {
                break;
            }
            s.push(b[0] as char);
        }
        Some(s)
    };
    if word()? != "P6" {
        return None;
    }
    let (w, h) = (word()?.parse().ok()?, word()?.parse().ok()?);
    (word()? == "255").then_some((w, h))
}

/// Beelden die een browser al heeft verkleind, achter elkaar.
pub fn from_raw(width: u32, height: u32, rgb: &[u8]) -> Result<Frames, String> {
    let mut b = Builder::new(width, height)?;
    for f in rgb.chunks((width * height * 3) as usize).take(MAX_FRAMES) {
        b.push(f)?;
    }
    if rgb.is_empty() {
        return Err(unreadable());
    }
    Ok(Frames::video(b.finish()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beelden_van_de_browser() {
        let f = from_raw(2, 1, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]).unwrap();
        assert_eq!((f.count(), f.width, f.height), (2, 2, 1));
        assert!(from_raw(2, 1, &[1, 2, 3]).is_err());
        assert!(from_raw(2, 1, &[]).is_err());
        assert!(from_raw(0, 1, &[1]).is_err());
        assert!(from_raw(4000, 4000, &[1]).is_err());
    }

    #[test]
    fn ppm_achter_elkaar() {
        let one = |v: u8| [b"P6\n2 1\n255\n".to_vec(), vec![v; 6]].concat();
        let mut data = [one(9), one(200)].concat();
        // Het laatste beeld is afgekapt.
        data.extend(&one(5)[..13]);
        let f = read_ppm(&data[..]).unwrap();
        assert_eq!(f.count(), 2);
        assert!(f.shot(1).unwrap().color((0.5, 0.5), (0.1, 0.1), false)[0] > 0.7);
        assert!(read_ppm(&b"onzin"[..]).is_err());
        assert!(read_ppm(&b""[..]).is_err());
    }

    /// Alleen waar ffmpeg staat.
    #[test]
    fn echte_video_met_ffmpeg() {
        if !has_ffmpeg() {
            return;
        }
        let path =
            std::env::temp_dir().join(format!("sterklicht-video-{}.mkv", std::process::id()));
        // Links rood, rechts blauw, twee seconden op 30 beelden per seconde.
        let made = ffmpeg()
            .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
            .arg("color=red:s=160x180:r=30:d=2[a];color=blue:s=160x180:r=30:d=2[b];[a][b]hstack")
            .args(["-c:v", "mpeg4", "-q:v", "2"])
            .arg(&path)
            .status()
            .unwrap();
        assert!(made.success());
        let f = convert(&path).unwrap();
        assert_eq!((f.width, f.height, f.count()), (64, 36, 50));
        let shot = f.shot(25).unwrap();
        let (l, r) = (
            shot.color((0.25, 0.5), (0.2, 0.2), false),
            shot.color((0.75, 0.5), (0.2, 0.2), false),
        );
        assert!(l[0] > 0.9 && l[2] < 0.1 && r[2] > 0.9 && r[0] < 0.1, "{l:?} {r:?}");
        std::fs::write(&path, "geen video").unwrap();
        assert!(convert(&path).is_err());
        let _ = std::fs::remove_file(&path);
    }
}
