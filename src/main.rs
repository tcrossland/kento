#![forbid(unsafe_code)]

use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use kento::decode::MOST_BYTES;
use kento::error::Refusal;
use kento::netpbm::MOST_GRID_BYTES;
use kento::settings::MOST_SETTINGS_FILE;
use kento::{Error, Stages};

/// The usage of every command. A line that doesn't start `kento ` after its first seven columns carries on the
/// command above it.
const SYNOPSIS: &str = "\
usage: kento init <original> -o <settings.json> [--inks N]
       kento pixels <settings.json> <original> -o <dir> [--stages]
       kento curves <settings.json> <dir> -o <trace.json> [--stages <dir>]
                    [--work]
       kento curves <settings.json> <dir> -o <trace.json> --budget <bytes>
                    [--finest <by>]
       kento trace [<settings.json>] <original> -o <trace.json|picture.svg>
                   [--inks N]
       kento decode <original> -o <picture.ppm>
       kento rectify <settings.json> <original> -o <picture.ppm> [--size WxH]
       kento draw <trace.json> -o <picture.ppm> [--size WxH] [--mask <layer>]
       kento svg <trace.json> -o <picture.svg>
       kento compare <a.json> <b.json> -o <picture.ppm> [--size WxH]
       kento score <settings.json> <original> [<trace.json>...]
                   [--line <line.pgm>] [--diff <picture.pgm>]
       kento score <settings.json> <original> --picture <drawn.png>
                   [--diff <picture.pgm>]
       kento survey <settings.json> <original> --colours N [--size WxH]
                    [--focus] [--accents N | --more N | --hues N]
       kento measure <settings.json> <original> [--size WxH]
       kento help [<command>] | --help | --version";

/// A command, the line `kento --help` gives it, and what `kento help <command>` says of it under its usage.
struct Command {
    name: &'static str,
    line: &'static str,
    help: &'static str,
}

const COMMANDS: [Command; 12] = [
    Command {
        name: "init",
        line: "starter settings for an original, as JSON",
        help: "\
Writes settings to start from, as the browser page makes them when it opens a
picture: the frame, the original's size with its longest side at most 1600; the
inks, from a survey of it 400 pixels wide, laid lightest first, so the lightest
is the paper; and the blocks and curves the page starts from. The same original
gives the same bytes on every machine.

  --inks N  how many inks, the paper among them, 2 to 256; 4 if not given. A
            picture with fewer colours gets fewer, and one with fewer than two
            is refused

See \"Starter settings\" in docs/architecture.md.",
    },
    Command {
        name: "pixels",
        line: "an original's ink grid and masks, as netpbm files",
        help: "\
Decodes an original, rectifies it (its region, corners, levels and saturation)
and sorts its pixels into the settings' inks. It writes blocks.pgm to <dir>,
each pixel's ink as its index in the inks; and when the settings have a key with
a line or a spray, line.pgm and spray.pgm, each 0 or 1 at the key's size.

  --stages  also write every picture made on the way, numbered in the order
            they are made

See \"The pixel stage\" in docs/architecture.md.",
    },
    Command {
        name: "curves",
        line: "the grids pixels wrote, traced as JSON",
        help: "\
Traces the grids pixels wrote in <dir> as the settings' curves say, and writes
the trace as JSON: its width, its height and its layers from the bottom up, each
a name, a fill and SVG path data. A run past its work limits is refused.

  --stages <dir>    also write each layer's loops (1-loops-), their sharp
                    corners (2-corners-) and their cubics (3-cubics-) as text,
                    a loop a line, every loop whether the trace keeps it or not
  --work            write what fitting took to standard error, a line of JSON
                    a layer
  --budget <bytes>  write the finest trace of at most <bytes>, and print how
                    many times coarser than the settings it is, {\"by\":<by>};
                    it takes neither --stages nor --work
  --finest <by>     the finest --budget tries, times the settings' coarseness,
                    0.001 to 8; 1 if not given

See \"The curve stage\", \"The coarseness search\" and \"Errors and exit codes\" in
docs/architecture.md.",
    },
    Command {
        name: "trace",
        line: "pixels then curves in one go: an original to a trace",
        help: "\
Runs pixels then curves on an original in one go, the grids kept in memory, and
writes the same trace as the two do. Without a settings file, it traces with the
settings init would write. When <out> ends in .svg it writes the trace as svg
does, and otherwise as JSON.

  --inks N  without a settings file, how many inks, as init takes it

See \"Two stages\" and \"Starter settings\" in docs/architecture.md.",
    },
    Command {
        name: "decode",
        line: "an original's own pixels, as a PPM",
        help: "\
Decodes an original and writes its pixels as a binary PPM, 8-bit RGB at its own
size: the picture pixels rectifies. It takes no settings. No colour profile or
orientation is applied, and an alpha channel is dropped.

Files that differ only in their metadata, or in how the same pixels are coded,
give the same bytes, so a hash of the PPM tells whether two files are the same
picture to kento.

See \"The original's pixels\" in docs/architecture.md.",
    },
    Command {
        name: "rectify",
        line: "an original as kento sees it, at any size, as a PPM",
        help: "\
Decodes an original, rectifies it as pixels does and resizes it, as a binary
PPM: the picture pixels sorts, at any size. Its settings need no inks or blocks.

  --size WxH  the picture's size, at most 16384 a side and 100,000,000 pixels
              in all; the frame's if not given

See \"Making the reference\" in docs/architecture.md.",
    },
    Command {
        name: "draw",
        line: "a trace drawn as a PPM, or one of its layers as a PGM",
        help: "\
Draws a trace as a binary PPM, each layer filled even-odd over the ones below
it, anti-aliased, the same bytes on every machine. The trace must be in the form
kento writes.

  --size WxH      the picture's size, each axis scaled on its own, within
                  rectify's bounds; the trace's width and height if not given
  --mask <layer>  draw only the named layer, as a PGM of how much of each pixel
                  it covers, 0 to 255

See \"Drawing a trace\" in docs/architecture.md.",
    },
    Command {
        name: "svg",
        line: "a trace as a standalone SVG",
        help: "\
Writes a trace as a standalone SVG, each layer a path with its fill, filled
even-odd, in a view box of the trace's width and height. The trace must be in
the form kento writes.",
    },
    Command {
        name: "compare",
        line: "where two traces differ, as a PPM and a line of JSON",
        help: "\
Draws two traces as draw does and writes the first as a binary PPM, faded toward
white where the second draws the same pixel and marked where it doesn't. It
prints a line of JSON, {\"changed\":<pixels>,\"share\":<of all>}.

  --size WxH  the size both are drawn at; the first's own if not given. Traces
              of different sizes need it

See \"Comparing two traces\" in docs/architecture.md.",
    },
    Command {
        name: "score",
        line: "traces scored against their original, as JSON",
        help: "\
Scores each trace against its original, both at the frame's size, and prints a
line of JSON a trace in the order given: colour, structure, accents, and focus
when the settings have focus boxes, each 0 for the same picture. The original is
read once, and nothing is printed if any trace is refused. With no trace, it
scores the ink grid pixels sorts against the picture it was sorted from.

  --line <line.pgm>      also score the trace's line layer against this line,
                         as pixels writes it: kept, 1 at best, and stray
  --diff <picture.pgm>   also write where the trace differs from the original,
                         as a PGM at the frame's size; it takes one trace or
                         --picture
  --picture <drawn.png>  score a tracer's rendered output in place of a trace:
                         a PNG or JPEG at the frame's size, every pixel
                         opaque. It takes no trace, and no --line, since it
                         has no layers

What each score means is under \"The scores\" in the README, and how each is
made under \"Scoring a trace\" in docs/architecture.md.",
    },
    Command {
        name: "survey",
        line: "a first palette for an original, as JSON",
        help: "\
Suggests a first palette: the original as rectify makes it, smoothed, and its
colours reduced to at most N, printed as a line of JSON, each with its count of
pixels, lightest first (those --more and --hues add in the order chosen). Its
settings need no inks or blocks, but for --more.

  --colours N  how many colours at most, 1 to 256
  --size WxH   the size it is surveyed at; the frame's if not given
  --focus      count only the pixels in the settings' focus boxes
  --accents N  write at most N of the colours, chosen to keep small shapes far
               in colour from the rest, 1 to 256
  --more N     write at most N colours to add to the settings' inks, chosen as
               --accents chooses, 1 to 256
  --hues N     write at most N colours to add to the settings' inks (or to the
               colours found, if there are none), for the pixels they get
               wrong in hue, 1 to 256

See \"Surveying a palette\" in docs/architecture.md.",
    },
    Command {
        name: "measure",
        line: "what kind of picture an original is, as JSON",
        help: "\
Measures what kind of picture an original is, as rectify makes it with its
levels and saturation, and prints a line of JSON: colour, line, edge, texture
and spread, each 0 to 1. Its settings need no inks or blocks.

  --size WxH  the size it is measured at; the frame's if not given

What each field means is under \"The kind\" in the README, and how each is
measured under \"Measuring a picture\" in docs/architecture.md.",
    },
];

/// The command named, if kento has one of that name.
fn command(name: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.name == name)
}

/// The synopsis's lines, each with the command it belongs to, as written after the first seven columns.
fn synopsis_lines() -> Vec<(&'static str, &'static str)> {
    let mut owner = "";
    SYNOPSIS
        .lines()
        .map(|line| {
            let rest = &line[7..]; // the synopsis is ASCII, so the seventh byte is a character's end
            if let Some(after) = rest.strip_prefix("kento ") {
                owner = after.split(' ').next().unwrap_or("");
            }
            (owner, rest)
        })
        .collect()
}

/// `kento --help`: the synopsis and a line a command.
fn overview() -> String {
    let commands: Vec<String> = COMMANDS
        .iter()
        .map(|c| format!("  {:<9} {}", c.name, c.line))
        .collect();
    format!(
        "{SYNOPSIS}\n\n{}\n\n\
         Any command also takes --errors json: a refusal is then one line of JSON on\n\
         standard error. `kento help <command>` or `kento <command> --help` gives a\n\
         command's options. The reference is the README and docs/architecture.md, at\n\
         https://github.com/tcrossland/kento.",
        commands.join("\n")
    )
}

/// The command's lines of the synopsis.
fn usage_of(command: &Command) -> String {
    let usage: Vec<String> = synopsis_lines()
        .into_iter()
        .filter(|(owner, _)| *owner == command.name)
        .enumerate()
        .map(|(i, (_, rest))| format!("{}{rest}", if i == 0 { "usage: " } else { "       " }))
        .collect();
    usage.join("\n")
}

/// `kento help <command>`: the command's usage, then what it does and its options.
fn help_of(command: &Command) -> String {
    format!("{}\n\n{}", usage_of(command), command.help)
}

/// What follows a mistake on the command line: the usage of the command the arguments name and where to read
/// more of it, or if they name none, the whole synopsis and where to read more.
fn usage_after_mistake(args: &[OsString]) -> String {
    match args.first().and_then(|a| a.to_str()).and_then(command) {
        Some(c) => format!("{}\n\n`kento {} --help` says more.", usage_of(c), c.name),
        None => format!("{SYNOPSIS}\n\n`kento --help` says more."),
    }
}

/// What the command line asks for.
#[derive(Debug, PartialEq)]
enum Asked {
    /// A bare `kento`.
    Usage,
    /// `--help`, or with a command, `help <command>` or `<command> --help`.
    Help(Option<&'static str>),
    Version,
    Init {
        original: PathBuf,
        out: PathBuf,
        inks: u32,
    },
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
        stages: Option<PathBuf>,
        work: bool,
        search: Option<Search>,
    },
    /// With no settings file, the starter settings for `inks`.
    Trace {
        settings: Given,
        original: PathBuf,
        out: PathBuf,
    },
    Decode {
        original: PathBuf,
        out: PathBuf,
    },
    Rectify {
        settings: PathBuf,
        original: PathBuf,
        out: PathBuf,
        size: Option<[u32; 2]>,
    },
    Draw {
        trace: PathBuf,
        out: PathBuf,
        size: Option<[u32; 2]>,
        mask: Option<String>,
    },
    Svg {
        trace: PathBuf,
        out: PathBuf,
    },
    Compare {
        a: PathBuf,
        b: PathBuf,
        out: PathBuf,
        size: Option<[u32; 2]>,
    },
    Score {
        settings: PathBuf,
        original: PathBuf,
        traces: Vec<PathBuf>,
        line: Option<PathBuf>,
        diff: Option<PathBuf>,
        picture: Option<PathBuf>,
    },
    Survey {
        settings: PathBuf,
        original: PathBuf,
        size: Option<[u32; 2]>,
        colours: u32,
        choice: kento::Choice,
        focus: bool,
    },
    Measure {
        settings: PathBuf,
        original: PathBuf,
        size: Option<[u32; 2]>,
    },
}

/// Where a trace's settings come from: a file, or the starter settings with this many inks.
#[derive(Debug, PartialEq)]
enum Given {
    File(PathBuf),
    Starter(u32),
}

/// A search for the finest trace within a budget: its bytes, and the finest coarseness it tries.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Search {
    budget: u64,
    finest: f64,
}

/// A command's arguments.
struct Parsed {
    /// Its paths, in order.
    paths: Vec<PathBuf>,
    /// What follows `-o`.
    out: Option<PathBuf>,
    /// Whether `--stages` was given, and the directory that followed it in a command where one does.
    stages: Option<Option<PathBuf>>,
    /// Whether `--work` was given.
    work: bool,
    /// The width and height that followed `--size`.
    size: Option<[u32; 2]>,
    /// What followed `--budget` and `--finest`.
    budget: Option<u64>,
    finest: Option<f64>,
    /// The layer that followed `--mask`.
    mask: Option<String>,
    /// The mask that followed `--line`.
    line: Option<PathBuf>,
    /// The picture that followed `--diff`.
    diff: Option<PathBuf>,
    /// The picture that followed `--picture`.
    picture: Option<PathBuf>,
    /// The number that followed `--colours`.
    colours: Option<u32>,
    /// The number that followed `--accents`.
    accents: Option<u32>,
    /// The number that followed `--more`.
    more: Option<u32>,
    /// The number that followed `--hues`.
    hues: Option<u32>,
    /// Whether `--focus` was given.
    focus: bool,
    /// The number that followed `--inks`.
    inks: Option<u32>,
}

/// What a command takes besides its paths and `-o`.
#[derive(Clone, Copy)]
struct Takes {
    /// Whether a directory follows `--stages`.
    stages_directory: bool,
    /// Whether the command takes `--work`, `--budget` and `--finest`.
    more: bool,
    /// Whether the command takes `--size`.
    size: bool,
    /// Whether the command takes `--mask`.
    mask: bool,
    /// Whether the command takes `--line`, `--diff` and `--picture`.
    line: bool,
    /// Whether the command takes `--colours` and `--focus`.
    survey: bool,
    /// Whether the command takes `--inks`.
    inks: bool,
}

/// What `pixels` and `trace` take: `--stages` alone, which `trace` then refuses.
const PLAIN: Takes = Takes {
    stages_directory: false,
    more: false,
    size: false,
    mask: false,
    line: false,
    survey: false,
    inks: false,
};

/// A command's arguments read. `out_is` names what `-o` takes.
fn parsed(args: &[OsString], out_is: &str, takes: Takes) -> Result<Parsed, String> {
    let (mut paths, mut out, mut stages, mut work, mut size) =
        (Vec::new(), None, None, false, None);
    let (mut budget, mut finest, mut mask, mut line) = (None, None, None, None);
    let (mut diff, mut picture) = (None, None);
    let (mut colours, mut accents, mut more, mut focus) = (None, None, None, false);
    let mut hues = None;
    let mut inks = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value = |option: &str, what: &str| {
            let given = rest
                .next()
                .filter(|d| !d.as_encoded_bytes().starts_with(b"-"));
            given.map(PathBuf::from).ok_or_else(|| {
                format!("{option} needs a {what} (write ./-name for one whose name starts with -)")
            })
        };
        match arg.to_str() {
            Some("-o" | "--out") => out = Some(value("-o", out_is)?),
            Some("--stages") => {
                stages = Some(if takes.stages_directory {
                    Some(value("--stages", "directory")?)
                } else {
                    None
                });
            }
            Some("--work") if takes.more => work = true,
            Some("--budget") if takes.more => {
                let given = value("--budget", "number of bytes")?;
                let read = given.to_str().and_then(|n| n.parse::<u64>().ok());
                budget = Some(read.filter(|&n| n > 0).ok_or_else(|| {
                    format!(
                        "--budget needs a whole number of bytes over 0, not {}",
                        given.display()
                    )
                })?);
            }
            Some("--finest") if takes.more => {
                let given = value("--finest", "number")?;
                let read = given.to_str().and_then(|n| n.parse::<f64>().ok());
                finest =
                    Some(read.ok_or_else(|| {
                        format!("--finest needs a number, not {}", given.display())
                    })?);
            }
            Some("--size") if takes.size => {
                let given = rest
                    .next()
                    .ok_or("--size needs a width and a height, WxH")?;
                size = Some(size_of(given)?);
            }
            Some("--mask") if takes.mask => {
                // a layer's name, which may start with -, as a name in the settings may
                let name = rest
                    .next()
                    .and_then(|given| given.to_str())
                    .ok_or("--mask needs a layer's name")?;
                mask = Some(name.to_string());
            }
            Some("--line") if takes.line => line = Some(value("--line", "mask")?),
            Some("--diff") if takes.line => diff = Some(value("--diff", "file")?),
            Some("--picture") if takes.line => picture = Some(value("--picture", "picture")?),
            Some(option @ ("--colours" | "--accents" | "--more" | "--hues")) if takes.survey => {
                let read = count_of(option, "colours", rest.next())?;
                *match option {
                    "--colours" => &mut colours,
                    "--accents" => &mut accents,
                    "--more" => &mut more,
                    _ => &mut hues,
                } = Some(read);
            }
            Some("--focus") if takes.survey => focus = true,
            Some("--inks") if takes.inks => inks = Some(count_of("--inks", "inks", rest.next())?),
            _ if is_option(arg) => {
                return Err(format!("unknown option {}", arg.to_string_lossy()));
            }
            _ => paths.push(PathBuf::from(arg)),
        }
    }
    Ok(Parsed {
        paths,
        out,
        stages,
        work,
        size,
        budget,
        finest,
        mask,
        line,
        diff,
        picture,
        colours,
        accents,
        more,
        hues,
        focus,
        inks,
    })
}

/// The whole number of `what` that follows `option`, in decimal digits alone: `u32::from_str` would take a
/// leading `+`.
fn count_of(option: &str, what: &str, given: Option<&OsString>) -> Result<u32, String> {
    let given = given.ok_or_else(|| format!("{option} needs a number of {what}"))?;
    given
        .to_str()
        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|n| n.parse::<u32>().ok())
        .ok_or_else(|| {
            format!(
                "{option} takes a whole number of {what}, not {}",
                given.to_string_lossy()
            )
        })
}

/// A width and a height written `WxH`, each in decimal digits alone, such as `400x269`.
fn size_of(given: &OsStr) -> Result<[u32; 2], String> {
    let refused = || {
        format!(
            "--size takes a width and a height as WxH, such as 400x269, not {}",
            given.to_string_lossy()
        )
    };
    let text = given.to_str().ok_or_else(refused)?;
    let (width, height) = text.split_once('x').ok_or_else(refused)?;
    let side = |s: &str| {
        // digits alone: `u32::from_str` would take a leading `+`
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(refused());
        }
        s.parse::<u32>().map_err(|_| refused())
    };
    Ok([side(width)?, side(height)?])
}

/// What the arguments ask for. They are read as the system gives them, so a path that isn't UTF-8 is still a
/// path; an option or a command must be UTF-8.
fn asked(args: &[OsString]) -> Result<Asked, String> {
    let first = args.first().map(|a| a.to_str().unwrap_or(""));
    // a command's --help only straight after it, so a --help given as an option's value stays that value
    if let Some(named) = first.and_then(command)
        && matches!(args.get(1).and_then(|a| a.to_str()), Some("--help" | "-h"))
    {
        return Ok(Asked::Help(Some(named.name)));
    }
    match first {
        None => Ok(Asked::Usage),
        Some("--help" | "-h") => Ok(Asked::Help(None)),
        Some("help") => match &args[1..] {
            [] => Ok(Asked::Help(None)),
            [name] => match name.to_str().and_then(command) {
                Some(named) => Ok(Asked::Help(Some(named.name))),
                None => Err(format!("no command {}", name.to_string_lossy())),
            },
            _ => Err("help takes one command".into()),
        },
        Some("--version" | "-V") => Ok(Asked::Version),
        Some("pixels") => {
            let Parsed {
                paths, out, stages, ..
            } = parsed(&args[1..], "directory", PLAIN)?;
            let [settings, original] = <[PathBuf; 2]>::try_from(paths).map_err(|given| {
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
                stages: stages.is_some(),
            })
        }
        Some("curves") => {
            let Parsed {
                paths,
                out,
                stages,
                work,
                budget,
                finest,
                ..
            } = parsed(
                &args[1..],
                "file",
                Takes {
                    stages_directory: true,
                    more: true,
                    ..PLAIN
                },
            )?;
            let [settings, grids] = <[PathBuf; 2]>::try_from(paths).map_err(|given| {
                format!(
                    "curves takes two paths, a settings file and the directory `pixels` wrote; {} given",
                    given.len()
                )
            })?;
            let out = out.ok_or("curves needs -o <trace.json>")?;
            let search = match (budget, finest) {
                (None, Some(_)) => return Err("--finest needs --budget".into()),
                (None, None) => None,
                (Some(_), _) if stages.is_some() || work => {
                    return Err("--budget takes neither --stages nor --work".into());
                }
                (Some(budget), finest) => Some(Search {
                    budget,
                    finest: finest.unwrap_or(1.0),
                }),
            };
            Ok(Asked::Curves {
                settings,
                grids,
                out,
                stages: stages.flatten(),
                work,
                search,
            })
        }
        Some("init") => {
            let Parsed {
                paths,
                out,
                stages,
                inks,
                ..
            } = parsed(
                &args[1..],
                "file",
                Takes {
                    inks: true,
                    ..PLAIN
                },
            )?;
            if stages.is_some() {
                return Err("init keeps no stages".into());
            }
            let [original] = <[PathBuf; 1]>::try_from(paths).map_err(|given| {
                format!("init takes one path, an original; {} given", given.len())
            })?;
            if is_settings(&original) {
                return Err(format!(
                    "init takes an original, and {} is named as settings",
                    original.display()
                ));
            }
            let out = out.ok_or("init needs -o <settings.json>")?;
            Ok(Asked::Init {
                original,
                out,
                inks: inks.unwrap_or(kento::starter::INKS),
            })
        }
        Some("trace") => {
            let Parsed {
                paths,
                out,
                stages,
                inks,
                ..
            } = parsed(
                &args[1..],
                "file",
                Takes {
                    inks: true,
                    ..PLAIN
                },
            )?;
            if stages.is_some() {
                return Err("trace keeps no stages: run pixels and curves for them".into());
            }
            let (settings, original) = match <[PathBuf; 2]>::try_from(paths) {
                Ok(_) if inks.is_some() => {
                    return Err(
                        "--inks is for a trace without a settings file: set the settings' inks"
                            .into(),
                    );
                }
                Ok([settings, original]) => (Given::File(settings), original),
                Err(paths) => match <[PathBuf; 1]>::try_from(paths) {
                    Ok([settings]) if is_settings(&settings) => {
                        return Err(format!(
                            "trace needs an original after {}, which is named as settings",
                            settings.display()
                        ));
                    }
                    Ok([original]) => (
                        Given::Starter(inks.unwrap_or(kento::starter::INKS)),
                        original,
                    ),
                    Err(given) => {
                        return Err(format!(
                            "trace takes an original, after a settings file if there is one; {} paths given",
                            given.len()
                        ));
                    }
                },
            };
            let out = out.ok_or("trace needs -o <trace.json> or -o <picture.svg>")?;
            Ok(Asked::Trace {
                settings,
                original,
                out,
            })
        }
        Some("decode") => {
            let Parsed {
                paths, out, stages, ..
            } = parsed(&args[1..], "file", PLAIN)?;
            if stages.is_some() {
                return Err("decode keeps no stages: run pixels --stages for them".into());
            }
            let [original] = <[PathBuf; 1]>::try_from(paths).map_err(|given| {
                format!("decode takes one path, an original; {} given", given.len())
            })?;
            let out = out.ok_or("decode needs -o <picture.ppm>")?;
            Ok(Asked::Decode { original, out })
        }
        Some("rectify") => {
            let Parsed {
                paths,
                out,
                stages,
                size,
                ..
            } = parsed(
                &args[1..],
                "file",
                Takes {
                    size: true,
                    ..PLAIN
                },
            )?;
            if stages.is_some() {
                return Err("rectify keeps no stages: run pixels --stages for them".into());
            }
            let [settings, original] = <[PathBuf; 2]>::try_from(paths).map_err(|given| {
                format!(
                    "rectify takes two paths, a settings file and an original; {} given",
                    given.len()
                )
            })?;
            let out = out.ok_or("rectify needs -o <picture.ppm>")?;
            Ok(Asked::Rectify {
                settings,
                original,
                out,
                size,
            })
        }
        Some("draw") => {
            let Parsed {
                paths,
                out,
                stages,
                size,
                mask,
                ..
            } = parsed(
                &args[1..],
                "file",
                Takes {
                    size: true,
                    mask: true,
                    ..PLAIN
                },
            )?;
            if stages.is_some() {
                return Err("draw keeps no stages".into());
            }
            let [trace] = <[PathBuf; 1]>::try_from(paths)
                .map_err(|given| format!("draw takes one path, a trace; {} given", given.len()))?;
            let out = out.ok_or("draw needs -o <picture.ppm>")?;
            Ok(Asked::Draw {
                trace,
                out,
                size,
                mask,
            })
        }
        Some("svg") => {
            let Parsed {
                paths, out, stages, ..
            } = parsed(&args[1..], "file", PLAIN)?;
            if stages.is_some() {
                return Err("svg keeps no stages".into());
            }
            let [trace] = <[PathBuf; 1]>::try_from(paths)
                .map_err(|given| format!("svg takes one path, a trace; {} given", given.len()))?;
            let out = out.ok_or("svg needs -o <picture.svg>")?;
            Ok(Asked::Svg { trace, out })
        }
        Some("compare") => {
            let Parsed {
                paths,
                out,
                stages,
                size,
                ..
            } = parsed(
                &args[1..],
                "file",
                Takes {
                    size: true,
                    ..PLAIN
                },
            )?;
            if stages.is_some() {
                return Err("compare keeps no stages".into());
            }
            let [a, b] = <[PathBuf; 2]>::try_from(paths).map_err(|given| {
                format!("compare takes two paths, two traces; {} given", given.len())
            })?;
            let out = out.ok_or("compare needs -o <picture.ppm>")?;
            Ok(Asked::Compare { a, b, out, size })
        }
        Some("score") => {
            let Parsed {
                paths,
                out,
                stages,
                line,
                diff,
                picture,
                ..
            } = parsed(
                &args[1..],
                "file",
                Takes {
                    line: true,
                    ..PLAIN
                },
            )?;
            if stages.is_some() {
                return Err("score keeps no stages".into());
            }
            if out.is_some() {
                return Err("score writes to standard output, and takes no -o".into());
            }
            let count = paths.len();
            let mut paths = paths.into_iter();
            let (Some(settings), Some(original)) = (paths.next(), paths.next()) else {
                return Err(format!(
                    "score takes a settings file, an original and perhaps traces; {count} paths given"
                ));
            };
            let traces: Vec<PathBuf> = paths.collect();
            if picture.is_some() && !traces.is_empty() {
                return Err(
                    "--picture is scored in place of a trace: give traces or a picture".into(),
                );
            }
            if picture.is_some() && line.is_some() {
                return Err("--line scores a trace's line layer, and a picture has none".into());
            }
            if traces.is_empty() && line.is_some() {
                return Err("--line scores a trace's line: give the trace".into());
            }
            if traces.is_empty() && picture.is_none() && diff.is_some() {
                return Err("--diff shows where a trace differs: give the trace".into());
            }
            if traces.len() > 1 && diff.is_some() {
                return Err("--diff shows where one trace differs: give one trace".into());
            }
            Ok(Asked::Score {
                settings,
                original,
                traces,
                line,
                diff,
                picture,
            })
        }
        Some("survey") => {
            let Parsed {
                paths,
                out,
                stages,
                size,
                colours,
                accents,
                more,
                hues,
                focus,
                ..
            } = parsed(
                &args[1..],
                "file",
                Takes {
                    size: true,
                    survey: true,
                    ..PLAIN
                },
            )?;
            if stages.is_some() {
                return Err("survey keeps no stages".into());
            }
            if out.is_some() {
                return Err("survey writes to standard output, and takes no -o".into());
            }
            let [settings, original] = <[PathBuf; 2]>::try_from(paths).map_err(|given| {
                format!(
                    "survey takes two paths, a settings file and an original; {} given",
                    given.len()
                )
            })?;
            let colours = colours.ok_or("survey needs --colours N")?;
            let choice = match (accents, more, hues) {
                (None, None, None) => kento::Choice::All,
                (Some(n), None, None) => kento::Choice::Accents(n),
                (None, Some(n), None) => kento::Choice::More(n),
                (None, None, Some(n)) => kento::Choice::Hues(n),
                _ => {
                    return Err("survey takes one of --accents, --more or --hues".into());
                }
            };
            Ok(Asked::Survey {
                settings,
                original,
                size,
                colours,
                choice,
                focus,
            })
        }
        Some("measure") => {
            let Parsed {
                paths,
                out,
                stages,
                size,
                ..
            } = parsed(
                &args[1..],
                "file",
                Takes {
                    size: true,
                    ..PLAIN
                },
            )?;
            if stages.is_some() {
                return Err("measure keeps no stages".into());
            }
            if out.is_some() {
                return Err("measure writes to standard output, and takes no -o".into());
            }
            let [settings, original] = <[PathBuf; 2]>::try_from(paths).map_err(|given| {
                format!(
                    "measure takes two paths, a settings file and an original; {} given",
                    given.len()
                )
            })?;
            Ok(Asked::Measure {
                settings,
                original,
                size,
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

/// Why a command that ran was refused: kento's own refusal, or what the command line found, with its kind.
#[derive(Debug)]
enum Failed {
    Refused(Error),
    /// kento's own refusal about the trace at `trace`, one of several a command was given.
    About {
        trace: String,
        error: Error,
    },
    /// `kind` as `--errors json` names it: `file` for a file that can't be read or written.
    Said {
        kind: &'static str,
        why: String,
    },
}

impl Failed {
    fn file(path: &Path, e: std::io::Error) -> Failed {
        Failed::Said {
            kind: "file",
            why: format!("{}: {e}", path.display()),
        }
    }

    /// The refusal in the form asked for, without a newline.
    fn shown(&self, form: Form) -> String {
        match (self, form) {
            (Failed::Refused(e), Form::Text) => format!("kento: {e}"),
            (Failed::Refused(e), Form::Json) => e.json(),
            (Failed::About { trace, error }, Form::Text) => format!("kento: {trace}: {error}"),
            (Failed::About { trace, error }, Form::Json) => error.refusal().about(trace).line(),
            (Failed::Said { why, .. }, Form::Text) => format!("kento: {why}"),
            (Failed::Said { kind, why }, Form::Json) => Refusal::new(kind, why.clone()).line(),
        }
    }
}

impl From<Error> for Failed {
    fn from(e: Error) -> Failed {
        Failed::Refused(e)
    }
}

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failed::Refused(e) => write!(f, "{e}"),
            Failed::About { trace, error } => write!(f, "{trace}: {error}"),
            Failed::Said { why, .. } => write!(f, "{why}"),
        }
    }
}

/// How a refusal is written to standard error: `kento: ` and its message, or a line of JSON (`--errors json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    Text,
    Json,
}

/// The arguments without `--errors` and its value, which any command takes anywhere, and the form it asks for.
/// `--mask`'s value is a layer's name, which may be `--errors`, so it is passed on as it is.
fn errors_form(args: &[OsString]) -> Result<(Vec<OsString>, Form), String> {
    let mut rest = Vec::with_capacity(args.len());
    let mut form = Form::Text;
    let mut given = args.iter();
    while let Some(arg) = given.next() {
        if arg == "--mask" {
            rest.push(arg.clone());
            rest.extend(given.next().cloned());
            continue;
        }
        if arg != "--errors" {
            rest.push(arg.clone());
            continue;
        }
        form = match given.next().map(|v| v.to_string_lossy()) {
            Some(v) if v == "text" => Form::Text,
            Some(v) if v == "json" => Form::Json,
            Some(other) => return Err(format!("--errors is text or json, not {other}")),
            None => return Err("--errors needs text or json".into()),
        };
    }
    Ok((rest, form))
}

/// The file's bytes, but no more than one past `most`: enough for `decode` to refuse a longer file, which is never
/// read whole, however long it is or if it has no end.
fn read_at_most(path: &Path, most: u64) -> Result<Vec<u8>, Failed> {
    let failed = |e: std::io::Error| Failed::file(path, e);
    let file = std::fs::File::open(path).map_err(failed)?;
    let length = file.metadata().map_err(failed)?.len();
    let mut bytes = Vec::with_capacity(length.min(most + 1) as usize);
    file.take(most + 1)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    Ok(bytes)
}

/// The settings in the file at `path`.
fn settings_at(path: &Path) -> Result<kento::Settings, Failed> {
    let bytes = read_at_most(path, MOST_SETTINGS_FILE)?;
    // before the text is checked, which a file cut at the bound may have split in a character
    kento::settings::within_file(bytes.len() as u64)?;
    let text = String::from_utf8(bytes).map_err(|_| Failed::Said {
        kind: "settings",
        why: format!("{}: not UTF-8 text", path.display()),
    })?;
    Ok(kento::settings::parse(&text)?)
}

fn pixels(settings: &Path, original: &Path, out: &Path, stages: bool) -> Result<(), Failed> {
    let settings = settings_at(settings)?;
    // before the original is read, which may be large
    kento::sortable(&settings)?;
    let original = read_at_most(original, MOST_BYTES)?;
    let keep = if stages {
        Stages::Kept
    } else {
        Stages::Skipped
    };
    let made = kento::pixels(original, &settings, keep)?;
    written(out, made.files().iter().chain(&made.stages))
}

/// Writes each file into `dir`, which is made if there is none.
fn written<'a>(dir: &Path, files: impl Iterator<Item = &'a kento::File>) -> Result<(), Failed> {
    std::fs::create_dir_all(dir).map_err(|e| Failed::file(dir, e))?;
    for (name, bytes) in files {
        let path = dir.join(name);
        std::fs::write(&path, bytes).map_err(|e| Failed::file(&path, e))?;
    }
    Ok(())
}

/// The curve stage on the grids in `dir`. The library asks for each grid when it needs it, after it has looked at
/// the settings, and none is read past the longest the settings allow.
fn curves(
    settings: &Path,
    dir: &Path,
    out: &Path,
    stages: Option<&Path>,
    work: bool,
) -> Result<(), Failed> {
    let settings = settings_at(settings)?;
    let grid = |name: &str| {
        read_at_most(&dir.join(name), MOST_GRID_BYTES).map_err(|f| Error::Grid(f.to_string()))
    };
    let keep = if stages.is_some() {
        Stages::Kept
    } else {
        Stages::Skipped
    };
    // the whole trace is made before anything is written, so a run refused for its grids or its work writes no file
    let made = kento::curves(&settings, grid, keep, work)?;
    if let Some(stages) = stages {
        written(stages, made.stages.iter())?;
    }
    std::fs::write(out, made.trace.to_json()).map_err(|e| Failed::file(out, e))?;
    // once the trace is written, so a run that fails reports no work
    if work {
        for (name, effort) in &made.effort {
            eprintln!("{}", effort_line(name, effort));
        }
    }
    Ok(())
}

/// The finest trace of the grids in `dir` within `search`'s budget, and how many times coarser than the settings
/// it is, written to standard output once the trace is written.
fn searched(settings: &Path, dir: &Path, out: &Path, search: Search) -> Result<(), Failed> {
    let settings = settings_at(settings)?;
    let grid = |name: &str| {
        read_at_most(&dir.join(name), MOST_GRID_BYTES).map_err(|f| Error::Grid(f.to_string()))
    };
    let found = kento::search(&settings, grid, search.budget, search.finest)?;
    std::fs::write(out, found.trace.to_json()).map_err(|e| Failed::file(out, e))?;
    // serde_json writes the shortest digits that read back as the same double
    println!("{}", serde_json::json!({ "by": found.by }));
    Ok(())
}

/// Starter settings for the original, written as JSON.
fn init(original: &Path, out: &Path, inks: u32) -> Result<(), Failed> {
    // before the original is read, which may be large
    kento::starter::counted(inks)?;
    let original = read_at_most(original, MOST_BYTES)?;
    let text = kento::starter(&original, inks)?;
    std::fs::write(out, text).map_err(|e| Failed::file(out, e))
}

/// Both stages on an original, the grids never written, with the settings in a file or the starter settings; the
/// trace written as an SVG when `out` ends in `.svg`, and as JSON otherwise.
fn trace(settings: &Given, original: &Path, out: &Path) -> Result<(), Failed> {
    let (settings, original) = match settings {
        Given::File(path) => {
            let settings = settings_at(path)?;
            // before the original is read, which may be large
            kento::traceable(&settings)?;
            kento::sortable(&settings)?;
            (settings, read_at_most(original, MOST_BYTES)?)
        }
        Given::Starter(inks) => {
            kento::starter::counted(*inks)?;
            let original = read_at_most(original, MOST_BYTES)?;
            // decoded once for the settings, and again to trace
            let text = kento::starter(&original, *inks)?;
            (kento::settings::parse(&text)?, original)
        }
    };
    let made = kento::trace(original, &settings)?;
    let bytes = if is_svg(out) {
        kento::svg::svg(&made)
    } else {
        made.to_json()
    };
    std::fs::write(out, bytes).map_err(|e| Failed::file(out, e))
}

/// Whether a path ends in `.svg`, in any case.
fn is_svg(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
}

/// Whether a path ends in `.json`, in any case: settings, or a trace, but never an original kento reads, so one
/// given alone to `trace` or `init` is a mistake on the command line.
fn is_settings(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
}

/// The original's pixels as kento decodes them, written as a PPM.
fn decode(original: &Path, out: &Path) -> Result<(), Failed> {
    // the file's bytes are dropped once decoded, before the PPM is made beside the pixels
    let made = kento::decode::decode(&read_at_most(original, MOST_BYTES)?)?;
    std::fs::write(out, kento::netpbm::ppm(&made)).map_err(|e| Failed::file(out, e))
}

/// The original rectified and resized, written as a PPM.
fn rectify(
    settings: &Path,
    original: &Path,
    out: &Path,
    size: Option<[u32; 2]>,
) -> Result<(), Failed> {
    let settings = settings_at(settings)?;
    // before the original is read, which may be large
    kento::picture_size(&settings, size)?;
    let original = read_at_most(original, MOST_BYTES)?;
    let made = kento::picture(original, &settings, size)?;
    std::fs::write(out, kento::netpbm::ppm(&made)).map_err(|e| Failed::file(out, e))
}

/// The trace drawn, written as a PPM, or as a PGM of one layer's coverage.
fn draw(
    trace: &Path,
    out: &Path,
    size: Option<[u32; 2]>,
    mask: Option<&str>,
) -> Result<(), Failed> {
    use kento::draw::{MOST_TRACE_FILE, Picture, drawn_json, size_checked};
    // before the trace is read, which may be large
    if let Some(size) = size {
        size_checked("the size", size)?;
    }
    let text = read_at_most(trace, MOST_TRACE_FILE)?;
    let bytes = match drawn_json(&text, size, mask)? {
        Picture::Colour(rgb) => kento::netpbm::ppm(&rgb),
        Picture::Mask(grey) => kento::netpbm::pgm(&grey, 255)?,
        _ => Err(Error::Asked(
            "the trace was drawn as a kind of picture this command can't write".into(),
        ))?,
    };
    std::fs::write(out, bytes).map_err(|e| Failed::file(out, e))
}

/// Two traces compared, the picture written as a PPM, and the pixels that differ as a line of JSON on standard
/// output.
fn compare(a: &Path, b: &Path, out: &Path, size: Option<[u32; 2]>) -> Result<(), Failed> {
    use kento::draw::{MOST_TRACE_FILE, size_checked};
    // before the traces are read, which may be large
    if let Some(size) = size {
        size_checked("the size", size)?;
    }
    let (a, b) = (
        read_at_most(a, MOST_TRACE_FILE)?,
        read_at_most(b, MOST_TRACE_FILE)?,
    );
    let compared = kento::draw::compare(&a, &b, size)?;
    std::fs::write(out, kento::netpbm::ppm(&compared.picture)).map_err(|e| Failed::file(out, e))?;
    println!("{}", compared.line());
    Ok(())
}

/// The trace written as an SVG.
fn svg(trace: &Path, out: &Path) -> Result<(), Failed> {
    let text = read_at_most(trace, kento::draw::MOST_TRACE_FILE)?;
    let written = kento::svg::svg_json(&text)?;
    std::fs::write(out, written).map_err(|e| Failed::file(out, e))
}

/// Traces scored against their original, a line of JSON each in the order given, or a tracer's rendered output in
/// place of one, or without either the ink grid against its picture, as a line of JSON on standard output; with
/// `diff`, where the one trace or the picture differs from its original, written there as a PGM. Every trace's form
/// is checked before the original is read, the first is drawn before it is read too, as the picture is decoded, and
/// the original is decoded and rectified once. The frame and the focus boxes are checked before anything large is
/// read. Nothing is written unless every trace is scored.
fn score(
    settings: &Path,
    original: &Path,
    traces: &[PathBuf],
    diff: Option<&Path>,
    line: Option<&Path>,
    picture: Option<&Path>,
) -> Result<(), Failed> {
    let settings = settings_at(settings)?;
    let written = match (traces, picture) {
        ([], Some(picture)) => {
            // before the picture and the original are read, which may be large
            let frame = kento::picture_size(&settings, None)?;
            kento::score::focus_checked(kento::focus_boxes(&settings), frame)?;
            let drawn = kento::traced_picture(&settings, &read_at_most(picture, MOST_BYTES)?)?;
            let original = read_at_most(original, MOST_BYTES)?;
            match diff {
                Some(out) => scored_with_difference(original, &settings, drawn, out)?,
                None => vec![serde_json::to_string(&kento::score(
                    original, &settings, drawn,
                )?)],
            }
        }
        ([], None) => {
            kento::sortable(&settings)?;
            let boxes = kento::focus_boxes(&settings);
            kento::score::focus_checked(boxes, settings.frame)?;
            let original = read_at_most(original, MOST_BYTES)?;
            vec![serde_json::to_string(&kento::mapped(original, &settings)?)]
        }
        // `asked` refuses a picture given with traces
        ([first, rest @ ..], _) => {
            // before the traces and the original are read, which may be large
            let frame = kento::picture_size(&settings, None)?;
            let boxes = kento::focus_boxes(&settings);
            kento::score::focus_checked(boxes, frame)?;
            let line = match line {
                Some(path) => {
                    let bytes = read_at_most(path, MOST_GRID_BYTES)?;
                    let name = path.display().to_string();
                    let (mask, most) = kento::netpbm::read_pgm(&name, bytes)?;
                    let bits = mask
                        .data()
                        .iter()
                        .map(|&v| u8::from(2 * u16::from(v) > u16::from(most)));
                    Some(kento::raster::Grey::new(
                        mask.width(),
                        mask.height(),
                        bits.collect(),
                    )?)
                }
                None => None,
            };
            // the line's own size, before any trace is read, so a refusal of it names no trace
            if let Some(there) = &line {
                kento::draw::size_checked("the line's size", [there.width(), there.height()])?;
            }
            // with several traces, a refusal about one names it
            let about = |trace: &Path, error: kento::Error| match rest.is_empty() {
                true => Failed::Refused(error),
                false => Failed::About {
                    trace: trace.display().to_string(),
                    error,
                },
            };
            let traced = |trace: &Path| -> Result<kento::Traced, Failed> {
                let text = read_at_most(trace, kento::draw::MOST_TRACE_FILE)?;
                kento::traced(&settings, &text, line.as_ref()).map_err(|e| about(trace, e))
            };
            // each trace's form, its path data included, before the original is read; one trace is drawn as it is
            // checked, so it is checked only when there are others. A point too far from the canvas at the size it
            // is drawn at, and a drawing's steps, are found only when a later trace is drawn, after the original
            if !rest.is_empty() {
                for trace in traces {
                    let text = read_at_most(trace, kento::draw::MOST_TRACE_FILE)?;
                    kento::draw::checked(&text).map_err(|e| about(trace, e))?;
                }
            }
            let drawn = traced(first)?;
            let original = read_at_most(original, MOST_BYTES)?;
            match diff {
                Some(out) => scored_with_difference(original, &settings, drawn, out)?,
                None => {
                    let reference = kento::picture(original, &settings, None)?;
                    let mut written = vec![serde_json::to_string(&kento::scored_against(
                        &reference, &settings, drawn,
                    )?)];
                    for trace in rest {
                        let scores = kento::scored_against(&reference, &settings, traced(trace)?)?;
                        written.push(serde_json::to_string(&scores));
                    }
                    written
                }
            }
        }
    };
    // a struct of numbers always serialises, a non-finite one as null; `score` and `mapped` check in debug
    // builds that the colour, structure and accents scores are finite
    for line in written {
        println!("{}", line.expect("scores serialise"));
    }
    Ok(())
}

/// A trace or picture `drawn` scored against its original, as `score` prints it, and where they differ written to
/// `out` as a PGM.
fn scored_with_difference(
    original: Vec<u8>,
    settings: &kento::Settings,
    drawn: kento::Traced,
    out: &Path,
) -> Result<Vec<serde_json::Result<String>>, Failed> {
    let (scores, difference) = kento::score_and_difference(original, settings, drawn)?;
    let bytes = kento::netpbm::pgm(&difference, 255)?;
    std::fs::write(out, bytes).map_err(|e| Failed::file(out, e))?;
    Ok(vec![serde_json::to_string(&scores)])
}

/// A first palette for the original, as a line of JSON on standard output.
fn survey(
    settings: &Path,
    original: &Path,
    size: Option<[u32; 2]>,
    colours: u32,
    choice: kento::Choice,
    focus: bool,
) -> Result<(), Failed> {
    let settings = settings_at(settings)?;
    // before the original is read, which may be large
    kento::survey_checked(&settings, size, colours, choice, focus)?;
    let original = read_at_most(original, MOST_BYTES)?;
    let found = kento::survey(original, &settings, size, colours, choice, focus)?;
    // integers and strings always serialise
    println!(
        "{}",
        serde_json::to_string(&found).expect("a survey serialises")
    );
    Ok(())
}

fn measure(settings: &Path, original: &Path, size: Option<[u32; 2]>) -> Result<(), Failed> {
    let settings = settings_at(settings)?;
    // before the original is read, which may be large
    kento::measure_checked(&settings, size)?;
    let original = read_at_most(original, MOST_BYTES)?;
    let found = kento::measure(original, &settings, size)?;
    // each measure is a finite share, which serialises
    println!(
        "{}",
        serde_json::to_string(&found).expect("measures serialise")
    );
    Ok(())
}

/// What fitting a layer took, as a line of JSON. A layer's name is plain letters, digits, `-` and `_`, as the
/// settings check, so it is written as it stands.
fn effort_line(name: &str, effort: &kento::trace::Effort) -> String {
    let w = &effort.work;
    format!(
        "{{\"layer\":\"{name}\",\"loops\":{},\"longest\":{},\"points\":{},\"skeleton\":{},\"fit\":{},\"corners_s\":{:.6},\"fit_s\":{:.6}}}",
        effort.loops,
        effort.longest,
        effort.points,
        w.skeleton,
        w.fit,
        effort.times.corners.as_secs_f64(),
        effort.times.fit.as_secs_f64(),
    )
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let (args, form) = match errors_form(&args) {
        Ok(found) => found,
        Err(why) => {
            eprintln!("kento: {why}\n\n{}", usage_after_mistake(&args));
            return ExitCode::from(2);
        }
    };
    let finished = |ran| finished(ran, form);
    match asked(&args) {
        Ok(Asked::Usage) => {
            match form {
                Form::Text => {
                    eprintln!("{SYNOPSIS}\n\n`kento --help` says what each command does.")
                }
                Form::Json => eprintln!(
                    "{}",
                    Refusal::new("usage", "no command given".into()).line()
                ),
            }
            ExitCode::from(2)
        }
        Ok(Asked::Help(None)) => {
            println!("{}", overview());
            ExitCode::SUCCESS
        }
        Ok(Asked::Help(Some(name))) => {
            println!(
                "{}",
                help_of(command(name).expect("asked names only kento's commands"))
            );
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
            stages,
            work,
            search: None,
        }) => finished(curves(&settings, &grids, &out, stages.as_deref(), work)),
        Ok(Asked::Curves {
            settings,
            grids,
            out,
            search: Some(search),
            ..
        }) => finished(searched(&settings, &grids, &out, search)),
        Ok(Asked::Init {
            original,
            out,
            inks,
        }) => finished(init(&original, &out, inks)),
        Ok(Asked::Trace {
            settings,
            original,
            out,
        }) => finished(trace(&settings, &original, &out)),
        Ok(Asked::Decode { original, out }) => finished(decode(&original, &out)),
        Ok(Asked::Rectify {
            settings,
            original,
            out,
            size,
        }) => finished(rectify(&settings, &original, &out, size)),
        Ok(Asked::Draw {
            trace,
            out,
            size,
            mask,
        }) => finished(draw(&trace, &out, size, mask.as_deref())),
        Ok(Asked::Svg { trace, out }) => finished(svg(&trace, &out)),
        Ok(Asked::Compare { a, b, out, size }) => finished(compare(&a, &b, &out, size)),
        Ok(Asked::Score {
            settings,
            original,
            traces,
            line,
            diff,
            picture,
        }) => finished(score(
            &settings,
            &original,
            &traces,
            diff.as_deref(),
            line.as_deref(),
            picture.as_deref(),
        )),
        Ok(Asked::Survey {
            settings,
            original,
            size,
            colours,
            choice,
            focus,
        }) => finished(survey(&settings, &original, size, colours, choice, focus)),
        Ok(Asked::Measure {
            settings,
            original,
            size,
        }) => finished(measure(&settings, &original, size)),
        Err(why) => {
            match form {
                Form::Text => eprintln!("kento: {why}\n\n{}", usage_after_mistake(&args)),
                Form::Json => eprintln!("{}", Refusal::new("usage", why).line()),
            }
            ExitCode::from(2)
        }
    }
}

/// The exit code for a command that ran: its failure printed in `form`, if it had one.
fn finished(ran: Result<(), Failed>, form: Form) -> ExitCode {
    match ran {
        Ok(()) => ExitCode::SUCCESS,
        Err(failed) => {
            eprintln!("{}", failed.shown(form));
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
            stages: None,
            work: false,
            search: None,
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
        assert!(matches!(
            asked(&args("curves s.json dir -o trace.json --stages made")),
            Ok(Asked::Curves { stages: Some(dir), .. }) if dir == Path::new("made")
        ));
        assert!(matches!(
            asked(&args("curves --work s.json dir -o trace.json")),
            Ok(Asked::Curves { work: true, .. })
        ));
        for line in [
            "curves s.json dir -o trace.json --stages",
            "curves s.json dir --stages -o trace.json",
        ] {
            assert_eq!(
                asked(&args(line)),
                Err(
                    "--stages needs a directory (write ./-name for one whose name starts with -)"
                        .into()
                )
            );
        }
    }

    #[test]
    fn a_search_takes_a_budget_and_a_finest_coarseness() {
        let search = |line: &str| match asked(&args(line)) {
            Ok(Asked::Curves { search, .. }) => Ok(search),
            Ok(other) => panic!("{other:?}"),
            Err(why) => Err(why),
        };
        assert_eq!(
            search("curves s.json dir -o t.json --budget 200000"),
            Ok(Some(Search {
                budget: 200_000,
                finest: 1.0
            }))
        );
        assert_eq!(
            search("curves --finest .25 s.json dir --budget 9 -o t.json"),
            Ok(Some(Search {
                budget: 9,
                finest: 0.25
            }))
        );
        for (line, why) in [
            (
                "curves s.json dir -o t.json --budget 0",
                "--budget needs a whole number of bytes over 0, not 0",
            ),
            (
                "curves s.json dir -o t.json --budget 2e5",
                "--budget needs a whole number of bytes over 0, not 2e5",
            ),
            (
                "curves s.json dir -o t.json --budget",
                "--budget needs a number of bytes (write ./-name for one whose name starts with -)",
            ),
            (
                "curves s.json dir -o t.json --budget 9 --finest x",
                "--finest needs a number, not x",
            ),
            (
                "curves s.json dir -o t.json --finest 1",
                "--finest needs --budget",
            ),
            (
                "curves s.json dir -o t.json --budget 9 --work",
                "--budget takes neither --stages nor --work",
            ),
            (
                "curves s.json dir -o t.json --budget 9 --stages made",
                "--budget takes neither --stages nor --work",
            ),
            (
                "pixels s.json o.jpg -o out --budget 9",
                "unknown option --budget",
            ),
            (
                "trace s.json o.jpg -o t.json --finest 1",
                "unknown option --finest",
            ),
        ] {
            assert_eq!(
                search(line).map(|_| ()).err(),
                Some(why.to_string()),
                "{line}"
            );
        }
    }

    #[test]
    fn trace_takes_two_paths_and_a_file() {
        let expected = Asked::Trace {
            settings: Given::File("s.json".into()),
            original: "o.jpg".into(),
            out: "trace.json".into(),
        };
        assert_eq!(
            asked(&args("trace s.json o.jpg -o trace.json")),
            Ok(expected)
        );
        assert_eq!(
            asked(&args("trace s.json o.jpg")),
            Err("trace needs -o <trace.json> or -o <picture.svg>".into())
        );
        assert_eq!(
            asked(&args("trace a.json b.json o.jpg -o trace.json")).unwrap_err(),
            "trace takes an original, after a settings file if there is one; 3 paths given"
        );
        assert_eq!(
            asked(&args("trace -o trace.json")).unwrap_err(),
            "trace takes an original, after a settings file if there is one; 0 paths given"
        );
        assert_eq!(
            asked(&args("trace s.json o.jpg -o trace.json --stages")),
            Err("trace keeps no stages: run pixels and curves for them".into())
        );
        assert_eq!(
            asked(&args("trace s.json o.jpg -o trace.json --work")),
            Err("unknown option --work".into())
        );
    }

    #[test]
    fn trace_without_a_settings_file_takes_the_starters() {
        assert_eq!(
            asked(&args("trace o.jpg -o out.svg")),
            Ok(Asked::Trace {
                settings: Given::Starter(4),
                original: "o.jpg".into(),
                out: "out.svg".into(),
            })
        );
        assert_eq!(
            asked(&args("trace o.jpg -o out.svg --inks 6")),
            Ok(Asked::Trace {
                settings: Given::Starter(6),
                original: "o.jpg".into(),
                out: "out.svg".into(),
            })
        );
        assert_eq!(
            asked(&args("trace s.json o.jpg -o out.svg --inks 6")).unwrap_err(),
            "--inks is for a trace without a settings file: set the settings' inks"
        );
        assert_eq!(
            asked(&args("trace o.jpg -o out.svg --inks +6")).unwrap_err(),
            "--inks takes a whole number of inks, not +6"
        );
        assert_eq!(
            asked(&args("trace o.jpg -o out.svg --inks")).unwrap_err(),
            "--inks needs a number of inks"
        );
        // a settings file alone: the original is missing
        assert_eq!(
            asked(&args("trace s.JSON -o trace.json")).unwrap_err(),
            "trace needs an original after s.JSON, which is named as settings"
        );
    }

    #[test]
    fn init_takes_an_original_and_a_file() {
        assert_eq!(
            asked(&args("init o.jpg -o s.json")),
            Ok(Asked::Init {
                original: "o.jpg".into(),
                out: "s.json".into(),
                inks: 4,
            })
        );
        assert_eq!(
            asked(&args("init --inks 8 o.jpg -o s.json")),
            Ok(Asked::Init {
                original: "o.jpg".into(),
                out: "s.json".into(),
                inks: 8,
            })
        );
        assert_eq!(
            asked(&args("init o.jpg")),
            Err("init needs -o <settings.json>".into())
        );
        assert_eq!(
            asked(&args("init s.json o.jpg -o s.json")).unwrap_err(),
            "init takes one path, an original; 2 given"
        );
        assert_eq!(
            asked(&args("init s.json -o t.json")).unwrap_err(),
            "init takes an original, and s.json is named as settings"
        );
        assert_eq!(
            asked(&args("init o.jpg -o s.json --stages")),
            Err("init keeps no stages".into())
        );
        assert_eq!(
            asked(&args("init o.jpg -o s.json --colours 4")),
            Err("unknown option --colours".into())
        );
    }

    #[test]
    fn an_svg_is_named_by_its_ending_in_any_case() {
        assert!(is_svg(Path::new("out.svg")));
        assert!(is_svg(Path::new("dir/out.SVG")));
        assert!(!is_svg(Path::new("out.json")));
        assert!(!is_svg(Path::new("out.svg.json")));
        assert!(!is_svg(Path::new("svg")));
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
        // the pixel stage fits nothing, so it has no work to report
        assert_eq!(
            asked(&args("pixels s.json o.jpg -o out --work")),
            Err("unknown option --work".into())
        );
    }

    #[test]
    fn a_layers_work_is_a_line_of_json() {
        // `Effort` is non-exhaustive, so it is made from its default
        let mut effort = kento::trace::Effort::default();
        effort.loops = 3;
        effort.longest = 120;
        effort.points = 200;
        effort.work = kento::trace::Work {
            skeleton: 400,
            fit: 9000,
        };
        effort.times = kento::trace::Times {
            corners: std::time::Duration::from_micros(1500),
            fit: std::time::Duration::from_millis(25),
        };
        assert_eq!(
            effort_line("sea", &effort),
            r#"{"layer":"sea","loops":3,"longest":120,"points":200,"skeleton":400,"fit":9000,"corners_s":0.001500,"fit_s":0.025000}"#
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
        assert_eq!(asked(&args("fit")), Err("unknown command fit".into()));
        assert_eq!(
            asked(&args("pixels s.json o.jpg -o out --fast")),
            Err("unknown option --fast".into())
        );
        // only rectify takes a size
        assert_eq!(
            asked(&args("pixels s.json o.jpg -o out --size 4x3")),
            Err("unknown option --size".into())
        );
    }

    #[test]
    fn decode_takes_an_original_and_a_file() {
        assert_eq!(
            asked(&args("decode o.jpg -o o.ppm")),
            Ok(Asked::Decode {
                original: "o.jpg".into(),
                out: "o.ppm".into(),
            })
        );
        for (line, said) in [
            ("decode o.jpg", "decode needs -o <picture.ppm>"),
            (
                "decode -o o.ppm",
                "decode takes one path, an original; 0 given",
            ),
            // it reads no settings, which the commands beside it take first
            (
                "decode s.json o.jpg -o o.ppm",
                "decode takes one path, an original; 2 given",
            ),
            (
                "decode o.jpg -o o.ppm --stages",
                "decode keeps no stages: run pixels --stages for them",
            ),
            ("decode o.jpg -o o.ppm --size 4x3", "unknown option --size"),
        ] {
            assert_eq!(asked(&args(line)).unwrap_err(), said, "{line}");
        }
    }

    #[test]
    fn rectify_takes_two_paths_a_file_and_perhaps_a_size() {
        let expected = Asked::Rectify {
            settings: "s.json".into(),
            original: "o.jpg".into(),
            out: "r.ppm".into(),
            size: Some([400, 269]),
        };
        assert_eq!(
            asked(&args("rectify s.json o.jpg -o r.ppm --size 400x269")),
            Ok(expected)
        );
        assert!(matches!(
            asked(&args("rectify --size 0x0 s.json o.jpg -o r.ppm")),
            Ok(Asked::Rectify {
                size: Some([0, 0]),
                ..
            })
        ));
        assert!(matches!(
            asked(&args("rectify s.json o.jpg -o r.ppm")),
            Ok(Asked::Rectify { size: None, .. })
        ));
        assert_eq!(
            asked(&args("rectify s.json o.jpg")),
            Err("rectify needs -o <picture.ppm>".into())
        );
        assert_eq!(
            asked(&args("rectify s.json -o r.ppm")).unwrap_err(),
            "rectify takes two paths, a settings file and an original; 1 given"
        );
        assert_eq!(
            asked(&args("rectify s.json o.jpg -o r.ppm --stages")),
            Err("rectify keeps no stages: run pixels --stages for them".into())
        );
        assert_eq!(
            asked(&args("rectify s.json o.jpg -o r.ppm --size")),
            Err("--size needs a width and a height, WxH".into())
        );
        for size in [
            "400",
            "400x",
            "x269",
            "400X269",
            "+400x269",
            "400x-269",
            "4.5x3",
            "400x269x1",
            "4294967296x1",
        ] {
            assert_eq!(
                asked(&args(&format!(
                    "rectify s.json o.jpg -o r.ppm --size {size}"
                ))),
                Err(format!(
                    "--size takes a width and a height as WxH, such as 400x269, not {size}"
                ))
            );
        }
    }

    #[test]
    fn score_takes_settings_an_original_and_perhaps_traces_and_a_line_or_a_picture() {
        assert_eq!(
            asked(&args("score s.json o.jpg t.json --line l.pgm")),
            Ok(Asked::Score {
                settings: "s.json".into(),
                original: "o.jpg".into(),
                traces: vec!["t.json".into()],
                line: Some("l.pgm".into()),
                diff: None,
                picture: None,
            })
        );
        assert_eq!(
            asked(&args(
                "score s.json o.jpg t.json u.json v.json --line l.pgm"
            )),
            Ok(Asked::Score {
                settings: "s.json".into(),
                original: "o.jpg".into(),
                traces: vec!["t.json".into(), "u.json".into(), "v.json".into()],
                line: Some("l.pgm".into()),
                diff: None,
                picture: None,
            })
        );
        assert_eq!(
            asked(&args("score s.json o.jpg")),
            Ok(Asked::Score {
                settings: "s.json".into(),
                original: "o.jpg".into(),
                traces: vec![],
                line: None,
                diff: None,
                picture: None,
            })
        );
        assert_eq!(
            asked(&args("score s.json o.jpg t.json --diff d.pgm")),
            Ok(Asked::Score {
                settings: "s.json".into(),
                original: "o.jpg".into(),
                traces: vec!["t.json".into()],
                line: None,
                diff: Some("d.pgm".into()),
                picture: None,
            })
        );
        assert_eq!(
            asked(&args("score s.json o.jpg --picture p.png --diff d.pgm")),
            Ok(Asked::Score {
                settings: "s.json".into(),
                original: "o.jpg".into(),
                traces: vec![],
                line: None,
                diff: Some("d.pgm".into()),
                picture: Some("p.png".into()),
            })
        );
        for (line, said) in [
            (
                "score s.json",
                "score takes a settings file, an original and perhaps traces; 1 paths given",
            ),
            (
                "score s.json o.jpg t.json u.json --diff d.pgm",
                "--diff shows where one trace differs: give one trace",
            ),
            (
                "score s.json o.jpg --line l.pgm",
                "--line scores a trace's line: give the trace",
            ),
            (
                "score s.json o.jpg --diff d.pgm",
                "--diff shows where a trace differs: give the trace",
            ),
            (
                "score s.json o.jpg t.json --diff",
                "--diff needs a file (write ./-name for one whose name starts with -)",
            ),
            (
                "score s.json o.jpg t.json -o out.json",
                "score writes to standard output, and takes no -o",
            ),
            (
                "score s.json o.jpg t.json --stages",
                "score keeps no stages",
            ),
            (
                "score s.json o.jpg t.json --size 4x4",
                "unknown option --size",
            ),
            (
                "score s.json o.jpg t.json --line",
                "--line needs a mask (write ./-name for one whose name starts with -)",
            ),
            (
                "score s.json o.jpg t.json --picture p.png",
                "--picture is scored in place of a trace: give traces or a picture",
            ),
            (
                "score s.json o.jpg --picture p.png --line l.pgm",
                "--line scores a trace's line layer, and a picture has none",
            ),
            (
                "score s.json o.jpg --picture",
                "--picture needs a picture (write ./-name for one whose name starts with -)",
            ),
            // only score takes a line
            ("draw t.json -o d.ppm --line l.pgm", "unknown option --line"),
            ("draw t.json -o d.ppm --diff d.pgm", "unknown option --diff"),
            (
                "draw t.json -o d.ppm --picture p.png",
                "unknown option --picture",
            ),
        ] {
            assert_eq!(asked(&args(line)).unwrap_err(), said, "{line}");
        }
    }

    #[test]
    fn survey_takes_settings_an_original_and_a_number_of_colours() {
        assert_eq!(
            asked(&args(
                "survey s.json o.jpg --colours 8 --size 400x269 --focus"
            )),
            Ok(Asked::Survey {
                settings: "s.json".into(),
                original: "o.jpg".into(),
                size: Some([400, 269]),
                colours: 8,
                choice: kento::Choice::All,
                focus: true,
            })
        );
        assert_eq!(
            asked(&args("survey s.json o.jpg --colours 64 --accents 8")),
            Ok(Asked::Survey {
                settings: "s.json".into(),
                original: "o.jpg".into(),
                size: None,
                colours: 64,
                choice: kento::Choice::Accents(8),
                focus: false,
            })
        );
        assert_eq!(
            asked(&args("survey s.json o.jpg --more 2 --colours 64 --focus")),
            Ok(Asked::Survey {
                settings: "s.json".into(),
                original: "o.jpg".into(),
                size: None,
                colours: 64,
                choice: kento::Choice::More(2),
                focus: true,
            })
        );
        assert_eq!(
            asked(&args("survey s.json o.jpg --hues 6 --colours 12")),
            Ok(Asked::Survey {
                settings: "s.json".into(),
                original: "o.jpg".into(),
                size: None,
                colours: 12,
                choice: kento::Choice::Hues(6),
                focus: false,
            })
        );
        assert_eq!(
            asked(&args("survey --colours 0 s.json o.jpg")),
            Ok(Asked::Survey {
                settings: "s.json".into(),
                original: "o.jpg".into(),
                size: None,
                colours: 0,
                choice: kento::Choice::All,
                focus: false,
            })
        );
        for (line, said) in [
            ("survey s.json o.jpg", "survey needs --colours N"),
            (
                "survey s.json --colours 8",
                "survey takes two paths, a settings file and an original; 1 given",
            ),
            (
                "survey s.json o.jpg --colours +8",
                "--colours takes a whole number of colours, not +8",
            ),
            (
                "survey s.json o.jpg --colours 4294967296",
                "--colours takes a whole number of colours, not 4294967296",
            ),
            (
                "survey s.json o.jpg --colours",
                "--colours needs a number of colours",
            ),
            (
                "survey s.json o.jpg --colours 8 -o out.json",
                "survey writes to standard output, and takes no -o",
            ),
            (
                "survey s.json o.jpg --colours 8 --stages",
                "survey keeps no stages",
            ),
            (
                "survey s.json o.jpg --colours 64 --accents 8 --more 2",
                "survey takes one of --accents, --more or --hues",
            ),
            (
                "survey s.json o.jpg --colours 64 --more 2 --hues 2",
                "survey takes one of --accents, --more or --hues",
            ),
            (
                "survey s.json o.jpg --colours 64 --hues 2 --accents 8",
                "survey takes one of --accents, --more or --hues",
            ),
            (
                "survey s.json o.jpg --colours 64 --accents",
                "--accents needs a number of colours",
            ),
            (
                "survey s.json o.jpg --colours 64 --more -2",
                "--more takes a whole number of colours, not -2",
            ),
            // only survey takes colours, focus, accents and more
            ("score s.json o.jpg --focus", "unknown option --focus"),
            (
                "measure s.json o.jpg --accents 8",
                "unknown option --accents",
            ),
            (
                "rectify s.json o.jpg -o r.ppm --colours 8",
                "unknown option --colours",
            ),
        ] {
            assert_eq!(asked(&args(line)).unwrap_err(), said, "{line}");
        }
    }

    #[test]
    fn measure_takes_settings_an_original_and_perhaps_a_size() {
        assert_eq!(
            asked(&args("measure s.json o.jpg --size 600x403")),
            Ok(Asked::Measure {
                settings: "s.json".into(),
                original: "o.jpg".into(),
                size: Some([600, 403]),
            })
        );
        assert_eq!(
            asked(&args("measure s.json o.jpg")),
            Ok(Asked::Measure {
                settings: "s.json".into(),
                original: "o.jpg".into(),
                size: None,
            })
        );
        for (line, said) in [
            (
                "measure s.json",
                "measure takes two paths, a settings file and an original; 1 given",
            ),
            (
                "measure s.json o.jpg -o out.json",
                "measure writes to standard output, and takes no -o",
            ),
            ("measure s.json o.jpg --stages", "measure keeps no stages"),
            (
                "measure s.json o.jpg --colours 8",
                "unknown option --colours",
            ),
        ] {
            assert_eq!(asked(&args(line)).unwrap_err(), said, "{line}");
        }
    }

    #[test]
    fn draw_takes_a_trace_a_file_and_perhaps_a_size_and_a_layer() {
        assert_eq!(
            asked(&args("draw t.json -o d.ppm --size 40x30 --mask line")),
            Ok(Asked::Draw {
                trace: "t.json".into(),
                out: "d.ppm".into(),
                size: Some([40, 30]),
                mask: Some("line".into()),
            })
        );
        assert_eq!(
            asked(&args("draw t.json -o d.ppm")),
            Ok(Asked::Draw {
                trace: "t.json".into(),
                out: "d.ppm".into(),
                size: None,
                mask: None,
            })
        );
        assert_eq!(
            asked(&args("draw t.json u.json -o d.ppm")).unwrap_err(),
            "draw takes one path, a trace; 2 given"
        );
        assert_eq!(
            asked(&args("draw t.json")),
            Err("draw needs -o <picture.ppm>".into())
        );
        assert_eq!(
            asked(&args("draw t.json -o d.ppm --mask")).unwrap_err(),
            "--mask needs a layer's name"
        );
        assert_eq!(
            asked(&args("draw t.json -o d.ppm --stages")),
            Err("draw keeps no stages".into())
        );
        // only draw takes a mask
        assert_eq!(
            asked(&args("rectify s.json o.jpg -o r.ppm --mask line")),
            Err("unknown option --mask".into())
        );
    }

    #[test]
    fn svg_takes_a_trace_and_a_file() {
        assert_eq!(
            asked(&args("svg t.json -o t.svg")),
            Ok(Asked::Svg {
                trace: "t.json".into(),
                out: "t.svg".into(),
            })
        );
        for (line, said) in [
            (
                "svg t.json u.json -o t.svg",
                "svg takes one path, a trace; 2 given",
            ),
            ("svg t.json", "svg needs -o <picture.svg>"),
            ("svg t.json -o t.svg --stages", "svg keeps no stages"),
            ("svg t.json -o t.svg --size 4x4", "unknown option --size"),
            ("svg t.json -o t.svg --mask line", "unknown option --mask"),
        ] {
            assert_eq!(asked(&args(line)).unwrap_err(), said, "{line}");
        }
    }

    #[test]
    fn errors_is_taken_out_wherever_it_is() {
        let form = |line: &str| errors_form(&args(line));
        assert_eq!(
            form("--errors json svg t.json -o t.svg"),
            Ok((args("svg t.json -o t.svg"), Form::Json))
        );
        assert_eq!(
            form("svg t.json --errors json -o t.svg"),
            Ok((args("svg t.json -o t.svg"), Form::Json))
        );
        assert_eq!(
            form("svg t.json -o t.svg --errors text"),
            Ok((args("svg t.json -o t.svg"), Form::Text))
        );
        assert_eq!(
            form("svg t.json -o t.svg"),
            Ok((args("svg t.json -o t.svg"), Form::Text))
        );
        assert_eq!(
            form("svg t.json -o t.svg --errors").unwrap_err(),
            "--errors needs text or json"
        );
        assert_eq!(
            form("svg t.json -o t.svg --errors xml").unwrap_err(),
            "--errors is text or json, not xml"
        );
        // a value that isn't UTF-8 is named, not taken for no value (made as Unix makes one; WASI has no such
        // constructor)
        #[cfg(unix)]
        {
            let mut given = args("svg t.json -o t.svg --errors");
            given.push(std::os::unix::ffi::OsStringExt::from_vec(
                b"\xffjson".to_vec(),
            ));
            assert_eq!(
                errors_form(&given).unwrap_err(),
                "--errors is text or json, not \u{fffd}json"
            );
        }
        // a layer named --errors, given to --mask, stays the mask's
        assert_eq!(
            form("draw t.json -o d.pgm --mask --errors --errors json"),
            Ok((args("draw t.json -o d.pgm --mask --errors"), Form::Json))
        );
        assert_eq!(
            form("draw t.json -o d.pgm --mask --errors"),
            Ok((args("draw t.json -o d.pgm --mask --errors"), Form::Text))
        );
    }

    #[test]
    fn no_command_is_usage() {
        assert_eq!(asked(&[]), Ok(Asked::Usage));
    }

    #[test]
    fn help_is_asked_for_kento_or_a_command() {
        assert_eq!(asked(&args("--help")), Ok(Asked::Help(None)));
        assert_eq!(asked(&args("-h")), Ok(Asked::Help(None)));
        assert_eq!(asked(&args("help")), Ok(Asked::Help(None)));
        assert_eq!(asked(&args("help trace")), Ok(Asked::Help(Some("trace"))));
        assert_eq!(asked(&args("trace --help")), Ok(Asked::Help(Some("trace"))));
        assert_eq!(
            asked(&args("score -h s.json")),
            Ok(Asked::Help(Some("score")))
        );
        assert_eq!(asked(&args("help nosuch")), Err("no command nosuch".into()));
        assert_eq!(
            asked(&args("help trace score")),
            Err("help takes one command".into())
        );
        // anywhere but straight after the command, --help is an option kento doesn't know, or a value
        assert!(asked(&args("trace s.json --help")).is_err());
        assert!(matches!(
            asked(&args("draw t.json -o d.pgm --mask --help")),
            Ok(Asked::Draw { .. })
        ));
    }

    #[test]
    fn every_line_of_help_fits_80_columns() {
        // synopsis_lines slices each line at its seventh byte
        assert!(SYNOPSIS.is_ascii());
        let mut texts = vec![SYNOPSIS.to_string(), overview()];
        texts.extend(COMMANDS.iter().map(help_of));
        for text in &texts {
            for line in text.lines() {
                assert!(
                    line.chars().count() <= 80,
                    "{} columns: {line}",
                    line.chars().count()
                );
            }
        }
    }

    #[test]
    fn the_synopsis_and_the_commands_name_the_same() {
        let mut named: Vec<&str> = synopsis_lines()
            .into_iter()
            .map(|(owner, _)| owner)
            .filter(|owner| !owner.starts_with('-') && *owner != "help")
            .collect();
        named.dedup();
        let commands: Vec<&str> = COMMANDS.iter().map(|c| c.name).collect();
        assert_eq!(named, commands);
    }
}
