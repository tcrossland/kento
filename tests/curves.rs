//! The curve stage run as a user runs it, through the `kento` binary: on grids the pixel stage wrote, and on grids
//! it must refuse; and what `kento trace` refuses.

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;

use sha2::Digest;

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
    common::kento(args)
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
fn work_is_reported_a_line_a_fitted_layer_and_changes_nothing() {
    let dir = scratch("work");
    let (settings, grids) = sorted(&dir, SETTINGS);
    let (plain, measured) = (dir.join("plain.json"), dir.join("measured.json"));
    assert!(curves(&settings, &grids, &plain).status.success());
    let ran = kento(&[
        "curves".as_ref(),
        &settings,
        &grids,
        "-o".as_ref(),
        &measured,
        "--work".as_ref(),
    ]);
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        std::fs::read(&plain).unwrap(),
        std::fs::read(&measured).unwrap()
    );
    let lines: Vec<String> = String::from_utf8(ran.stderr)
        .unwrap()
        .lines()
        .map(String::from)
        .collect();
    assert_eq!(lines.len(), 4, "{lines:?}");
    for (line, name) in lines.iter().zip(["night", "sea", "line", "spray"]) {
        assert!(
            line.starts_with(&format!("{{\"layer\":\"{name}\",\"loops\":")),
            "{line}"
        );
    }
}

#[test]
fn a_run_whose_trace_cant_be_written_reports_no_work() {
    let dir = scratch("work-unwritten");
    let (settings, grids) = sorted(&dir, SETTINGS);
    let out = dir.join("missing").join("trace.json");
    let ran = kento(&[
        "curves".as_ref(),
        &settings,
        &grids,
        "-o".as_ref(),
        &out,
        "--work".as_ref(),
    ]);
    assert_eq!(ran.status.code(), Some(1));
    let said = String::from_utf8(ran.stderr).unwrap();
    assert!(said.contains("trace.json"), "{said}");
    assert!(!said.contains("\"layer\""), "{said}");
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
        "kento: settings: curves and names are needed to trace\n"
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

/// Each search `budgets.json` lists, against the trace and `by` comic-spec's `within` finds on the same grids, or
/// its refusal when the coarsest trace is over the budget.
#[test]
fn a_search_finds_what_comic_specs_within_finds() {
    let cases = Path::new(FIXTURES).join("curves");
    let read = |path: PathBuf| -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    };
    let originals: std::collections::HashMap<String, String> =
        std::fs::read_to_string(cases.join("cases.txt"))
            .unwrap()
            .lines()
            .map(|line| {
                let (case, original) = line.split_once(' ').unwrap();
                (case.to_string(), original.to_string())
            })
            .collect();
    let searches = read(cases.join("budgets.json"));
    let searches = searches.as_array().unwrap();
    assert!(searches.len() >= 9);
    let (mut found, mut halved) = (0, 0);
    for (n, search) in searches.iter().enumerate() {
        let case = search["case"].as_str().unwrap();
        let dir = scratch(&format!("budget-{n}"));
        let mut settings = read(cases.join(case).join("settings.json"));
        settings["curves"] = search["curves"].clone();
        let (file, grids) = (dir.join("settings.json"), dir.join("pixels"));
        std::fs::write(&file, settings.to_string()).unwrap();
        let original = Path::new(FIXTURES).join(&originals[case]);
        let ran = kento(&["pixels".as_ref(), &file, &original, "-o".as_ref(), &grids]);
        assert!(ran.status.success(), "{case}");
        let (budget, finest) = (search["budget"].to_string(), search["finest"].to_string());
        let out = dir.join("trace.json");
        let ran = kento(&[
            "curves".as_ref(),
            file.as_path(),
            &grids,
            "-o".as_ref(),
            &out,
            "--budget".as_ref(),
            budget.as_ref(),
            "--finest".as_ref(),
            finest.as_ref(),
        ]);
        let said = String::from_utf8_lossy(&ran.stderr);
        match search.get("by") {
            Some(by) => {
                assert!(ran.status.success(), "{case} {n}: {said}");
                let expected =
                    std::fs::read(cases.join(case).join(search["trace"].as_str().unwrap()))
                        .unwrap();
                assert!(
                    std::fs::read(&out).unwrap() == expected,
                    "{case} {n}: the trace differs from Python's"
                );
                let line: serde_json::Value = serde_json::from_slice(&ran.stdout).unwrap();
                let (by, kentos) = (by.as_f64().unwrap(), line["by"].as_f64().unwrap());
                assert_eq!(
                    kentos.to_bits(),
                    by.to_bits(),
                    "{case} {n}: by {kentos}, not {by}"
                );
                assert!(
                    ran.stdout.ends_with(b"}\n")
                        && ran.stdout.iter().filter(|&&b| b == b'\n').count() == 1
                );
                found += 1;
                halved += usize::from(![search["finest"].as_f64().unwrap(), 8.0].contains(&by));
            }
            None => {
                assert_eq!(ran.status.code(), Some(1), "{case} {n}");
                assert!(!out.exists(), "a refused search wrote a trace");
                assert!(ran.stdout.is_empty());
                let message = format!(
                    "budget: the coarsest trace, 8 times as coarse, is {} bytes, over the budget of {}",
                    search["coarsest"], search["budget"]
                );
                assert_eq!(said, format!("kento: {message}\n"));
                // and as a line of JSON, the two sizes beside the same words
                let ran = kento(&[
                    "curves".as_ref(),
                    file.as_path(),
                    &grids,
                    "-o".as_ref(),
                    &out,
                    "--budget".as_ref(),
                    budget.as_ref(),
                    "--finest".as_ref(),
                    finest.as_ref(),
                    "--errors".as_ref(),
                    "json".as_ref(),
                ]);
                assert_eq!(ran.status.code(), Some(1), "{case} {n}");
                assert_eq!(
                    String::from_utf8(ran.stderr).unwrap(),
                    format!(
                        "{{\"refused\":\"budget\",\"message\":\"{message}\",\"coarsest\":{},\"budget\":{}}}\n",
                        search["coarsest"], search["budget"]
                    )
                );
            }
        }
    }
    // the finest fitting, halving, and the coarsest over the budget, each met
    assert!(
        found > halved && halved > 0 && found < searches.len(),
        "{found} {halved}"
    );
}

#[test]
fn trace_checks_the_settings_before_it_reads_the_original() {
    let dir = scratch("trace-no-curves");
    let file = dir.join("settings.json");
    let plain = &SETTINGS[..SETTINGS.find(r#""curves""#).unwrap()];
    std::fs::write(
        &file,
        format!("{} }}", plain.trim_end().trim_end_matches(',')),
    )
    .unwrap();
    let out = dir.join("trace.json");
    // the original isn't there, and the settings are refused first
    let ran = kento(&[
        "trace".as_ref(),
        &file,
        &dir.join("none.png"),
        "-o".as_ref(),
        &out,
    ]);
    assert_eq!(ran.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(ran.stderr).unwrap(),
        "kento: settings: curves and names are needed to trace\n"
    );
    assert!(!out.exists());
}

#[test]
fn every_command_checks_what_it_needs_before_it_reads_the_original() {
    let dir = scratch("refused-before-reading");
    // no inks or blocks: `pixels` and `trace` need both, `rectify` neither
    let bare = dir.join("bare.json");
    std::fs::write(&bare, r#"{"version": 1, "frame": [600, 400]}"#).unwrap();
    let unsorted = dir.join("unsorted.json");
    let blocks = r#""blocks": {"width": 140, "height": 100, "median": 3, "mode": 3},"#;
    assert!(SETTINGS.contains(blocks));
    std::fs::write(&unsorted, SETTINGS.replace(blocks, "")).unwrap();
    let (none, out) = (dir.join("none.png"), dir.join("out"));
    let needs = "kento: settings: inks and blocks are needed to sort the pixels\n";
    for (args, said) in [
        (vec!["pixels".as_ref(), bare.as_path()], needs),
        (vec!["trace".as_ref(), unsorted.as_path()], needs),
        (
            vec![
                "rectify".as_ref(),
                bare.as_path(),
                "--size".as_ref(),
                "0x5".as_ref(),
            ],
            "kento: the size is 0 × 5: it has no area\n",
        ),
        (
            vec![
                "rectify".as_ref(),
                bare.as_path(),
                "--size".as_ref(),
                "16385x1".as_ref(),
            ],
            "kento: the size is 16385 × 1: it must be at most 16384 a side and 100000000 pixels in all\n",
        ),
    ] {
        let mut args: Vec<&Path> = args;
        // the original isn't there, and what was asked for is refused first
        args.extend([none.as_path(), "-o".as_ref(), out.as_path()]);
        let ran = kento(&args);
        assert_eq!(ran.status.code(), Some(1), "{args:?}");
        assert_eq!(String::from_utf8(ran.stderr).unwrap(), said, "{args:?}");
        assert!(!out.exists());
    }
}

#[test]
fn trace_names_an_original_it_cant_read() {
    let dir = scratch("trace-no-original");
    let file = dir.join("settings.json");
    std::fs::write(&file, SETTINGS).unwrap();
    let (original, out) = (dir.join("none.png"), dir.join("trace.json"));
    let ran = kento(&["trace".as_ref(), &file, &original, "-o".as_ref(), &out]);
    assert_eq!(ran.status.code(), Some(1));
    let said = String::from_utf8(ran.stderr).unwrap();
    assert!(
        said.starts_with(&format!("kento: {}: ", original.display())),
        "{said}"
    );
    assert!(!out.exists());
}

#[test]
fn draw_refuses_a_size_before_it_reads_the_trace_and_a_trace_too_long_unread() {
    let dir = scratch("draw-refused");
    let (none, out) = (dir.join("none.json"), dir.join("out.ppm"));
    let ran = kento(&[
        "draw".as_ref(),
        &none,
        "-o".as_ref(),
        &out,
        "--size".as_ref(),
        "16385x1".as_ref(),
    ]);
    assert_eq!(ran.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(ran.stderr).unwrap(),
        "kento: the size is 16385 × 1: it must be at most 16384 a side and 100000000 pixels in all\n"
    );
    // a file one byte longer than a trace may be, read no further than that byte
    let long = dir.join("long.json");
    let file = std::fs::File::create(&long).unwrap();
    file.set_len(kento::draw::MOST_TRACE_FILE + 1).unwrap();
    let ran = kento(&["draw".as_ref(), &long, "-o".as_ref(), &out]);
    assert_eq!(ran.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(ran.stderr).unwrap(),
        format!(
            "kento: trace: it is over {} bytes\n",
            kento::draw::MOST_TRACE_FILE
        )
    );
    assert!(!out.exists());
    // the file is sparse where the file system allows, but 257 MiB long all the same
    std::fs::remove_file(&long).unwrap();
}

#[test]
fn svg_writes_the_svg_comic_spec_wrote() {
    let dir = scratch("svg");
    let mut written = 0;
    for case in std::fs::read_dir(Path::new(FIXTURES).join("curves")).unwrap() {
        let case = case.unwrap().path();
        let Ok(wanted) = std::fs::read(case.join("trace-0.svg")) else {
            continue;
        };
        let out = dir.join(format!(
            "{}.svg",
            case.file_name().unwrap().to_str().unwrap()
        ));
        let ran = kento(&[
            "svg".as_ref(),
            &case.join("trace-0.json"),
            "-o".as_ref(),
            &out,
        ]);
        assert!(
            ran.status.success(),
            "{}",
            String::from_utf8_lossy(&ran.stderr)
        );
        assert!(std::fs::read(&out).unwrap() == wanted, "{}", case.display());
        written += 1;
    }
    assert_eq!(written, 8);
}

/// Each pair `compare.json` lists, against what comic-spec's `difference_pixels` makes of kento's drawings of the
/// two: the picture's SHA-256 and the pixels that differ. And a trace against itself changes nothing.
#[test]
fn compare_makes_the_picture_comic_spec_makes() {
    let cases = Path::new(FIXTURES).join("curves");
    let pairs: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(cases.join("compare.json")).unwrap())
            .unwrap();
    let pairs = pairs.as_array().unwrap();
    assert_eq!(pairs.len(), 8);
    let dir = scratch("compare");
    let out = dir.join("compare.ppm");
    for pair in pairs {
        let case = cases.join(pair["case"].as_str().unwrap());
        let (a, b) = (
            case.join(pair["a"].as_str().unwrap()),
            case.join(pair["b"].as_str().unwrap()),
        );
        let ran = kento(&["compare".as_ref(), &a, &b, "-o".as_ref(), &out]);
        assert!(
            ran.status.success(),
            "{}",
            String::from_utf8_lossy(&ran.stderr)
        );
        let line: serde_json::Value = serde_json::from_slice(&ran.stdout).unwrap();
        assert_eq!(line["changed"], pair["changed"], "{}", case.display());
        let picture = std::fs::read(&out).unwrap();
        assert_eq!(
            hex(&sha2::Sha256::digest(&picture)),
            pair["sha256"].as_str().unwrap(),
            "{}",
            case.display()
        );
        // the share, from the picture's own size
        let header = String::from_utf8_lossy(&picture[..20]);
        let mut size = header.split_ascii_whitespace().skip(1).take(2);
        let (w, h): (u64, u64) = (
            size.next().unwrap().parse().unwrap(),
            size.next().unwrap().parse().unwrap(),
        );
        let changed = pair["changed"].as_u64().unwrap();
        assert_eq!(
            line["share"].as_f64().unwrap(),
            changed as f64 / (w * h) as f64
        );
        assert!(ran.stdout.ends_with(b"}\n"));
        // the first against itself: nothing changed, the drawing faded
        let ran = kento(&["compare".as_ref(), &a, &a, "-o".as_ref(), &out]);
        assert!(ran.status.success());
        assert_eq!(ran.stdout, b"{\"changed\":0,\"share\":0.0}\n");
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn svg_refuses_a_trace_out_of_form_and_one_too_long_unread() {
    let dir = scratch("svg-refused");
    let out = dir.join("out.svg");
    let bad = dir.join("bad.json");
    std::fs::write(
        &bad,
        r##"{"width":4,"height":4,"layers":[{"name":"a","fill":"#000000","d":"M0 0h1\"/><script/>z"}]}"##,
    )
    .unwrap();
    let ran = kento(&["svg".as_ref(), &bad, "-o".as_ref(), &out]);
    assert_eq!(ran.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(ran.stderr).unwrap(),
        "kento: trace: layer a: byte 6 is '\"', where a command belongs\n"
    );
    assert!(!out.exists());
    // a file one byte longer than a trace may be, read no further than that byte
    let long = dir.join("long.json");
    let file = std::fs::File::create(&long).unwrap();
    file.set_len(kento::draw::MOST_TRACE_FILE + 1).unwrap();
    let ran = kento(&["svg".as_ref(), &long, "-o".as_ref(), &out]);
    assert_eq!(ran.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(ran.stderr).unwrap(),
        format!(
            "kento: trace: it is over {} bytes\n",
            kento::draw::MOST_TRACE_FILE
        )
    );
    assert!(!out.exists());
    std::fs::remove_file(&long).unwrap();
}

/// `compare` refuses traces whose frames differ without a size, either trace out of form, and a trace too long
/// unread past its bound; it refuses a size out of bounds and a wrong command line before it reads a trace.
#[test]
fn compare_refuses_what_it_cannot_compare() {
    let dir = scratch("compare-refused");
    let out = dir.join("out.ppm");
    let write = |name: &str, text: &str| {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        path
    };
    let paper = |w: u32, h: u32| {
        format!(
            r##"{{"width":{w},"height":{h},"layers":[{{"name":"paper","fill":"#FFFFFF","d":"M0 0h{w}v{h}h-{w}z"}}]}}"##
        )
    };
    let (small, large) = (
        write("small.json", &paper(4, 3)),
        write("large.json", &paper(8, 6)),
    );
    let bad = write(
        "bad.json",
        r##"{"width":4,"height":3,"layers":[{"name":"a","fill":"#000000","d":"M0 0 L1 1z"}]}"##,
    );
    let missing = dir.join("none.json");
    let run = |args: &[&Path]| {
        let ran = kento(args);
        (ran.status.code(), String::from_utf8(ran.stderr).unwrap())
    };
    let compare = |a: &Path, b: &Path, more: &[&str]| {
        let mut args: Vec<&Path> = vec!["compare".as_ref(), a, b, "-o".as_ref(), &out];
        args.extend(more.iter().map(Path::new));
        run(&args)
    };
    assert_eq!(
        compare(&small, &large, &[]),
        (
            Some(1),
            "kento: the traces' frames differ, 4 × 3 and 8 × 6: give a size to draw both at\n"
                .into()
        )
    );
    let (code, said) = compare(&small, &large, &["--size", "16x12"]);
    assert_eq!((code, said.as_str()), (Some(0), ""));
    std::fs::remove_file(&out).unwrap();
    for (a, b) in [(&bad, &small), (&small, &bad)] {
        let (code, said) = compare(a, b, &[]);
        assert_eq!(code, Some(1));
        assert!(said.starts_with("kento: trace: layer a: "), "{said}");
        assert!(!out.exists());
    }
    // the size is checked before either trace is read: neither exists
    let (code, said) = compare(&missing, &missing, &["--size", "0x10"]);
    assert_eq!(code, Some(1));
    assert!(said.starts_with("kento: the size "), "{said}");
    // a trace one byte too long, read no further than that byte, second as first
    let long = dir.join("long.json");
    let file = std::fs::File::create(&long).unwrap();
    file.set_len(kento::draw::MOST_TRACE_FILE + 1).unwrap();
    let over = format!(
        "kento: trace: it is over {} bytes\n",
        kento::draw::MOST_TRACE_FILE
    );
    assert_eq!(compare(&small, &long, &[]), (Some(1), over.clone()));
    assert_eq!(compare(&long, &small, &[]), (Some(1), over));
    assert!(!out.exists());
    std::fs::remove_file(&long).unwrap();
    let usage = Some(if common::in_wasm() { 1 } else { 2 });
    let (code, said) = run(&["compare".as_ref(), &small, "-o".as_ref(), &out]);
    assert_eq!(code, usage);
    assert!(
        said.contains("compare takes two paths, two traces; 1 given"),
        "{said}"
    );
    let (code, said) = run(&["compare".as_ref(), &small, &small]);
    assert_eq!(code, usage);
    assert!(said.contains("compare needs -o <picture.ppm>"), "{said}");
}

/// A settings file over `MOST_SETTINGS_FILE` is refused for its size, even one cut inside a character at the bound,
/// and before anything else is read.
#[test]
fn a_settings_file_over_its_most_bytes_is_refused() {
    let dir = scratch("settings-size");
    let most = kento::settings::MOST_SETTINGS_FILE as usize;
    let least = br#"{"version": 1, "frame": [60, 40]}"#;
    let (settings, out) = (dir.join("settings.json"), dir.join("out.ppm"));
    let missing = dir.join("none.png");
    let run = |args: &[&Path]| {
        let ran = kento(args);
        (ran.status.code(), String::from_utf8(ran.stderr).unwrap())
    };
    let rectify = |more: &[&str]| {
        let mut args: Vec<&Path> = vec![
            "rectify".as_ref(),
            settings.as_path(),
            missing.as_path(),
            "-o".as_ref(),
            out.as_path(),
        ];
        args.extend(more.iter().map(Path::new));
        run(&args)
    };
    let padded = |bytes: usize, tail: &[u8]| {
        let mut text = least.to_vec();
        text.resize(bytes, b' ');
        text.extend_from_slice(tail);
        std::fs::write(&settings, text).unwrap();
    };
    // at the bound, it is read, and the missing original is what's refused
    padded(most, b"");
    let (code, said) = rectify(&[]);
    assert_eq!(code, Some(1));
    assert!(said.contains("none.png"), "{said}");
    // one byte over, the settings are refused, in either form
    padded(most + 1, b"");
    let over = "settings: it is over 1048576 bytes";
    assert_eq!(rectify(&[]), (Some(1), format!("kento: {over}\n")));
    assert_eq!(
        rectify(&["--errors", "json"]),
        (
            Some(1),
            format!("{{\"refused\":\"settings\",\"message\":\"{over}\"}}\n")
        )
    );
    // an é whose first byte is the last one read is refused for the size, not as text that isn't UTF-8
    padded(most, "é}".as_bytes());
    assert_eq!(rectify(&[]), (Some(1), format!("kento: {over}\n")));
    assert!(!out.exists());
}

#[test]
fn errors_json_writes_each_refusal_as_one_line_of_json() {
    let dir = scratch("errors-json");
    let run = |args: &[&str]| {
        let args: Vec<&Path> = args.iter().map(Path::new).collect();
        let ran = kento(&args);
        (ran.status.code(), String::from_utf8(ran.stderr).unwrap())
    };
    let bad = dir.join("bad.json");
    std::fs::write(
        &bad,
        r##"{"width":4,"height":4,"layers":[{"name":"sea","fill":"#000000","d":"M0 0H1z"}]}"##,
    )
    .unwrap();
    let (bad, out) = (
        bad.to_str().unwrap(),
        dir.join("out").to_str().unwrap().to_string(),
    );
    let missing = dir.join("none.json");
    let missing = missing.to_str().unwrap();
    // a layer's refusal, for draw and svg, the flag before the command or after it
    let sea =
        r#"{"refused":"trace","message":"trace: layer sea: 'H' is no command here","layer":"sea"}"#;
    for args in [
        vec!["--errors", "json", "svg", bad, "-o", &out],
        vec!["svg", bad, "-o", &out, "--errors", "json"],
        vec!["draw", bad, "-o", &out, "--errors", "json"],
    ] {
        assert_eq!(run(&args), (Some(1), format!("{sea}\n")), "{args:?}");
    }
    // a file it can't read, named as the text form names it
    let (code, said) = run(&["svg", missing, "-o", &out, "--errors", "json"]);
    assert_eq!(code, Some(1));
    let line: serde_json::Value = serde_json::from_str(said.trim_end()).unwrap();
    assert_eq!(line["refused"], "file");
    let (_, text) = run(&["svg", missing, "-o", &out]);
    assert_eq!(
        format!("kento: {}\n", line["message"].as_str().unwrap()),
        text
    );
    assert_eq!(said.lines().count(), 1);
    // settings that aren't UTF-8, and a grid that isn't there, each named as kento's own kind
    let settings = dir.join("settings.json");
    std::fs::write(&settings, b"\xff").unwrap();
    let settings = settings.to_str().unwrap();
    let (code, said) = run(&["rectify", settings, missing, "-o", &out, "--errors", "json"]);
    assert_eq!(code, Some(1));
    assert_eq!(
        said,
        format!("{{\"refused\":\"settings\",\"message\":\"{settings}: not UTF-8 text\"}}\n")
    );
    let (file, _) = sorted(&dir, SETTINGS);
    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let file = file.to_str().unwrap();
    let (code, said) = run(&[
        "curves",
        file,
        empty.to_str().unwrap(),
        "-o",
        &out,
        "--errors",
        "json",
    ]);
    assert_eq!(code, Some(1));
    let line: serde_json::Value = serde_json::from_str(said.trim_end()).unwrap();
    assert_eq!(line["refused"], "grid", "{said}");
    // arguments it can't parse: the reason alone, without the usage, with exit 2 (under WASI only failure)
    let usage = Some(if common::in_wasm() { 1 } else { 2 });
    assert_eq!(
        run(&["svg", bad, "--errors", "json"]),
        (
            usage,
            "{\"refused\":\"usage\",\"message\":\"svg needs -o <picture.svg>\"}\n".into()
        )
    );
    // --errors text is the default, and a bad form is refused as text, with the usage
    assert_eq!(
        run(&["svg", bad, "-o", &out, "--errors", "text"]),
        run(&["svg", bad, "-o", &out])
    );
    let (code, said) = run(&["svg", bad, "-o", &out, "--errors", "yaml"]);
    assert_eq!(code, usage);
    assert!(
        said.starts_with("kento: --errors is text or json, not yaml\n\nusage: kento"),
        "{said}"
    );
    assert!(!dir.join("out").exists());
}

#[test]
fn score_refuses_what_it_can_before_it_reads_the_original() {
    let dir = scratch("score-refused");
    let (none, trace, line) = (
        dir.join("none.jpg"),
        dir.join("trace.json"),
        dir.join("line.pgm"),
    );
    let settings: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(Path::new(FIXTURES).join("curves/png-line-spray/settings.json"))
            .unwrap(),
    )
    .unwrap();
    let written = |name: &str, change: &dyn Fn(&mut serde_json::Value)| {
        let mut changed = settings.clone();
        change(&mut changed);
        let path = dir.join(name);
        std::fs::write(&path, changed.to_string()).unwrap();
        path
    };
    let refused = |args: &[&Path]| {
        let ran = kento(&[&[Path::new("score")], args].concat());
        assert_eq!(ran.status.code(), Some(1), "{args:?}");
        assert!(ran.stdout.is_empty());
        String::from_utf8(ran.stderr).unwrap()
    };
    // a frame out of bounds, before the trace is read
    let wide = written("wide.json", &|s| s["frame"] = serde_json::json!([16385, 1]));
    assert_eq!(
        refused(&[&wide, &none, &trace]),
        "kento: the frame is 16385 × 1: it must be at most 16384 a side and 100000000 pixels in all\n"
    );
    // without a trace, settings that can't sort the pixels
    let unsorted = written("unsorted.json", &|s| {
        s.as_object_mut().unwrap().remove("blocks");
    });
    assert_eq!(
        refused(&[&unsorted, &none]),
        "kento: settings: inks and blocks are needed to sort the pixels\n"
    );
    // focus boxes covering more than four frames, with a trace and without
    let boxed = written("boxed.json", &|s| {
        let whole = serde_json::json!([0, 0, 600, 400]);
        s["curves"]["focus"]["boxes"] =
            serde_json::json!([whole, whole, whole, whole, [0, 0, 1, 1]]);
    });
    for args in [vec![boxed.as_path(), &none, &trace], vec![&boxed, &none]] {
        assert_eq!(
            refused(&args),
            "kento: settings: curves.focus.boxes cover 1000521 pixels in all, each with 5 more every way for \
             SSIM's windows, more than 4 times the frame's 250100 counted the same way: each box is scored on \
             its own\n"
        );
    }
    // a trace that can't be drawn, and a line too large, before the original is read
    std::fs::write(&trace, r#"{"width":4,"height":4,"layers":[]}"#).unwrap();
    let ok = written("ok.json", &|_| {});
    assert_eq!(
        refused(&[&ok, &none, &trace]),
        "kento: trace: it has no layers\n"
    );
    std::fs::write(&trace, r##"{"width":4,"height":4,"layers":[{"name":"paper","fill":"#FFFFFF","d":"M0 0h4v4h-4z"}]}"##).unwrap();
    let mut pgm = b"P5 16385 1 1\n".to_vec();
    pgm.resize(pgm.len() + 16385, 0);
    std::fs::write(&line, pgm).unwrap();
    assert_eq!(
        refused(&[&ok, &none, &trace, Path::new("--line"), &line]),
        "kento: the line's size is 16385 × 1: it must be at most 16384 a side and 100000000 pixels in all\n"
    );
    // and then the original, which isn't there, with no difference picture written
    assert!(refused(&[&ok, &none, &trace]).starts_with(&format!("kento: {}", none.display())));
    let diff = dir.join("diff.pgm");
    let said = refused(&[&ok, &none, &trace, Path::new("--diff"), &diff]);
    assert!(said.starts_with(&format!("kento: {}", none.display())));
    assert!(!diff.exists());
    // with several traces, each one's form, its path data included, before the original, the refusal naming it
    let bad = dir.join("bad.json");
    std::fs::write(
        &bad,
        r##"{"width":4,"height":4,"layers":[{"name":"paper","fill":"#FFFFFF","d":"M0 0H4z"}]}"##,
    )
    .unwrap();
    assert_eq!(
        refused(&[&ok, &none, &trace, &bad]),
        format!(
            "kento: {}: trace: layer paper: 'H' is no command here\n",
            bad.display()
        )
    );
    let said: serde_json::Value = serde_json::from_str(&refused(&[
        &ok,
        &none,
        &trace,
        &bad,
        Path::new("--errors"),
        Path::new("json"),
    ]))
    .unwrap();
    assert_eq!(said["refused"], "trace");
    assert_eq!(said["trace"], bad.display().to_string());
    assert_eq!(said["layer"], "paper");
    // with several traces, the line's size before any trace, and naming none
    let mut pgm = b"P5 16385 1 1\n".to_vec();
    pgm.resize(pgm.len() + 16385, 0);
    std::fs::write(&line, pgm).unwrap();
    let said: serde_json::Value = serde_json::from_str(&refused(&[
        &ok,
        &none,
        &bad,
        &trace,
        Path::new("--line"),
        &line,
        Path::new("--errors"),
        Path::new("json"),
    ]))
    .unwrap();
    assert_eq!(said["refused"], "asked");
    assert!(said.get("trace").is_none(), "{said}");
    // a later trace's point too far from the canvas is found when it is drawn, after the original, and named
    let far = dir.join("far.json");
    std::fs::write(
        &far,
        r##"{"width":4,"height":4,"layers":[{"name":"paper","fill":"#FFFFFF","d":"M0 0h1000000000v1z"}]}"##,
    )
    .unwrap();
    assert!(
        refused(&[&ok, &none, &trace, &far]).starts_with(&format!("kento: {}", none.display()))
    );
    let original = Path::new(FIXTURES).join("great-wave-crop.png");
    assert_eq!(
        refused(&[&ok, &original, &trace, &far]),
        format!(
            "kento: {}: trace: layer paper: a point lies too far from the canvas\n",
            far.display()
        )
    );
    // two good traces, then the original
    assert!(
        refused(&[&ok, &none, &trace, &trace]).starts_with(&format!("kento: {}", none.display()))
    );
}

/// A PNG of `width` × `height` RGB pixels, each `rgb`.
fn rgb_png(width: u32, height: u32, rgb: [u8; 3]) -> Vec<u8> {
    let pixels = rgb.repeat(width as usize * height as usize);
    png_of(width, height, &pixels)
}

/// A PNG of RGB pixels, row by row.
fn png_of(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(pixels).unwrap();
    writer.finish().unwrap();
    file
}

#[test]
fn score_scores_a_picture_as_the_trace_it_was_drawn_from() {
    let dir = scratch("score-picture");
    let fixture = Path::new(FIXTURES).join("curves/png-line-spray");
    let (settings, trace) = (fixture.join("settings.json"), fixture.join("trace-1.json"));
    let original = Path::new(FIXTURES).join("great-wave-crop.png");
    let scored = |args: &[&Path]| {
        let ran = kento(&[&[Path::new("score"), &settings, &original], args].concat());
        assert!(
            ran.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&ran.stderr)
        );
        String::from_utf8(ran.stdout).unwrap()
    };
    // the trace drawn at the frame's size, as score draws it, its pixels written unchanged as a PNG
    let (ppm, picture) = (dir.join("drawn.ppm"), dir.join("drawn.png"));
    let ran = kento(&[
        Path::new("draw"),
        &trace,
        Path::new("-o"),
        &ppm,
        Path::new("--size"),
        Path::new("600x400"),
    ]);
    assert!(ran.status.success());
    let drawn = std::fs::read(&ppm).unwrap();
    let header = b"P6\n600 400\n255\n";
    assert!(drawn.starts_with(header));
    std::fs::write(&picture, png_of(600, 400, &drawn[header.len()..])).unwrap();
    let as_picture = scored(&[Path::new("--picture"), &picture]);
    assert_eq!(as_picture, scored(&[&trace]));
    // with --diff, the same scores and the same difference
    let (a, b) = (dir.join("trace.pgm"), dir.join("picture.pgm"));
    assert_eq!(
        scored(&[&trace, Path::new("--diff"), &a]),
        scored(&[Path::new("--picture"), &picture, Path::new("--diff"), &b])
    );
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
    // the scores have no line, though pixels finds one: a picture has no layers
    let read: serde_json::Value = serde_json::from_str(&as_picture).unwrap();
    assert!(read.get("line").is_none(), "{read}");
}

#[test]
fn score_refuses_a_picture_before_it_reads_the_original() {
    let dir = scratch("score-picture-refused");
    let settings = Path::new(FIXTURES).join("curves/png-line-spray/settings.json");
    let (none, picture) = (dir.join("none.jpg"), dir.join("picture.png"));
    // settings that can't be scored, before the picture, which isn't there yet, is read
    let read: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
    let written = |name: &str, change: &dyn Fn(&mut serde_json::Value)| {
        let mut changed = read.clone();
        change(&mut changed);
        let path = dir.join(name);
        std::fs::write(&path, changed.to_string()).unwrap();
        path
    };
    let wide = written("wide.json", &|s| s["frame"] = serde_json::json!([16385, 1]));
    let boxed = written("boxed.json", &|s| {
        let whole = serde_json::json!([0, 0, 600, 400]);
        s["curves"]["focus"]["boxes"] =
            serde_json::json!([whole, whole, whole, whole, [0, 0, 1, 1]]);
    });
    for (bad, said) in [
        (&wide, "kento: the frame is 16385"),
        (&boxed, "kento: settings: curves.focus.boxes"),
    ] {
        let ran = kento(&[
            Path::new("score"),
            bad,
            &none,
            Path::new("--picture"),
            &picture,
        ]);
        assert_eq!(ran.status.code(), Some(1));
        let stderr = String::from_utf8(ran.stderr).unwrap();
        assert!(stderr.starts_with(said), "{stderr}");
    }
    let refused = |more: &[&Path]| {
        let args = [
            &[
                Path::new("score"),
                &settings,
                &none,
                Path::new("--picture"),
                &picture,
            ],
            more,
        ]
        .concat();
        let ran = kento(&args);
        assert_eq!(ran.status.code(), Some(1), "{args:?}");
        assert!(ran.stdout.is_empty());
        String::from_utf8(ran.stderr).unwrap()
    };
    let with = |file: &[u8]| {
        std::fs::write(&picture, file).unwrap();
        refused(&[])
    };
    // another size than the frame's
    assert_eq!(
        with(&rgb_png(300, 200, [0, 0, 0])),
        "kento: picture: it is 300 × 200: it must be the frame's size, 600 × 400\n"
    );
    // too large, from its header
    assert_eq!(
        with(&rgb_png(16385, 1, [0, 0, 0])),
        "kento: picture: it is 16385 × 1: kento reads up to 16384 pixels a side and 150 megapixels\n"
    );
    // cut short
    let whole = std::fs::read(Path::new(FIXTURES).join("great-wave-crop.png")).unwrap();
    assert!(with(&whole[..whole.len() / 2]).starts_with("kento: picture: PNG: "));
    // neither PNG nor JPEG
    assert!(with(b"P6\n1 1\n255\n\0\0\0").starts_with("kento: picture: "));
    // one byte over 512 MiB, sparse: nothing is written to the disk
    std::fs::File::create(&picture)
        .unwrap()
        .set_len(512 * 1024 * 1024 + 1)
        .unwrap();
    let said = refused(&[]);
    std::fs::remove_file(&picture).unwrap();
    assert_eq!(
        said,
        "kento: picture: its file is over 512 MiB, the most kento reads\n"
    );
    // a pixel that isn't opaque
    let mut pixels = [0xF7, 0xE8, 0xD0, 0xFF].repeat(600 * 400);
    pixels[3] = 0;
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, 600, 400);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels).unwrap();
    writer.finish().unwrap();
    assert_eq!(
        with(&file),
        "kento: picture: PNG: it has pixels that aren't opaque: render it on a background, as `rsvg-convert -b \
         white` does\n"
    );
    // its kind under --errors json
    std::fs::write(&picture, rgb_png(300, 200, [0, 0, 0])).unwrap();
    let said: serde_json::Value =
        serde_json::from_str(&refused(&[Path::new("--errors"), Path::new("json")])).unwrap();
    assert_eq!(said["refused"], "picture");
    // a picture that fits, and then the original, which isn't there, with no difference picture written
    std::fs::write(&picture, rgb_png(600, 400, [0xF7, 0xE8, 0xD0])).unwrap();
    let diff = dir.join("diff.pgm");
    let said = refused(&[Path::new("--diff"), &diff]);
    assert!(
        said.starts_with(&format!("kento: {}", none.display())),
        "{said}"
    );
    assert!(!diff.exists());
}

#[test]
fn survey_refuses_what_it_can_before_it_reads_the_original() {
    let dir = scratch("survey-refused");
    let none = dir.join("none.jpg");
    // no inks or blocks: a survey needs neither
    let bare = dir.join("bare.json");
    std::fs::write(&bare, r#"{"version": 1, "frame": [600, 400]}"#).unwrap();
    // a focus box off the frame has no pixel in the picture
    let mut settings: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(Path::new(FIXTURES).join("curves/png-line-spray/settings.json"))
            .unwrap(),
    )
    .unwrap();
    settings["curves"]["focus"]["boxes"] = serde_json::json!([[700, 0, 800, 100]]);
    let off = dir.join("off.json");
    std::fs::write(&off, settings.to_string()).unwrap();
    // five boxes over the whole frame cover the picture five times
    settings["curves"]["focus"]["boxes"] = serde_json::json!(vec![[0, 0, 600, 400]; 5]);
    let five = dir.join("five.json");
    std::fs::write(&five, settings.to_string()).unwrap();
    // a box that rounds away in a frame of one pixel still covers much of the picture at a larger size
    settings["frame"] = serde_json::json!([1, 1]);
    settings["curves"]["focus"]["boxes"] = serde_json::json!(vec![[0.6, 0.0, 1.0, 1.0]; 11]);
    let thin = dir.join("thin.json");
    std::fs::write(&thin, settings.to_string()).unwrap();
    for (settings, more, said) in [
        (
            &bare,
            vec!["--colours", "0"],
            "kento: the colours asked for are 0: they must be 1 to 256\n",
        ),
        (
            &bare,
            vec!["--colours", "257"],
            "kento: the colours asked for are 257: they must be 1 to 256\n",
        ),
        (
            &bare,
            vec!["--colours", "8", "--size", "16385x1"],
            "kento: the size is 16385 × 1: it must be at most 16384 a side and 100000000 pixels in all\n",
        ),
        (
            &bare,
            vec!["--colours", "8", "--focus"],
            "kento: --focus surveys curves.focus.boxes, and the settings have none\n",
        ),
        (
            &bare,
            vec!["--colours", "64", "--accents", "0"],
            "kento: --accents asks for 0 colours: it must be 1 to 256\n",
        ),
        (
            &bare,
            vec!["--colours", "64", "--more", "257"],
            "kento: --more asks for 257 colours: it must be 1 to 256\n",
        ),
        (
            &bare,
            vec!["--colours", "64", "--more", "2"],
            "kento: --more adds to the settings' inks, and the settings have none\n",
        ),
        (
            &bare,
            vec!["--colours", "64", "--hues", "0"],
            "kento: --hues asks for 0 colours: it must be 1 to 256\n",
        ),
        (
            &bare,
            vec!["--colours", "64", "--hues", "257"],
            "kento: --hues asks for 257 colours: it must be 1 to 256\n",
        ),
        (
            &off,
            vec!["--colours", "8", "--focus"],
            "kento: --focus surveys curves.focus.boxes, and none has a pixel in the picture\n",
        ),
        (
            &five,
            vec!["--colours", "8", "--focus"],
            "kento: --focus surveys curves.focus.boxes, which cover 1200000 pixels in all at 600 × 400, \
             more than 4 times the picture's 240000\n",
        ),
        (
            &thin,
            vec!["--colours", "8", "--focus", "--size", "1000x1000"],
            "kento: --focus surveys curves.focus.boxes, which cover 4400000 pixels in all at 1000 × 1000, \
             more than 4 times the picture's 1000000\n",
        ),
    ] {
        let mut args = vec![Path::new("survey"), settings, &none];
        args.extend(more.iter().map(Path::new));
        let ran = kento(&args);
        assert_eq!(ran.status.code(), Some(1), "{args:?}");
        assert!(ran.stdout.is_empty());
        assert_eq!(String::from_utf8(ran.stderr).unwrap(), said, "{args:?}");
    }
    // and then the original, which isn't there, with the box off the frame but no --focus
    let ran = kento(&[
        Path::new("survey"),
        &off,
        &none,
        Path::new("--colours"),
        Path::new("8"),
    ]);
    assert!(
        String::from_utf8(ran.stderr)
            .unwrap()
            .starts_with(&format!("kento: {}", none.display()))
    );
}

#[test]
fn measure_refuses_a_bad_size_before_it_reads_the_original() {
    let dir = scratch("measure-refused");
    let none = dir.join("none.jpg");
    // no inks or blocks: a measure needs neither
    let bare = dir.join("bare.json");
    std::fs::write(&bare, r#"{"version": 1, "frame": [600, 400]}"#).unwrap();
    let ran = kento(&[
        Path::new("measure"),
        &bare,
        &none,
        Path::new("--size"),
        Path::new("16385x1"),
    ]);
    assert_eq!(ran.status.code(), Some(1));
    assert!(ran.stdout.is_empty());
    assert_eq!(
        String::from_utf8(ran.stderr).unwrap(),
        "kento: the size is 16385 × 1: it must be at most 16384 a side and 100000000 pixels in all\n"
    );
    // and then the original, which isn't there
    let ran = kento(&[Path::new("measure"), &bare, &none]);
    assert_eq!(ran.status.code(), Some(1));
    assert!(
        String::from_utf8(ran.stderr)
            .unwrap()
            .starts_with(&format!("kento: {}", none.display()))
    );
}

#[test]
fn the_pages_own_great_wave_settings_are_at_its_size_and_trace_it_with_a_line() {
    // web/build.sh gives the browser page these settings for its Great Wave example
    let dir = scratch("page-great-wave");
    let settings = Path::new(env!("CARGO_MANIFEST_DIR")).join("web/examples/great-wave.json");
    let original = Path::new(FIXTURES).join("great-wave.jpg");
    // at the picture's own size, 1,200 × 806, as the test fixture's are not: the frame and the key, and the
    // blocks at half
    let read: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&settings).unwrap()).unwrap();
    assert_eq!(read["frame"], serde_json::json!([1200, 806]));
    let sides = |of: &serde_json::Value| [of["width"].as_u64(), of["height"].as_u64()];
    assert_eq!(sides(&read["key"]), [Some(1200), Some(806)]);
    assert_eq!(sides(&read["blocks"]), [Some(600), Some(403)]);
    let out = dir.join("trace.json");
    let ran = kento(&[
        Path::new("trace"),
        &settings,
        &original,
        Path::new("-o"),
        &out,
    ]);
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let trace: serde_json::Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    let names: Vec<&str> = trace["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["paper", "night", "sea", "line", "spray"]);
}

#[test]
fn the_pages_own_wheat_field_settings_are_at_its_size_and_trace_it_without_a_line() {
    // web/build.sh gives the browser page these settings for its painting example: the frame at the picture's
    // own size, 1,200 × 946, and the blocks at 800 wide, the most the page's Detail goes to
    let dir = scratch("page-wheat-field");
    let settings = Path::new(env!("CARGO_MANIFEST_DIR")).join("web/examples/wheat-field.json");
    let original = Path::new(FIXTURES).join("wheat-field.jpg");
    let read: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&settings).unwrap()).unwrap();
    assert_eq!(read["frame"], serde_json::json!([1200, 946]));
    let sides = |of: &serde_json::Value| [of["width"].as_u64(), of["height"].as_u64()];
    assert_eq!(sides(&read["blocks"]), [Some(800), Some(631)]);
    let out = dir.join("trace.json");
    let ran = kento(&[
        Path::new("trace"),
        &settings,
        &original,
        Path::new("-o"),
        &out,
    ]);
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let trace: serde_json::Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    let names: Vec<&str> = trace["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "cream", "cloud", "mint", "sky", "haze", "straw", "blue", "teal", "gold", "leaf",
            "ochre", "deep", "cypress", "dark"
        ]
    );
}
