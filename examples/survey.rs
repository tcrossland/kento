//! Surveys *Wheat Field with Cypresses* for a first palette, and measures what kind of picture it is, with settings
//! that give only a frame:
//!
//! ```bash
//! cargo run --release --example survey
//! ```

use kento::{Choice, Settings};

const ORIGINAL: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/wheat-field.jpg"
);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let original = std::fs::read(ORIGINAL)?;

    // a survey and the measures need no inks, blocks or curves
    let mut settings = Settings::default();
    settings.frame = [1200, 946];

    // 8 of 64 colours, chosen for being far apart as well as common; each one's share is of the pixels nearer to it
    // than to the other 63
    let size = Some([400, 315]);
    let survey = kento::survey(
        original.clone(),
        &settings,
        size,
        64,
        Choice::Accents(8),
        false,
    )?;
    for found in &survey.colours {
        let share = 100.0 * found.pixels as f64 / survey.pixels as f64;
        println!("{} {share:>5.1}%", found.colour);
    }

    let measures = kento::measure(original, &settings, Some([600, 473]))?;
    println!(
        "colour {:.3}, line {:.3}, edge {:.3}, texture {:.3}, spread {:.3}",
        measures.colour, measures.line, measures.edge, measures.texture, measures.spread
    );
    Ok(())
}
