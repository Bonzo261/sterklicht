//! Maak de ingebouwde bibliotheek opnieuw uit de zip van de Open Fixture Library.
//!
//! ```text
//! cargo run -p sterklicht-show --example ofl-bundel -- open-fixture-library-master.zip 2026-12-07
//! ```
//! Schrijft `crates/show/ofl/bibliotheek.json.gz`.

use sterklicht_show::library::Library;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (Some(zip), Some(version)) = (args.get(1), args.get(2)) else {
        eprintln!("gebruik: ofl-bundel <zip> <versie>");
        std::process::exit(2);
    };
    let bytes = std::fs::read(zip).expect("zip lezen");
    let lib = Library::from_ofl_zip(&bytes, version).unwrap_or_else(|e| panic!("{e}"));
    let out = concat!(env!("CARGO_MANIFEST_DIR"), "/ofl/bibliotheek.json.gz");
    let gz = lib.to_bundle();
    std::fs::write(out, &gz).expect("bundel schrijven");
    let idx = lib.index();
    println!(
        "{} profielen ({} overgeslagen), {} kB → {out}",
        idx.entries.len(),
        idx.skipped,
        gz.len() / 1024
    );
}
