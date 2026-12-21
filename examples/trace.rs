//! Traces *The Great Wave* in the two stages, printing what each makes, and writes the trace as an SVG:
//!
//! ```bash
//! cargo run --release --example trace > great-wave.svg
//! ```

use kento::Stages;

const ORIGINAL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/great-wave.jpg");

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let original = std::fs::read(ORIGINAL)?;

    // Starter settings are JSON, as `kento init` writes them. Parsed, they can be changed: the curve stage checks
    // them again, so a value out of bounds is refused there.
    let mut settings = kento::settings::parse(&kento::starter(&original, 6)?)?;
    if let Some(curves) = &mut settings.curves {
        curves.tolerance = 1.0;
    }

    let made = kento::pixels(original, &settings, Stages::Skipped)?;
    let blocks = &made.grids().blocks;
    eprintln!("the ink grid is {} × {}", blocks.width(), blocks.height());

    let curved = kento::curves_from(&settings, made.into_grids(), Stages::Skipped, false)?;
    for layer in curved.trace.layers() {
        eprintln!(
            "{:>6} {}: {} bytes of path data",
            layer.name,
            layer.fill,
            layer.d.len()
        );
    }

    print!("{}", kento::svg::svg(&curved.trace));
    Ok(())
}
