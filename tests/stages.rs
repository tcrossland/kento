//! Both stages, the measures (`rectify`, `draw`, `score`, `survey` and `measure`), `decode` and `init` run as a user
//! runs them, through the `kento` binary, on the test pictures. Every file or line of JSON each case writes is hashed, and
//! the hashes must match `tests/fixtures/stages.sha256` on every platform.
//!
//! After a change meant to alter the output, rewrite the hashes with `KENTO_BLESS=1 cargo test --test stages`,
//! and look at the pictures that changed before committing them. The curve cases' traces and stage files must
//! still be the ones comic-spec's Python made, kept in `tests/fixtures/curves`, blessing or not.

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;

use sha2::{Digest, Sha256};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

/// The least settings, with `rectify` as given.
fn settings(rectify: &str) -> String {
    format!(
        r##"{{"version": 1, "frame": [600, 400], "inks": ["#F7E8D0", "#1B2A4A"], "rectify": {rectify},
             "blocks": {{"width": 300, "height": 200, "median": 7, "mode": 7}}}}"##
    )
}

/// Settings with `inks` (a JSON array), `space` and `blocks` (its JSON object) as given, and no rectifying.
fn sorting(inks: &str, space: &str, blocks: &str) -> String {
    format!(
        r##"{{"version": 1, "frame": [600, 400], "inks": {inks}, "space": "{space}", "blocks": {blocks}}}"##
    )
}

/// Settings with three inks and `key`, `line` and `spray` (JSON members, each possibly absent) as given, on blocks
/// of `blocks` (a JSON object).
fn keyed(blocks: &str, key: &str, rest: &str) -> String {
    let comma = if rest.is_empty() { "" } else { ", " };
    format!(
        r##"{{"version": 1, "frame": [600, 400], "inks": {THREE_INKS}, "blocks": {blocks}, "key": {key}{comma}{rest}}}"##
    )
}

const THREE_INKS: &str = r##"["#F7E8D0", "#1B2A4A", "#6F9FB5"]"##;

/// Each case: its name, its original and its settings.
fn cases() -> Vec<(&'static str, &'static str, String)> {
    vec![
        ("jpeg", "great-wave.jpg", settings("{}")),
        (
            "jpeg-region",
            "great-wave.jpg",
            settings(r#"{"region": [100, 50, 700, 450]}"#),
        ),
        ("progressive", "great-wave-progressive.jpg", settings("{}")),
        ("jpeg-444", "great-wave-444.jpg", settings("{}")),
        ("jpeg-grey", "great-wave-grey.jpg", settings("{}")),
        ("jpeg-422", "great-wave-422.jpg", settings("{}")),
        ("jpeg-cmyk", "great-wave-cmyk.jpg", settings("{}")),
        ("jpeg-restart", "great-wave-restart.jpg", settings("{}")),
        ("png-16", "great-wave-16.png", settings("{}")),
        ("png-alpha", "great-wave-alpha.png", settings("{}")),
        ("png-grey", "great-wave-grey.png", settings("{}")),
        (
            "png",
            "great-wave-crop.png",
            settings(r#"{"region": [10, 20, 150, 100]}"#),
        ),
        (
            "png-corners",
            "great-wave-crop.png",
            settings(
                r#"{"corners": {"points": [[-10, 5], [150, -8.5], [170, 125], [12.25, 110]], "size": [140, 100]}}"#,
            ),
        ),
        (
            "png-levelled",
            "great-wave-crop.png",
            settings(r#"{"levelled": [14, 90]}"#),
        ),
        (
            "png-saturation",
            "great-wave-crop.png",
            settings(r#"{"saturation": 160}"#),
        ),
        (
            "jpeg-key",
            "great-wave.jpg",
            settings(r#"{}"#).replace(
                r#""blocks""#,
                r#""key": {"width": 900, "height": 604, "window": 5}, "blocks""#,
            ),
        ),
        (
            "png-oklab",
            "great-wave-crop.png",
            sorting(
                THREE_INKS,
                "Oklab",
                r#"{"width": 140, "height": 100, "median": 7, "mode": 7}"#,
            ),
        ),
        (
            "png-windows",
            "great-wave-crop.png",
            sorting(
                THREE_INKS,
                "sRGB",
                r#"{"width": 140, "height": 100, "median": 3, "mode": 5}"#,
            ),
        ),
        (
            "png-no-windows",
            "great-wave-crop.png",
            sorting(
                THREE_INKS,
                "sRGB",
                r#"{"width": 140, "height": 100, "median": 0, "mode": 0}"#,
            ),
        ),
        (
            "jpeg-only",
            "great-wave.jpg",
            sorting(
                THREE_INKS,
                "sRGB",
                r#"{"width": 300, "height": 200, "median": 5, "mode": 5,
                    "only": [{"ink": 2, "boxes": [[100, 50, 400, 250.5], [450, 300, 590, 390]]}]}"#,
            ),
        ),
        (
            "jpeg-only-oklab",
            "great-wave.jpg",
            sorting(
                r##"["#F7E8D0", "#1B2A4A", "#6F9FB5", "#B8453A"]"##,
                "Oklab",
                r#"{"width": 300, "height": 200, "median": 5, "mode": 5,
                    "only": [{"ink": 2, "boxes": [[0, 0, 300, 200]]}, {"ink": 3, "boxes": []}]}"#,
            ),
        ),
        (
            "jpeg-line",
            "great-wave.jpg",
            keyed(
                r#"{"width": 300, "height": 200, "median": 5, "mode": 5}"#,
                r#"{"width": 900, "height": 604, "window": 25}"#,
                r#""line": {"threshold": 8}"#,
            ),
        ),
        (
            "jpeg-line-smooth",
            "great-wave.jpg",
            keyed(
                r#"{"width": 300, "height": 200, "median": 5, "mode": 5}"#,
                r#"{"width": 900, "height": 604, "smooth": 5, "window": 25}"#,
                r#""line": {"threshold": 8.25}"#,
            ),
        ),
        (
            // The ink grid is coarser than the key.
            "jpeg-spray",
            "great-wave.jpg",
            keyed(
                r#"{"width": 300, "height": 200, "median": 5, "mode": 5,
                    "only": [{"ink": 2, "boxes": [[0, 0, 600, 200]]}]}"#,
                r#"{"width": 900, "height": 604, "smooth": 3, "window": 25}"#,
                r#""spray": {"threshold": 4, "over": [0, 2]}"#,
            ),
        ),
        (
            // The ink grid is finer than the key.
            "png-line-spray",
            "great-wave-crop.png",
            keyed(
                r#"{"width": 140, "height": 100, "median": 3, "mode": 3}"#,
                r#"{"width": 70, "height": 50, "smooth": 3, "window": 5}"#,
                r#""line": {"threshold": 6}, "spray": {"threshold": 3.5, "over": [1, 2]}"#,
            ),
        ),
        (
            "jpeg-photograph",
            "great-wave.jpg",
            settings(
                r#"{"region": [100, 50, 1100, 750], "levelled": [6, 90], "saturation": 145,
                    "corners": {"points": [[40, 30], [960, 12], [985, 690], [20, 660]], "size": [900, 630]}}"#,
            ),
        ),
    ]
}

/// A directory of its own under Cargo's scratch space for integration tests, emptied first.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn kento(args: &[&Path]) -> Output {
    common::kento(args)
}

/// Runs `kento pixels --stages` on one case, and gives each file it wrote with its hash, in name order.
/// `kento decode` must write the bytes of `1-decoded.ppm`, and `kento rectify` at the blocks' size those of
/// `3-blocks-sized.ppm`.
fn hashed(name: &str, original: &str, settings: &str) -> Vec<(String, String)> {
    let dir = scratch(name);
    let settings_file = dir.join("settings.json");
    std::fs::write(&settings_file, settings).unwrap();
    let out = dir.join("out");
    let ran = kento(&[
        Path::new("pixels"),
        &settings_file,
        &Path::new(FIXTURES).join(original),
        Path::new("-o"),
        &out,
        Path::new("--stages"),
    ]);
    assert!(
        ran.status.success(),
        "{name}: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let decoded = decoded(&Path::new(FIXTURES).join(original), &dir);
    // not `assert_eq!`, which would print both pictures whole
    assert!(
        decoded == std::fs::read(out.join("1-decoded.ppm")).unwrap(),
        "{name}: decode differs from 1-decoded.ppm"
    );
    let blocks = &serde_json::from_str::<serde_json::Value>(settings).unwrap()["blocks"];
    let size = format!("{}x{}", blocks["width"], blocks["height"]);
    let rectified = dir.join("rectified.ppm");
    let ran = kento(&[
        Path::new("rectify"),
        &settings_file,
        &Path::new(FIXTURES).join(original),
        Path::new("-o"),
        &rectified,
        Path::new("--size"),
        Path::new(&size),
    ]);
    assert!(
        ran.status.success(),
        "{name}: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert!(
        std::fs::read(&rectified).unwrap()
            == std::fs::read(out.join("3-blocks-sized.ppm")).unwrap(),
        "{name}: rectify at {size} differs from 3-blocks-sized.ppm"
    );
    hashes_in(&out)
}

/// What `kento decode` writes for `original`, through a file in `dir`.
fn decoded(original: &Path, dir: &Path) -> Vec<u8> {
    let out = dir.join("decoded.ppm");
    let ran = kento(&[Path::new("decode"), original, Path::new("-o"), &out]);
    assert!(
        ran.status.success(),
        "{}: {}",
        original.display(),
        String::from_utf8_lossy(&ran.stderr)
    );
    std::fs::read(&out).unwrap()
}

/// Each `rectify` case: its name, its original, its settings and the sizes it is made at, `None` for the frame's.
fn rectify_cases() -> Vec<(
    &'static str,
    &'static str,
    String,
    Vec<Option<&'static str>>,
)> {
    let photograph = cases()
        .into_iter()
        .find(|(name, ..)| *name == "jpeg-photograph")
        .unwrap()
        .2;
    let corners = cases()
        .into_iter()
        .find(|(name, ..)| *name == "png-corners")
        .unwrap()
        .2;
    vec![
        // no inks and no blocks, which rectify doesn't need
        (
            "bare",
            "great-wave.jpg",
            r#"{"version": 1, "frame": [400, 269]}"#.to_owned(),
            vec![None, Some("1200x807"), Some("37x25")],
        ),
        (
            "photograph",
            "great-wave.jpg",
            photograph,
            vec![None, Some("400x280")],
        ),
        // the corners' 140 × 100 enlarged to the frame
        ("corners", "great-wave-crop.png", corners, vec![None]),
    ]
}

/// Runs `kento rectify` on one case at each of its sizes, and gives each picture with its hash, named by its size.
fn rectify_hashed(
    name: &str,
    original: &str,
    settings: &str,
    sizes: &[Option<&str>],
) -> Vec<(String, String)> {
    let dir = scratch(&format!("rectify-{name}"));
    let settings_file = dir.join("settings.json");
    std::fs::write(&settings_file, settings).unwrap();
    let frame = &serde_json::from_str::<serde_json::Value>(settings).unwrap()["frame"];
    let mut found: Vec<(String, String)> = sizes
        .iter()
        .map(|size| {
            let (out, original) = (dir.join("picture.ppm"), Path::new(FIXTURES).join(original));
            let mut args = vec![
                Path::new("rectify"),
                &settings_file,
                &original,
                Path::new("-o"),
                &out,
            ];
            if let Some(size) = size {
                args.extend([Path::new("--size"), Path::new(size)]);
            }
            let ran = kento(&args);
            assert!(
                ran.status.success(),
                "rectify-{name}: {}",
                String::from_utf8_lossy(&ran.stderr)
            );
            let named = size.map_or_else(|| format!("{}x{}", frame[0], frame[1]), str::to_owned);
            let bytes = std::fs::read(&out).unwrap();
            let (width, height) = named.split_once('x').unwrap();
            assert!(
                bytes.starts_with(format!("P6\n{width} {height}\n255\n").as_bytes()),
                "rectify-{name}: not {named}"
            );
            (format!("{named}.ppm"), sha256(&bytes))
        })
        .collect();
    found.sort();
    found
}

/// Runs `kento draw` on a curve case's `trace-1.json`: at its own size, at 333 × 250 (each axis scaled apart),
/// and as each named layer's mask at its own size. Gives each picture with its hash.
fn draw_hashed(case: &str) -> Vec<(String, String)> {
    let trace = Path::new(FIXTURES)
        .join("curves")
        .join(case)
        .join("trace-1.json");
    let layers: Vec<String> = serde_json::from_slice::<serde_json::Value>(
        &std::fs::read(&trace).unwrap(),
    )
    .unwrap()["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|layer| layer["name"].as_str().unwrap().to_owned())
        .collect();
    let dir = scratch(&format!("draw-{case}"));
    let mut runs: Vec<(String, Vec<&str>)> = vec![
        ("own.ppm".into(), vec![]),
        ("333x250.ppm".into(), vec!["--size", "333x250"]),
    ];
    for name in ["line", "spray"] {
        if layers.iter().any(|layer| layer == name) {
            runs.push((format!("mask-{name}.pgm"), vec!["--mask", name]));
        }
    }
    let mut found: Vec<(String, String)> = runs
        .into_iter()
        .map(|(file, more)| {
            let out = dir.join(&file);
            let mut args = vec![Path::new("draw"), &trace, Path::new("-o"), &out];
            args.extend(more.iter().map(Path::new));
            let ran = kento(&args);
            assert!(
                ran.status.success(),
                "draw-{case} {file}: {}",
                String::from_utf8_lossy(&ran.stderr)
            );
            (file, sha256(&std::fs::read(&out).unwrap()))
        })
        .collect();
    found.sort();
    found
}

/// `kento compare` of one case's two traces, at their frame and at a size of its own: the picture and the line.
fn compare_hashed(case: &str) -> Vec<(String, String)> {
    let traces = Path::new(FIXTURES).join("curves").join(case);
    let (a, b) = (traces.join("trace-0.json"), traces.join("trace-1.json"));
    let dir = scratch(&format!("compare-{case}"));
    let mut found = Vec::new();
    for (name, more) in [("own", vec![]), ("333x250", vec!["--size", "333x250"])] {
        let out = dir.join(format!("{name}.ppm"));
        let mut args = vec![Path::new("compare"), &a, &b, Path::new("-o"), &out];
        args.extend(more.iter().map(Path::new));
        let ran = kento(&args);
        assert!(
            ran.status.success(),
            "compare-{case} {name}: {}",
            String::from_utf8_lossy(&ran.stderr)
        );
        found.push((format!("{name}.ppm"), sha256(&std::fs::read(&out).unwrap())));
        found.push((format!("{name}.json"), sha256(&ran.stdout)));
    }
    found.sort();
    found
}

/// Runs `kento score` on a curve case: its `trace-1.json` against its original, with the line `pixels` finds as
/// `--line` where it finds one, and the ink grid without a trace. Gives each line of JSON with its hash.
fn score_hashed(case: &str, original: &str) -> Vec<(String, String)> {
    let fixture = Path::new(FIXTURES).join("curves").join(case);
    let (settings, original) = (
        fixture.join("settings.json"),
        Path::new(FIXTURES).join(original),
    );
    let dir = scratch(&format!("score-{case}"));
    let ran = kento(&[
        Path::new("pixels"),
        &settings,
        &original,
        Path::new("-o"),
        &dir,
    ]);
    assert!(
        ran.status.success(),
        "score-{case}: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let (trace, line) = (fixture.join("trace-1.json"), dir.join("line.pgm"));
    let mut runs = vec![("mapped.json", vec![settings.as_path(), &original])];
    let mut traced = vec![settings.as_path(), &original, &trace];
    if line.exists() {
        traced.extend([Path::new("--line"), &line]);
    }
    runs.push(("trace.json", traced));
    let mut found: Vec<(String, String)> = runs
        .into_iter()
        .map(|(file, paths)| {
            let mut args = vec![Path::new("score")];
            args.extend(paths);
            let ran = kento(&args);
            assert!(
                ran.status.success(),
                "score-{case} {file}: {}",
                String::from_utf8_lossy(&ran.stderr)
            );
            // a line of JSON, its numbers finite
            let read: serde_json::Value = serde_json::from_slice(&ran.stdout).unwrap();
            assert!(
                read["colour"].as_f64().is_some(),
                "score-{case} {file}: {read}"
            );
            (file.to_string(), sha256(&ran.stdout))
        })
        .collect();
    // the trace again with --diff: the same scores, and the difference picture
    let diff = dir.join("diff.pgm");
    let mut args = vec![Path::new("score"), &settings, &original, &trace];
    if line.exists() {
        args.extend([Path::new("--line"), &line]);
    }
    args.extend([Path::new("--diff"), &diff]);
    let ran = kento(&args);
    assert!(
        ran.status.success(),
        "score-{case} diff.pgm: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let without = found.iter().find(|(file, _)| file == "trace.json").unwrap();
    assert_eq!(
        sha256(&ran.stdout),
        without.1,
        "score-{case}: --diff moved the scores"
    );
    found.push(("diff.pgm".into(), sha256(&std::fs::read(&diff).unwrap())));
    // two traces in one call: each line as the trace alone gives it, in the order given
    let first = fixture.join("trace-0.json");
    let alone = |trace: &Path| {
        let mut args = vec![Path::new("score"), &settings, &original, trace];
        if line.exists() {
            args.extend([Path::new("--line"), &line]);
        }
        let ran = kento(&args);
        assert!(ran.status.success(), "score-{case} alone");
        ran.stdout
    };
    let mut args = vec![Path::new("score"), &settings, &original, &first, &trace];
    if line.exists() {
        args.extend([Path::new("--line"), &line]);
    }
    let ran = kento(&args);
    assert!(
        ran.status.success(),
        "score-{case} two traces: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        String::from_utf8(ran.stdout).unwrap(),
        String::from_utf8([alone(&first), alone(&trace)].concat()).unwrap(),
        "score-{case}: two traces in one call moved a score"
    );
    found.sort();
    found
}

/// Runs `kento survey` on a curve case's original as comic-spec surveys it, 400 pixels wide: with 8 colours, with
/// 64, 8 accents of 64, and 4 hues to add to the settings' inks (or to the 64, where there are none); and where its
/// settings have focus boxes, with 64 over them and 2 more inks of those 64. Gives each line of JSON with its hash.
fn survey_hashed(case: &str, original: &str) -> Vec<(String, String)> {
    /// What a survey's colours are.
    enum Kind {
        /// Colours whose counts add up to the pixels counted.
        Counted,
        /// Some of another run's colours, with their counts.
        Among(&'static str),
        /// Colours to add to the palette, of another run's pixels.
        Added(&'static str),
    }
    let fixture = Path::new(FIXTURES).join("curves").join(case);
    let (settings, original) = (
        fixture.join("settings.json"),
        Path::new(FIXTURES).join(original),
    );
    let read: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&settings).unwrap()).unwrap();
    let [width, height] = [0, 1].map(|i| read["frame"][i].as_u64().unwrap());
    // comic-spec's round(400·h/w), its halves to even; no fixture's frame gives a half
    let size = format!("400x{}", (800 * height + width) / (2 * width));
    // each run's file, its flags, and what its colours are
    let mut runs = vec![
        ("8.json", vec!["--colours", "8"], Kind::Counted),
        ("64.json", vec!["--colours", "64"], Kind::Counted),
        (
            "accents-8.json",
            vec!["--colours", "64", "--accents", "8"],
            Kind::Among("64.json"),
        ),
        (
            "hues-4.json",
            vec!["--colours", "64", "--hues", "4"],
            Kind::Added("64.json"),
        ),
    ];
    if read["curves"]["focus"]["boxes"]
        .as_array()
        .is_some_and(|b| !b.is_empty())
    {
        runs.push((
            "focus-64.json",
            vec!["--colours", "64", "--focus"],
            Kind::Counted,
        ));
        runs.push((
            "focus-more-2.json",
            vec!["--colours", "64", "--focus", "--more", "2"],
            Kind::Among("focus-64.json"),
        ));
    }
    let mut written = std::collections::BTreeMap::new();
    let mut found: Vec<(String, String)> = runs
        .iter()
        .map(|(file, more, _)| {
            let mut args = vec![
                Path::new("survey"),
                &settings,
                &original,
                Path::new("--size"),
            ];
            args.push(Path::new(&size));
            args.extend(more.iter().map(Path::new));
            let ran = kento(&args);
            assert!(
                ran.status.success(),
                "survey-{case} {file}: {}",
                String::from_utf8_lossy(&ran.stderr)
            );
            let read: serde_json::Value = serde_json::from_slice(&ran.stdout).unwrap();
            written.insert(*file, read);
            (file.to_string(), sha256(&ran.stdout))
        })
        .collect();
    // the palette `--hues` adds to: the settings' inks, or the colours found where there are none
    let inks: Vec<serde_json::Value> = match read["inks"].as_array() {
        Some(inks) if !inks.is_empty() => inks.clone(),
        _ => written["64.json"]["colours"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["colour"].clone())
            .collect(),
    };
    for (file, _, kind) in &runs {
        let read = &written[file];
        let colours = read["colours"].as_array().unwrap();
        match kind {
            // some of the colours chosen among, with their counts, of the same pixels
            Kind::Among(pool) => {
                let pool = &written[pool];
                assert_eq!(read["pixels"], pool["pixels"], "survey-{case} {file}");
                let pool = pool["colours"].as_array().unwrap();
                assert!(
                    !colours.is_empty() && colours.iter().all(|c| pool.contains(c)),
                    "survey-{case} {file}"
                );
            }
            // at most 4 colours that are no ink, of the same pixels, their counts some of them
            Kind::Added(pool) => {
                assert_eq!(
                    read["pixels"], written[pool]["pixels"],
                    "survey-{case} {file}"
                );
                let counts: u64 = colours.iter().map(|c| c["pixels"].as_u64().unwrap()).sum();
                assert!(
                    colours.len() <= 4
                        && colours.iter().all(|c| !inks.contains(&c["colour"]))
                        && counts <= read["pixels"].as_u64().unwrap(),
                    "survey-{case} {file}"
                );
            }
            // counts that add up to the pixels counted
            Kind::Counted => {
                let counts: u64 = colours.iter().map(|c| c["pixels"].as_u64().unwrap()).sum();
                assert_eq!(
                    Some(counts),
                    read["pixels"].as_u64(),
                    "survey-{case} {file}"
                );
            }
        }
    }
    found.sort();
    found
}

/// Runs `kento measure` on a curve case's original as comic-spec measures it, 600 pixels wide. Gives the line of
/// JSON with its hash.
fn measure_hashed(case: &str, original: &str) -> Vec<(String, String)> {
    let fixture = Path::new(FIXTURES).join("curves").join(case);
    let (settings, original) = (
        fixture.join("settings.json"),
        Path::new(FIXTURES).join(original),
    );
    let read: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&settings).unwrap()).unwrap();
    let [width, height] = [0, 1].map(|i| read["frame"][i].as_u64().unwrap());
    // comic-spec's round(600·h/w), its halves to even; no fixture's frame gives a half
    let size = format!("600x{}", (1200 * height + width) / (2 * width));
    let ran = kento(&[
        Path::new("measure"),
        &settings,
        &original,
        Path::new("--size"),
        Path::new(&size),
    ]);
    assert!(
        ran.status.success(),
        "measure-{case}: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    // a line of JSON, each measure from 0 to 1
    let read: serde_json::Value = serde_json::from_slice(&ran.stdout).unwrap();
    for name in ["colour", "line", "edge", "texture", "spread"] {
        let value = read[name].as_f64().unwrap();
        assert!(
            (0.0..=1.0).contains(&value),
            "measure-{case} {name}: {read}"
        );
    }
    vec![("600.json".to_string(), sha256(&ran.stdout))]
}

/// The paths as `kento` takes them.
fn refs(paths: &[PathBuf]) -> Vec<&Path> {
    paths.iter().map(PathBuf::as_path).collect()
}

/// Each `init` case: its name, its original and the inks asked for, `None` for the default.
fn init_cases() -> Vec<(&'static str, &'static str, Option<&'static str>)> {
    vec![
        ("jpeg", "great-wave.jpg", None),
        ("jpeg-8", "great-wave.jpg", Some("8")),
        ("jpeg-grey", "great-wave-grey.jpg", None),
        ("png", "great-wave-crop.png", None),
        ("png-discs", "discs.png", None),
    ]
}

/// Runs `kento init` on an original, then `kento trace` with no settings file, to JSON and to SVG, and gives the
/// settings and the JSON trace with their hashes. The inks must be `kento survey`'s at the starter's survey size,
/// in the survey's order, lightest first; the trace must be the one `kento trace` makes with the settings `init`
/// wrote; and the SVG must be what `kento svg` makes of the trace.
fn init_hashed(case: &str, original: &str, inks: Option<&str>) -> Vec<(String, String)> {
    let dir = scratch(&format!("init-{case}"));
    let original = Path::new(FIXTURES).join(original);
    // `--inks N`, if asked for, after the other arguments
    let asked: Vec<&Path> = inks
        .map(|n| vec![Path::new("--inks"), Path::new(n)])
        .unwrap_or_default();
    let with_inks = |args: &[&Path]| -> Vec<PathBuf> {
        args.iter().chain(&asked).map(|p| p.to_path_buf()).collect()
    };
    let run = |args: &[&Path]| {
        let ran = kento(args);
        assert!(
            ran.status.success(),
            "init-{case} {args:?}: {}",
            String::from_utf8_lossy(&ran.stderr)
        );
        ran
    };
    let settings = dir.join("settings.json");
    run(&refs(&with_inks(&[
        Path::new("init"),
        &original,
        Path::new("-o"),
        &settings,
    ])));
    let read: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&settings).unwrap()).unwrap();

    // the inks are the survey's, in its order, lightest first, named from the paper
    let [width, height] = [0, 1].map(|i| read["frame"][i].as_u64().unwrap());
    let across = width.min(400);
    let size = format!(
        "{across}x{}",
        ((2 * height * across + width) / (2 * width)).max(1)
    );
    let colours = inks.unwrap_or("4");
    let surveyed = run(&[
        Path::new("survey"),
        &settings,
        &original,
        Path::new("--colours"),
        Path::new(colours),
        Path::new("--size"),
        Path::new(&size),
    ]);
    let surveyed: serde_json::Value = serde_json::from_slice(&surveyed.stdout).unwrap();
    let expected: Vec<&str> = surveyed["colours"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["colour"].as_str().unwrap())
        .collect();
    assert_eq!(read["inks"], serde_json::json!(expected), "init-{case}");
    let names: Vec<String> = (0..expected.len())
        .map(|i| {
            if i == 0 {
                "paper".into()
            } else {
                format!("ink-{i}")
            }
        })
        .collect();
    assert_eq!(read["names"], serde_json::json!(names), "init-{case}");

    // a trace without the settings is the trace with them
    let (bare, given, svg, drawn) = (
        dir.join("trace.json"),
        dir.join("given.json"),
        dir.join("trace.SVG"),
        dir.join("svg.svg"),
    );
    run(&refs(&with_inks(&[
        Path::new("trace"),
        &original,
        Path::new("-o"),
        &bare,
    ])));
    run(&[
        Path::new("trace"),
        &settings,
        &original,
        Path::new("-o"),
        &given,
    ]);
    assert!(
        std::fs::read(&bare).unwrap() == std::fs::read(&given).unwrap(),
        "init-{case}: the trace without settings differs from the trace with init's"
    );
    run(&refs(&with_inks(&[
        Path::new("trace"),
        &original,
        Path::new("-o"),
        &svg,
    ])));
    run(&[Path::new("svg"), &bare, Path::new("-o"), &drawn]);
    assert!(
        std::fs::read(&svg).unwrap() == std::fs::read(&drawn).unwrap(),
        "init-{case}: trace -o .SVG differs from svg of the trace"
    );
    let hash = |path: &Path| sha256(&std::fs::read(path).unwrap());
    vec![
        ("settings.json".into(), hash(&settings)),
        ("trace.json".into(), hash(&bare)),
    ]
}

/// Each file in `dir` with its hash, in name order.
fn hashes_in(dir: &Path) -> Vec<(String, String)> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    files
        .iter()
        .map(|path| {
            (
                path.file_name().unwrap().to_string_lossy().into_owned(),
                sha256(&std::fs::read(path).unwrap()),
            )
        })
        .collect()
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Each case in `tests/fixtures/curves`: its name and its original. Between them they hold holes, loops touching
/// at a corner, loops of ten points or fewer, a focus, a line and a spray.
fn curve_cases() -> Vec<(String, String)> {
    std::fs::read_to_string(Path::new(FIXTURES).join("curves/cases.txt"))
        .unwrap()
        .lines()
        .map(|line| {
            let (case, original) = line.split_once(' ').unwrap();
            (case.to_owned(), original.to_owned())
        })
        .collect()
}

/// Runs `kento pixels` on a curve case, then `kento curves` at 0 and 1 decimals, the first with `--stages`, and
/// gives each file the two wrote with its hash: the grids, the stage files, `trace-0.json` and `trace-1.json`.
/// Each stage file and trace must be the one Python made from the same grids, and `kento trace` on the original
/// must write the bytes of `trace-1.json`.
fn curve_hashed(case: &str, original: &str) -> Vec<(String, String)> {
    let python = Path::new(FIXTURES).join("curves").join(case);
    let dir = scratch(&format!("curves-{case}"));
    let mut settings: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(python.join("settings.json")).unwrap())
            .unwrap();
    let focus = if settings["curves"].get("focus").is_some() {
        "-focus"
    } else {
        ""
    };
    let (file, grids, stages) = (
        dir.join("settings.json"),
        dir.join("pixels"),
        dir.join("stages"),
    );
    std::fs::write(&file, settings.to_string()).unwrap();
    let ran = kento(&[
        Path::new("pixels"),
        &file,
        &Path::new(FIXTURES).join(original),
        Path::new("-o"),
        &grids,
    ]);
    let ok = |ran: &Output| {
        assert!(
            ran.status.success(),
            "{case}: {}",
            String::from_utf8_lossy(&ran.stderr)
        );
    };
    ok(&ran);
    let mut found = hashes_in(&grids);
    for decimals in [0, 1] {
        settings["curves"]["decimals"] = decimals.into();
        std::fs::write(&file, settings.to_string()).unwrap();
        let trace = dir.join(format!("trace-{decimals}.json"));
        let mut args = vec![Path::new("curves"), &file, &grids, Path::new("-o"), &trace];
        if decimals == 0 {
            args.extend([Path::new("--stages"), &stages]);
        }
        ok(&kento(&args));
        let bytes = std::fs::read(&trace).unwrap();
        let theirs = format!("trace-{decimals}{focus}.json");
        // not `assert_eq!`, which would print both traces whole
        assert!(
            bytes == std::fs::read(python.join(&theirs)).unwrap(),
            "curves-{case}/trace-{decimals}.json differs from Python's {theirs}"
        );
        found.push((format!("trace-{decimals}.json"), sha256(&bytes)));
    }
    // the settings file is left at 1 decimal
    let traced = dir.join("traced.json");
    ok(&kento(&[
        Path::new("trace"),
        &file,
        &Path::new(FIXTURES).join(original),
        Path::new("-o"),
        &traced,
    ]));
    assert!(
        std::fs::read(&traced).unwrap() == std::fs::read(dir.join("trace-1.json")).unwrap(),
        "curves-{case}: kento trace differs from pixels then curves"
    );
    let staged = hashes_in(&stages);
    let mut theirs: Vec<String> = std::fs::read_dir(&python)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".txt"))
        .collect();
    theirs.sort();
    assert!(!theirs.is_empty(), "{case}");
    let ours: Vec<&String> = staged.iter().map(|(name, _)| name).collect();
    assert!(
        ours == theirs.iter().collect::<Vec<_>>(),
        "curves-{case}: kento's stage files {ours:?} are not Python's {theirs:?}"
    );
    for (name, _) in &staged {
        assert!(
            std::fs::read(stages.join(name)).unwrap() == std::fs::read(python.join(name)).unwrap(),
            "curves-{case}/{name} differs from Python's"
        );
    }
    found.extend(staged);
    found.sort();
    found
}

#[test]
fn every_stage_hashes_as_recorded() {
    let pixels = cases()
        .into_iter()
        .map(|(name, original, settings)| (name.to_owned(), hashed(name, original, &settings)));
    let curves = curve_cases().into_iter().map(|(case, original)| {
        let found = curve_hashed(&case, &original);
        (format!("curves-{case}"), found)
    });
    let rectified = rectify_cases()
        .into_iter()
        .map(|(name, original, settings, sizes)| {
            let found = rectify_hashed(name, original, &settings, &sizes);
            (format!("rectify-{name}"), found)
        });
    let drawn = curve_cases()
        .into_iter()
        .map(|(case, _)| (format!("draw-{case}"), draw_hashed(&case)));
    let compared = ["png-discs"]
        .into_iter()
        .map(|case| (format!("compare-{case}"), compare_hashed(case)));
    let scored = curve_cases()
        .into_iter()
        .map(|(case, original)| (format!("score-{case}"), score_hashed(&case, &original)));
    let surveyed = curve_cases()
        .into_iter()
        .map(|(case, original)| (format!("survey-{case}"), survey_hashed(&case, &original)));
    let measured = curve_cases()
        .into_iter()
        .map(|(case, original)| (format!("measure-{case}"), measure_hashed(&case, &original)));
    let started = init_cases()
        .into_iter()
        .map(|(case, original, inks)| (format!("init-{case}"), init_hashed(case, original, inks)));
    let found: String = pixels
        .chain(curves)
        .chain(rectified)
        .chain(drawn)
        .chain(compared)
        .chain(scored)
        .chain(surveyed)
        .chain(measured)
        .chain(started)
        .flat_map(|(name, files)| {
            files
                .into_iter()
                .map(move |(file, hash)| format!("{hash}  {name}/{file}\n"))
        })
        .collect();
    let recorded = Path::new(FIXTURES).join("stages.sha256");
    if std::env::var_os("KENTO_BLESS").is_some() {
        std::fs::write(&recorded, &found).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&recorded).unwrap_or_default();
    assert!(
        found == expected,
        "the stages' hashes differ from tests/fixtures/stages.sha256 on {} {}.\nFound:\n{found}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
}

/// The PPM is the same for every file of the same pixels, and another for a picture a pixel apart, so its hash tells
/// one picture from another where the files' own can't.
#[test]
fn decode_gives_the_same_bytes_however_the_pixels_are_stored() {
    let dir = scratch("decode-same");
    let jpeg = std::fs::read(Path::new(FIXTURES).join("great-wave.jpg")).unwrap();
    let given = |name: &str, bytes: &[u8]| {
        let file = dir.join(name);
        std::fs::write(&file, bytes).unwrap();
        decoded(&file, &dir)
    };
    let ppm = given("original.jpg", &jpeg);
    // a comment after the start-of-image marker, its length counting its own two bytes: metadata, as a server may add
    let comment = b"\xFF\xFE\x00\x08served";
    let commented = [&jpeg[..2], comment, &jpeg[2..]].concat();
    assert!(
        given("commented.jpg", &commented) == ppm,
        "a comment changed the pixels"
    );
    // the same coefficients coded another way, which no metadata stripped from both files would show
    let fixture = |name: &str| decoded(&Path::new(FIXTURES).join(name), &dir);
    assert!(
        fixture("great-wave-444-progressive.jpg") == fixture("great-wave-444.jpg"),
        "a lossless re-code changed the pixels"
    );
    // the same pixels stored as a PNG
    let header = b"P6\n1200 806\n255\n";
    assert!(ppm.starts_with(header));
    let png_of = |pixels: &[u8]| {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, 1200, 806);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(pixels).unwrap();
        writer.finish().unwrap();
        file
    };
    let mut pixels = ppm[header.len()..].to_vec();
    assert!(
        given("stored.png", &png_of(&pixels)) == ppm,
        "a PNG of the same pixels gives others"
    );
    *pixels.last_mut().unwrap() ^= 1;
    assert!(
        given("changed.png", &png_of(&pixels)) != ppm,
        "a changed pixel wasn't seen"
    );
}

#[test]
fn decode_refuses_what_kento_doesnt_read_and_writes_nothing() {
    let dir = scratch("decode-refused");
    let out = dir.join("out.ppm");
    let short = dir.join("short.jpg");
    let jpeg = std::fs::read(Path::new(FIXTURES).join("great-wave.jpg")).unwrap();
    std::fs::write(&short, &jpeg[..5000]).unwrap();
    let text = dir.join("page.html");
    std::fs::write(&text, "<!doctype html>").unwrap();
    for (original, why) in [
        (short, "original: JPEG: it stops early"),
        (text, "original: The image format could not be determined"),
        (
            Path::new(FIXTURES).join("too-wide.jpg"),
            "original: it is 20000 × 10: kento reads up to 16384 pixels a side",
        ),
    ] {
        let args = [Path::new("decode"), &original, Path::new("-o"), &out];
        let ran = kento(&args);
        assert_eq!(ran.status.code(), Some(1), "{why}");
        let said = String::from_utf8(ran.stderr).unwrap();
        assert!(said.starts_with(&format!("kento: {why}")), "{said}");
        let ran = kento(&[&args[..], &[Path::new("--errors"), Path::new("json")]].concat());
        assert_eq!(ran.status.code(), Some(1), "{why}");
        let line: serde_json::Value = serde_json::from_slice(&ran.stderr).unwrap();
        assert_eq!(line["refused"], "original", "{line}");
        assert!(line["message"].as_str().unwrap().starts_with(why), "{line}");
        assert!(!out.exists(), "{why}");
    }
}

#[test]
fn a_region_is_the_rectified_size() {
    let dir = scratch("region-size");
    let out = dir.join("out");
    let settings_file = dir.join("settings.json");
    std::fs::write(
        &settings_file,
        settings(r#"{"region": [100, 50, 700, 450]}"#),
    )
    .unwrap();
    let original = Path::new(FIXTURES).join("great-wave.jpg");
    let ran = kento(&[
        Path::new("pixels"),
        &settings_file,
        &original,
        Path::new("-o"),
        &out,
        Path::new("--stages"),
    ]);
    assert!(ran.status.success());
    let rectified = std::fs::read(out.join("2-rectified.ppm")).unwrap();
    assert!(rectified.starts_with(b"P6\n600 400\n255\n"));
    assert_eq!(rectified.len(), b"P6\n600 400\n255\n".len() + 600 * 400 * 3);
}

#[test]
fn bad_settings_fail_with_the_reason() {
    let dir = scratch("bad-settings");
    let settings_file = dir.join("settings.json");
    std::fs::write(&settings_file, settings(r#"{"levelled": [60, 40]}"#)).unwrap();
    let original = Path::new(FIXTURES).join("great-wave-crop.png");
    let ran = kento(&[
        Path::new("pixels"),
        &settings_file,
        &original,
        Path::new("-o"),
        &dir.join("out"),
    ]);
    assert_eq!(ran.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&ran.stderr),
        "kento: settings: levelled is 60% to 40%: it must rise within 0% to 100%\n"
    );
}

#[test]
fn a_command_line_mistake_exits_2() {
    let ran = kento(&[Path::new("pixels"), Path::new("settings.json")]);
    // WASI 0.2 carries only success or failure out of a program, and Wasmtime turns a failure into 1
    let code = if common::in_wasm() { 1 } else { 2 };
    assert_eq!(ran.status.code(), Some(code));
    assert!(String::from_utf8_lossy(&ran.stderr).starts_with("kento: pixels takes two paths"));
}

#[test]
fn help_comes_for_kento_or_for_a_command() {
    let mistake = Some(if common::in_wasm() { 1 } else { 2 });
    let said = |ran: &Output| String::from_utf8_lossy(&ran.stdout).into_owned();
    let told = |ran: &Output| String::from_utf8_lossy(&ran.stderr).into_owned();
    // a bare kento: the usage alone, on standard error, as a mistake
    let bare = common::kento::<&str>(&[]);
    assert_eq!(bare.status.code(), mistake);
    assert!(said(&bare).is_empty());
    assert!(
        told(&bare).starts_with("usage: kento init"),
        "{}",
        told(&bare)
    );
    assert!(told(&bare).ends_with("`kento --help` says what each command does.\n"));
    // and with --errors json, a refusal of kind usage, as every other mistake is
    let bare_json = common::kento::<&str>(&["--errors", "json"]);
    assert_eq!(bare_json.status.code(), mistake);
    assert_eq!(
        told(&bare_json),
        "{\"refused\":\"usage\",\"message\":\"no command given\"}\n"
    );
    // --help: the usage and a line a command, on standard output
    let overview = common::kento::<&str>(&["--help"]);
    assert!(overview.status.success());
    assert!(
        said(&overview).contains("\n  measure   what kind of picture"),
        "{}",
        said(&overview)
    );
    assert!(said(&overview).lines().count() < 40);
    // a command's help, asked for either way
    let help = common::kento::<&str>(&["help", "curves"]);
    assert!(help.status.success());
    assert!(said(&help).starts_with("usage: kento curves"));
    assert!(said(&help).contains("--finest <by>"));
    assert_eq!(
        said(&common::kento::<&str>(&["curves", "--help"])),
        said(&help)
    );
    // a mistake: its reason, then the command's usage alone
    let wrong = common::kento::<&str>(&["svg", "trace.json"]);
    assert_eq!(wrong.status.code(), mistake);
    assert_eq!(
        told(&wrong),
        "kento: svg needs -o <picture.svg>\n\nusage: kento svg <trace.json> -o <picture.svg>\n\n\
         `kento svg --help` says more.\n"
    );
    let unknown = common::kento::<&str>(&["help", "nosuch"]);
    assert_eq!(unknown.status.code(), mistake);
    assert!(told(&unknown).starts_with("kento: no command nosuch\n\nusage: kento init"));
}

#[test]
fn without_stages_only_the_outputs_are_written() {
    let dir = scratch("no-stages");
    let settings_file = dir.join("settings.json");
    std::fs::write(&settings_file, settings("{}")).unwrap();
    let original = Path::new(FIXTURES).join("great-wave-crop.png");
    let out = dir.join("out");
    let ran = kento(&[
        Path::new("pixels"),
        &settings_file,
        &original,
        Path::new("-o"),
        &out,
    ]);
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let mut written: Vec<_> = std::fs::read_dir(&out)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    written.sort();
    assert_eq!(written, ["blocks.pgm"]);
    // 300 × 200 inks, the second ink's index being the largest value.
    let grid = std::fs::read(out.join("blocks.pgm")).unwrap();
    let header = b"P5\n300 200\n1\n";
    assert!(grid.starts_with(header));
    assert_eq!(grid.len(), header.len() + 300 * 200);
    assert!(grid[header.len()..].iter().all(|&ink| ink <= 1));
}

#[cfg(unix)]
#[test]
fn a_path_that_is_not_utf8_is_read_as_a_path() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let dir = scratch("not-utf8");
    let settings_file = dir.join("settings.json");
    std::fs::write(&settings_file, settings("{}")).unwrap();
    let original = dir.join(OsStr::from_bytes(b"\xff.png"));
    let ran = kento(&[
        Path::new("pixels"),
        &settings_file,
        &original,
        Path::new("-o"),
        &dir.join("out"),
    ]);
    if common::in_wasm() {
        // WASI 0.2's arguments are strings, so Wasmtime refuses the path before kento starts
        assert_eq!(ran.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&ran.stderr).contains("to utf-8"));
        assert!(!dir.join("out").exists());
        return;
    }
    assert_eq!(
        ran.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert!(String::from_utf8_lossy(&ran.stderr).contains("No such file"));
}

#[test]
fn the_line_and_the_spray_are_written_without_stages_at_the_keys_size() {
    let dir = scratch("line-spray-outputs");
    let settings_file = dir.join("settings.json");
    std::fs::write(
        &settings_file,
        keyed(
            r#"{"width": 140, "height": 100, "median": 3, "mode": 3}"#,
            r#"{"width": 70, "height": 50, "window": 5}"#,
            r#""line": {"threshold": 6}, "spray": {"threshold": 3.5, "over": [1, 2]}"#,
        ),
    )
    .unwrap();
    let original = Path::new(FIXTURES).join("great-wave-crop.png");
    let out = dir.join("out");
    let ran = kento(&[
        Path::new("pixels"),
        &settings_file,
        &original,
        Path::new("-o"),
        &out,
    ]);
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let mut written: Vec<_> = std::fs::read_dir(&out)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    written.sort();
    assert_eq!(written, ["blocks.pgm", "line.pgm", "spray.pgm"]);
    let header = b"P5\n70 50\n1\n";
    for name in ["line.pgm", "spray.pgm"] {
        let mask = std::fs::read(out.join(name)).unwrap();
        assert!(mask.starts_with(header), "{name}");
        assert_eq!(mask.len(), header.len() + 70 * 50, "{name}");
        assert!(mask[header.len()..].iter().all(|&v| v <= 1), "{name}");
    }
}

#[test]
fn a_key_with_neither_line_nor_spray_finds_nothing() {
    let dir = scratch("key-only");
    let settings_file = dir.join("settings.json");
    std::fs::write(
        &settings_file,
        keyed(
            r#"{"width": 140, "height": 100, "median": 3, "mode": 3}"#,
            r#"{"width": 70, "height": 50, "window": 5}"#,
            "",
        ),
    )
    .unwrap();
    let original = Path::new(FIXTURES).join("great-wave-crop.png");
    let out = dir.join("out");
    let ran = kento(&[
        Path::new("pixels"),
        &settings_file,
        &original,
        Path::new("-o"),
        &out,
        Path::new("--stages"),
    ]);
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert!(!out.join("line.pgm").exists() && !out.join("4-key-grey.pgm").exists());
    assert!(out.join("3-key-sized.ppm").exists());
}

#[test]
fn an_original_too_long_is_refused() {
    let dir = scratch("too-long");
    let settings_file = dir.join("settings.json");
    std::fs::write(&settings_file, settings("{}")).unwrap();
    // one byte over 512 MiB, sparse: nothing is written to the disk
    let original = dir.join("long.png");
    std::fs::File::create(&original)
        .unwrap()
        .set_len(512 * 1024 * 1024 + 1)
        .unwrap();
    let ran = kento(&[
        Path::new("pixels"),
        &settings_file,
        &original,
        Path::new("-o"),
        &dir.join("out"),
    ]);
    std::fs::remove_file(&original).unwrap();
    assert_eq!(ran.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&ran.stderr),
        "kento: original: its file is over 512 MiB, the most kento reads\n"
    );
}

#[test]
fn init_refuses_its_inks_before_it_reads_the_original() {
    let dir = scratch("starter-inks");
    let out = dir.join("settings.json");
    // the count is refused before the original is read: there is none
    let ran = kento(&[
        Path::new("init"),
        &dir.join("none.png"),
        Path::new("-o"),
        &out,
        Path::new("--inks"),
        Path::new("1"),
    ]);
    assert_eq!(ran.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&ran.stderr),
        "kento: the inks asked for are 1: they must be 2 to 256\n"
    );
    let ran = kento(&[
        Path::new("trace"),
        &dir.join("none.png"),
        Path::new("-o"),
        &dir.join("out.svg"),
        Path::new("--inks"),
        Path::new("257"),
    ]);
    assert_eq!(ran.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&ran.stderr),
        "kento: the inks asked for are 257: they must be 2 to 256\n"
    );
}

#[test]
fn a_picture_of_one_colour_has_no_starter() {
    let dir = scratch("starter-flat");
    let out = dir.join("settings.json");
    // one grey, from which no second ink can be surveyed
    let flat = dir.join("flat.png");
    image::RgbImage::from_pixel(8, 6, image::Rgb([200, 200, 200]))
        .save(&flat)
        .unwrap();
    for command in ["init", "trace"] {
        let ran = kento(&[Path::new(command), &flat, Path::new("-o"), &out]);
        assert_eq!(ran.status.code(), Some(1), "{command}");
        assert_eq!(
            String::from_utf8_lossy(&ran.stderr),
            "kento: the picture has fewer than two colours to trace\n",
            "{command}"
        );
        assert!(!out.exists(), "{command} wrote a file it refused");
    }
}
