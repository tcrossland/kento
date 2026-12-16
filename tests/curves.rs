//! The curve stage run as a user runs it, through the `kento` binary: on grids the pixel stage wrote, and on grids
//! it must refuse.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

const SETTINGS: &str = r##"{"version": 1, "frame": [600, 400], "inks": ["#F7E8D0", "#1B2A4A", "#6F9FB5"],
    "names": ["paper", "night", "sea"],
    "blocks": {"width": 140, "height": 100, "median": 3, "mode": 3},
    "key": {"width": 70, "height": 50, "smooth": 3, "window": 5},
    "line": {"threshold": 6}, "spray": {"threshold": 3.5, "over": [1, 2]},
    "curves": {"grid": 2, "decimals": 1, "tolerance": 1.3, "min_area": 12,
               "focus": {"boxes": [[100, 100, 300, 200]], "detail": 3},
               "line": {"fill": "#1B2A4A", "tolerance": 0.9, "min_area": 4, "least": 1.2},
               "spray": {"fill": "#F7E8D0", "tolerance": 0.9, "min_area": 2}}}"##;

/// A directory of this test's own, empty, under the target directory.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("curves")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn kento(args: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kento"))
        .args(args)
        .output()
        .unwrap()
}

/// The settings written to `dir`, and the pixel stage run on the crop of the Great Wave into `dir/pixels`.
fn sorted(dir: &Path, settings: &str) -> (PathBuf, PathBuf) {
    let file = dir.join("settings.json");
    std::fs::write(&file, settings).unwrap();
    let grids = dir.join("pixels");
    let original = Path::new(FIXTURES).join("great-wave-crop.png");
    let ran = kento(&["pixels".as_ref(), &file, &original, "-o".as_ref(), &grids]);
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    (file, grids)
}

fn curves(settings: &Path, grids: &Path, out: &Path) -> Output {
    kento(&["curves".as_ref(), settings, grids, "-o".as_ref(), out])
}

/// What a refused run printed, having exited 1 and written nothing.
fn refused(settings: &Path, grids: &Path, out: &Path) -> String {
    let ran = curves(settings, grids, out);
    assert_eq!(ran.status.code(), Some(1));
    assert!(!out.exists(), "a refused run wrote a trace");
    String::from_utf8(ran.stderr).unwrap()
}

#[test]
fn the_grids_the_pixel_stage_wrote_are_traced() {
    let dir = scratch("traced");
    let (settings, grids) = sorted(&dir, SETTINGS);
    let out = dir.join("trace.json");
    let ran = curves(&settings, &grids, &out);
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let trace = std::fs::read_to_string(&out).unwrap();
    assert!(trace.starts_with(
        "{\"width\":1200,\"height\":800,\"layers\":[{\"name\":\"paper\",\"fill\":\"#F7E8D0\",\"d\":\"M0 0h1200v800h-1200z\"}"
    ));
    for name in ["night", "sea", "line", "spray"] {
        assert!(trace.contains(&format!("{{\"name\":\"{name}\"")), "{name}");
    }
}

#[test]
fn settings_without_curves_are_refused() {
    let dir = scratch("no-curves");
    let plain = &SETTINGS[..SETTINGS.find(r#""curves""#).unwrap()];
    let plain = format!("{} }}", plain.trim_end().trim_end_matches(','));
    let (settings, grids) = sorted(&dir, &plain);
    let said = refused(&settings, &grids, &dir.join("trace.json"));
    assert_eq!(
        said,
        "kento: settings: curves and names are needed to trace the grids\n"
    );
}

#[test]
fn a_missing_grid_is_named() {
    let dir = scratch("missing");
    let (settings, grids) = sorted(&dir, SETTINGS);
    std::fs::remove_file(grids.join("line.pgm")).unwrap();
    let said = refused(&settings, &grids, &dir.join("trace.json"));
    assert!(
        said.starts_with("kento: ") && said.contains("line.pgm: "),
        "{said}"
    );
}

#[test]
fn a_grid_of_another_size_is_refused() {
    let dir = scratch("resized");
    let (settings, grids) = sorted(&dir, SETTINGS);
    // the line's mask where the blocks belong: a true PGM, of the key's size
    std::fs::copy(grids.join("line.pgm"), grids.join("blocks.pgm")).unwrap();
    let said = refused(&settings, &grids, &dir.join("trace.json"));
    assert_eq!(
        said,
        "kento: blocks.pgm: it is 70 × 50, and the settings give 140 × 100\n"
    );
}

#[test]
fn a_pixel_that_is_no_ink_is_refused() {
    let dir = scratch("no-ink");
    let (settings, grids) = sorted(&dir, SETTINGS);
    let mut blocks = b"P5\n140 100\n255\n".to_vec();
    blocks.extend(std::iter::repeat_n(7u8, 140 * 100));
    std::fs::write(grids.join("blocks.pgm"), blocks).unwrap();
    let said = refused(&settings, &grids, &dir.join("trace.json"));
    assert_eq!(
        said,
        "kento: blocks.pgm: it holds a pixel of 7, and the last of the 3 inks is 2\n"
    );
}

#[test]
fn a_grid_cut_short_is_refused() {
    let dir = scratch("short");
    let (settings, grids) = sorted(&dir, SETTINGS);
    let spray = std::fs::read(grids.join("spray.pgm")).unwrap();
    std::fs::write(grids.join("spray.pgm"), &spray[..spray.len() - 10]).unwrap();
    let said = refused(&settings, &grids, &dir.join("trace.json"));
    assert!(
        said.starts_with("kento: spray.pgm: it is cut short"),
        "{said}"
    );
}

#[test]
fn the_pixel_stage_ignores_curves() {
    // the same pixels with and without `names` and `curves` in the settings
    let with = scratch("with-curves");
    let (_, traced) = sorted(&with, SETTINGS);
    let without = scratch("without-curves");
    let plain = &SETTINGS[..SETTINGS.find(r#""curves""#).unwrap()];
    let plain = format!("{} }}", plain.trim_end().trim_end_matches(','))
        .replace(r#""names": ["paper", "night", "sea"],"#, "");
    let (_, bare) = sorted(&without, &plain);
    for name in ["blocks.pgm", "line.pgm", "spray.pgm"] {
        assert_eq!(
            std::fs::read(traced.join(name)).unwrap(),
            std::fs::read(bare.join(name)).unwrap(),
            "{name}"
        );
    }
}

/// The names of the files in `dir`, in order.
fn files_in(dir: &Path, ending: &str) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(ending))
        .collect();
    names.sort();
    names
}

/// Each case in `tests/fixtures/curves`: the pixel stage's grids, and their loops, corners and cubics against the
/// ones comic-spec's Python made of the same grids, each cubic's floats bit for bit.
#[test]
fn the_loops_and_cubics_are_the_ones_python_makes() {
    let cases = Path::new(FIXTURES).join("curves");
    for line in std::fs::read_to_string(cases.join("cases.txt"))
        .unwrap()
        .lines()
    {
        let (case, original) = line.split_once(' ').unwrap();
        let dir = scratch(&format!("curves-{case}"));
        let settings = cases.join(case).join("settings.json");
        let (grids, stages) = (dir.join("pixels"), dir.join("stages"));
        let original = Path::new(FIXTURES).join(original);
        let ran = kento(&[
            "pixels".as_ref(),
            &settings,
            &original,
            "-o".as_ref(),
            &grids,
        ]);
        assert!(ran.status.success(), "{case}");
        let ran = kento(&[
            "curves".as_ref(),
            &settings,
            &grids,
            "-o".as_ref(),
            &dir.join("trace.json"),
            "--stages".as_ref(),
            &stages,
        ]);
        assert!(
            ran.status.success(),
            "{case}: {}",
            String::from_utf8_lossy(&ran.stderr)
        );
        let expected = files_in(&cases.join(case), ".txt");
        assert!(!expected.is_empty(), "{case}");
        assert_eq!(files_in(&stages, ""), expected, "{case}");
        for name in expected {
            // not `assert_eq!`, which would print both files whole
            assert!(
                std::fs::read(stages.join(&name)).unwrap()
                    == std::fs::read(cases.join(case).join(&name)).unwrap(),
                "{case}/{name} differs from Python's"
            );
        }
    }
}

/// Every case at 0 and 1 decimals, without a focus and with one (its own, or `focus.json`), against the trace
/// comic-spec's Python `document` writes from the same grids and sizes, byte for byte.
#[test]
fn the_traces_are_the_ones_python_writes() {
    let cases = Path::new(FIXTURES).join("curves");
    let read = |path: PathBuf| -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    };
    let lent = read(cases.join("focus.json"));
    for line in std::fs::read_to_string(cases.join("cases.txt"))
        .unwrap()
        .lines()
    {
        let (case, original) = line.split_once(' ').unwrap();
        let dir = scratch(&format!("trace-{case}"));
        let settings = read(cases.join(case).join("settings.json"));
        let (file, grids) = (dir.join("settings.json"), dir.join("pixels"));
        std::fs::write(&file, settings.to_string()).unwrap();
        let original = Path::new(FIXTURES).join(original);
        let ran = kento(&["pixels".as_ref(), &file, &original, "-o".as_ref(), &grids]);
        assert!(ran.status.success(), "{case}");
        let own = settings["curves"].get("focus").unwrap_or(&lent);
        for decimals in [0, 1] {
            let mut traces = Vec::new();
            for (suffix, focus) in [("", None), ("-focus", Some(own))] {
                let mut settings = settings.clone();
                settings["curves"]["decimals"] = decimals.into();
                let curved = settings["curves"].as_object_mut().unwrap();
                match focus {
                    Some(focus) => curved.insert("focus".into(), focus.clone()),
                    None => curved.remove("focus"),
                };
                std::fs::write(&file, settings.to_string()).unwrap();
                let out = dir.join("trace.json");
                let ran = curves(&file, &grids, &out);
                assert!(
                    ran.status.success(),
                    "{case}: {}",
                    String::from_utf8_lossy(&ran.stderr)
                );
                let name = format!("trace-{decimals}{suffix}.json");
                let expected = std::fs::read(cases.join(case).join(&name)).unwrap();
                // not `assert_eq!`, which would print both traces whole
                assert!(
                    std::fs::read(&out).unwrap() == expected,
                    "{case}/{name} differs from Python's"
                );
                traces.push(expected);
            }
            assert_ne!(traces[0], traces[1], "{case}: its focus changes nothing");
        }
    }
}
