use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use kento::decode::MOST_BYTES;
use kento::netpbm::MOST_GRID_BYTES;
use kento::{Grids, Stages};

const USAGE: &str = "\
usage: kento pixels <settings.json> <original> -o <dir> [--stages]
       kento curves <settings.json> <dir> -o <trace.json>
       kento --help | --version

  pixels    decode an original, rectify it (its region, corners, levels and saturation), resize it
            to the blocks' and the key's sizes and sort its pixels into inks (a median, each pixel's
            nearest ink, the mode of the inks about it, and `only`), as netpbm files in <dir>:
            blocks.pgm, each pixel's ink as its index in the settings' inks; and, when the settings
            have key with line or spray, the key's grey compared with its neighbourhood's median:
            line.pgm (the pixels darker than it) and spray.pgm (those lighter, over the spray's inks
            only), each 0 or 1 at the key's size
  --stages  write every intermediate picture, numbered in the order they are made; two made from
            the same picture share a number
  curves    trace the grids `pixels` wrote in <dir> as the settings' curves say, and write the
            trace as JSON: its width and height and its layers from the bottom up, each a name, a
            fill and SVG path data. It reads blocks.pgm, and line.pgm and spray.pgm when curves
            has a line or a spray. So far it checks the grids and writes the paper's layer alone";

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
enum Asked {
    Help,
    Version,
    Pixels {
        settings: PathBuf,
        original: PathBuf,
        out: PathBuf,
        stages: bool,
    },
    Curves {
        settings: PathBuf,
        grids: PathBuf,
        out: PathBuf,
    },
}

/// A command's arguments: its paths in order, what follows `-o`, and whether `--stages` was given. `flags` are
/// the options the command takes beside `-o`, and `kind` what `-o` names.
fn parsed(
    args: &[OsString],
    flags: &[&str],
    kind: &str,
) -> Result<(Vec<PathBuf>, Option<PathBuf>, bool), String> {
    let (mut positional, mut out, mut stages) = (Vec::new(), None, false);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.to_str() {
            Some("-o" | "--out") => {
                let given = rest
                    .next()
                    .filter(|d| !d.as_encoded_bytes().starts_with(b"-"));
                out = Some(PathBuf::from(given.ok_or_else(|| {
                    format!("-o needs a {kind} (write ./-name for one whose name starts with -)")
                })?));
            }
            Some("--stages") if flags.contains(&"--stages") => stages = true,
            _ if is_option(arg) => {
                return Err(format!("unknown option {}", arg.to_string_lossy()));
            }
            _ => positional.push(PathBuf::from(arg)),
        }
    }
    Ok((positional, out, stages))
}

/// What the arguments ask for. They are read as the system gives them, so a path that isn't UTF-8 is still a
/// path; an option or a command must be UTF-8.
fn asked(args: &[OsString]) -> Result<Asked, String> {
    match args.first().map(|a| a.to_str().unwrap_or("")) {
        None | Some("--help" | "-h") => Ok(Asked::Help),
        Some("--version" | "-V") => Ok(Asked::Version),
        Some("pixels") => {
            let (positional, out, stages) = parsed(&args[1..], &["--stages"], "directory")?;
            let [settings, original] = <[PathBuf; 2]>::try_from(positional).map_err(|given| {
                format!(
                    "pixels takes two paths, a settings file and an original; {} given",
                    given.len()
                )
            })?;
            let out = out.ok_or("pixels needs -o <dir>")?;
            Ok(Asked::Pixels {
                settings,
                original,
                out,
                stages,
            })
        }
        Some("curves") => {
            let (positional, out, _) = parsed(&args[1..], &[], "file")?;
            let [settings, grids] = <[PathBuf; 2]>::try_from(positional).map_err(|given| {
                format!(
                    "curves takes two paths, a settings file and the directory `pixels` wrote; {} given",
                    given.len()
                )
            })?;
            let out = out.ok_or("curves needs -o <trace.json>")?;
            Ok(Asked::Curves {
                settings,
                grids,
                out,
            })
        }
        Some(_) => Err(format!("unknown command {}", args[0].to_string_lossy())),
    }
}

/// Whether an argument is an option: it starts with `-` and is more than `-` alone.
fn is_option(arg: &OsStr) -> bool {
    let bytes = arg.as_encoded_bytes();
    bytes.len() > 1 && bytes[0] == b'-'
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The file's bytes, but no more than one past `most`: enough for `decode` to refuse a longer file, which is never
/// read whole, however long it is or if it has no end.
fn read_at_most(path: &Path, most: u64) -> Result<Vec<u8>, String> {
    let failed = |e: std::io::Error| format!("{}: {e}", path.display());
    let file = std::fs::File::open(path).map_err(failed)?;
    let length = file.metadata().map_err(failed)?.len();
    let mut bytes = Vec::with_capacity(length.min(most + 1) as usize);
    file.take(most + 1)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    Ok(bytes)
}

/// The settings in the file at `path`.
fn settings_at(path: &Path) -> Result<kento::Settings, String> {
    let text = String::from_utf8(read(path)?)
        .map_err(|_| format!("{}: not UTF-8 text", path.display()))?;
    kento::settings::parse(&text).map_err(|e| e.to_string())
}

fn pixels(settings: &Path, original: &Path, out: &Path, stages: bool) -> Result<(), String> {
    let settings = settings_at(settings)?;
    let original = read_at_most(original, MOST_BYTES)?;
    let keep = if stages {
        Stages::Kept
    } else {
        Stages::Skipped
    };
    let made = kento::pixels(original, &settings, keep).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    for (name, bytes) in made.outputs.iter().chain(&made.stages) {
        let path = out.join(name);
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

/// The curve stage on the grids in `dir`. A mask is read only when the settings trace it, and no grid is read
/// past the longest the settings allow.
fn curves(settings: &Path, dir: &Path, out: &Path) -> Result<(), String> {
    let settings = settings_at(settings)?;
    let traced = settings.curves.as_ref();
    let grid = |name: &str| read_at_most(&dir.join(name), MOST_GRID_BYTES);
    let mask = |asked: bool, name: &str| asked.then(|| grid(name)).transpose();
    let grids = Grids {
        blocks: grid("blocks.pgm")?,
        line: mask(traced.is_some_and(|c| c.line.is_some()), "line.pgm")?,
        spray: mask(traced.is_some_and(|c| c.spray.is_some()), "spray.pgm")?,
    };
    let text = kento::curves(&grids, &settings).map_err(|e| e.to_string())?;
    std::fs::write(out, text).map_err(|e| format!("{}: {e}", out.display()))
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    match asked(&args) {
        Ok(Asked::Help) => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Ok(Asked::Version) => {
            println!("kento {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Asked::Pixels {
            settings,
            original,
            out,
            stages,
        }) => finished(pixels(&settings, &original, &out, stages)),
        Ok(Asked::Curves {
            settings,
            grids,
            out,
        }) => finished(curves(&settings, &grids, &out)),
        Err(why) => {
            eprintln!("kento: {why}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// The exit code for a command that ran: its failure printed, if it had one.
fn finished(ran: Result<(), String>) -> ExitCode {
    match ran {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("kento: {why}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<OsString> {
        line.split_whitespace().map(OsString::from).collect()
    }

    #[test]
    fn pixels_takes_two_paths_and_a_directory() {
        let expected = Asked::Pixels {
            settings: "s.json".into(),
            original: "o.jpg".into(),
            out: "out".into(),
            stages: true,
        };
        assert_eq!(
            asked(&args("pixels s.json o.jpg -o out --stages")),
            Ok(expected)
        );
        assert!(matches!(
            asked(&args("pixels -o out s.json o.jpg")),
            Ok(Asked::Pixels { stages: false, .. })
        ));
    }

    #[test]
    fn curves_takes_two_paths_and_a_file() {
        let expected = Asked::Curves {
            settings: "s.json".into(),
            grids: "dir".into(),
            out: "trace.json".into(),
        };
        assert_eq!(
            asked(&args("curves s.json dir -o trace.json")),
            Ok(expected)
        );
        assert_eq!(
            asked(&args("curves s.json dir")),
            Err("curves needs -o <trace.json>".into())
        );
        assert_eq!(
            asked(&args("curves s.json -o trace.json")).unwrap_err(),
            "curves takes two paths, a settings file and the directory `pixels` wrote; 1 given"
        );
        assert_eq!(
            asked(&args("curves s.json dir -o")),
            Err("-o needs a file (write ./-name for one whose name starts with -)".into())
        );
        // `--stages` is the pixel stage's alone, so far
        assert_eq!(
            asked(&args("curves s.json dir -o trace.json --stages")),
            Err("unknown option --stages".into())
        );
    }

    #[test]
    fn what_is_missing_is_named() {
        assert_eq!(
            asked(&args("pixels s.json o.jpg")),
            Err("pixels needs -o <dir>".into())
        );
        assert_eq!(
            asked(&args("pixels s.json -o out")).unwrap_err(),
            "pixels takes two paths, a settings file and an original; 1 given"
        );
        assert_eq!(
            asked(&args("pixels s.json o.jpg -o")),
            Err("-o needs a directory (write ./-name for one whose name starts with -)".into())
        );
        assert_eq!(
            asked(&args("pixels s.json o.jpg -o --stages")),
            Err("-o needs a directory (write ./-name for one whose name starts with -)".into())
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_path_need_not_be_utf8() {
        use std::os::unix::ffi::OsStringExt;
        let odd = OsString::from_vec(b"\xff.png".to_vec());
        let line = [args("pixels s.json"), vec![odd.clone()], args("-o out")].concat();
        assert!(
            matches!(asked(&line), Ok(Asked::Pixels { original, .. }) if original.as_os_str() == odd)
        );
    }

    #[test]
    fn a_read_stops_one_byte_past_the_limit() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let whole = std::fs::read(&file).unwrap();
        let length = whole.len() as u64;
        assert_eq!(read_at_most(&file, length).unwrap(), whole);
        assert_eq!(read_at_most(&file, 10).unwrap(), whole[..11]);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_with_no_end_is_not_read_whole() {
        assert_eq!(
            read_at_most(Path::new("/dev/zero"), 1000).unwrap().len(),
            1001
        );
    }

    #[test]
    fn an_unknown_word_is_refused() {
        assert_eq!(asked(&args("trace")), Err("unknown command trace".into()));
        assert_eq!(
            asked(&args("pixels s.json o.jpg -o out --fast")),
            Err("unknown option --fast".into())
        );
    }

    #[test]
    fn no_command_is_help() {
        assert_eq!(asked(&[]), Ok(Asked::Help));
    }
}
