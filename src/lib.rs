//! kento traces a scanned artwork into flat vector shapes, and gives the same bytes on every machine.
//!
//! It takes the settings, JSON that names the inks, the sizes to work at and how closely to trace, and the bytes of
//! a JPEG or PNG original. [`trace()`] gives the [`Trace`]: a layer for each ink, each layer an SVG path filled
//! even-odd, which [`Trace::to_json`] writes as one line of JSON. [`svg::svg`] writes a trace as an SVG document.
//! The repository's `schema/settings.schema.json` and `schema/trace.schema.json` define both forms of JSON.
//! [`starter()`] writes settings for an original, to begin from.
//!
//! ```no_run
//! let settings = kento::settings::parse(&std::fs::read_to_string("settings.json")?)?;
//! let trace = kento::trace(std::fs::read("original.jpg")?, &settings)?;
//! std::fs::write("trace.svg", kento::svg::svg(&trace))?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Two stages
//!
//! [`trace()`] runs two stages, which the `kento` command line can also run one at a time:
//!
//! - [`pixels`] decodes the original ([`decode`]), rectifies it, and sorts it into the ink grid, and the line and
//!   the spray if the settings ask for them.
//! - [`curves_from`] traces those [`Grids`]: it finds each layer's loops, fits cubics to them, and gives the
//!   layers as a [`Trace`]. [`curves`] traces them from the files `kento pixels` writes.
//!
//! Beside them are the measures that guide a choice of settings: [`picture`], the original rectified and resized
//! to any size, the reference a trace is measured against; [`score()`], how far a trace is from it; [`survey()`],
//! a first palette; and [`measure()`], what kind of picture an original is. [`starter()`] makes settings to
//! begin from: the frame from the original's size and the inks from a survey of it.
//!
//! # What is checked
//!
//! kento trusts nothing a caller passes: it refuses bad input with an [`Error`], whose variant says what was
//! wrong, and doesn't panic on it. Every function here that takes settings checks them first with
//! [`settings::check`], so settings changed after [`settings::parse`] are held to the same rules; only
//! [`traceable`], [`sortable`] and [`focus_boxes`], which read a part of them out, don't. An original, a grid and a
//! trace's JSON are each checked before they are used, and a run that would take too much work is refused with
//! [`Error::Work`], at the same place on every machine. Each function's `Errors` section lists its refusals.
//!
//! The examples in these pages read a picture from the repository's `tests/fixtures/`, and its `examples/` holds
//! three longer ones: `trace`, `score` and `survey`.
//!
//! # The same bytes everywhere
//!
//! Every image operation after decoding is kento's own code: integer arithmetic per pixel, and floats only where
//! IEEE 754 fixes the result, with `libm` in place of the platform's maths, in the same order on every machine.
//! JPEGs are decoded by `kento-jpeg`, kento's own crate. It isn't pinned to one version: it is written to give
//! libjpeg-turbo 3.2.2's pixels, and a version that gave others would have a bug. The crates that decide a PNG's
//! pixels and the floats, `image` and `libm`, are each pinned to one version, so a build outside kento's lockfile
//! computes with the versions its hashes were checked against; `cargo install kento --locked` holds every other
//! dependency too, `kento-jpeg` among them. The pins mean a project that needs a newer version of either can't add
//! kento until a kento release moves it. The promise holds within one release of kento: a later release may trace the
//! same original differently.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(clippy::missing_errors_doc, clippy::missing_panics_doc)]

pub(crate) mod blocks;
pub mod decode;
pub mod draw;
pub mod error;
pub(crate) mod fit;
pub(crate) mod key;
pub(crate) mod loops;
pub mod measure;
pub mod netpbm;
pub(crate) mod path;
pub mod raster;
pub(crate) mod rectify;
pub(crate) mod resize;
pub mod score;
pub mod settings;
pub mod starter;
pub mod survey;
pub mod svg;
pub mod trace;
pub(crate) mod window;

pub use error::Error;
pub use raster::{Grey, Rgb};
pub use settings::Settings;
pub use trace::Trace;

/// The README's example, compiled with the doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

/// One file the pixel stage writes: its name and its bytes.
pub type File = (String, Vec<u8>);

/// The grids the pixel stage makes and the curve stage traces.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Grids {
    /// Each block's ink, as its place in the settings' `inks`, at the size of `blocks`: `blocks.pgm`.
    pub blocks: Grey,
    /// The line, 1 where it is and 0 elsewhere, at the size of `key`, if the settings ask for one: `line.pgm`.
    pub line: Option<Grey>,
    /// The spray, as the line is: `spray.pgm`.
    pub spray: Option<Grey>,
}

impl Grids {
    /// The ink grid alone; set `line` and `spray` to add them.
    pub fn new(blocks: Grey) -> Grids {
        Grids {
            blocks,
            line: None,
            spray: None,
        }
    }
}

/// What the pixel stage made of one original.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Pixels {
    /// The grids, which [`curves_from`] traces: read through `grids` and `into_grids`, so `files` writes only what
    /// the pixel stage made.
    grids: Grids,
    /// Every intermediate picture, numbered in the order they are made, for comparing two machines' output. Empty
    /// when the stages were skipped.
    pub stages: Vec<File>,
    /// The last ink's place, the largest value `blocks.pgm` gives.
    last: u8,
}

impl Pixels {
    /// The grids, which [`curves_from`] traces.
    pub fn grids(&self) -> &Grids {
        &self.grids
    }

    /// The grids, taken.
    pub fn into_grids(self) -> Grids {
        self.grids
    }

    /// The grids as the files `kento pixels` writes, binary PGMs: `blocks.pgm`, its largest value the last ink's
    /// place, then `line.pgm` and `spray.pgm`, whose largest value is 1, when they were made.
    pub fn files(&self) -> Vec<File> {
        let Grids {
            blocks,
            line,
            spray,
        } = &self.grids;
        let mut files = vec![("blocks.pgm".to_string(), netpbm::pgm_of(blocks, self.last))];
        for (name, mask) in [("line.pgm", line), ("spray.pgm", spray)] {
            files.extend(
                mask.as_ref()
                    .map(|m| (name.to_string(), netpbm::pgm_of(m, 1))),
            );
        }
        files
    }
}

/// What the curve stage made of the grids.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Curved {
    /// The trace.
    pub trace: Trace,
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
    /// Keep what each step made, as `--stages` writes it.
    Kept,
    /// Make only the stage's outputs.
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
///
/// # Errors
///
/// `Error::Settings` if the settings fail [`settings::check`] or have no inks or no `blocks`; `Error::Decode` if the
/// original can't be decoded or is over its limits ([`decode::decode`]). `Error::Settings` too if `rectify.region`
/// isn't inside the original, which is known only once it is decoded.
///
/// # Examples
///
/// ```
/// use kento::Stages;
///
/// let original = std::fs::read("tests/fixtures/discs.png")?;
/// let settings = kento::settings::parse(&kento::starter(&original, 3)?)?;
/// let made = kento::pixels(original, &settings, Stages::Skipped)?;
///
/// // each pixel of the ink grid is an ink, as its place in the settings' `inks`
/// let blocks = &made.grids().blocks;
/// assert_eq!([blocks.width(), blocks.height()], [200, 150]);
/// assert!(blocks.data().iter().all(|&ink| ink < 3));
/// // these settings ask for no line
/// assert!(made.grids().line.is_none());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn pixels(original: Vec<u8>, settings: &Settings, keep: Stages) -> Result<Pixels, Error> {
    settings::check(settings)?;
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
        stages.extend(keep.file("5-mapped.pgm", || netpbm::pgm_of(&made.mapped, most)));
        stages.extend(keep.file("6-mode.pgm", || netpbm::pgm_of(&made.moded, most)));
        if let Some((mapped, moded)) = &made.free {
            stages.extend(keep.file("5-free-mapped.pgm", || netpbm::pgm_of(mapped, most)));
            stages.extend(keep.file("6-free-mode.pgm", || netpbm::pgm_of(moded, most)));
        }
        made.grid
    };
    let mut grids = Grids::new(grid);
    // The line and the spray, found in the key's grey: the spray is kept over the final ink grid.
    if let Some(grey) = key_grey {
        let found = key::found(grey, settings, &grids.blocks, keep);
        (grids.line, grids.spray) = (found.line, found.spray);
        stages.extend(found.stages);
    }
    Ok(Pixels {
        grids,
        stages,
        last: most,
    })
}

/// The grid `read`, named `name`, refused unless it is `width` × `height` with no pixel over `most`.
fn grid(
    name: &str,
    read: Grey,
    [width, height]: [u32; 2],
    most: u8,
    holds: &str,
) -> Result<Grey, Error> {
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
/// `timed` says whether to time the fit, for `Curved::effort`. A run that would pass a work limit, all its layers
/// together, is refused with `Error::Work` before it does: the points it visits fitting ([`trace::MOST_VISITS`]),
/// the points it holds and the corners of one loop ([`trace::MOST_POINTS`]), and the bytes of path data
/// ([`trace::MOST_TRACE_BYTES`]) and of stage text ([`trace::MOST_STAGE_BYTES`]) it writes.
///
/// # Errors
///
/// `Error::Settings` if the settings fail [`settings::check`] or lack `curves`, `names`, inks or `blocks`;
/// `Error::Grid` if a grid can't be read or isn't the one the settings describe, or what `file` returns; `Error::Work`
/// if the run would pass a work limit.
///
/// # Examples
///
/// ```
/// use kento::{Error, Stages};
///
/// let original = std::fs::read("tests/fixtures/discs.png")?;
/// let settings = kento::settings::parse(&kento::starter(&original, 3)?)?;
/// let files = kento::pixels(original, &settings, Stages::Skipped)?.files();
/// let file = |name: &str| match files.iter().find(|(n, _)| n == name) {
///     Some((_, bytes)) => Ok(bytes.clone()),
///     None => Err(Error::Grid(format!("{name}: there is no such grid"))),
/// };
///
/// let curved = kento::curves(&settings, file, Stages::Skipped, false)?;
/// assert_eq!(curved.trace.layers().len(), 3);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn curves(
    settings: &Settings,
    file: impl FnMut(&str) -> Result<Vec<u8>, Error>,
    keep: Stages,
    timed: bool,
) -> Result<Curved, Error> {
    settings::check(settings)?;
    curves_within(
        settings,
        from_files(file),
        keep,
        timed,
        fit::Allowance::run(),
    )
}

/// The curve stage on the grids given, as [`curves`] traces the grids its files hold: each is checked as `curves`
/// checks it, and the same grids give the same trace. A grid the settings don't trace is left unread.
///
/// # Errors
///
/// `Error::Settings` if the settings fail [`settings::check`] or lack `curves`, `names`, inks or `blocks`;
/// `Error::Grid` if a grid the settings trace isn't given, or isn't the one the settings describe; `Error::Work`
/// if the run would pass a work limit.
///
/// # Examples
///
/// ```
/// use kento::{Error, Grey, Grids, Stages};
///
/// let original = std::fs::read("tests/fixtures/discs.png")?;
/// let settings = kento::settings::parse(&kento::starter(&original, 3)?)?;
/// let grids = kento::pixels(original, &settings, Stages::Skipped)?.into_grids();
/// let curved = kento::curves_from(&settings, grids, Stages::Skipped, false)?;
/// assert_eq!(curved.trace.layers().len(), 3);
///
/// // a grid of another size than the settings' `blocks` is refused
/// let small = Grids::new(Grey::new(2, 1, vec![0, 1])?);
/// let refused = kento::curves_from(&settings, small, Stages::Skipped, false);
/// assert!(matches!(refused, Err(Error::Grid(_))));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn curves_from(
    settings: &Settings,
    grids: Grids,
    keep: Stages,
    timed: bool,
) -> Result<Curved, Error> {
    settings::check(settings)?;
    curves_within(
        settings,
        from_grids(grids),
        keep,
        timed,
        fit::Allowance::run(),
    )
}

/// Each grid the curve stage asks for, by its file's name, read from the bytes `file` gives, and named by the file
/// in a refusal.
fn from_files(
    mut file: impl FnMut(&str) -> Result<Vec<u8>, Error>,
) -> impl FnMut(&str) -> Result<(Grey, String), Error> {
    move |name| Ok((netpbm::read_pgm(name, file(name)?)?.0, name.to_string()))
}

/// Each grid the curve stage asks for, by its file's name, moved out of `grids`, and named by its field in a
/// refusal.
fn from_grids(grids: Grids) -> impl FnMut(&str) -> Result<(Grey, String), Error> {
    let (mut blocks, mut line, mut spray) = (Some(grids.blocks), grids.line, grids.spray);
    move |name| {
        let (grid, field) = match name {
            "blocks.pgm" => (blocks.take(), "grids.blocks"),
            "line.pgm" => (line.take(), "grids.line"),
            _ => (spray.take(), "grids.spray"),
        };
        let grid = grid.ok_or_else(|| {
            Error::Grid(format!(
                "{field}: none was given, and the settings trace it"
            ))
        })?;
        Ok((grid, field.to_string()))
    }
}

/// `curves` within `allowed`, which the tests make small.
fn curves_within(
    settings: &Settings,
    file: impl FnMut(&str) -> Result<(Grey, String), Error>,
    keep: Stages,
    timed: bool,
    allowed: fit::Allowance,
) -> Result<Curved, Error> {
    let mut left = allowed;
    let (curves, names) = traceable(settings)?;
    sortable(settings)?;
    let frame = Frame::of(settings, curves);
    let mut layers = vec![frame.paper(settings, names)];
    let mut stages = Vec::new();
    let mut effort = Vec::new();
    each_layer(settings, curves, names, file, |layer, grid| {
        let size = [grid.width, grid.height];
        let how = frame.tracing(
            settings,
            curves,
            size,
            layer.source,
            curves.coarseness,
            timed,
        );
        let made = trace::traced(grid, layer.level, &how, keep == Stages::Kept, &mut left)
            .map_err(|over| refusal(&layer.name, over, &allowed, keep))?;
        stages.extend(stage_files(layers.len(), &layer.name, made.stages));
        effort.push((layer.name.clone(), made.effort));
        layers.push(trace::Layer {
            name: layer.name.clone(),
            fill: layer.fill.clone(),
            d: made.d,
        });
        Ok(())
    })?;
    Ok(Curved {
        trace: frame.trace(layers),
        stages,
        effort,
    })
}

/// The coarsest a search tries, times the settings' own coarseness, as comic-spec's `within` has it.
pub const COARSEST: f64 = 8.0;

/// The finest a search may try, times the settings' own coarseness: far below comic-spec's finest, a quarter. Above
/// it no product of two tries underflows, so each mean is at least the finest.
pub const FINEST: f64 = 1.0 / settings::MOST_COARSENESS;

/// How many times a search halves the range between the finest and the coarsest, as comic-spec's `within` does.
pub const HALVINGS: usize = 7;

/// What a search found: the finest trace within its budget, and how many times coarser than the settings it is.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Searched {
    /// The trace.
    pub trace: Trace,
    /// The coarseness it was traced at, over the settings' own `curves.coarseness`.
    pub by: f64,
}

/// The curve stage made as many times coarser as it must be to weigh at most `budget` bytes: comic-spec's `within`,
/// which returns the same trace and the same `by`. From `finest` times the settings' coarseness to `COARSEST` times
/// it, it tries the coarsest, refused with `Error::Budget` if that is over the budget, then the finest, kept if
/// it fits, then halves the range `HALVINGS` times by the geometric mean, keeping the finest that fits.
///
/// The grids are read once, as `curves` reads them, and each layer's loops found once, at the finest coarseness
/// the search can try; each try then fits them at its own. Each try is charged to a run's allowance of its own, as a
/// lone `curves` run at its coarseness would be, and is refused with `Error::Work` where that run would be. Finding
/// the loops is charged to a run's allowance too: the loop cap, the points the finest try holds and the visits
/// of its skeletons, so the loops kept between tries hold no more points than one run may.
///
/// # Errors
///
/// `Error::Settings` if the settings fail [`settings::check`] or lack `curves`, `names`, inks or `blocks`;
/// `Error::Budget` if `finest` is outside `FINEST` to `COARSEST`, or even the coarsest trace is over `budget`;
/// `Error::Grid` and `Error::Work` as [`curves`] gives them.
///
/// # Examples
///
/// ```
/// use kento::{Error, Stages};
///
/// let original = std::fs::read("tests/fixtures/discs.png")?;
/// let settings = kento::settings::parse(&kento::starter(&original, 3)?)?;
/// let files = kento::pixels(original, &settings, Stages::Skipped)?.files();
/// let file = |name: &str| match files.iter().find(|(n, _)| n == name) {
///     Some((_, bytes)) => Ok(bytes.clone()),
///     None => Err(Error::Grid(format!("{name}: there is no such grid"))),
/// };
///
/// let whole = kento::curves(&settings, file, Stages::Skipped, false)?.trace.to_json();
/// let budget = whole.len() as u64 * 3 / 4;
/// let found = kento::search(&settings, file, budget, 1.0)?;
/// assert!(found.trace.to_json().len() as u64 <= budget);
/// assert!(found.by > 1.0);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn search(
    settings: &Settings,
    file: impl FnMut(&str) -> Result<Vec<u8>, Error>,
    budget: u64,
    finest: f64,
) -> Result<Searched, Error> {
    settings::check(settings)?;
    search_within(
        settings,
        from_files(file),
        budget,
        finest,
        fit::Allowance::run(),
    )
}

/// `search` with each try, and finding the loops, within `allowed`, which the tests make small.
fn search_within(
    settings: &Settings,
    file: impl FnMut(&str) -> Result<(Grey, String), Error>,
    budget: u64,
    finest: f64,
    allowed: fit::Allowance,
) -> Result<Searched, Error> {
    let kept = Kept::find(settings, file, finest, allowed)?;
    let weight =
        |layers: &[trace::Layer]| trace::document_len(kept.frame.width, kept.frame.height, layers);
    let (mut lo, mut hi) = (finest, COARSEST);
    let mut best = kept.tried(hi, allowed)?;
    if weight(&best) > budget {
        let coarsest = weight(&best);
        return Err(Error::Budget {
            why: format!(
                "the coarsest trace, {COARSEST} times as coarse, is {coarsest} bytes, over the budget of {budget}"
            ),
            over: Some(error::Over { coarsest, budget }),
        });
    }
    let first = kept.tried(lo, allowed)?;
    if weight(&first) <= budget {
        return Ok(Searched {
            trace: kept.document(first),
            by: lo,
        });
    }
    drop(first);
    let mut by = hi;
    for _ in 0..HALVINGS {
        // correctly rounded on every platform, as Python's `math.sqrt` is
        let mid = (lo * hi).sqrt();
        let tried = kept.tried(mid, allowed)?;
        if weight(&tried) <= budget {
            (best, by, hi) = (tried, mid, mid);
        } else {
            lo = mid;
        }
    }
    Ok(Searched {
        trace: kept.document(best),
        by,
    })
}

/// Each layer's loops, found once for a search's tries.
struct Kept<'a> {
    settings: &'a Settings,
    curves: &'a settings::Curves,
    names: &'a [String],
    frame: Frame,
    /// The finest coarseness a try may have: the one the loops were found at.
    floor: f64,
    /// Each layer over the paper, with its grid's size and its loops.
    layers: Vec<(Layered<'a>, [u32; 2], Vec<trace::Found>)>,
}

impl<'a> Kept<'a> {
    /// The loops of each layer the grids `file` gives, for tries from `finest` times the settings' coarseness to
    /// `COARSEST` times it, found within `allowed`.
    fn find(
        settings: &'a Settings,
        file: impl FnMut(&str) -> Result<(Grey, String), Error>,
        finest: f64,
        allowed: fit::Allowance,
    ) -> Result<Kept<'a>, Error> {
        let (curves, names) = traceable(settings)?;
        sortable(settings)?;
        if !(FINEST..=COARSEST).contains(&finest) {
            return Err(Error::Budget {
                why: format!(
                    "the finest coarseness tried is {finest}: it must be from {FINEST} to {COARSEST}"
                ),
                over: None,
            });
        }
        let frame = Frame::of(settings, curves);
        let floor = curves.coarseness * finest;
        let mut left = allowed;
        let mut layers = Vec::new();
        each_layer(settings, curves, names, file, |layer, grid| {
            let size = [grid.width, grid.height];
            let how = frame.tracing(settings, curves, size, layer.source, floor, false);
            let loops = trace::found(grid, layer.level, &how, &mut left)
                .map_err(|over| refusal(&layer.name, over, &allowed, Stages::Skipped))?;
            layers.push((layer, size, loops));
            Ok(())
        })?;
        Ok(Kept {
            settings,
            curves,
            names,
            frame,
            floor,
            layers,
        })
    }

    /// The layers of the try `by` times as coarse as the settings, the paper first, within `allowed`: those of
    /// `curves` at that coarseness, refused where it is. `by` must be from the `finest` the loops were found for to
    /// `COARSEST`.
    fn tried(&self, by: f64, allowed: fit::Allowance) -> Result<Vec<trace::Layer>, Error> {
        let coarseness = self.curves.coarseness * by;
        // `lo * hi` is at least `lo * lo`, which doesn't underflow as `lo` is at least `FINEST`, and the square root
        // of a square rounded is the number squared, so a search's every mean is at least its finest; scaling by
        // the settings' coarseness keeps the order
        assert!(
            coarseness >= self.floor,
            "a search tries nothing finer than its finest"
        );
        let mut left = allowed;
        let mut layers = vec![self.frame.paper(self.settings, self.names)];
        for (layer, size, loops) in &self.layers {
            let how = self.frame.tracing(
                self.settings,
                self.curves,
                *size,
                layer.source,
                coarseness,
                false,
            );
            let d = trace::refitted(loops, &how, &mut left)
                .map_err(|over| refusal(&layer.name, over, &allowed, Stages::Skipped))?;
            layers.push(trace::Layer {
                name: layer.name.clone(),
                fill: layer.fill.clone(),
                d,
            });
        }
        Ok(layers)
    }

    fn document(&self, layers: Vec<trace::Layer>) -> Trace {
        self.frame.trace(layers)
    }
}

/// A run's refusal, naming the layer it was tracing and the limit `over` it would have passed in `allowed`.
fn refusal(name: &str, over: fit::Over, allowed: &fit::Allowance, keep: Stages) -> Error {
    use error::Limit;
    let (what, most, limit) = match over {
        fit::Over::Visits => ("visit more than {} points", allowed.visits, Limit::Visits),
        fit::Over::Points => ("hold more than {} points", allowed.points, Limit::Points),
        fit::Over::Trace => (
            "write more than {} bytes of path data",
            allowed.trace_bytes,
            Limit::TraceBytes,
        ),
        fit::Over::Stages => (
            "write more than {} bytes of stages",
            allowed.stage_bytes,
            Limit::StageBytes,
        ),
        fit::Over::Loop => (
            "find a loop of more than {} points",
            allowed.loop_points,
            Limit::LoopPoints,
        ),
    };
    // the stages fit and hold every loop, the trace only those it keeps
    let every = if keep == Stages::Kept && matches!(over, fit::Over::Visits | fit::Over::Points) {
        ", with --stages counting every loop"
    } else {
        ""
    };
    let what = what.replace("{}", &most.to_string());
    Error::Work {
        why: format!("tracing {name} would {what}, the most a run may{every}"),
        layer: Some(name.to_string()),
        limit,
        most,
    }
}

/// The trace's frame: its width and height in its units, the settings' frame times the grid.
#[derive(Debug, Clone, Copy)]
struct Frame {
    width: u64,
    height: u64,
}

impl Frame {
    fn of(settings: &Settings, curves: &settings::Curves) -> Frame {
        let scale = u64::from(curves.grid);
        Frame {
            width: u64::from(settings.frame[0]) * scale,
            height: u64::from(settings.frame[1]) * scale,
        }
    }

    /// The trace of these layers, the paper first, in this frame.
    fn trace(self, layers: Vec<trace::Layer>) -> Trace {
        Trace {
            width: self.width,
            height: self.height,
            layers,
        }
    }

    /// The paper's layer: the first ink, over the whole frame.
    fn paper(self, settings: &Settings, names: &[String]) -> trace::Layer {
        trace::Layer {
            name: names[0].clone(),
            fill: settings.inks[0].hex(),
            d: trace::paper(self.width, self.height),
        }
    }

    /// How a layer traced from a grid `size` is traced at the coarseness `by`.
    fn tracing(
        self,
        settings: &Settings,
        curves: &settings::Curves,
        [width, height]: [u32; 2],
        source: Source,
        by: f64,
        timed: bool,
    ) -> trace::Tracing {
        let focus = curves.focus.as_ref();
        let detail = focus.map_or(1.0, |f| f.detail);
        let (tolerance, min_area, least) = match source {
            Source::Blocks => {
                let (tolerance, min_area) = coarsened(curves.tolerance, curves.min_area, by);
                (tolerance, min_area, None)
            }
            Source::Over(over) => {
                let (tolerance, min_area) = coarsened(over.tolerance, over.min_area, by);
                (tolerance, min_area, least_in_focus(over, min_area, detail))
            }
        };
        trace::Tracing {
            tolerance,
            min_area,
            boxes: focus.map_or_else(Vec::new, |f| {
                fit::in_grid(&f.boxes, [width, height], settings.frame)
            }),
            detail,
            least,
            // the frame times the grid is far below 2^53, so it is exact as a float
            scale: [
                self.width as f64 / f64::from(width),
                self.height as f64 / f64::from(height),
            ],
            decimals: curves.decimals,
            timed,
        }
    }
}

/// What a layer's sizes come from: the inks' or a mask's own.
#[derive(Debug, Clone, Copy)]
enum Source<'a> {
    Blocks,
    Over(&'a settings::Over),
}

/// One layer over the paper: its name, its fill, what its sizes come from, and the level its grid is traced at.
#[derive(Debug, Clone)]
struct Layered<'a> {
    name: String,
    fill: String,
    source: Source<'a>,
    level: u8,
}

/// Each layer over the paper, from the bottom up, handed to `layer` with the grid it is traced from: each ink's
/// over `blocks.pgm`, then the line's over `line.pgm` and the spray's over `spray.pgm` if `curves` traces them.
/// Each grid is asked of `file` once, when its first layer needs it, checked, and dropped once its layers are done,
/// so no two are held together.
fn each_layer<'a>(
    settings: &'a Settings,
    curves: &'a settings::Curves,
    names: &[String],
    mut file: impl FnMut(&str) -> Result<(Grey, String), Error>,
    mut layer: impl FnMut(Layered<'a>, &Grey) -> Result<(), Error>,
) -> Result<(), Error> {
    // `curves` and `search` have asked for it before the paper's ink is read
    let b = sortable(settings)?;
    let last = (settings.inks.len() - 1) as u8;
    {
        let (read, name) = file("blocks.pgm")?;
        let blocks = grid(
            &name,
            read,
            [b.width, b.height],
            last,
            &format!("the last of the {} inks is {last}", settings.inks.len()),
        )?;
        // each ink's layer covers every later ink, so no gap opens between two fitted edges
        for level in 1..=last {
            let ink = usize::from(level);
            let this = Layered {
                name: names[ink].clone(),
                fill: settings.inks[ink].hex(),
                source: Source::Blocks,
                level,
            };
            layer(this, &blocks)?;
        }
    }
    for (name, mask_name, over) in [
        ("line", "line.pgm", &curves.line),
        ("spray", "spray.pgm", &curves.spray),
    ] {
        let Some(over) = over else {
            continue;
        };
        // `settings::check` refuses a line or a spray without a key
        let key = settings.key.as_ref().expect("a line or a spray has a key");
        let (read, named) = file(mask_name)?;
        let mask = grid(&named, read, [key.width, key.height], 1, "a mask is 0 or 1")?;
        let this = Layered {
            name: name.to_string(),
            fill: over.fill.hex(),
            source: Source::Over(over),
            level: 1,
        };
        layer(this, &mask)?;
    }
    Ok(())
}

/// A tolerance and an area at the coarseness `by`: `tolerance * by` and `min_area * by * by`, in comic-spec's
/// order, so each is the double its `sizes` gives. At 1 both are as given.
pub(crate) fn coarsened(tolerance: f64, min_area: f64, by: f64) -> (f64, f64) {
    (tolerance * by, min_area * by * by)
}

/// The area a patch of a line or a spray in a focus `detail` times finer is kept from, `min_area` being its area
/// at this coarseness: its `least` as given; or `min_area` over `detail` squared, or its `speck` if that is
/// larger, as comic-spec's `layers` takes the larger, the first of equals; or, with neither, None, which
/// `trace::traced` takes as `min_area` over `detail` squared.
fn least_in_focus(over: &settings::Over, min_area: f64, detail: f64) -> Option<f64> {
    match over.speck {
        Some(speck) => {
            let scaled = min_area / (detail * detail);
            Some(if speck > scaled { speck } else { scaled })
        }
        None => over.least,
    }
}

/// The settings' `curves` and `names`, which tracing needs, or an `Error` if either is missing.
///
/// # Errors
///
/// `Error::Settings` if the settings have no `curves` or no `names`.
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
///
/// # Errors
///
/// `Error::Settings` if the settings have no inks or no `blocks`.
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
///
/// # Errors
///
/// `Error::Settings` if the settings fail [`settings::check`]; `Error::Asked` if the size has no area or is over its
/// bounds.
///
/// # Examples
///
/// ```
/// use kento::Error;
///
/// let original = std::fs::read("tests/fixtures/discs.png")?;
/// let settings = kento::settings::parse(&kento::starter(&original, 3)?)?;
/// assert_eq!(kento::picture_size(&settings, None)?, [200, 150]); // the frame's
/// assert_eq!(kento::picture_size(&settings, Some([80, 60]))?, [80, 60]);
/// assert!(matches!(kento::picture_size(&settings, Some([0, 60])), Err(Error::Asked(_))));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn picture_size(settings: &Settings, size: Option<[u32; 2]>) -> Result<[u32; 2], Error> {
    settings::check(settings)?;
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
///
/// # Errors
///
/// `Error::Settings` if the settings fail [`settings::check`]; `Error::Asked` if the size has no area or is over its
/// bounds; `Error::Decode` if the original can't be decoded or is over its limits. `Error::Settings` too if
/// `rectify.region` isn't inside the original, which is known only once it is decoded.
///
/// # Examples
///
/// ```
/// let original = std::fs::read("tests/fixtures/discs.png")?;
/// let settings = kento::settings::parse(&kento::starter(&original, 3)?)?;
/// let picture = kento::picture(original, &settings, Some([80, 60]))?;
/// assert_eq!([picture.width(), picture.height()], [80, 60]);
/// let ppm = kento::netpbm::ppm(&picture); // as `kento rectify` writes it
/// assert!(ppm.starts_with(b"P6"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn picture(
    original: Vec<u8>,
    settings: &Settings,
    size: Option<[u32; 2]>,
) -> Result<Rgb, Error> {
    settings::check(settings)?;
    let [width, height] = picture_size(settings, size)?;
    let decoded = decode::decode(&original)?;
    drop(original);
    let flat = rectify::rectified(decoded, &settings.rectify)?;
    Ok(resize::resized(&flat, width, height))
}

/// The settings' focus boxes, in the frame, or none.
pub fn focus_boxes(settings: &Settings) -> &[[f64; 4]] {
    settings
        .curves
        .as_ref()
        .and_then(|c| c.focus.as_ref())
        .map_or(&[], |f| &f.boxes)
}

/// A trace drawn to be scored (`traced`), before the original is read.
#[derive(Debug, Clone)]
pub struct Traced {
    drawn: raster::Rgb,
    line: Option<score::Line>,
}

impl Traced {
    /// The frame's size, refused unless the drawing is that size and the focus boxes are within bounds there: a
    /// trace drawn for one frame, then scored with settings of another, is refused rather than compared.
    fn fits(&self, settings: &Settings) -> Result<[u32; 2], Error> {
        let frame = picture_size(settings, None)?;
        score::focus_checked(focus_boxes(settings), frame)?;
        if [self.drawn.width, self.drawn.height] != frame {
            return Err(Error::Asked(format!(
                "the trace was drawn at {} × {}: it must be the frame's size, {} × {}",
                self.drawn.width, self.drawn.height, frame[0], frame[1]
            )));
        }
        Ok(frame)
    }
}

/// The first half of a trace's score: the trace drawn at the frame's size, and with `line`, the original's line as a
/// mask of 0 and 1, the trace's `line` layer drawn at its size and the two compared. It needs no original, so a
/// trace that can't be drawn is refused before one is read.
///
/// # Errors
///
/// `Error::Settings` if the settings fail [`settings::check`], or their focus boxes cover too much
/// ([`score::focus_checked`]); `Error::Asked` if the frame or the line's size is over its bounds; `Error::Trace` if the
/// trace can't be read or isn't in form; `Error::Work` if drawing it would pass [`draw::MOST_DRAW_STEPS`].
///
/// # Examples
///
/// ```
/// use kento::Error;
///
/// let original = std::fs::read("tests/fixtures/discs.png")?;
/// let settings = kento::settings::parse(&kento::starter(&original, 3)?)?;
/// let trace = kento::trace(original.clone(), &settings)?.to_json();
/// let traced = kento::traced(&settings, trace.as_bytes(), None)?;
/// let scores = kento::score(original, &settings, traced)?;
/// assert!(scores.line.is_none()); // no line was given to compare
///
/// // a trace is read as untrusted
/// let refused = kento::traced(&settings, b"not a trace", None);
/// assert!(matches!(refused, Err(Error::Trace { .. })));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn traced(
    settings: &Settings,
    trace: &[u8],
    line: Option<&raster::Grey>,
) -> Result<Traced, Error> {
    settings::check(settings)?;
    let frame = picture_size(settings, None)?;
    score::focus_checked(focus_boxes(settings), frame)?;
    if let Some(there) = line {
        draw::size_checked("the line's size", [there.width, there.height])?;
    }
    let drawn = match draw::drawn_json(trace, Some(frame), None)? {
        draw::Picture::Colour(drawn) => drawn,
        draw::Picture::Mask(_) => unreachable!("a trace without a mask is drawn in colour"),
    };
    let line = match line {
        Some(there) => {
            let size = [there.width, there.height];
            let traced = match draw::drawn_layer(trace, size, settings::OVERS[0])? {
                // a pixel is the line's where the layer covers at least half of it
                Some(coverage) => {
                    let bits = coverage.data.iter().map(|&c| u8::from(c >= 128)).collect();
                    raster::Grey::of(size[0], size[1], bits)
                }
                None => raster::Grey::of(size[0], size[1], vec![0; there.data.len()]),
            };
            Some(score::line(there, &traced))
        }
        None => None,
    };
    Ok(Traced { drawn, line })
}

/// A tracer's rendered output, made ready to score against the original as `traced` makes a trace: a PNG or JPEG
/// file, decoded as an original is, its limits included, and refused if any pixel isn't opaque or unless it is the
/// frame's size. It has no line layer, so it has no line score. It needs no original, so a picture that can't be
/// scored is refused before one is read.
///
/// # Errors
///
/// `Error::Settings` if the settings fail [`settings::check`], or their focus boxes cover too much; `Error::Asked` if
/// the frame is over its bounds; `Error::Picture` if the picture can't be decoded, isn't opaque or isn't the frame's
/// size.
///
/// # Examples
///
/// ```
/// let original = std::fs::read("tests/fixtures/discs.png")?;
/// let settings = kento::settings::parse(&kento::starter(&original, 3)?)?;
/// // the original itself stands in for a tracer's output here, so nothing differs
/// let traced = kento::traced_picture(&settings, &original)?;
/// let scores = kento::score(original, &settings, traced)?;
/// assert_eq!(scores.colour, 0.0);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn traced_picture(settings: &Settings, picture: &[u8]) -> Result<Traced, Error> {
    settings::check(settings)?;
    let frame = picture_size(settings, None)?;
    score::focus_checked(focus_boxes(settings), frame)?;
    let drawn = decode::decode_opaque(picture).map_err(|e| match e {
        Error::Decode(why) => Error::Picture(why),
        other => other,
    })?;
    if [drawn.width, drawn.height] != frame {
        return Err(Error::Picture(format!(
            "it is {} × {}: it must be the frame's size, {} × {}",
            drawn.width, drawn.height, frame[0], frame[1]
        )));
    }
    Ok(Traced { drawn, line: None })
}

/// A trace scored against the original it was traced from (`score::Scores`): the trace `traced` drew against the
/// original rectified at the frame's size, as `picture` makes it. The bytes of the original are taken.
///
/// # Errors
///
/// `Error::Settings` if the settings fail [`settings::check`], or their focus boxes cover too much; `Error::Asked`
/// if the frame is over its bounds, or `traced` was drawn at another size; `Error::Decode` if the original can't be
/// decoded or is over its limits. `Error::Settings` too if `rectify.region` isn't inside the original, which is
/// known only once it is decoded.
///
/// # Examples
///
/// ```
/// let original = std::fs::read("tests/fixtures/discs.png")?;
/// let settings = kento::settings::parse(&kento::starter(&original, 3)?)?;
/// let trace = kento::trace(original.clone(), &settings)?.to_json();
/// let traced = kento::traced(&settings, trace.as_bytes(), None)?;
/// let scores = kento::score(original, &settings, traced)?;
/// // 0 is no difference
/// println!("colour {}, structure {}", scores.colour, scores.structure);
/// assert!(scores.colour > 0.0);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn score(
    original: Vec<u8>,
    settings: &Settings,
    traced: Traced,
) -> Result<score::Scores, Error> {
    settings::check(settings)?;
    let reference = reference(original, settings, &traced)?;
    scored_against(&reference, settings, traced)
}

/// The trace scored as `score` scores it, and where it differs from the reference, the picture `kento score --diff`
/// writes: black where they are the same, and lighter as the colours grow apart, white from
/// [`score::DIFFERENCE_AT`] on.
///
/// # Errors
///
/// As [`score()`].
///
/// # Examples
///
/// ```
/// let original = std::fs::read("tests/fixtures/discs.png")?;
/// let settings = kento::settings::parse(&kento::starter(&original, 3)?)?;
/// let trace = kento::trace(original.clone(), &settings)?.to_json();
/// let traced = kento::traced(&settings, trace.as_bytes(), None)?;
/// let (scores, difference) = kento::score_and_difference(original, &settings, traced)?;
/// assert!(scores.colour > 0.0);
/// assert_eq!([difference.width(), difference.height()], settings.frame);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn score_and_difference(
    original: Vec<u8>,
    settings: &Settings,
    traced: Traced,
) -> Result<(score::Scores, raster::Grey), Error> {
    settings::check(settings)?;
    let reference = reference(original, settings, &traced)?;
    let difference = score::difference(&reference, &traced.drawn);
    Ok((scored_against(&reference, settings, traced)?, difference))
}

/// A trace scored as `score` scores it, against a reference already made: the original rectified at the frame's
/// size, as `picture(original, settings, None)` makes it. Several traces of one original are scored against one
/// reference this way, the original decoded and rectified once. A reference of any other size is refused.
///
/// # Errors
///
/// `Error::Settings` if the settings fail [`settings::check`], or their focus boxes cover too much; `Error::Asked` if
/// the frame is over its bounds, or the reference or `traced` isn't the frame's size.
///
/// # Examples
///
/// ```
/// let original = std::fs::read("tests/fixtures/discs.png")?;
/// let mut settings = kento::settings::parse(&kento::starter(&original, 3)?)?;
/// let reference = kento::picture(original.clone(), &settings, None)?;
/// for tolerance in [1.0, 4.0] {
///     if let Some(curves) = &mut settings.curves {
///         curves.tolerance = tolerance;
///     }
///     let trace = kento::trace(original.clone(), &settings)?.to_json();
///     let traced = kento::traced(&settings, trace.as_bytes(), None)?;
///     let scores = kento::scored_against(&reference, &settings, traced)?;
///     println!("{tolerance}: {} bytes, colour {}", trace.len(), scores.colour);
/// }
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn scored_against(
    reference: &Rgb,
    settings: &Settings,
    traced: Traced,
) -> Result<score::Scores, Error> {
    settings::check(settings)?;
    let frame = traced.fits(settings)?;
    if [reference.width, reference.height] != frame {
        return Err(Error::Asked(format!(
            "the reference is {} × {}: it must be the frame's size, {} × {}",
            reference.width, reference.height, frame[0], frame[1]
        )));
    }
    Ok(score::Scores {
        line: traced.line,
        ..score::scored(reference, &traced.drawn, focus_boxes(settings))
    })
}

/// The reference `traced` is scored against: the original rectified at the frame's size, as `picture` makes it,
/// once `traced` is known to fit the frame, so the original isn't decoded for a trace that would be refused.
fn reference(original: Vec<u8>, settings: &Settings, traced: &Traced) -> Result<Rgb, Error> {
    traced.fits(settings)?;
    picture(original, settings, None)
}

/// The ink grid scored against the picture it was sorted from (`score::Mapped`), as `pixels` sorts it at the
/// blocks' size: what the inks and the smoothing cost before anything is traced. The settings need inks and
/// blocks, and are looked at before the original is decoded.
///
/// # Errors
///
/// `Error::Settings` if the settings fail [`settings::check`], have no inks or no `blocks`, or their focus boxes
/// cover too much; `Error::Decode` if the original can't be decoded or is over its limits. `Error::Settings` too if
/// `rectify.region` isn't inside the original, which is known only once it is decoded.
///
/// # Examples
///
/// ```
/// let original = std::fs::read("tests/fixtures/discs.png")?;
/// let settings = kento::settings::parse(&kento::starter(&original, 3)?)?;
/// let mapped = kento::mapped(original, &settings)?;
/// println!("the inks alone cost {}", mapped.colour);
/// assert!(mapped.focus.is_none()); // the settings have no focus boxes
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn mapped(original: Vec<u8>, settings: &Settings) -> Result<score::Mapped, Error> {
    settings::check(settings)?;
    let b = sortable(settings)?;
    score::focus_checked(focus_boxes(settings), settings.frame)?;
    let decoded = decode::decode(&original)?;
    drop(original);
    let flat = rectify::rectified(decoded, &settings.rectify)?;
    let sized = resize::resized(&flat, b.width, b.height);
    drop(flat);
    let grid = blocks::sorted(sized.clone(), b, settings).grid;
    let painted = grid
        .data
        .iter()
        .flat_map(|&ink| settings.inks[usize::from(ink)].0)
        .collect();
    let painted = raster::Rgb::of(grid.width, grid.height, painted);
    Ok(score::mapped(
        &sized,
        &painted,
        focus_boxes(settings),
        settings.frame,
    ))
}

/// Which of a survey's colours are written (`survey`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Choice {
    /// Every colour found.
    All,
    /// At most this many of them, chosen for being far apart as well as common, which keeps
    /// the picture's accents.
    Accents(u32),
    /// At most this many more of them, to add to the settings' inks, chosen the same way.
    More(u32),
    /// At most this many colours to add to the settings' inks, or to the colours found if the settings have none,
    /// for the pixels they get wrong in hue.
    Hues(u32),
}

/// The pixels a survey counts. Refused before the original is read if the size, `colours` or the count `choice`
/// asks for is out of bounds, or `choice` asks for more inks and the settings have none. With `focus`, refused
/// too if there are no focus boxes, none has a pixel in the picture, or they cover more than
/// `score::MOST_FOCUS_FRAMES` times the picture in all, overlaps counted each time. With `focus`, the settings'
/// focus boxes scaled from the frame to the picture's size and made whole pixels as comic-spec's `box_pixels`
/// makes them; without it, none, for every pixel.
///
/// # Errors
///
/// `Error::Settings` if the settings fail [`settings::check`]; `Error::Asked` for the refusals above.
///
/// # Examples
///
/// ```
/// use kento::{Choice, Error};
///
/// let original = std::fs::read("tests/fixtures/discs.png")?;
/// let settings = kento::settings::parse(&kento::starter(&original, 3)?)?;
/// // every pixel is counted, so there are no regions
/// assert!(kento::survey_checked(&settings, None, 8, Choice::All, false)?.is_none());
/// // these settings have no focus boxes to count in
/// let refused = kento::survey_checked(&settings, None, 8, Choice::All, true);
/// assert!(matches!(refused, Err(Error::Asked(_))));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn survey_checked(
    settings: &Settings,
    size: Option<[u32; 2]>,
    colours: u32,
    choice: Choice,
    focus: bool,
) -> Result<Option<Vec<score::Region>>, Error> {
    settings::check(settings)?;
    let [width, height] = picture_size(settings, size)?;
    if !(1..=survey::MOST_COLOURS).contains(&colours) {
        return Err(Error::Asked(format!(
            "the colours asked for are {colours}: they must be 1 to {}",
            survey::MOST_COLOURS
        )));
    }
    match choice {
        Choice::All => {}
        Choice::Accents(n) | Choice::More(n) | Choice::Hues(n)
            if !(1..=survey::MOST_COLOURS).contains(&n) =>
        {
            let flag = match choice {
                Choice::Accents(_) => "--accents",
                Choice::More(_) => "--more",
                _ => "--hues",
            };
            return Err(Error::Asked(format!(
                "{flag} asks for {n} colours: it must be 1 to {}",
                survey::MOST_COLOURS
            )));
        }
        Choice::More(_) if settings.inks.is_empty() => {
            return Err(Error::Asked(
                "--more adds to the settings' inks, and the settings have none".into(),
            ));
        }
        Choice::Accents(_) | Choice::More(_) | Choice::Hues(_) => {}
    }
    if !focus {
        return Ok(None);
    }
    let boxes = focus_boxes(settings);
    if boxes.is_empty() {
        return Err(Error::Asked(
            "--focus surveys curves.focus.boxes, and the settings have none".into(),
        ));
    }
    let [fw, fh] = settings.frame;
    let (kx, ky) = (
        f64::from(width) / f64::from(fw),
        f64::from(height) / f64::from(fh),
    );
    let scaled: Vec<[f64; 4]> = boxes
        .iter()
        .map(|&[x0, y0, x1, y1]| [x0 * kx, y0 * ky, x1 * kx, y1 * ky])
        .collect();
    let regions = score::regions(&scaled, [width, height]).ok_or_else(|| {
        Error::Asked(
            "--focus surveys curves.focus.boxes, and none has a pixel in the picture".into(),
        )
    })?;
    // the mask costs a row's fill for each row of each box: bounded at the picture's size, where it is made, as
    // a box that rounds away in the frame may still cover the picture
    let covered: u64 = regions
        .iter()
        .map(|r| u64::from(r.width) * u64::from(r.height))
        .sum();
    let area = u64::from(width) * u64::from(height);
    if covered > score::MOST_FOCUS_FRAMES * area {
        return Err(Error::Asked(format!(
            "--focus surveys curves.focus.boxes, which cover {covered} pixels in all at {width} × {height}, \
             more than {} times the picture's {area}",
            score::MOST_FOCUS_FRAMES
        )));
    }
    Ok(Some(regions))
}

/// A first palette for the original (`survey::Survey`): the picture `picture` makes at `size`, smoothed by a
/// 3 × 3 median, its colours reduced to at most `colours` by Wu's quantiser and each counted pixel given to the
/// nearest. With `focus`, only the pixels in the focus boxes are counted, each once. `choice` says which of the
/// colours found are written or, for `Choice::Hues`, which colours to add to the palette for the pixels it gets
/// wrong in hue. The settings need no inks or blocks, but for `Choice::More`. The bytes of the original are taken.
///
/// # Errors
///
/// As [`survey_checked`], and `Error::Decode` if the original can't be decoded or is over its limits.
/// `Error::Settings` too if `rectify.region` isn't inside the original, which is known only once it is decoded.
///
/// # Examples
///
/// ```
/// use kento::Choice;
///
/// let original = std::fs::read("tests/fixtures/discs.png")?;
/// let settings = kento::settings::parse(&kento::starter(&original, 3)?)?;
/// let survey = kento::survey(original, &settings, None, 8, Choice::All, false)?;
/// assert_eq!(survey.pixels, 200 * 150);
/// for found in &survey.colours {
///     println!("{} is nearest to {} pixels", found.colour, found.pixels);
/// }
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn survey(
    original: Vec<u8>,
    settings: &Settings,
    size: Option<[u32; 2]>,
    colours: u32,
    choice: Choice,
    focus: bool,
) -> Result<survey::Survey, Error> {
    settings::check(settings)?;
    let regions = survey_checked(settings, size, colours, choice, focus)?;
    let smoothed = window::median3(&picture(original, settings, size)?);
    let counted = regions.map(|regions| survey::within(&regions, smoothed.width, smoothed.height));
    let tally = survey::tallied(&smoothed, counted.as_deref());
    let found = survey::reduced(&tally, colours);
    Ok(match choice {
        Choice::All => found,
        Choice::Accents(n) => survey::accents(&found, n as usize),
        Choice::More(n) => {
            let inks: Vec<[u8; 3]> = settings.inks.iter().map(|ink| ink.0).collect();
            survey::more(&found, &inks, n as usize)
        }
        Choice::Hues(n) => {
            let palette: Vec<[u8; 3]> = if settings.inks.is_empty() {
                found
                    .colours
                    .iter()
                    .map(|c| survey::bytes_of(&c.colour))
                    .collect()
            } else {
                settings.inks.iter().map(|ink| ink.0).collect()
            };
            survey::hues(&tally, &palette, n as usize)
        }
    })
}

/// Refused before the original is read if the size is out of bounds.
///
/// # Errors
///
/// `Error::Settings` if the settings fail [`settings::check`]; `Error::Asked` if the size has no area or is over its
/// bounds.
///
/// # Examples
///
/// ```
/// use kento::Error;
///
/// let original = std::fs::read("tests/fixtures/discs.png")?;
/// let settings = kento::settings::parse(&kento::starter(&original, 3)?)?;
/// assert!(kento::measure_checked(&settings, Some([80, 60])).is_ok());
/// let refused = kento::measure_checked(&settings, Some([0, 60]));
/// assert!(matches!(refused, Err(Error::Asked(_))));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn measure_checked(settings: &Settings, size: Option<[u32; 2]>) -> Result<(), Error> {
    settings::check(settings)?;
    picture_size(settings, size).map(|_| ())
}

/// What kind of picture the original is (`measure::Measures`), measured on the picture `picture` makes at `size`.
/// The settings need no inks or blocks. The bytes of the original are taken.
///
/// # Errors
///
/// As [`measure_checked`], and `Error::Decode` if the original can't be decoded or is over its limits.
/// `Error::Settings` too if `rectify.region` isn't inside the original, which is known only once it is decoded.
///
/// # Examples
///
/// ```
/// let original = std::fs::read("tests/fixtures/discs.png")?;
/// let settings = kento::settings::parse(&kento::starter(&original, 3)?)?;
/// let measures = kento::measure(original, &settings, None)?;
/// println!("colour {}, line {}", measures.colour, measures.line);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn measure(
    original: Vec<u8>,
    settings: &Settings,
    size: Option<[u32; 2]>,
) -> Result<measure::Measures, Error> {
    settings::check(settings)?;
    measure_checked(settings, size)?;
    Ok(measure::measured(&picture(original, settings, size)?))
}

/// Starter settings for an original, as JSON text (`starter`): its frame, at most `starter::LONGEST` a side;
/// `inks` inks (2 to 256) from a survey of it at most 400 pixels wide, as `survey` makes one with no `rectify`;
/// and the page's blocks and curves. The original is decoded once. Refused if `inks` is out of bounds, before the
/// original is decoded, or if the picture has fewer than two colours. What it gives passes `settings::parse` and
/// `traceable`.
///
/// # Errors
///
/// `Error::Asked` if `inks` is outside 2 to 256, or the picture has fewer than two colours; `Error::Decode` if the
/// original can't be decoded or is over its limits.
///
/// # Examples
///
/// ```
/// let original = std::fs::read("tests/fixtures/discs.png")?;
/// let mut settings = kento::settings::parse(&kento::starter(&original, 3)?)?;
/// assert_eq!(settings.frame, [200, 150]);
/// assert_eq!(settings.inks.len(), 3);
///
/// // a starting point: change what the picture needs, then trace with it
/// if let Some(curves) = &mut settings.curves {
///     curves.tolerance = 0.8;
/// }
/// let trace = kento::trace(original, &settings)?;
/// assert_eq!(trace.layers().len(), 3);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn starter(original: &[u8], inks: u32) -> Result<String, Error> {
    starter::counted(inks)?;
    let decoded = decode::decode(original)?;
    let frame = starter::frame(decoded.width, decoded.height);
    let flat = rectify::rectified(decoded, &settings::Rectify::default())?;
    let [width, height] = starter::survey_size(frame);
    let smoothed = window::median3(&resize::resized(&flat, width, height));
    drop(flat);
    let chosen = starter::chosen(&survey::surveyed(&smoothed, None, inks))?;
    let text = starter::text(frame, &chosen);
    // a check on what the starter writes, which the tests hold too: settings kento wrote are settings it reads
    traceable(&settings::parse(&text)?)?;
    Ok(text)
}

/// A starter's inks for settings already made (`starter::Inks`), as `starter` picks them: `inks` of them from a
/// survey of the original at most 400 pixels wide, in the frame's shape, rectified as the settings say. The page takes
/// them when the count of inks changes. The bytes of the original are taken.
///
/// # Errors
///
/// `Error::Settings` if the settings fail [`settings::check`]; `Error::Asked` if `inks` is outside 2 to 256, or the
/// picture has fewer than two colours; `Error::Decode` if the original can't be decoded or is over its limits.
/// `Error::Settings` too if `rectify.region` isn't inside the original, which is known only once it is decoded.
///
/// # Examples
///
/// ```
/// let original = std::fs::read("tests/fixtures/discs.png")?;
/// let settings = kento::settings::parse(&kento::starter(&original, 3)?)?;
/// let two = kento::starter_inks(original, &settings, 2)?;
/// assert_eq!(two.inks.len(), 2);
/// assert_eq!(two.names[0], "paper");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn starter_inks(
    original: Vec<u8>,
    settings: &Settings,
    inks: u32,
) -> Result<starter::Inks, Error> {
    settings::check(settings)?;
    starter::counted(inks)?;
    let size = starter::survey_size(settings.frame);
    let found = survey(original, settings, Some(size), inks, Choice::All, false)?;
    starter::chosen(&found)
}

/// Both stages on one original: the trace `curves_from` makes of the grids `pixels` makes, which are handed over in
/// memory and never written. The settings must have `curves`, and are looked at before the original is decoded.
/// The bytes of the original are taken, as `pixels` takes them. The pixel stage makes every grid before the first is
/// traced, so the masks are held while the ink grid is, which `curves` from a folder avoids.
///
/// # Errors
///
/// As [`pixels`] and [`curves_from`] give them.
///
/// # Examples
///
/// ```
/// let original = std::fs::read("tests/fixtures/discs.png")?;
/// let settings = kento::settings::parse(&kento::starter(&original, 3)?)?;
/// let trace = kento::trace(original, &settings)?;
/// for layer in trace.layers() {
///     println!("{} is filled {}", layer.name, layer.fill);
/// }
/// // drawn at two units to a pixel of the frame, as `curves.grid` asks
/// assert_eq!(settings.frame, [200, 150]);
/// assert_eq!([trace.width(), trace.height()], [400, 300]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn trace(original: Vec<u8>, settings: &Settings) -> Result<Trace, Error> {
    settings::check(settings)?;
    traceable(settings)?;
    // each grid is moved out when it is asked for, so it is freed once traced; `settings::check` refuses a
    // curves.line or a curves.spray the pixel stage isn't asked to make
    let grids = pixels(original, settings, Stages::Skipped)?.into_grids();
    Ok(curves_from(settings, grids, Stages::Skipped, false)?.trace)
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
        let mask = netpbm::pgm_of(&Grey::of(4, 3, vec![0, 1, 0, 0, 1, 1, 0, 0, 0, 0, 0, 1]), 1);
        vec![
            (
                "blocks.pgm".into(),
                netpbm::pgm_of(&Grey::of(3, 2, vec![0, 1, 2, 2, 1, 0]), 2),
            ),
            ("line.pgm".into(), mask.clone()),
            ("spray.pgm".into(), mask),
        ]
    }

    #[test]
    fn grids_given_are_checked_and_traced_as_their_files_are() {
        let settings = settings::parse(SETTINGS).unwrap();
        let files = grids();
        let bytes = |name: &str| Ok(files.iter().find(|(n, _)| n == name).unwrap().1.clone());
        let read = |name: &str| netpbm::read_pgm(name, bytes(name).unwrap()).unwrap().0;
        let mut given = Grids::new(read("blocks.pgm"));
        given.line = Some(read("line.pgm"));
        let traced = |given: &Grids| curves_from(&settings, given.clone(), Stages::Skipped, false);
        assert_eq!(
            traced(&given).unwrap_err(),
            Error::Grid("grids.spray: none was given, and the settings trace it".into())
        );
        given.spray = Some(read("spray.pgm"));
        let from_files = curves(&settings, bytes, Stages::Kept, false).unwrap();
        let from_grids = curves_from(&settings, given.clone(), Stages::Kept, false).unwrap();
        assert_eq!(from_grids.trace, from_files.trace);
        assert_eq!(from_grids.stages, from_files.stages);
        given.blocks = Grey::of(2, 2, vec![0; 4]);
        assert_eq!(
            traced(&given).unwrap_err(),
            Error::Grid("grids.blocks: it is 2 × 2, and the settings give 3 × 2".into())
        );
        given.blocks = read("blocks.pgm");
        given.line = Some(Grey::of(4, 3, vec![2; 12]));
        assert_eq!(
            traced(&given).unwrap_err(),
            Error::Grid("grids.line: it holds a pixel of 2, and a mask is 0 or 1".into())
        );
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
        let made = curves(&settings, file, Stages::Skipped, false).map(|made| made.trace.to_json());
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
        let turned = netpbm::pgm_of(&Grey::of(2, 3, vec![0, 1, 2, 2, 1, 0]), 2);
        assert_eq!(
            refused(&with("blocks.pgm", turned), SETTINGS),
            "blocks.pgm: it is 2 × 3, and the settings give 3 × 2"
        );
        let small = netpbm::pgm_of(&Grey::of(3, 2, vec![0; 6]), 1);
        assert_eq!(
            refused(&with("spray.pgm", small), SETTINGS),
            "spray.pgm: it is 3 × 2, and the settings give 4 × 3"
        );
    }

    #[test]
    fn a_pixel_is_an_ink_or_in_a_mask_0_or_1() {
        let fourth = netpbm::pgm_of(&Grey::of(3, 2, vec![0, 1, 2, 3, 1, 0]), 255);
        assert_eq!(
            refused(&with("blocks.pgm", fourth), SETTINGS),
            "blocks.pgm: it holds a pixel of 3, and the last of the 3 inks is 2"
        );
        let white = netpbm::pgm_of(
            &Grey::of(4, 3, vec![0, 0, 0, 0, 0, 255, 0, 0, 0, 0, 0, 0]),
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
    fn the_ink_grid_is_scored_for_a_frame_past_the_size_bounds() {
        // the frame only scales the focus boxes here, so a frame larger than any picture kento makes is scored
        let original = include_bytes!("../tests/fixtures/great-wave-crop.png");
        let settings = settings::parse(
            r##"{"version": 1, "frame": [20000, 15000], "inks": ["#FFFFFF", "#000000"],
                "blocks": {"width": 30, "height": 22, "median": 3, "mode": 3}}"##,
        )
        .unwrap();
        assert!(mapped(original.to_vec(), &settings).is_ok());
    }

    #[test]
    fn a_trace_drawn_for_one_frame_is_refused_when_scored_with_another() {
        let original = include_bytes!("../tests/fixtures/great-wave-crop.png");
        let drawn_for = settings::parse(r#"{"version": 1, "frame": [4, 3]}"#).unwrap();
        let scored_with = settings::parse(r#"{"version": 1, "frame": [160, 120]}"#).unwrap();
        let trace = br##"{"width":4,"height":3,"layers":[{"name":"paper","fill":"#FFFFFF","d":"M0 0h4v3h-4z"}]}"##;
        let drawn = || traced(&drawn_for, trace, None).unwrap();
        let refusal = Error::Asked(
            "the trace was drawn at 4 × 3: it must be the frame's size, 160 × 120".into(),
        );
        assert_eq!(
            score(original.to_vec(), &scored_with, drawn()).unwrap_err(),
            refusal
        );
        assert_eq!(
            score_and_difference(original.to_vec(), &scored_with, drawn()).unwrap_err(),
            refusal
        );
        let reference = picture(original.to_vec(), &scored_with, None).unwrap();
        assert_eq!(
            scored_against(&reference, &scored_with, drawn()).unwrap_err(),
            refusal
        );
    }

    #[test]
    fn a_reference_not_at_the_frames_size_is_refused() {
        let settings = settings::parse(r#"{"version": 1, "frame": [4, 3]}"#).unwrap();
        let trace = br##"{"width":4,"height":3,"layers":[{"name":"paper","fill":"#FFFFFF","d":"M0 0h4v3h-4z"}]}"##;
        let at = |w: u32, h: u32| Rgb::of(w, h, vec![255; (w * h * 3) as usize]);
        let drawn = || traced(&settings, trace, None).unwrap();
        assert!(scored_against(&at(4, 3), &settings, drawn()).is_ok());
        assert_eq!(
            scored_against(&at(3, 4), &settings, drawn()).unwrap_err(),
            Error::Asked("the reference is 3 × 4: it must be the frame's size, 4 × 3".into())
        );
    }

    #[test]
    fn a_starters_inks_are_its_surveys() {
        let original = include_bytes!("../tests/fixtures/great-wave-crop.png");
        let text = starter(original, 5).unwrap();
        let settings = settings::parse(&text).unwrap();
        assert_eq!(settings.frame, [160, 120]);
        // through `survey`, which decodes and rectifies on its own
        let inks = starter_inks(original.to_vec(), &settings, 5).unwrap();
        let hex: Vec<String> = settings.inks.iter().map(|ink| ink.hex()).collect();
        assert_eq!(hex, inks.inks);
        assert_eq!(settings.names.as_deref(), Some(&inks.names[..]));
        assert_eq!(inks.inks.len(), 5);
    }

    /// Settings that pass `settings::check` and reach every key a row of `settings_changed_after_parse_are_refused`
    /// changes.
    const CHECKED: &str = r##"{"version": 1, "frame": [160, 120],
        "inks": ["#FFFFFF", "#000000", "#B03030"], "names": ["paper", "black", "red"],
        "blocks": {"width": 16, "height": 12, "median": 0, "mode": 0,
                   "only": [{"ink": 2, "boxes": [[0, 0, 80, 60]]}]},
        "curves": {"grid": 2, "tolerance": 1, "min_area": 1,
                   "focus": {"boxes": [[0, 0, 80, 60]], "detail": 2}}}"##;

    /// A way to break one bound of settings that `parse` had passed.
    type Break = fn(&mut Settings);

    /// Each bound a caller can break by changing settings after `parse`.
    const BREAKS: &[(&str, Break)] = &[
        ("version", |s| s.version = 2),
        ("frame without area", |s| s.frame = [0, 120]),
        ("one ink", |s| s.inks.truncate(1)),
        ("257 inks", |s| s.inks = vec![settings::Ink([0; 3]); 257]),
        ("a region without area", |s| {
            s.rectify.region = Some([5, 5, 5, 9]);
        }),
        ("saturation", |s| s.rectify.saturation = 1e9),
        ("a blocks size without area", |s| {
            s.blocks.as_mut().unwrap().width = 0;
        }),
        ("an even median window", |s| {
            s.blocks.as_mut().unwrap().median = 2;
        }),
        ("an ink index in only", |s| {
            s.blocks.as_mut().unwrap().only[0].ink = 9;
        }),
        ("the paper in only", |s| {
            s.blocks.as_mut().unwrap().only[0].ink = 0;
        }),
        ("a line without a key", |s| {
            s.line = Some(settings::Line { threshold: 5.0 });
        }),
        ("a name too few", |s| {
            s.names.as_mut().unwrap().pop();
        }),
        ("a grid of none", |s| s.curves.as_mut().unwrap().grid = 0),
        ("decimals", |s| {
            s.curves.as_mut().unwrap().decimals = settings::MOST_DECIMALS + 1;
        }),
        ("a negative tolerance", |s| {
            s.curves.as_mut().unwrap().tolerance = -1.0;
        }),
        ("a tolerance that is not a number", |s| {
            s.curves.as_mut().unwrap().tolerance = f64::NAN;
        }),
        ("an area past the most", |s| {
            s.curves.as_mut().unwrap().min_area = settings::MOST_AREA * 2.0;
        }),
        ("a coarseness past the most", |s| {
            s.curves.as_mut().unwrap().coarseness = settings::MOST_COARSENESS * 2.0;
        }),
        ("a focus box without area", |s| {
            s.curves.as_mut().unwrap().focus.as_mut().unwrap().boxes[0] = [5.0, 5.0, 1.0, 1.0];
        }),
        ("a focus box out of reach", |s| {
            s.curves.as_mut().unwrap().focus.as_mut().unwrap().boxes[0] =
                [0.0, 0.0, settings::MOST_REACH * 2.0, 1.0];
        }),
        ("a focus box that is not a number", |s| {
            s.curves.as_mut().unwrap().focus.as_mut().unwrap().boxes[0] = [f64::NAN, 0.0, 5.0, 5.0];
        }),
        ("an only box that is not finite", |s| {
            s.blocks.as_mut().unwrap().only[0].boxes[0] = [0.0, 0.0, f64::INFINITY, 1.0];
        }),
        ("a detail below one", |s| {
            s.curves.as_mut().unwrap().focus.as_mut().unwrap().detail = 0.5;
        }),
    ];

    /// An entry point as the table calls it. The test holds each to its behaviour, that settings are refused before
    /// the original is read, and not to each call site: an entry point that reaches another that checks first, as
    /// `measure` does `measure_checked`, passes whether or not it calls `settings::check` itself.
    type Entry = (&'static str, Box<dyn Fn(&Settings) -> Result<(), Error>>);

    /// Every public function of this module that takes settings and works on an original, a trace or a grid, by
    /// its name. The inputs are ones that fail otherwise, so only a check made first gives `Error::Settings`.
    fn entry_points() -> Vec<Entry> {
        let original = || include_bytes!("../tests/fixtures/great-wave-crop.png").to_vec();
        let drawn = || Traced {
            drawn: Rgb::of(1, 1, vec![0; 3]),
            line: None,
        };
        let no_grid = |name: &str| Err(Error::Grid(format!("{name}: not asked for")));
        vec![
            (
                "pixels",
                Box::new(move |s| pixels(original(), s, Stages::Skipped).map(drop)),
            ),
            (
                "curves",
                Box::new(move |s| curves(s, no_grid, Stages::Skipped, false).map(drop)),
            ),
            (
                "curves_from",
                Box::new(move |s| {
                    let grids = Grids::new(Grey::of(1, 1, vec![0]));
                    curves_from(s, grids, Stages::Skipped, false).map(drop)
                }),
            ),
            (
                "search",
                Box::new(move |s| search(s, no_grid, 1000, FINEST).map(drop)),
            ),
            (
                "picture",
                Box::new(move |s| picture(original(), s, None).map(drop)),
            ),
            (
                "picture_size",
                Box::new(|s| picture_size(s, None).map(drop)),
            ),
            (
                "traced",
                Box::new(|s| traced(s, b"not a trace", None).map(drop)),
            ),
            (
                "traced_picture",
                Box::new(|s| traced_picture(s, b"not a picture").map(drop)),
            ),
            (
                "score",
                Box::new(move |s| score(original(), s, drawn()).map(drop)),
            ),
            (
                "score_and_difference",
                Box::new(move |s| score_and_difference(original(), s, drawn()).map(drop)),
            ),
            (
                "scored_against",
                Box::new(move |s| scored_against(&Rgb::of(1, 1, vec![0; 3]), s, drawn()).map(drop)),
            ),
            ("mapped", Box::new(move |s| mapped(original(), s).map(drop))),
            (
                "survey_checked",
                Box::new(|s| survey_checked(s, None, 8, Choice::All, false).map(drop)),
            ),
            (
                "survey",
                Box::new(move |s| survey(original(), s, None, 8, Choice::All, false).map(drop)),
            ),
            ("measure_checked", Box::new(|s| measure_checked(s, None))),
            (
                "measure",
                Box::new(move |s| measure(original(), s, None).map(drop)),
            ),
            (
                "starter_inks",
                Box::new(move |s| starter_inks(original(), s, 4).map(drop)),
            ),
            ("trace", Box::new(move |s| trace(original(), s).map(drop))),
        ]
    }

    #[test]
    fn settings_changed_after_parse_are_refused_by_every_entry_point() {
        let base = settings::parse(CHECKED).unwrap();
        assert_eq!(settings::check(&base), Ok(()));
        let entries = entry_points();
        for (name, change) in BREAKS {
            let mut broken = base.clone();
            change(&mut broken);
            // a row that breaks nothing would pass every entry point without testing any
            assert!(
                matches!(settings::check(&broken), Err(Error::Settings(_))),
                "{name}: settings::check lets it pass"
            );
            for (entry, call) in &entries {
                assert!(
                    matches!(call(&broken), Err(Error::Settings(_))),
                    "{entry} is not refused for {name}"
                );
            }
        }
    }

    #[test]
    fn a_region_outside_the_original_is_refused_by_every_function_that_rectifies_one() {
        let original = || include_bytes!("../tests/fixtures/great-wave-crop.png").to_vec(); // 160 × 120
        let mut s = settings::parse(CHECKED).unwrap();
        s.rectify.region = Some([100, 100, 200, 200]);
        // `check` can't know the original's size
        assert_eq!(settings::check(&s), Ok(()));
        let [width, height] = s.frame;
        let drawn = || Traced {
            drawn: Rgb::of(width, height, vec![0; width as usize * height as usize * 3]),
            line: None,
        };
        let refusals = [
            ("pixels", pixels(original(), &s, Stages::Skipped).map(drop)),
            ("picture", picture(original(), &s, None).map(drop)),
            ("score", score(original(), &s, drawn()).map(drop)),
            (
                "score_and_difference",
                score_and_difference(original(), &s, drawn()).map(drop),
            ),
            ("mapped", mapped(original(), &s).map(drop)),
            (
                "survey",
                survey(original(), &s, None, 8, Choice::All, false).map(drop),
            ),
            ("measure", measure(original(), &s, None).map(drop)),
            ("starter_inks", starter_inks(original(), &s, 4).map(drop)),
            ("trace", trace(original(), &s).map(drop)),
        ];
        for (name, refused) in refusals {
            assert!(
                matches!(&refused, Err(Error::Settings(why)) if why.contains("isn't inside the original")),
                "{name}: {refused:?}"
            );
        }
    }

    #[test]
    fn the_table_holds_every_entry_point_of_the_library() {
        // a public function of `lib.rs` that takes settings and isn't a helper to read them is an entry point, and
        // belongs in `entry_points`: this reads the source, so a new one fails here until it is added
        let source = include_str!("lib.rs");
        let public: Vec<&str> = source
            .lines()
            .filter_map(|line| line.strip_prefix("pub fn "))
            .filter_map(|rest| rest.split(['(', '<']).next())
            .collect();
        // `starter` takes no settings; the rest read, or pick from, settings already checked
        let helpers = [
            "coarsened",
            "traceable",
            "sortable",
            "focus_boxes",
            "starter",
        ];
        let listed: Vec<&str> = entry_points().iter().map(|(name, _)| *name).collect();
        for name in &public {
            assert!(
                listed.contains(name) || helpers.contains(name),
                "pub fn {name} is in neither the table nor the helpers"
            );
        }
        for name in &listed {
            assert!(public.contains(name), "{name} is not a pub fn of lib.rs");
        }
    }

    #[test]
    fn settings_that_pass_check_are_not_refused_by_the_cheap_entry_points() {
        // the table's control: the unbroken settings get past the check in the entry points that only check
        let base = settings::parse(CHECKED).unwrap();
        assert!(picture_size(&base, None).is_ok());
        assert!(measure_checked(&base, None).is_ok());
        assert!(survey_checked(&base, None, 8, Choice::All, true).is_ok());
    }

    #[test]
    fn a_starter_is_refused_for_a_count_out_of_bounds_or_one_colour() {
        let original = include_bytes!("../tests/fixtures/great-wave-crop.png");
        assert_eq!(
            starter(original, 1).unwrap_err(),
            Error::Asked("the inks asked for are 1: they must be 2 to 256".into())
        );
        assert!(starter(original, 257).is_err());
        // a picture of one grey, as a PNG
        let mut png = Vec::new();
        image::RgbImage::from_raw(4, 3, vec![200; 36])
            .unwrap()
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        assert_eq!(
            starter(&png, 4).unwrap_err(),
            Error::Asked("the picture has fewer than two colours to trace".into())
        );
    }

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
        assert_eq!(kept.files(), skipped.files());
        assert_eq!(kept.files().len(), 3);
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
        assert_eq!(
            search(&traced, no_grid, 1 << 20, 1.0)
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
            .files();
        let file = |name: &str| Ok(grids.iter().find(|(n, _)| n == name).unwrap().1.clone());
        let two = curves(&settings, file, Stages::Skipped, false)
            .unwrap()
            .trace
            .to_json();
        assert_eq!(trace(original.to_vec(), &settings).unwrap().to_json(), two);
        assert!(two.contains(r#"{"name":"line","#) && two.contains(r#"{"name":"spray","#));
    }

    /// `TRACED` with its `curves` changed by `change`.
    fn traced_with(change: impl FnOnce(&mut serde_json::Value)) -> Settings {
        let mut read: serde_json::Value = serde_json::from_str(TRACED).unwrap();
        change(&mut read["curves"]);
        settings::parse(&read.to_string()).unwrap()
    }

    /// The trace of the crop's grids, sorted with `TRACED`, under `settings`.
    fn crop_traced(settings: &Settings) -> String {
        let original = include_bytes!("../tests/fixtures/great-wave-crop.png");
        let sorting = settings::parse(TRACED).unwrap();
        let grids = pixels(original.to_vec(), &sorting, Stages::Skipped)
            .unwrap()
            .files();
        let file = |name: &str| Ok(grids.iter().find(|(n, _)| n == name).unwrap().1.clone());
        curves(settings, file, Stages::Skipped, false)
            .unwrap()
            .trace
            .to_json()
    }

    #[test]
    fn a_coarseness_scales_each_tolerance_once_and_each_area_twice() {
        let by = 1.7;
        let coarse = crop_traced(&traced_with(|c| c["coarseness"] = by.into()));
        // the same sizes worked out beforehand, as comic-spec's `sizes` does: `r * by` and `r * by * by`
        let scaled = crop_traced(&traced_with(|c| {
            c["tolerance"] = (1.95 * by).into();
            c["min_area"] = (12.0 * by * by).into();
            for (over, area) in [("line", 4.0), ("spray", 2.0)] {
                c[over]["tolerance"] = (0.9 * by).into();
                c[over]["min_area"] = (area * by * by).into();
            }
        }));
        assert_eq!(coarse, scaled);
        assert_ne!(coarse, crop_traced(&traced_with(|_| {})));
        // a coarseness of 1 is the settings as they were
        assert_eq!(
            crop_traced(&traced_with(|c| c["coarseness"] = 1.into())),
            crop_traced(&traced_with(|_| {}))
        );
    }

    #[test]
    fn a_speck_is_the_least_area_in_a_focus_unless_the_detail_allows_less() {
        for by in [1.7, 5.0] {
            let focused = |c: &mut serde_json::Value| {
                c["coarseness"] = by.into();
                c["focus"] = serde_json::json!({"boxes": [[0, 0, 600, 400]], "detail": 3});
            };
            let specked = crop_traced(&traced_with(|c| {
                focused(c);
                c["line"]["speck"] = 8.into();
                c["spray"]["speck"] = 4.into();
            }));
            // comic-spec's `max(min_area / detail², speck)`, its min_area at this coarseness: at 1.7 the speck,
            // at 5 the area over the detail squared
            let least = |area: f64, speck: f64| {
                let scaled = area * by * by / (3.0 * 3.0);
                if speck > scaled { speck } else { scaled }
            };
            let given = crop_traced(&traced_with(|c| {
                focused(c);
                c["line"]["least"] = least(4.0, 8.0).into();
                c["spray"]["least"] = least(2.0, 4.0).into();
            }));
            assert_eq!(specked, given, "{by}");
            // without it, a patch in the focus is kept from the area over the detail squared alone
            let unspecked = crop_traced(&traced_with(focused));
            assert_eq!(specked == unspecked, by == 5.0, "{by}");
        }
    }

    /// `TRACED` at the coarseness `c0`, with a focus three times finer and a speck on the line and the spray.
    fn searching(c0: f64) -> Settings {
        traced_with(|c| {
            c["coarseness"] = c0.into();
            c["focus"] = serde_json::json!({"boxes": [[100, 100, 400, 300]], "detail": 3});
            c["line"]["speck"] = 4.into();
            c["spray"]["speck"] = 2.into();
        })
    }

    /// The grids `TRACED` sorts the crop into.
    fn crop_grids() -> Vec<File> {
        let original = include_bytes!("../tests/fixtures/great-wave-crop.png");
        pixels(
            original.to_vec(),
            &settings::parse(TRACED).unwrap(),
            Stages::Skipped,
        )
        .unwrap()
        .files()
    }

    fn bytes(grids: &[File]) -> impl FnMut(&str) -> Result<Vec<u8>, Error> + Copy + '_ {
        |name: &str| Ok(grids.iter().find(|(n, _)| n == name).unwrap().1.clone())
    }

    fn files(grids: &[File]) -> impl FnMut(&str) -> Result<(Grey, String), Error> + '_ {
        from_files(bytes(grids))
    }

    /// `settings` `by` times as coarse, as comic-spec's `coarser` makes them.
    fn coarser(settings: &Settings, by: f64) -> Settings {
        let mut made = settings.clone();
        let curves = made.curves.as_mut().unwrap();
        curves.coarseness *= by;
        made
    }

    /// A lone run of `curves` `by` times as coarse as `settings`, within `allowed`.
    fn lone(
        settings: &Settings,
        grids: &[File],
        by: f64,
        allowed: fit::Allowance,
    ) -> Result<Curved, Error> {
        curves_within(
            &coarser(settings, by),
            files(grids),
            Stages::Skipped,
            false,
            allowed,
        )
    }

    /// The tries `within` can make from `finest`: both ends, the settings' own and means between.
    const TRIES: [f64; 6] = [8.0, 0.25, 1.0, std::f64::consts::SQRT_2, 3.7, 0.6];

    #[test]
    fn each_try_of_a_search_is_the_lone_run_at_its_coarseness() {
        let grids = crop_grids();
        for c0 in [1.0, 1.4] {
            let settings = searching(c0);
            let kept = Kept::find(&settings, files(&grids), 0.25, fit::Allowance::run()).unwrap();
            let mut traces = Vec::new();
            for by in TRIES {
                let tried = kept.tried(by, fit::Allowance::run()).unwrap();
                let alone = lone(&settings, &grids, by, fit::Allowance::run())
                    .unwrap()
                    .trace;
                assert_eq!(
                    trace::document_len(kept.frame.width, kept.frame.height, &tried),
                    alone.to_json().len() as u64
                );
                assert_eq!(kept.document(tried), alone, "{c0} × {by}");
                traces.push(alone.to_json());
            }
            // the tries differ, so the coarseness reaches every layer's fit and areas
            traces.sort();
            traces.dedup();
            assert_eq!(traces.len(), TRIES.len(), "{c0}");
        }
    }

    #[test]
    fn a_try_is_refused_where_its_lone_run_is() {
        let grids = crop_grids();
        let settings = searching(1.4);
        let kept = Kept::find(&settings, files(&grids), 0.25, fit::Allowance::run()).unwrap();
        for by in [8.0, 0.25] {
            let whole = lone(&settings, &grids, by, fit::Allowance::run()).unwrap();
            let trace: serde_json::Value = serde_json::from_str(&whole.trace.to_json()).unwrap();
            let spent = fit::Allowance {
                visits: whole
                    .effort
                    .iter()
                    .map(|(_, e)| e.work.skeleton + e.work.fit)
                    .sum(),
                points: whole.effort.iter().map(|(_, e)| e.points).sum(),
                trace_bytes: trace["layers"].as_array().unwrap()[1..]
                    .iter()
                    .map(|l| l["d"].as_str().unwrap().len() as u64)
                    .sum(),
                ..fit::Allowance::run()
            };
            let less = [
                fit::Allowance {
                    visits: spent.visits - 1,
                    ..spent
                },
                fit::Allowance {
                    points: spent.points - 1,
                    ..spent
                },
                fit::Allowance {
                    trace_bytes: spent.trace_bytes - 1,
                    ..spent
                },
            ];
            let tried = |allowed| kept.tried(by, allowed).map(|layers| kept.document(layers));
            assert_eq!(tried(spent).unwrap(), whole.trace, "{by}");
            for allowed in less {
                let alone = lone(&settings, &grids, by, allowed)
                    .unwrap_err()
                    .to_string();
                assert_eq!(tried(allowed).unwrap_err().to_string(), alone, "{by}");
            }
        }
    }

    /// comic-spec's `within` made of lone runs: the trace and `by`, or None if the coarsest is over the budget.
    fn within(
        settings: &Settings,
        grids: &[File],
        budget: u64,
        finest: f64,
    ) -> Option<(String, f64)> {
        let run = |by: f64| {
            lone(settings, grids, by, fit::Allowance::run())
                .unwrap()
                .trace
                .to_json()
        };
        let fits = |text: &String| text.len() as u64 <= budget;
        let (mut lo, mut hi) = (finest, 8.0);
        let mut best = run(hi);
        if !fits(&best) {
            return None;
        }
        let text = run(lo);
        if fits(&text) {
            return Some((text, lo));
        }
        let mut by = hi;
        for _ in 0..7 {
            let mid = f64::sqrt(lo * hi);
            let text = run(mid);
            if fits(&text) {
                (best, by, hi) = (text, mid, mid);
            } else {
                lo = mid;
            }
        }
        Some((best, by))
    }

    #[test]
    fn a_search_finds_what_lone_runs_find() {
        let grids = crop_grids();
        let settings = searching(1.4);
        let weight = |by: f64| {
            lone(&settings, &grids, by, fit::Allowance::run())
                .unwrap()
                .trace
                .to_json()
                .len() as u64
        };
        let (coarsest, finest) = (weight(8.0), weight(0.25));
        assert!(coarsest < finest);
        let mut means = 0;
        for (budget, from) in [
            (finest, 0.25),
            (finest + 100, 1.0),
            ((coarsest + finest) / 2, 0.25),
            (coarsest + 50, 1.0),
            (coarsest, 0.25),
            (coarsest - 1, 0.25),
        ] {
            let searched = search(&settings, bytes(&grids), budget, from);
            match within(&settings, &grids, budget, from) {
                Some((trace, by)) => {
                    let searched = searched.unwrap();
                    means += usize::from(![from, 8.0].contains(&by));
                    assert_eq!(
                        (searched.trace.to_json(), searched.by.to_bits()),
                        (trace, by.to_bits()),
                        "{budget}"
                    );
                }
                None => assert_eq!(
                    searched.unwrap_err().to_string(),
                    format!(
                        "budget: the coarsest trace, 8 times as coarse, is {coarsest} bytes, over the budget of {budget}"
                    )
                ),
            }
        }
        // the budgets between the ends are met by halving
        assert!(means >= 2, "{means}");
        // the finest fits, so it is what is found
        assert_eq!(
            search(&settings, bytes(&grids), finest, 0.25).unwrap().by,
            0.25
        );
    }

    #[test]
    fn a_search_tries_from_a_thousandth_to_8() {
        let grids = crop_grids();
        let settings = searching(1.0);
        for finest in [0.0, -1.0, 0.000_999, 1e-170, 8.5, f64::NAN] {
            let said = search(&settings, bytes(&grids), 1 << 30, finest)
                .unwrap_err()
                .to_string();
            assert!(
                said.starts_with("budget: the finest coarseness tried is "),
                "{said}"
            );
        }
        for finest in [FINEST, 8.0] {
            assert_eq!(
                search(&settings, bytes(&grids), 1 << 30, finest)
                    .unwrap()
                    .by,
                finest
            );
        }
    }

    #[test]
    fn finding_the_loops_is_refused_past_a_runs_points() {
        let grids = crop_grids();
        let settings = searching(1.0);
        let finest = lone(&settings, &grids, 0.25, fit::Allowance::run()).unwrap();
        let points: u64 = finest.effort.iter().map(|(_, e)| e.points).sum();
        let allowed = |points| fit::Allowance {
            points,
            ..fit::Allowance::run()
        };
        // the loops kept hold what the finest try holds, no more
        assert!(Kept::find(&settings, files(&grids), 0.25, allowed(points)).is_ok());
        let refused = search_within(&settings, files(&grids), 1 << 30, 0.25, allowed(points - 1))
            .unwrap_err();
        let said = refused.to_string();
        assert!(
            said.ends_with(&format!(
                "would hold more than {} points, the most a run may",
                points - 1
            )),
            "{said}"
        );
        // and as --errors json writes it: the layer, the limit and its value beside the same words
        let line: serde_json::Value = serde_json::from_str(&refused.json()).unwrap();
        let layer = line["layer"].as_str().unwrap();
        assert!(
            said.starts_with(&format!("work: tracing {layer} would")),
            "{said}"
        );
        assert_eq!(line["refused"], "work");
        assert_eq!(line["message"], said);
        assert_eq!(line["limit"], "points");
        assert_eq!(line["most"], points - 1);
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
            .files();
        let file = |name: &str| Ok(grids.iter().find(|(n, _)| n == name).unwrap().1.clone());
        let run = |keep, allowed| curves_within(&settings, from_files(file), keep, false, allowed);
        let refusal = |keep, allowed| run(keep, allowed).unwrap_err().to_string();
        let whole = run(Stages::Kept, fit::Allowance::unlimited()).unwrap();
        // what the run spends: its fit, its points, its path data (the paper's is not fitted) and its stage text
        let trace: serde_json::Value = serde_json::from_str(&whole.trace.to_json()).unwrap();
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
