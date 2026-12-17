//! Schrijft de Sterklicht-indeling voor de BCF2000 als .syx-bestand, om zonder
//! Sterklicht naar het paneel te sturen (bijv. `amidi -p hw:1,0,0 -i 50 -s bcf2000.syx`).
//!
//! Gebruik: `cargo run -p sterklicht-control --example bcf2000_syx -- [bestand] [preset]`

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let path = args.next().unwrap_or_else(|| "sterklicht-bcf2000.syx".into());
    let preset: u8 = args.next().and_then(|p| p.parse().ok()).unwrap_or(1);
    let bytes: Vec<u8> = sterklicht_control::Bcf2000Map::default().bcl_sysex(preset).concat();
    std::fs::write(&path, bytes)?;
    println!("{path}: preset {preset} geschreven");
    Ok(())
}
