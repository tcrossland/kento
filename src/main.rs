use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
usage: kento pixels <settings.json> <original> -o <dir> [--stages]
       kento --help | --version

  pixels    sort an original's pixels into inks, the line and the spray, as netpbm files in <dir>
  --stages  also write every intermediate picture, numbered in the order they are made";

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
}

fn asked(args: &[String]) -> Result<Asked, String> {
    match args.first().map(String::as_str) {
        None | Some("--help" | "-h") => Ok(Asked::Help),
        Some("--version" | "-V") => Ok(Asked::Version),
        Some("pixels") => {
            let (mut positional, mut out, mut stages) = (Vec::new(), None, false);
            let mut rest = args[1..].iter();
            while let Some(arg) = rest.next() {
                match arg.as_str() {
                    "-o" | "--out" => out = Some(rest.next().ok_or("-o needs a directory")?.into()),
                    "--stages" => stages = true,
                    flag if flag.starts_with('-') && flag.len() > 1 => {
                        return Err(format!("unknown option {flag}"));
                    }
                    _ => positional.push(PathBuf::from(arg)),
                }
            }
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
        Some(other) => Err(format!("unknown command {other}")),
    }
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn pixels(settings: &Path, original: &Path, out: &Path, stages: bool) -> Result<(), String> {
    let text = String::from_utf8(read(settings)?)
        .map_err(|_| format!("{}: not UTF-8 text", settings.display()))?;
    let settings = kento::settings::parse(&text).map_err(|e| e.to_string())?;
    let made = kento::pixels(&read(original)?, &settings).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let files = made.outputs.iter().chain(if stages {
        made.stages.iter()
    } else {
        [].iter()
    });
    for (name, bytes) in files {
        let path = out.join(name);
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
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
        }) => match pixels(&settings, &original, &out, stages) {
            Ok(()) => ExitCode::SUCCESS,
            Err(why) => {
                eprintln!("kento: {why}");
                ExitCode::FAILURE
            }
        },
        Err(why) => {
            eprintln!("kento: {why}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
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
            Err("-o needs a directory".into())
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
