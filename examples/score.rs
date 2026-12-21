//! Traces *The Great Wave* at three tolerances and scores each against the original, to show what a coarser trace
//! saves in bytes and costs in likeness:
//!
//! ```bash
//! cargo run --release --example score
//! ```

const ORIGINAL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/great-wave.jpg");
const SETTINGS: &str = include_str!("../tests/fixtures/curves/jpeg-only/settings.json");

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let original = std::fs::read(ORIGINAL)?;
    let mut settings = kento::settings::parse(SETTINGS)?;

    // the original rectified at the frame's size, made once for all three
    let reference = kento::picture(original.clone(), &settings, None)?;

    println!("tolerance    bytes  colour  structure");
    for tolerance in [0.5, 1.3, 4.0] {
        if let Some(curves) = &mut settings.curves {
            curves.tolerance = tolerance;
        }
        let trace = kento::trace(original.clone(), &settings)?.to_json();
        let traced = kento::traced(&settings, trace.as_bytes(), None)?;
        // 0 is no difference
        let scores = kento::scored_against(&reference, &settings, traced)?;
        println!(
            "{tolerance:>9} {:>8} {:>7.3} {:>10.4}",
            trace.len(),
            scores.colour,
            scores.structure
        );
    }
    Ok(())
}
