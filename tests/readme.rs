//! The README's worked examples, run as it gives them: where it says what a command prints or how many bytes a trace
//! is, those must be the figures the command gives now.

mod common;

use std::path::{Path, PathBuf};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn readme() -> String {
    std::fs::read_to_string(Path::new(ROOT).join("README.md")).unwrap()
}

/// A directory of this test's own, empty, under the target directory.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("readme")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The README's one line of commands that starts with `start` and has `part` in it.
fn line<'a>(readme: &'a str, start: &str, part: &str) -> &'a str {
    let found: Vec<&str> = readme
        .lines()
        .filter(|line| line.starts_with(start) && line.contains(part))
        .collect();
    assert_eq!(found.len(), 1, "lines from {start:?} with {part:?}");
    found[0]
}

/// Runs each command of `line`, and gives what the last one printed. The files in `tests/` are the repository's, and
/// every other file, and the folder `out`, is in `dir`.
fn run(line: &str, dir: &Path) -> String {
    line.split(" && ").fold(String::new(), |_, command| {
        let args: Vec<PathBuf> = command
            .strip_prefix("kento ")
            .unwrap()
            .split(' ')
            .map(|arg| match arg {
                _ if arg.starts_with("tests/") => Path::new(ROOT).join(arg),
                _ if arg == "out" || arg.contains('.') => dir.join(arg),
                _ => PathBuf::from(arg),
            })
            .collect();
        let ran = common::kento(&args);
        assert!(
            ran.status.success(),
            "{command}: {}",
            String::from_utf8_lossy(&ran.stderr)
        );
        String::from_utf8(ran.stdout).unwrap()
    })
}

/// The size of a file in bytes, its thousands marked by a comma, as the README writes it.
fn bytes(file: &Path) -> String {
    let size = std::fs::metadata(file).unwrap().len();
    assert!((1_000..1_000_000).contains(&size), "{size} bytes");
    format!("{},{:03}", size / 1_000, size % 1_000)
}

#[test]
fn the_budget_example_gives_the_figures_it_shows() {
    let (readme, dir) = (readme(), scratch("budget"));
    run(line(&readme, "kento pixels ", " && kento curves "), &dir);
    let printed = run(line(&readme, "kento curves ", " --budget "), &dir);
    let shown = format!(
        "here `{}` for {} bytes where the settings alone give {}.",
        printed.trim_end(),
        bytes(&dir.join("great-wave-small.json")),
        bytes(&dir.join("great-wave.json"))
    );
    assert!(readme.contains(&shown), "README.md should say: {shown}");
}

#[test]
fn the_comparison_example_gives_the_figures_it_shows() {
    let (readme, dir) = (readme(), scratch("compare"));
    let printed = run(line(&readme, "kento compare ", " --size "), &dir);
    let shown = format!("here `{}`.", printed.trim_end());
    assert!(readme.contains(&shown), "README.md should say: {shown}");
}
