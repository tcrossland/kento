//! The typed forms of the engine against the byte forms: on every curve case, the trace `curves_from` makes of the
//! grids `pixels` gives is the one `curves` makes of the files `Pixels::files` writes, `Trace::to_json` writes the
//! bytes whose hash `tests/fixtures/stages.sha256` records, and `Trace::from_json` reads them back as the same trace,
//! which `svg` and `drawn` write and draw as their JSON forms do.

use std::path::Path;

use kento::{Stages, Trace};
use sha2::{Digest, Sha256};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

/// The hash `stages.sha256` records for `name`.
fn recorded(name: &str) -> String {
    let hashes = std::fs::read_to_string(Path::new(FIXTURES).join("stages.sha256")).unwrap();
    let line = hashes
        .lines()
        .find(|line| line.ends_with(&format!("  {name}")))
        .unwrap_or_else(|| panic!("{name} has no recorded hash"));
    line[..64].to_string()
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[test]
fn the_typed_trace_is_the_trace_kento_writes_on_every_curve_case() {
    let cases = std::fs::read_to_string(Path::new(FIXTURES).join("curves/cases.txt")).unwrap();
    for line in cases.lines() {
        let (case, original) = line.split_once(' ').unwrap();
        let dir = Path::new(FIXTURES).join("curves").join(case);
        let mut settings: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("settings.json")).unwrap())
                .unwrap();
        let original = std::fs::read(Path::new(FIXTURES).join(original)).unwrap();
        let sorting = kento::settings::parse(&settings.to_string()).unwrap();
        let pixels = kento::pixels(original, &sorting, Stages::Skipped).unwrap();
        let files = pixels.files();
        for decimals in [0, 1] {
            settings["curves"]["decimals"] = decimals.into();
            let settings = kento::settings::parse(&settings.to_string()).unwrap();
            let file = |name: &str| {
                let (_, bytes) = files.iter().find(|(n, _)| n == name).unwrap();
                Ok(bytes.clone())
            };
            let read = kento::curves(&settings, file, Stages::Skipped, false).unwrap();
            let given =
                kento::curves_from(&settings, pixels.grids().clone(), Stages::Skipped, false)
                    .unwrap();
            // not `assert_eq!`, which would print both traces whole
            assert!(
                read.trace == given.trace,
                "{case}: curves_from differs from curves"
            );
            let json = given.trace.to_json();
            assert_eq!(
                sha256(json.as_bytes()),
                recorded(&format!("curves-{case}/trace-{decimals}.json")),
                "{case} at {decimals} decimals"
            );
            let back = Trace::from_json(json.as_bytes()).unwrap();
            assert!(back == given.trace, "{case}: from_json(to_json) differs");
            assert_eq!(
                kento::svg::svg(&given.trace),
                kento::svg::svg_json(json.as_bytes()).unwrap(),
                "{case}"
            );
            for mask in [None, Some("paper")] {
                let drawn = kento::draw::drawn(&given.trace, Some([60, 40]), mask).unwrap();
                let read = kento::draw::drawn_json(json.as_bytes(), Some([60, 40]), mask).unwrap();
                assert!(drawn == read, "{case}: drawn differs from drawn_json");
            }
        }
    }
}

#[test]
fn a_trace_from_json_is_refused_unless_it_is_in_form() {
    let good = r##"{"width":4,"height":3,"layers":[{"name":"paper","fill":"#FFFFFF","d":"M0 0h4v3h-4z"}]}"##;
    let trace = Trace::from_json(good.as_bytes()).unwrap();
    assert_eq!((trace.width(), trace.height()), (4, 3));
    assert_eq!(trace.layers()[0].name, "paper");
    assert_eq!(trace.to_json(), format!("{good}\n"));
    for bad in [
        good.replace("#FFFFFF", "#ffffff"),
        good.replace("h-4z", "h-4q"),
        good.replace("\"width\":4", "\"width\":0"),
        good.replace("paper", "pa per"),
        good.replace("]}", "],\"extra\":1}"),
    ] {
        assert!(
            matches!(
                Trace::from_json(bad.as_bytes()),
                Err(kento::Error::Trace { .. })
            ),
            "{bad}"
        );
    }
}
