//! kento: a tracer that turns a scanned artwork into flat vector shapes, byte-identical on every machine.
//!
//! The pixel stage, `pixels`, makes the ink grid, the line and the spray. Every image operation is kento's own
//! code, so its arithmetic is the same on every platform. Decoding is the exception: it goes through zune-jpeg and
//! `image` (`decode`), and the tests check its output on each platform CI runs on.
//!
//! The curve stage, `curves`, makes a trace from those grids: it reads and checks them, finds each layer's loops
//! (`loops`), fits cubics to them (`fit`), writes those as SVG path data (`path`) and lays the layers out as JSON
//! (`trace`).
//!
//! `trace` runs the two in turn on one original, the grids passed from one to the other in memory.
//!
//! `picture` is the original rectified and resized to any size, without sorting it: the reference a trace is
//! measured against.

pub mod blocks;
pub mod decode;
pub mod error;
pub mod fit;
pub mod key;
pub mod loops;
pub mod netpbm;
pub mod path;
pub mod raster;
pub mod rectify;
pub mod resize;
pub mod settings;
pub mod trace;
pub mod window;

pub use error::Error;
pub use raster::Rgb;
pub use settings::Settings;

/// One file the pixel stage writes: its name and its bytes.
pub type File = (String, Vec<u8>);

/// What the pixel stage made of one original.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    /// The files a caller reads: `blocks.pgm`, each pixel's ink, and `line.pgm` and `spray.pgm` when the settings
    /// ask for them.
    pub outputs: Vec<File>,
    /// Every intermediate picture, numbered in the order they are made, for comparing two machines' output. Empty
    /// when the stages were skipped.
    pub stages: Vec<File>,
}

/// What the curve stage made of the grids.
#[derive(Debug, Clone)]
pub struct Curved {
    /// The trace's text.
    pub trace: String,
    /// What the fitter made on the way, as text, numbered in the order it is made: each layer's loops (`1-`), their
    /// sharp corners (`2-`) and their cubics (`3-`), a file a layer, named by the layer's place in the trace and its
    /// name, and a line a loop in each. Empty when the stages were skipped.
    pub stages: Vec<File>,
    /// What fitting each layer took, by its name, from the bottom up; the paper, which is not fitted, left out. Its
    /// times are zero unless the fit was timed.
    pub effort: Vec<(String, trace::Effort)>,
}

/// Whether a stage of kento keeps what it made on the way. Each copy is as large as what it shows, so it is made
/// only when a caller wants it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stages {
    Kept,
    Skipped,
}

impl Stages {
    /// The stage `name`, its bytes made by `picture` only if stages are kept.
    fn file(self, name: &str, picture: impl FnOnce() -> Vec<u8>) -> Option<File> {
        (self == Stages::Kept).then(|| (name.to_string(), picture()))
    }
}

/// The pixel stage on one original, from the bytes of its file and its settings. The bytes are taken, so they are
/// freed once decoded.
pub fn pixels(original: Vec<u8>, settings: &Settings, keep: Stages) -> Result<Pixels, Error> {
    let b = sortable(settings)?;
    // Each picture is written out as a stage once made, if stages are kept, and dropped once the next is made from
    // it, so the large ones aren't all held at once.
    let decoded = decode::decode(&original)?;
    drop(original);
    let mut stages = Vec::new();
    stages.extend(keep.file("1-decoded.ppm", || netpbm::ppm(&decoded)));
    let flat = rectify::rectified(decoded, &settings.rectify)?;
    stages.extend(keep.file("2-rectified.ppm", || netpbm::ppm(&flat)));
    let blocks = resize::resized(&flat, b.width, b.height);
    stages.extend(keep.file("3-blocks-sized.ppm", || netpbm::ppm(&blocks)));
    // The key picture is kept as grey, a third of its size, until the ink grid it is read over is made; with neither
    // a line nor a spray asked for, nothing is found in it.
    let mut key_grey = None;
    if let Some(k) = &settings.key {
        let key = resize::resized(&flat, k.width, k.height);
        stages.extend(keep.file("3-key-sized.ppm", || netpbm::ppm(&key)));
        if settings.line.is_some() || settings.spray.is_some() {
            key_grey = Some(key::grey(&key));
        }
    }
    drop(flat);
    // Sorting into inks: the median, then each pixel's nearest ink, then the mode of the inks. The pictures
    // made from the median share the numbers 5 and 6 with their free-ink counterparts, as `only` makes them.
    let most = (settings.inks.len() - 1) as u8;
    // Only the ink grid outlives this block: the pictures it was made through are dropped with it.
    let grid = {
        let made = blocks::sorted(blocks, b, settings);
        stages.extend(keep.file("4-median.ppm", || netpbm::ppm(&made.median)));
        stages.extend(keep.file("5-mapped.pgm", || netpbm::pgm(&made.mapped, most)));
        stages.extend(keep.file("6-mode.pgm", || netpbm::pgm(&made.moded, most)));
        if let Some((mapped, moded)) = &made.free {
            stages.extend(keep.file("5-free-mapped.pgm", || netpbm::pgm(mapped, most)));
            stages.extend(keep.file("6-free-mode.pgm", || netpbm::pgm(moded, most)));
        }
        made.grid
    };
    let mut outputs = vec![("blocks.pgm".to_string(), netpbm::pgm(&grid, most))];
    // The line and the spray, found in the key's grey: the spray is kept over the final ink grid.
    if let Some(grey) = key_grey {
        let found = key::found(grey, settings, &grid, keep);
        outputs.extend(found.outputs);
        stages.extend(found.stages);
    }
    Ok(Pixels { outputs, stages })
}

/// A grid read from the bytes of `name`, refused unless it is `width` × `height` with no pixel over `most`.
fn grid(
    name: &str,
    bytes: Vec<u8>,
    [width, height]: [u32; 2],
    most: u8,
    holds: &str,
) -> Result<raster::Grey, Error> {
    let (read, _) = netpbm::read_pgm(name, bytes)?;
    if (read.width, read.height) != (width, height) {
        return Err(Error::Grid(format!(
            "{name}: it is {} × {}, and the settings give {width} × {height}",
            read.width, read.height
        )));
    }
    if let Some(over) = read.data.iter().find(|&&v| v > most) {
        return Err(Error::Grid(format!(
            "{name}: it holds a pixel of {over}, and {holds}"
        )));
    }
    Ok(read)
}

/// The curve stage: the trace of the grids the pixel stage wrote. The settings must have `curves`, and are looked
/// at before any grid is asked for. `file` gives a grid's bytes by its name, a binary PGM: `blocks.pgm`, then
/// `line.pgm` and `spray.pgm` if `curves` traces them, each asked for once, when it is needed, so no two are held
/// together. Each is checked before it is traced: its size, and that every pixel is an ink or, in a mask, 0 or 1.
/// `timed` says whether to time the fit, for `Curved::effort`. A run that would pass one of `fit::Allowance::run`'s
/// limits, all its layers together, is refused with `Error::Work` before it does: the points it visits fitting,
/// the points it holds, the corners of one loop, and the bytes of path data and of stage text it writes.
pub fn curves(
    settings: &Settings,
    file: impl FnMut(&str) -> Result<Vec<u8>, Error>,
    keep: Stages,
    timed: bool,
) -> Result<Curved, Error> {
    curves_within(settings, file, keep, timed, fit::Allowance::run())
}

/// `curves` within `allowed`, which the tests make small.
fn curves_within(
    settings: &Settings,
    mut file: impl FnMut(&str) -> Result<Vec<u8>, Error>,
    keep: Stages,
    timed: bool,
    allowed: fit::Allowance,
) -> Result<Curved, Error> {
    let mut left = allowed;
    let refused = |name: &str, over: fit::Over| {
        let (what, most) = match over {
            fit::Over::Visits => ("visit more than {} points", allowed.visits),
            fit::Over::Points => ("hold more than {} points", allowed.points),
            fit::Over::Trace => ("write more than {} bytes of path data", allowed.trace_bytes),
            fit::Over::Stages => ("write more than {} bytes of stages", allowed.stage_bytes),
            fit::Over::Loop => ("find a loop of more than {} points", allowed.loop_points),
        };
        // the stages fit and hold every loop, the trace only those it keeps
        let every = if keep == Stages::Kept && matches!(over, fit::Over::Visits | fit::Over::Points)
        {
            ", with --stages counting every loop"
        } else {
            ""
        };
        let what = what.replace("{}", &most.to_string());
        Error::Work(format!(
            "tracing {name} would {what}, the most a run may{every}"
        ))
    };
    let (curves, names) = traceable(settings)?;
    let b = sortable(settings)?;
    let last = (settings.inks.len() - 1) as u8;
    let scale = u64::from(curves.grid);
    let (width, height) = (
        u64::from(settings.frame[0]) * scale,
        u64::from(settings.frame[1]) * scale,
    );
    let focus = curves.focus.as_ref();
    let tracing = |grid: &raster::Grey, tolerance: f64, min_area: f64, least: Option<f64>| {
        trace::Tracing {
            tolerance,
            min_area,
            boxes: focus.map_or_else(Vec::new, |f| {
                fit::in_grid(&f.boxes, [grid.width, grid.height], settings.frame)
            }),
            detail: focus.map_or(1.0, |f| f.detail),
            least,
            // the frame times the grid is far below 2^53, so it is exact as a float
            scale: [
                width as f64 / f64::from(grid.width),
                height as f64 / f64::from(grid.height),
            ],
            decimals: curves.decimals,
            timed,
        }
    };
    let mut layers = vec![trace::Layer {
        name: names[0].clone(),
        fill: settings.inks[0].hex(),
        d: trace::paper(width, height),
    }];
    let mut stages = Vec::new();
    let mut effort = Vec::new();
    {
        let blocks = grid(
            "blocks.pgm",
            file("blocks.pgm")?,
            [b.width, b.height],
            last,
            &format!("the last of the {} inks is {last}", settings.inks.len()),
        )?;
        let how = tracing(&blocks, curves.tolerance, curves.min_area, None);
        // each ink's layer covers every later ink, so no gap opens between two fitted edges
        for level in 1..=last {
            let ink = usize::from(level);
            let made = trace::traced(&blocks, level, &how, keep == Stages::Kept, &mut left)
                .map_err(|over| refused(&names[ink], over))?;
            stages.extend(stage_files(layers.len(), &names[ink], made.stages));
            effort.push((names[ink].clone(), made.effort));
            layers.push(trace::Layer {
                name: names[ink].clone(),
                fill: settings.inks[ink].hex(),
                d: made.d,
            });
        }
    }
    for (name, mask_name, over) in [
        ("line", "line.pgm", &curves.line),
        ("spray", "spray.pgm", &curves.spray),
    ] {
        let Some(over) = over else {
            continue;
        };
        // `settings::parse` refuses a line or a spray without a key
        let key = settings.key.as_ref().expect("a line or a spray has a key");
        let mask = grid(
            mask_name,
            file(mask_name)?,
            [key.width, key.height],
            1,
            "a mask is 0 or 1",
        )?;
        let how = tracing(&mask, over.tolerance, over.min_area, over.least);
        let made = trace::traced(&mask, 1, &how, keep == Stages::Kept, &mut left)
            .map_err(|over| refused(name, over))?;
        stages.extend(stage_files(layers.len(), name, made.stages));
        effort.push((name.to_string(), made.effort));
        layers.push(trace::Layer {
            name: name.to_string(),
            fill: over.fill.hex(),
            d: made.d,
        });
    }
    Ok(Curved {
        trace: trace::document(width, height, &layers),
        stages,
        effort,
    })
}

/// The settings' `curves` and `names`, which tracing needs, or an `Error` if either is missing.
pub fn traceable(settings: &Settings) -> Result<(&settings::Curves, &[String]), Error> {
    match (&settings.curves, &settings.names) {
        (Some(curves), Some(names)) => Ok((curves, names)),
        _ => Err(Error::Settings(
            "curves and names are needed to trace".into(),
        )),
    }
}

/// The settings' `blocks`, which sorting the pixels needs with at least two `inks`, or an `Error` if either is
/// missing. The pixel and curve stages ask for it before they read a picture or a grid.
pub fn sortable(settings: &Settings) -> Result<&settings::Blocks, Error> {
    match &settings.blocks {
        Some(b) if !settings.inks.is_empty() => Ok(b),
        _ => Err(Error::Settings(
            "inks and blocks are needed to sort the pixels".into(),
        )),
    }
}

/// The size `picture` makes: `size` if given, or the frame's, refused unless it has area and is at most
/// `decode::MOST_SIDE` a side and `settings::MOST_SIZE_PIXELS` in all.
pub fn picture_size(settings: &Settings, size: Option<[u32; 2]>) -> Result<[u32; 2], Error> {
    let [width, height] = size.unwrap_or(settings.frame);
    let what = if size.is_some() {
        "the size"
    } else {
        "the frame"
    };
    settings::within_size(what, width, height).map_err(Error::Asked)?;
    Ok([width, height])
}

/// The original rectified as the settings' `rectify` says, then resized to `size`, or to the frame's size if none
/// is given: the picture the pixel stage sorts, at any size, as `pixels` makes it for the blocks and the key. The
/// settings need no inks or blocks. The size is checked before the original is decoded, and the bytes are taken,
/// as `pixels` takes them.
pub fn picture(
    original: Vec<u8>,
    settings: &Settings,
    size: Option<[u32; 2]>,
) -> Result<Rgb, Error> {
    let [width, height] = picture_size(settings, size)?;
    let decoded = decode::decode(&original)?;
    drop(original);
    let flat = rectify::rectified(decoded, &settings.rectify)?;
    Ok(resize::resized(&flat, width, height))
}

/// Both stages on one original: the trace `curves` makes of the grids `pixels` makes, which are handed over in
/// memory and never written. The settings must have `curves`, and are looked at before the original is decoded.
/// The bytes of the original are taken, as `pixels` takes them. The pixel stage makes every grid before the first is
/// traced, so the masks are held while the ink grid is, which `curves` from a folder avoids.
pub fn trace(original: Vec<u8>, settings: &Settings) -> Result<String, Error> {
    traceable(settings)?;
    let mut grids = pixels(original, settings, Stages::Skipped)?.outputs;
    // each grid is moved out when it is asked for, so it is freed once read
    let file = |name: &str| match grids.iter().position(|(n, _)| n == name) {
        Some(at) => Ok(grids.swap_remove(at).1),
        // `settings::parse` refuses a curves.line or a curves.spray the pixel stage isn't asked to make
        None => Err(Error::Grid(format!("{name}: the pixel stage made none"))),
    };
    Ok(curves(settings, file, Stages::Skipped, false)?.trace)
}

/// A layer's stages as files, named by its place in the trace, the paper being 0, and its name; none if they
/// weren't kept.
fn stage_files(place: usize, name: &str, texts: Option<[String; 3]>) -> Vec<File> {
    texts.map_or_else(Vec::new, |texts| {
        ["1-loops", "2-corners", "3-cubics"]
            .into_iter()
            .zip(texts)
            .map(|(what, text)| (format!("{what}-{place}-{name}.txt"), text.into_bytes()))
            .collect()
    })
}

#[cfg(test)]
mod curve_tests {
    use super::*;
    use raster::Grey;

    const SETTINGS: &str = r##"{"version": 1, "frame": [6, 4], "inks": ["#f7e8d0", "#1B2A4A", "#6F9FB5"],
        "names": ["paper", "night", "sea"],
        "blocks": {"width": 3, "height": 2, "median": 0, "mode": 0},
        "key": {"width": 4, "height": 3, "window": 3}, "line": {"threshold": 6},
        "spray": {"threshold": 3, "over": [1]},
        "curves": {"grid": 2, "tolerance": 1.3, "min_area": 1,
                   "line": {"fill": "#101010", "tolerance": 1, "min_area": 1},
                   "spray": {"fill": "#FFFFFF", "tolerance": 1, "min_area": 1}}}"##;

    /// The three grids by name, as the pixel stage would write them.
    fn grids() -> Vec<File> {
        let mask = netpbm::pgm(
            &Grey::new(4, 3, vec![0, 1, 0, 0, 1, 1, 0, 0, 0, 0, 0, 1]),
            1,
        );
        vec![
            (
                "blocks.pgm".into(),
                netpbm::pgm(&Grey::new(3, 2, vec![0, 1, 2, 2, 1, 0]), 2),
            ),
            ("line.pgm".into(), mask.clone()),
            ("spray.pgm".into(), mask),
        ]
    }

    /// The curve stage on `grids`, and the names it asked for, in order.
    fn ran(grids: &[File], settings: &str) -> (Result<String, Error>, Vec<String>) {
        let mut asked = Vec::new();
        let file = |name: &str| {
            asked.push(name.to_string());
            grids
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, bytes)| bytes.clone())
                .ok_or_else(|| Error::Grid(format!("{name}: there is none")))
        };
        let settings = settings::parse(settings).unwrap();
        let made = curves(&settings, file, Stages::Skipped, false).map(|made| made.trace);
        (made, asked)
    }

    fn refused(grids: &[File], settings: &str) -> String {
        match ran(grids, settings).0 {
            Err(e) => e.to_string(),
            Ok(text) => panic!("expected a refusal, got {text}"),
        }
    }

    /// `grids` with the one named `name` replaced.
    fn with(name: &str, bytes: Vec<u8>) -> Vec<File> {
        let mut given = grids();
        given.iter_mut().find(|(n, _)| n == name).unwrap().1 = bytes;
        given
    }

    /// The layers of a trace's text as `name fill d`.
    fn layers(text: &str) -> Vec<String> {
        let read: serde_json::Value = serde_json::from_str(text).unwrap();
        read["layers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| {
                ["name", "fill", "d"]
                    .map(|k| l[k].as_str().unwrap())
                    .join(" ")
            })
            .collect()
    }

    #[test]
    fn the_layers_are_the_paper_each_ink_then_the_line_and_the_spray() {
        let (text, asked) = ran(&grids(), SETTINGS);
        let text = text.unwrap();
        assert!(
            text.starts_with("{\"width\":12,\"height\":8,\"layers\":[") && text.ends_with("]}\n")
        );
        let laid = layers(&text);
        let names: Vec<&str> = laid.iter().map(|l| l.split(' ').next().unwrap()).collect();
        assert_eq!(names, ["paper", "night", "sea", "line", "spray"]);
        assert_eq!(laid[0], "paper #F7E8D0 M0 0h12v8h-12z");
        // the sea is two single pixels of 4 × 4 units, each a diamond through its edges' middles
        assert_eq!(
            laid[2],
            "sea #6F9FB5 M10 0l2 2-2 2-2-2 2-2zM2 4l2 2-2 2-2-2 2-2z"
        );
        assert!(laid[3].starts_with("line #101010 M") && laid[4].starts_with("spray #FFFFFF M"));
        assert_eq!(asked, ["blocks.pgm", "line.pgm", "spray.pgm"]);
    }

    #[test]
    fn a_layer_with_nothing_kept_is_still_laid() {
        let bare = SETTINGS.replace(
            r#""tolerance": 1.3, "min_area": 1,"#,
            r#""tolerance": 1.3, "min_area": 100,"#,
        );
        assert_ne!(bare, SETTINGS);
        let laid = layers(&ran(&grids(), &bare).0.unwrap());
        assert_eq!(laid[1], "night #1B2A4A ");
        assert_eq!(laid[2], "sea #6F9FB5 ");
        assert!(laid[3].len() > "line #101010 ".len());
    }

    #[test]
    fn settings_without_curves_are_refused_before_a_grid_is_read() {
        let plain = SETTINGS.replace(r#""names": ["paper", "night", "sea"],"#, "");
        let plain = &plain[..plain.find(r#""curves""#).unwrap()];
        let plain = format!("{} }}", plain.trim_end().trim_end_matches(','));
        let (made, asked) = ran(&[], &plain);
        assert_eq!(
            made.unwrap_err().to_string(),
            "settings: curves and names are needed to trace"
        );
        assert!(asked.is_empty());
    }

    #[test]
    fn a_layers_loops_corners_and_cubics_are_kept_as_stages() {
        let settings = settings::parse(SETTINGS).unwrap();
        let given = grids();
        let file = |name: &str| Ok(given.iter().find(|(n, _)| n == name).unwrap().1.clone());
        let kept = curves(&settings, file, Stages::Kept, false).unwrap();
        let names: Vec<&str> = kept.stages.iter().map(|(n, _)| n.as_str()).collect();
        let layers = ["1-night", "2-sea", "3-line", "4-spray"];
        let expected: Vec<String> = layers
            .iter()
            .flat_map(|l| ["1-loops", "2-corners", "3-cubics"].map(|s| format!("{s}-{l}.txt")))
            .collect();
        assert_eq!(names, expected);
        // the sea's layer is the pixels of ink 2: two single pixels, each drawn straight round its four midpoints
        let text = |n: usize| String::from_utf8_lossy(&kept.stages[n].1).into_owned();
        assert_eq!(text(3), "2,0 3,0 3,1 2,1\n0,1 1,1 1,2 0,2\n");
        assert_eq!(text(4), "-\n-\n");
        let first = text(5).lines().next().unwrap().to_string();
        let cubics: Vec<&str> = first.split(' ').collect();
        assert_eq!(cubics.len(), 4);
        // from (2.5, 0) to (3, 0.5), its control points at its ends
        let [a, b] = [2.5f64, 0.0].map(|v| format!("{:016x}", v.to_bits()));
        let [c, d] = [3.0f64, 0.5].map(|v| format!("{:016x}", v.to_bits()));
        assert_eq!(
            cubics[0],
            [&a, &b, &a, &b, &c, &d, &c, &d]
                .map(|s| s.as_str())
                .join(",")
        );
        let skipped = curves(&settings, file, Stages::Skipped, false).unwrap();
        assert_eq!(skipped.trace, kept.trace);
        assert!(skipped.stages.is_empty());
    }

    #[test]
    fn a_grid_is_the_size_the_settings_give() {
        let turned = netpbm::pgm(&Grey::new(2, 3, vec![0, 1, 2, 2, 1, 0]), 2);
        assert_eq!(
            refused(&with("blocks.pgm", turned), SETTINGS),
            "blocks.pgm: it is 2 × 3, and the settings give 3 × 2"
        );
        let small = netpbm::pgm(&Grey::new(3, 2, vec![0; 6]), 1);
        assert_eq!(
            refused(&with("spray.pgm", small), SETTINGS),
            "spray.pgm: it is 3 × 2, and the settings give 4 × 3"
        );
    }

    #[test]
    fn a_pixel_is_an_ink_or_in_a_mask_0_or_1() {
        let fourth = netpbm::pgm(&Grey::new(3, 2, vec![0, 1, 2, 3, 1, 0]), 255);
        assert_eq!(
            refused(&with("blocks.pgm", fourth), SETTINGS),
            "blocks.pgm: it holds a pixel of 3, and the last of the 3 inks is 2"
        );
        let white = netpbm::pgm(
            &Grey::new(4, 3, vec![0, 0, 0, 0, 0, 255, 0, 0, 0, 0, 0, 0]),
            255,
        );
        assert_eq!(
            refused(&with("line.pgm", white), SETTINGS),
            "line.pgm: it holds a pixel of 255, and a mask is 0 or 1"
        );
    }

    #[test]
    fn a_mask_is_asked_for_only_by_its_layer() {
        let mut given = grids();
        given.remove(1);
        assert_eq!(refused(&given, SETTINGS), "line.pgm: there is none");
        // with no spray layer, the spray's mask is never asked for
        let unsprayed = SETTINGS.replace(
            r##",
                   "spray": {"fill": "#FFFFFF", "tolerance": 1, "min_area": 1}"##,
            "",
        );
        assert_ne!(unsprayed, SETTINGS);
        let (made, asked) = ran(&grids(), &unsprayed);
        assert!(made.is_ok());
        assert_eq!(asked, ["blocks.pgm", "line.pgm"]);
    }

    #[test]
    fn a_grid_that_is_no_pgm_is_refused_by_name() {
        let mut short = grids().remove(0).1;
        short.pop();
        assert!(
            refused(&with("blocks.pgm", short), SETTINGS)
                .starts_with("blocks.pgm: it is cut short")
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skipping_the_stages_changes_no_output() {
        let original = include_bytes!("../tests/fixtures/great-wave-crop.png");
        // `only`, a line and a spray, so every branch that makes a stage is taken
        let settings = settings::parse(
            r##"{"version": 1, "frame": [600, 400], "inks": ["#F7E8D0", "#1B2A4A", "#6F9FB5"],
                 "blocks": {"width": 140, "height": 100, "median": 3, "mode": 3,
                            "only": [{"ink": 2, "boxes": [[0, 0, 300, 200]]}]},
                 "key": {"width": 70, "height": 50, "smooth": 3, "window": 5},
                 "line": {"threshold": 6}, "spray": {"threshold": 3.5, "over": [1, 2]}}"##,
        )
        .unwrap();
        let kept = pixels(original.to_vec(), &settings, Stages::Kept).unwrap();
        let skipped = pixels(original.to_vec(), &settings, Stages::Skipped).unwrap();
        assert_eq!(kept.outputs, skipped.outputs);
        assert_eq!(kept.outputs.len(), 3);
        // the three pictures before sorting, the key's size, five from sorting and six from the key
        assert_eq!(kept.stages.len(), 15);
        assert!(skipped.stages.is_empty());
    }

    #[test]
    fn the_picture_at_the_blocks_size_is_the_one_the_inks_are_sorted_from() {
        let original = include_bytes!("../tests/fixtures/great-wave-crop.png");
        let settings = settings::parse(
            r##"{"version": 1, "frame": [600, 400], "inks": ["#F7E8D0", "#1B2A4A"],
                 "rectify": {"region": [10, 20, 150, 100], "levelled": [6, 90], "saturation": 145},
                 "blocks": {"width": 140, "height": 100, "median": 3, "mode": 3}}"##,
        )
        .unwrap();
        let made = pixels(original.to_vec(), &settings, Stages::Kept).unwrap();
        let (_, sized) = made
            .stages
            .iter()
            .find(|(name, _)| name == "3-blocks-sized.ppm")
            .unwrap();
        let ours = picture(original.to_vec(), &settings, Some([140, 100])).unwrap();
        assert!(netpbm::ppm(&ours) == *sized);
        // with no size asked for, the frame's
        let framed = picture(original.to_vec(), &settings, None).unwrap();
        assert_eq!((framed.width, framed.height), (600, 400));
    }

    #[test]
    fn a_picture_needs_no_inks_and_sorting_does() {
        let original = include_bytes!("../tests/fixtures/great-wave-crop.png");
        let bare = settings::parse(r#"{"version": 1, "frame": [60, 40]}"#).unwrap();
        let made = picture(original.to_vec(), &bare, None).unwrap();
        assert_eq!((made.width, made.height), (60, 40));
        let needs = "settings: inks and blocks are needed to sort the pixels";
        let refused = |settings: &Settings| {
            pixels(b"no picture".to_vec(), settings, Stages::Skipped)
                .unwrap_err()
                .to_string()
        };
        assert_eq!(refused(&bare), needs);
        let no_inks = settings::parse(
            r#"{"version": 1, "frame": [60, 40], "blocks": {"width": 6, "height": 4, "median": 0, "mode": 0}}"#,
        )
        .unwrap();
        assert_eq!(refused(&no_inks), needs);
        let traced = settings::parse(&TRACED.replace(
            r#""blocks": {"width": 140, "height": 100, "median": 3, "mode": 3},"#,
            "",
        ))
        .unwrap();
        let no_grid = |_: &str| -> Result<Vec<u8>, Error> { panic!("a grid was read") };
        assert_eq!(
            curves(&traced, no_grid, Stages::Skipped, false)
                .unwrap_err()
                .to_string(),
            needs
        );
    }

    #[test]
    fn a_picture_with_no_area_or_too_large_is_refused_before_decoding() {
        let bare = settings::parse(r#"{"version": 1, "frame": [60, 40]}"#).unwrap();
        let refused = |size: Option<[u32; 2]>, settings: &Settings| {
            picture(b"no picture".to_vec(), settings, size)
                .unwrap_err()
                .to_string()
        };
        assert_eq!(
            refused(Some([0, 40]), &bare),
            "the size is 0 × 40: it has no area"
        );
        assert!(refused(Some([16_385, 1]), &bare).contains("at most 16384 a side"));
        assert!(refused(Some([10_001, 10_000]), &bare).contains("100000000 pixels in all"));
        let wide = settings::parse(r#"{"version": 1, "frame": [20000, 40]}"#).unwrap();
        assert!(refused(None, &wide).contains("the frame is 20000 × 40"));
    }

    const TRACED: &str = r##"{"version": 1, "frame": [600, 400], "inks": ["#F7E8D0", "#1B2A4A", "#6F9FB5"],
        "names": ["paper", "night", "sea"],
        "blocks": {"width": 140, "height": 100, "median": 3, "mode": 3},
        "key": {"width": 70, "height": 50, "smooth": 3, "window": 5},
        "line": {"threshold": 6}, "spray": {"threshold": 3.5, "over": [1, 2]},
        "curves": {"grid": 1, "decimals": 1, "tolerance": 1.95, "min_area": 12,
                   "line": {"fill": "#1B2A4A", "tolerance": 0.9, "min_area": 4},
                   "spray": {"fill": "#F7E8D0", "tolerance": 0.9, "min_area": 2}}}"##;

    #[test]
    fn a_trace_is_the_curves_of_the_pixels() {
        let original = include_bytes!("../tests/fixtures/great-wave-crop.png");
        let settings = settings::parse(TRACED).unwrap();
        let grids = pixels(original.to_vec(), &settings, Stages::Skipped)
            .unwrap()
            .outputs;
        let file = |name: &str| Ok(grids.iter().find(|(n, _)| n == name).unwrap().1.clone());
        let two = curves(&settings, file, Stages::Skipped, false)
            .unwrap()
            .trace;
        assert_eq!(trace(original.to_vec(), &settings).unwrap(), two);
        assert!(two.contains(r#"{"name":"line","#) && two.contains(r#"{"name":"spray","#));
    }

    /// The pixel stage's settings alone: no `names`, no `curves`.
    const UNTRACED: &str = r##"{"version": 1, "frame": [600, 400], "inks": ["#F7E8D0", "#1B2A4A"],
        "blocks": {"width": 140, "height": 100, "median": 3, "mode": 3}}"##;

    #[test]
    fn a_run_is_refused_once_it_would_pass_its_allowance() {
        let original = include_bytes!("../tests/fixtures/great-wave-crop.png");
        let settings = settings::parse(TRACED).unwrap();
        let grids = pixels(original.to_vec(), &settings, Stages::Skipped)
            .unwrap()
            .outputs;
        let file = |name: &str| Ok(grids.iter().find(|(n, _)| n == name).unwrap().1.clone());
        let run = |keep, allowed| curves_within(&settings, file, keep, false, allowed);
        let refusal = |keep, allowed| run(keep, allowed).unwrap_err().to_string();
        let whole = run(Stages::Kept, fit::Allowance::unlimited()).unwrap();
        // what the run spends: its fit, its points, its path data (the paper's is not fitted) and its stage text
        let trace: serde_json::Value = serde_json::from_str(&whole.trace).unwrap();
        let layers = trace["layers"].as_array().unwrap();
        let spent = fit::Allowance {
            visits: whole
                .effort
                .iter()
                .map(|(_, e)| e.work.skeleton + e.work.fit)
                .sum(),
            points: whole.effort.iter().map(|(_, e)| e.points).sum(),
            trace_bytes: layers[1..]
                .iter()
                .map(|l| l["d"].as_str().unwrap().len() as u64)
                .sum(),
            stage_bytes: whole.stages.iter().map(|(_, t)| t.len() as u64).sum(),
            // with the stages every loop is fitted, so the longest fitted is the longest found
            loop_points: whole
                .effort
                .iter()
                .map(|(_, e)| e.longest as u64)
                .max()
                .unwrap(),
        };
        assert!(
            spent.visits > 0 && spent.points > 0 && spent.trace_bytes > 0 && spent.stage_bytes > 0
        );
        // exactly what the run needs is enough, and it changes nothing
        let exact = run(Stages::Kept, spent).unwrap();
        assert_eq!(
            (exact.trace, exact.stages),
            (whole.trace.clone(), whole.stages)
        );
        // a unit less of each is refused, naming the limit
        let less = [
            (
                fit::Allowance {
                    visits: spent.visits - 1,
                    ..spent
                },
                "visit more than {} points",
                spent.visits - 1,
            ),
            (
                fit::Allowance {
                    points: spent.points - 1,
                    ..spent
                },
                "hold more than {} points",
                spent.points - 1,
            ),
            (
                fit::Allowance {
                    trace_bytes: spent.trace_bytes - 1,
                    ..spent
                },
                "write more than {} bytes of path data",
                spent.trace_bytes - 1,
            ),
            (
                fit::Allowance {
                    stage_bytes: spent.stage_bytes - 1,
                    ..spent
                },
                "write more than {} bytes of stages",
                spent.stage_bytes - 1,
            ),
            (
                fit::Allowance {
                    loop_points: spent.loop_points - 1,
                    ..spent
                },
                "find a loop of more than {} points",
                spent.loop_points - 1,
            ),
        ];
        for (n, (allowed, what, most)) in less.into_iter().enumerate() {
            let said = refusal(Stages::Kept, allowed);
            let what = what.replace("{}", &most.to_string());
            // only the visits and the points count the loops the trace leaves out
            let every = if n < 2 {
                ", with --stages counting every loop"
            } else {
                ""
            };
            assert!(
                said.starts_with("work: tracing ")
                    && said.ends_with(&format!(" would {what}, the most a run may{every}")),
                "{said}"
            );
        }
        // without the stages, the path data is all that is written
        let plain = run(
            Stages::Skipped,
            fit::Allowance {
                stage_bytes: 0,
                ..spent
            },
        )
        .unwrap();
        assert_eq!(plain.trace, whole.trace);
        // the first layer is refused when nothing at all is allowed, and the stages are named
        let nothing = fit::Allowance {
            visits: 0,
            points: 0,
            trace_bytes: 0,
            stage_bytes: 0,
            loop_points: u64::MAX,
        };
        assert_eq!(
            refusal(
                Stages::Kept,
                fit::Allowance {
                    stage_bytes: u64::MAX,
                    ..nothing
                }
            ),
            "work: tracing night would hold more than 0 points, the most a run may, with --stages counting every loop"
        );
        assert_eq!(
            refusal(Stages::Kept, nothing),
            "work: tracing night would write more than 0 bytes of stages, the most a run may"
        );
        assert_eq!(
            refusal(
                Stages::Skipped,
                fit::Allowance {
                    loop_points: 0,
                    ..nothing
                }
            ),
            "work: tracing night would find a loop of more than 0 points, the most a run may"
        );
    }

    #[test]
    fn settings_that_cant_trace_are_refused_before_the_original_is_decoded() {
        let settings = settings::parse(UNTRACED).unwrap();
        assert_eq!(
            trace(b"no picture".to_vec(), &settings)
                .unwrap_err()
                .to_string(),
            "settings: curves and names are needed to trace"
        );
    }
}
