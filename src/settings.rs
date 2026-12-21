//! What to do to one original: kento's own settings, version 1. Every size is in pixels, and every height is
//! given rather than worked out, so kento rounds nothing the caller has already rounded. A key kento doesn't
//! know is refused, so a misspelt setting can't pass unnoticed.
//!
//! One file serves every command. The pixel stage reads all but `names` and `curves`, which it checks and then
//! ignores; the curve stage reads those two, the frame, the inks and the sizes of the grids. The `rectify` command
//! reads only the frame and the `rectify` key, so its settings need no `inks` or `blocks`: an artwork has none
//! before its palette is chosen.
//!
//! A key that may be left out and has no default (an `Option` here) may also be given as `null`, read as left out;
//! one with a default may not. `schema/settings.schema.json` describes the file, and `tests/schema.rs` holds it to
//! `parse`, the limits below included.

use serde::Deserialize;

use crate::decode::MOST_SIDE;
use crate::error::Error;
pub use crate::window::MOST_WINDOW;

/// The one version of the settings kento reads.
pub const VERSION: u32 = 1;

/// The longest settings file read, in bytes. Settings are a few KB at most but for their boxes (`blocks.only`,
/// `curves.focus`), which have no count; this holds some 40,000. A longer file is refused, unread past it.
pub const MOST_SETTINGS_FILE: u64 = 1 << 20;

/// The most pixels `blocks`, `key` or the corners' size may have: 100 megapixels. It is below what an original may
/// have (`decode::MOST_PIXELS`), as the pixel work holds several pictures of these sizes at once.
pub const MOST_SIZE_PIXELS: u64 = 100_000_000;

/// The settings for tracing one artwork, as `schema/settings.schema.json` defines their JSON. Read them with
/// [`parse`], which checks them. A caller outside the crate can change them afterwards, so every entry point of the
/// engine checks them again ([`check`]).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Settings {
    /// Must be `VERSION`.
    pub version: u32,
    /// The size the trace is drawn at, width and height: the units `only`'s boxes are in.
    pub frame: [u32; 2],
    /// The inks, as `#RRGGBB`, in the order they are laid: the first is the paper. A pixel's ink in `blocks.pgm`
    /// is its index here. Absent or empty, there are none, and nothing can be sorted into inks.
    #[serde(default)]
    pub inks: Vec<Ink>,
    /// The colour space a pixel's nearest ink is found in.
    #[serde(default)]
    pub space: Space,
    /// How the original becomes the flat picture.
    #[serde(default)]
    pub rectify: Rectify,
    /// How the picture is sorted into inks; needed, with `inks`, by the pixel and curve stages.
    #[serde(default)]
    pub blocks: Option<Blocks>,
    /// How the picture is read for the line and the spray; needed by either.
    #[serde(default)]
    pub key: Option<Key>,
    /// The key block's line: the pixels darker than their neighbourhood.
    #[serde(default)]
    pub line: Option<Line>,
    /// The spray: the pixels lighter than their neighbourhood, on some inks only.
    #[serde(default)]
    pub spray: Option<Spray>,
    /// Each ink's name, in the order of `inks`: its layer's name in a trace. Needed by `curves`.
    #[serde(default)]
    pub names: Option<Vec<String>>,
    /// How the ink grid and the masks are traced.
    #[serde(default)]
    pub curves: Option<Curves>,
}

impl Default for Settings {
    /// Settings at `VERSION` with a frame of no area and nothing else: every key that has a default has it, and
    /// `check` refuses them until the frame is given.
    fn default() -> Settings {
        Settings {
            version: VERSION,
            frame: [0, 0],
            inks: Vec::new(),
            space: Space::default(),
            rectify: Rectify::default(),
            blocks: None,
            key: None,
            line: None,
            spray: None,
            names: None,
            curves: None,
        }
    }
}

/// An ink's colour.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct Ink(pub [u8; 3]);

impl TryFrom<String> for Ink {
    type Error = String;

    fn try_from(given: String) -> Result<Ink, String> {
        let hex = given
            .strip_prefix('#')
            .filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(|| format!("an ink is #RRGGBB, not {given:?}"))?;
        let channel =
            |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).expect("checked hex digits");
        Ok(Ink([channel(0), channel(2), channel(4)]))
    }
}

impl Ink {
    /// The ink as a trace writes it: `#RRGGBB`, in capitals however the settings spelt it.
    pub fn hex(self) -> String {
        let [r, g, b] = self.0;
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}

/// The colour space a pixel's nearest ink is found in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub enum Space {
    /// Nearest by distance in sRGB's own values.
    #[default]
    #[serde(rename = "sRGB")]
    Srgb,
    /// Nearest by distance in Oklab.
    Oklab,
}

/// How the original becomes the flat picture: cropped, pulled square and levelled, each only if asked.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Rectify {
    /// The part of the original that is the artwork, `[x0, y0, x1, y1]` in its pixels: one sheet of three.
    #[serde(default)]
    pub region: Option<[u32; 4]>,
    /// A photograph taken at an angle: where the picture's corners are, and the size it is pulled square to.
    #[serde(default)]
    pub corners: Option<Corners>,
    /// A photograph through glass: its black and white points, in percent.
    #[serde(default)]
    pub levelled: Option<[f64; 2]>,
    /// The colour brought back up after levelling, in percent; 100 leaves it.
    #[serde(default = "full")]
    pub saturation: f64,
}

fn full() -> f64 {
    100.0
}

impl Default for Rectify {
    fn default() -> Rectify {
        Rectify {
            region: None,
            corners: None,
            levelled: None,
            saturation: full(),
        }
    }
}

/// A photograph taken at an angle, pulled square.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Corners {
    /// The picture's corners in the original (in its region, if it has one), clockwise from the top left.
    pub points: [[f64; 2]; 4],
    /// The width and height the picture is pulled square to.
    pub size: [u32; 2],
}

/// How the picture is sorted into inks: the ink grid's size and its smoothing.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Blocks {
    /// The width the inks are sorted at.
    pub width: u32,
    /// The height the inks are sorted at.
    pub height: u32,
    /// The median window before the inks are mapped, odd; 0 is none.
    pub median: u32,
    /// The mode window after, on the inks, odd; 0 is none.
    pub mode: u32,
    /// Inks kept to boxes: outside them, their pixels go to the nearest ink that isn't so kept. The paper is
    /// never kept to boxes, so one ink is always free.
    #[serde(default)]
    pub only: Vec<Only>,
}

/// An ink kept to boxes.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Only {
    /// The ink, by its index in `inks`.
    pub ink: usize,
    /// The boxes it is kept to, `[x0, y0, x1, y1]` in the frame.
    pub boxes: Vec<[f64; 4]>,
}

/// How the picture is read for the line and the spray: the key grid's size and its windows.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Key {
    /// The width the line and the spray are found at.
    pub width: u32,
    /// The height the line and the spray are found at.
    pub height: u32,
    /// A median window before the line is looked for, odd; 0 is none.
    #[serde(default)]
    pub smooth: u32,
    /// The neighbourhood a pixel is compared with, odd.
    pub window: u32,
}

/// The line: the pixels darker than their neighbourhood.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Line {
    /// How much darker than its neighbourhood a pixel of the line is, in percent of full scale.
    pub threshold: f64,
}

/// The spray: the pixels lighter than their neighbourhood, on some inks only.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Spray {
    /// How much lighter than its neighbourhood a fleck is, in percent of full scale.
    pub threshold: f64,
    /// The inks a fleck may lie on, by their index in `inks`.
    pub over: Vec<usize>,
}

/// How the grids become a trace. A tolerance or an area is in pixels of the grid it is used on: the blocks' for
/// the inks, the key's for the line and the spray. Each is the trace's at a `coarseness` of 1, and is used times
/// the coarseness, an area times it twice.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Curves {
    /// How many of the trace's units one of the frame's is drawn as: the trace is the frame times this.
    pub grid: u32,
    /// The decimal places a coordinate is written to.
    #[serde(default)]
    pub decimals: u32,
    /// How far a curve may stray from the edge of an ink.
    pub tolerance: f64,
    /// The area under which a patch of an ink, or a hole in one, is left out.
    pub min_area: f64,
    /// How many times as loosely the grids are traced: each tolerance used is `tolerance * coarseness`, and each
    /// area `min_area * coarseness * coarseness`, in that order, as comic-spec's `sizes` works them out. 1, the
    /// default, changes nothing.
    #[serde(default = "one")]
    pub coarseness: f64,
    /// Where the trace is finer.
    #[serde(default)]
    pub focus: Option<Focus>,
    /// The line's layer, traced from `line.pgm`; the settings must have a `line`.
    #[serde(default)]
    pub line: Option<Over>,
    /// The spray's layer, traced from `spray.pgm`; the settings must have a `spray`.
    #[serde(default)]
    pub spray: Option<Over>,
}

impl Default for Curves {
    /// Every key that has a default has it, and the others are zero: `check` refuses the grid, which has none, until it
    /// is given.
    fn default() -> Curves {
        Curves {
            grid: 0,
            decimals: 0,
            tolerance: 0.0,
            min_area: 0.0,
            coarseness: one(),
            focus: None,
            line: None,
            spray: None,
        }
    }
}

/// Boxes traced finer than the rest. A run of an edge with a point in one is fitted `detail` times as closely,
/// and a patch with a point in one is kept from a smaller area: an ink's from `min_area` over `detail` squared,
/// the line's and the spray's from their `least`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Focus {
    /// `[x0, y0, x1, y1]` in the frame. `kento score` scores each on its own, and refuses boxes that cover more
    /// than `score::MOST_FOCUS_FRAMES` times the frame in all, each box and the frame with SSIM's window margin
    /// (`score::focus_checked`). `kento survey --focus` refuses boxes that cover more than that many times the
    /// picture at its size, with no margin (`survey_checked`).
    pub boxes: Vec<[f64; 4]>,
    /// How many times finer: 1 is no finer.
    pub detail: f64,
}

/// A layer laid over the inks, traced from a mask.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Over {
    /// The colour it is drawn in.
    pub fill: Ink,
    /// How far a curve may stray from the edge of the mask, in the key's pixels.
    pub tolerance: f64,
    /// The area under which a patch, or a hole, is left out, in the key's pixels.
    pub min_area: f64,
    /// The area a patch in the focus is kept from, `min_area` if that is smaller, whatever the coarseness.
    /// Without it or `speck`, `min_area` over the focus's `detail` squared.
    #[serde(default)]
    pub least: Option<f64>,
    /// The smallest patch kept in the focus at any coarseness: the area a patch in it is kept from is `min_area`
    /// over the focus's `detail` squared, or `speck` if that is larger, as comic-spec's `layers` works it out.
    /// Not with `least`.
    #[serde(default)]
    pub speck: Option<f64>,
}

/// The default coarseness.
fn one() -> f64 {
    1.0
}

/// Refuses settings of more than `MOST_SETTINGS_FILE` bytes, before they are parsed.
///
/// # Errors
///
/// `Error::Settings` if `bytes` is over `MOST_SETTINGS_FILE`.
pub fn within_file(bytes: u64) -> Result<(), Error> {
    if bytes > MOST_SETTINGS_FILE {
        return Err(Error::Settings(format!(
            "it is over {MOST_SETTINGS_FILE} bytes"
        )));
    }
    Ok(())
}

/// The settings in a JSON text, refused unless every one is valid.
///
/// # Errors
///
/// `Error::Settings` if the text is over `MOST_SETTINGS_FILE` bytes, isn't valid JSON, has a key kento doesn't know, or
/// fails [`check`].
pub fn parse(text: &str) -> Result<Settings, Error> {
    within_file(text.len() as u64)?;
    let settings: Settings =
        serde_json::from_str(text).map_err(|e| Error::Settings(e.to_string()))?;
    check(&settings)?;
    Ok(settings)
}

/// Refuses settings unless every one is valid: the checks `parse` makes, for settings a caller has built or changed
/// since. Each entry point of the engine makes them again before it uses the settings.
///
/// # Errors
///
/// `Error::Settings`, naming the first setting out of bounds.
///
/// # Examples
///
/// ```
/// use kento::{Error, Settings, settings};
///
/// // made by assignment: a frame is all a survey needs
/// let mut settings = Settings::default();
/// assert!(settings::check(&settings).is_err());
/// settings.frame = [600, 400];
/// assert!(settings::check(&settings).is_ok());
///
/// settings.version = 2;
/// assert!(matches!(settings::check(&settings), Err(Error::Settings(_))));
/// ```
pub fn check(s: &Settings) -> Result<(), Error> {
    let fail = |why: String| Err(Error::Settings(why));
    if s.version != VERSION {
        return fail(format!(
            "version {} is not read: kento reads version {VERSION}",
            s.version
        ));
    }
    if s.frame.contains(&0) {
        return fail("the frame has no area".into());
    }
    // no inks at all is allowed here, and refused by the commands that sort (`lib::sortable`)
    if !s.inks.is_empty() && !(2..=256).contains(&s.inks.len()) {
        return fail(format!(
            "there are {} inks: there must be 2 to 256",
            s.inks.len()
        ));
    }
    let ink = |i: usize, what: &str| {
        if i < s.inks.len() {
            Ok(())
        } else {
            Err(Error::Settings(format!(
                "{what} names ink {i}, and there are {}",
                s.inks.len()
            )))
        }
    };
    let r = &s.rectify;
    if let Some([x0, y0, x1, y1]) = r.region
        && (x0 >= x1 || y0 >= y1)
    {
        return fail(format!("the region {:?} has no area", [x0, y0, x1, y1]));
    }
    if let Some(c) = &r.corners {
        corners(c)?;
    }
    if let Some([black, white]) = r.levelled {
        if !(0.0 <= black && black < white && white <= 100.0) {
            return fail(format!(
                "levelled is {black}% to {white}%: it must rise within 0% to 100%"
            ));
        }
        if (black * 100.0).round() >= (white * 100.0).round() {
            return fail(format!(
                "levelled is {black}% to {white}%: they must differ by at least a hundredth of a percent"
            ));
        }
    }
    if !(0.0..=MOST_SATURATION).contains(&r.saturation) {
        return fail(format!(
            "saturation is {}%: it must be 0% to {MOST_SATURATION}%",
            r.saturation
        ));
    }
    if let Some(b) = &s.blocks {
        sized("blocks", b.width, b.height)?;
        window("blocks.median", b.median, true)?;
        window("blocks.mode", b.mode, true)?;
        for (n, only) in b.only.iter().enumerate() {
            ink(only.ink, "blocks.only")?;
            if b.only[..n].iter().any(|o| o.ink == only.ink) {
                return fail(format!("blocks.only names ink {} twice", only.ink));
            }
            if only.ink == 0 {
                return fail("blocks.only names the paper, ink 0".into());
            }
            // the JSON can't hold a value that is not finite, so only a caller who changed the settings can
            if only.boxes.iter().flatten().any(|v| !v.is_finite()) {
                return fail(format!(
                    "blocks.only has a box for ink {} with a value that is not finite",
                    only.ink
                ));
            }
        }
    }
    match &s.key {
        Some(k) => {
            sized("key", k.width, k.height)?;
            window("key.smooth", k.smooth, true)?;
            window("key.window", k.window, false)?;
        }
        None if s.line.is_some() || s.spray.is_some() => {
            return fail("a line or a spray needs key".into());
        }
        None => {}
    }
    for (what, threshold) in [
        ("line", s.line.as_ref().map(|l| l.threshold)),
        ("spray", s.spray.as_ref().map(|p| p.threshold)),
    ] {
        if let Some(t) = threshold
            && !(0.0..=100.0).contains(&t)
        {
            return fail(format!("{what}.threshold is {t}%: it must be 0% to 100%"));
        }
    }
    if let Some(spray) = &s.spray {
        for &i in &spray.over {
            ink(i, "spray.over")?;
        }
    }
    if let Some(names) = &s.names {
        named(names, s.inks.len())?;
    }
    if let Some(c) = &s.curves {
        if s.names.is_none() {
            return fail("curves needs names, one for each ink".into());
        }
        curves(c, s)?;
    }
    Ok(())
}

/// The most of the trace's units to one of the frame's.
pub const MOST_GRID: u32 = 256;

/// The most decimal places a coordinate is written to.
pub const MOST_DECIMALS: u32 = 4;

/// The longest side a trace may have, in the units its numbers are written in (the frame times the grid, times
/// ten for each decimal place): 2 to the 53rd, so every coordinate is a whole number a float holds exactly.
pub const MOST_UNITS: u64 = 1 << 53;

/// The loosest a curve may be fitted, in pixels: beyond any grid's side.
pub const MOST_TOLERANCE: f64 = 1e6;

/// The largest area a patch may be asked to have, in pixels: beyond any grid's.
pub const MOST_AREA: f64 = 1e12;

/// The most `curves.coarseness` may be: far beyond comic-spec's coarsest, eight times its roughest level's 4.2. A
/// search tries up to eight times the setting, so a size may be used up to 8,000 times over, which stays finite.
pub const MOST_COARSENESS: f64 = 1000.0;

/// The most times finer a focus may be traced.
pub const MOST_DETAIL: f64 = 16.0;

/// The longest name an ink may have, in characters.
pub const MOST_NAME: usize = 64;

/// The layers a trace names itself: no ink may take one of these.
pub const OVERS: [&str; 2] = ["line", "spray"];

/// A name for each ink, each plain enough to be written into JSON as it stands, and no two layers alike.
fn named(names: &[String], inks: usize) -> Result<(), Error> {
    let fail = |why: String| Err(Error::Settings(why));
    if names.len() != inks {
        return fail(format!(
            "names holds {}, and there are {inks} inks: each ink has one name",
            names.len()
        ));
    }
    for (n, name) in names.iter().enumerate() {
        let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
        if name.is_empty() || name.len() > MOST_NAME || !name.bytes().all(plain) {
            return fail(format!(
                "the name {name:?} isn't 1 to {MOST_NAME} letters, digits, - or _"
            ));
        }
        if OVERS.contains(&name.as_str()) {
            return fail(format!(
                "an ink is named {name}, which is a layer over the inks"
            ));
        }
        if names[..n].contains(name) {
            return fail(format!("two inks are named {name}"));
        }
    }
    Ok(())
}

fn curves(c: &Curves, s: &Settings) -> Result<(), Error> {
    let fail = |why: String| Err(Error::Settings(why));
    if !(1..=MOST_GRID).contains(&c.grid) {
        return fail(format!(
            "curves.grid is {}: it must be 1 to {MOST_GRID}",
            c.grid
        ));
    }
    if c.decimals > MOST_DECIMALS {
        return fail(format!(
            "curves.decimals is {}: it must be at most {MOST_DECIMALS}",
            c.decimals
        ));
    }
    let side = u64::from(s.frame[0].max(s.frame[1]));
    if side * u64::from(c.grid) * 10u64.pow(c.decimals) > MOST_UNITS {
        return fail(format!(
            "a frame of {} × {} at a grid of {} to {} decimal places is over {MOST_UNITS} units a side",
            s.frame[0], s.frame[1], c.grid, c.decimals
        ));
    }
    let within = |what: &str, value: f64, most: f64| {
        if (0.0..=most).contains(&value) {
            Ok(())
        } else {
            Err(Error::Settings(format!(
                "{what} is {value}: it must be 0 to {most}"
            )))
        }
    };
    within("curves.tolerance", c.tolerance, MOST_TOLERANCE)?;
    within("curves.min_area", c.min_area, MOST_AREA)?;
    within("curves.coarseness", c.coarseness, MOST_COARSENESS)?;
    if let Some(focus) = &c.focus {
        if !(1.0..=MOST_DETAIL).contains(&focus.detail) {
            return fail(format!(
                "curves.focus.detail is {}: it must be 1 to {MOST_DETAIL}",
                focus.detail
            ));
        }
        // `abs() > MOST_REACH` is false for NaN, so a value that is not finite is refused first
        if focus
            .boxes
            .iter()
            .flatten()
            .any(|v| !v.is_finite() || v.abs() > MOST_REACH)
        {
            return fail(format!(
                "curves.focus.boxes reach more than {MOST_REACH} from the origin"
            ));
        }
        // as comic-spec's `entered` refuses it, which asks for `x0 < x1` and `y0 < y1`
        if let Some(b) = focus.boxes.iter().find(|b| b[0] >= b[2] || b[1] >= b[3]) {
            return fail(format!("curves.focus.boxes has {b:?}, which has no area"));
        }
    }
    for (what, over, found) in [
        ("line", &c.line, s.line.is_some()),
        ("spray", &c.spray, s.spray.is_some()),
    ] {
        let Some(over) = over else { continue };
        if !found {
            return fail(format!(
                "curves.{what} traces the {what}, which the settings don't ask for"
            ));
        }
        within(
            &format!("curves.{what}.tolerance"),
            over.tolerance,
            MOST_TOLERANCE,
        )?;
        within(&format!("curves.{what}.min_area"), over.min_area, MOST_AREA)?;
        if let Some(least) = over.least {
            within(&format!("curves.{what}.least"), least, MOST_AREA)?;
        }
        if let Some(speck) = over.speck {
            within(&format!("curves.{what}.speck"), speck, MOST_AREA)?;
            if over.least.is_some() {
                return fail(format!("curves.{what} has both least and speck: give one"));
            }
        }
    }
    Ok(())
}

/// How far from the origin a corner may lie, in pixels, a side: far beyond any picture kento reads, so a corner
/// further out is a mistake.
pub const MOST_REACH: f64 = 1_048_576.0;

/// The sine of the least turn a corner may make: about 0.06°, so a corner is a corner and not a point on a straight
/// edge.
pub const MOST_FLAT: f64 = 1e-3;

/// The most saturation asked for, in percent.
pub const MOST_SATURATION: f64 = 1000.0;

/// Corners within reach, convex and clockwise, so the map from the square onto them is defined over the whole
/// square, and a size no larger than kento works at.
fn corners(c: &Corners) -> Result<(), Error> {
    let [width, height] = c.size;
    sized("the corners' size", width, height)?;
    if c.points.iter().flatten().any(|v| v.abs() > MOST_REACH) {
        return Err(Error::Settings(format!(
            "the corners {:?} reach more than {MOST_REACH} pixels from the origin",
            c.points
        )));
    }
    // Each corner must turn right by more than a sliver: the sine of the turn over MOST_FLAT, compared squared, so
    // three points meant to lie in a line are refused however their decimals round.
    let p = c.points;
    let turns_right = (0..4).all(|i| {
        let ([ax, ay], [bx, by], [cx, cy]) = (p[i], p[(i + 1) % 4], p[(i + 2) % 4]);
        let (ux, uy, vx, vy) = (bx - ax, by - ay, cx - bx, cy - by);
        let cross = ux * vy - uy * vx;
        cross > 0.0
            && cross * cross > MOST_FLAT * MOST_FLAT * (ux * ux + uy * uy) * (vx * vx + vy * vy)
    });
    if !turns_right {
        return Err(Error::Settings(format!(
            "the corners {:?} aren't a convex quadrilateral given clockwise from the top left",
            c.points
        )));
    }
    Ok(())
}

/// A size in the settings with area, at most `MOST_SIDE` a side and `MOST_SIZE_PIXELS` in all.
fn sized(what: &str, width: u32, height: u32) -> Result<(), Error> {
    within_size(what, width, height).map_err(Error::Settings)
}

/// Why a size has no area, or is over `MOST_SIDE` a side or `MOST_SIZE_PIXELS` in all, if it is: the bounds on
/// every size kento resizes to, whether the settings give it or the caller asks for it.
pub(crate) fn within_size(what: &str, width: u32, height: u32) -> Result<(), String> {
    within_sides(what, u64::from(width), u64::from(height))
}

/// `within_size` for sides that may be past what a `u32` holds, such as a trace's width in its units.
pub(crate) fn within_sides(what: &str, width: u64, height: u64) -> Result<(), String> {
    if width == 0 || height == 0 {
        return Err(format!("{what} is {width} × {height}: it has no area"));
    }
    // the product only once both sides are within MOST_SIDE, so it can't overflow
    if width.max(height) > u64::from(MOST_SIDE) || width * height > MOST_SIZE_PIXELS {
        return Err(format!(
            "{what} is {width} × {height}: it must be at most {MOST_SIDE} a side and {MOST_SIZE_PIXELS} pixels in all"
        ));
    }
    Ok(())
}

fn window(what: &str, size: u32, none_allowed: bool) -> Result<(), Error> {
    match size {
        0 if none_allowed => Ok(()),
        n if n > MOST_WINDOW => Err(Error::Settings(format!(
            "{what} is {n}: a window is at most {MOST_WINDOW}"
        ))),
        n if n % 2 == 1 => Ok(()),
        n => Err(Error::Settings(format!(
            "{what} is {n}: a window is odd{}",
            if none_allowed { ", or 0 for none" } else { "" }
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEAST: &str = r##"{"version": 1, "frame": [600, 400], "inks": ["#F7E8D0", "#1B2A4A"],
                             "blocks": {"width": 300, "height": 200, "median": 7, "mode": 7}}"##;

    fn with(change: impl FnOnce(&mut serde_json::Value)) -> String {
        let mut v: serde_json::Value = serde_json::from_str(LEAST).unwrap();
        change(&mut v);
        v.to_string()
    }

    fn refused(text: &str) -> String {
        match parse(text) {
            Err(Error::Settings(why)) => why,
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn settings_over_their_most_bytes_are_refused() {
        let padded = |bytes: u64| LEAST.to_string() + &" ".repeat(bytes as usize - LEAST.len());
        assert!(parse(&padded(MOST_SETTINGS_FILE)).is_ok());
        assert_eq!(
            refused(&padded(MOST_SETTINGS_FILE + 1)),
            "it is over 1048576 bytes"
        );
    }

    #[test]
    fn the_least_settings_are_read_with_defaults() {
        let s = parse(LEAST).unwrap();
        assert_eq!(s.inks, [Ink([0xF7, 0xE8, 0xD0]), Ink([0x1B, 0x2A, 0x4A])]);
        assert_eq!(s.space, Space::Srgb);
        assert_eq!(s.rectify, Rectify::default());
        assert_eq!(s.rectify.saturation, 100.0);
        assert!(s.key.is_none() && s.line.is_none() && s.spray.is_none());
    }

    #[test]
    fn every_part_is_read() {
        let text = with(|v| {
            v["space"] = "Oklab".into();
            v["rectify"] = serde_json::json!({"region": [10, 20, 610, 420], "levelled": [2, 98], "saturation": 120,
                                              "corners": {"points": [[0, 0], [5, 0], [5, 5], [0, 5]], "size": [600, 400]}});
            v["blocks"]["only"] = serde_json::json!([{"ink": 1, "boxes": [[0, 0, 100, 50.5]]}]);
            v["inks"] = serde_json::json!(["#ffffff", "#000000", "#808080"]);
            v["key"] = serde_json::json!({"width": 600, "height": 400, "smooth": 3, "window": 25});
            v["line"] = serde_json::json!({"threshold": 9});
            v["spray"] = serde_json::json!({"threshold": 9.5, "over": [2]});
        });
        let s = parse(&text).unwrap();
        assert_eq!(s.space, Space::Oklab);
        assert_eq!(s.rectify.region, Some([10, 20, 610, 420]));
        assert_eq!(s.rectify.corners.as_ref().unwrap().size, [600, 400]);
        assert_eq!(s.blocks.unwrap().only[0].boxes[0][3], 50.5);
        assert_eq!(s.key.as_ref().unwrap().smooth, 3);
        assert_eq!(s.spray.as_ref().unwrap().over, [2]);
    }

    /// The least settings with names, a key, a line and a spray, and `curves` as given.
    fn traced(curves: serde_json::Value) -> String {
        with(|v| {
            v["names"] = serde_json::json!(["paper", "ink"]);
            v["key"] = serde_json::json!({"width": 60, "height": 40, "window": 5});
            v["line"] = serde_json::json!({"threshold": 9});
            v["spray"] = serde_json::json!({"threshold": 9, "over": [1]});
            v["curves"] = curves;
        })
    }

    fn least_curves() -> serde_json::Value {
        serde_json::json!({"grid": 2, "tolerance": 1.3, "min_area": 12})
    }

    #[test]
    fn curves_are_read_with_defaults() {
        let s = parse(&traced(least_curves())).unwrap();
        let c = s.curves.unwrap();
        assert_eq!((c.grid, c.decimals), (2, 0));
        assert_eq!((c.tolerance, c.min_area, c.coarseness), (1.3, 12.0, 1.0));
        assert!(c.focus.is_none() && c.line.is_none() && c.spray.is_none());
        assert_eq!(s.names.unwrap(), ["paper", "ink"]);
    }

    #[test]
    fn every_part_of_curves_is_read() {
        let mut curves = least_curves();
        curves["decimals"] = 1.into();
        curves["focus"] = serde_json::json!({"boxes": [[64, 11.5, 79, 45]], "detail": 3});
        curves["line"] =
            serde_json::json!({"fill": "#1b2a4a", "tolerance": 0.9, "min_area": 4, "least": 1.2});
        curves["spray"] =
            serde_json::json!({"fill": "#F7E8D0", "tolerance": 0.9, "min_area": 2, "speck": 2});
        curves["coarseness"] = 1.4.into();
        let c = parse(&traced(curves)).unwrap().curves.unwrap();
        assert_eq!((c.decimals, c.coarseness), (1, 1.4));
        let focus = c.focus.unwrap();
        assert_eq!((focus.boxes[0][1], focus.detail), (11.5, 3.0));
        let line = c.line.unwrap();
        assert_eq!(line.fill.hex(), "#1B2A4A");
        assert_eq!(line.least, Some(1.2));
        let spray = c.spray.unwrap();
        assert_eq!(
            (spray.least, spray.speck, line.speck),
            (None, Some(2.0), None)
        );
    }

    #[test]
    fn a_line_takes_a_least_or_a_speck_not_both() {
        let mut curves = least_curves();
        curves["line"] = serde_json::json!(
            {"fill": "#000000", "tolerance": 1, "min_area": 4, "least": 1, "speck": 1});
        assert!(refused(&traced(curves)).contains("curves.line has both least and speck"));
        let mut curves = least_curves();
        curves["spray"] =
            serde_json::json!({"fill": "#000000", "tolerance": 1, "min_area": 4, "speck": -1});
        assert!(refused(&traced(curves)).contains("curves.spray.speck is -1"));
    }

    #[test]
    fn the_pixel_stage_takes_settings_with_names_alone() {
        assert!(parse(&with(|v| v["names"] = serde_json::json!(["paper", "ink"]))).is_ok());
    }

    #[test]
    fn curves_need_a_name_for_each_ink() {
        let unnamed = with(|v| v["curves"] = least_curves());
        assert!(refused(&unnamed).contains("curves needs names"));
        let short = with(|v| v["names"] = serde_json::json!(["paper"]));
        assert!(refused(&short).contains("names holds 1, and there are 2 inks"));
    }

    #[test]
    fn a_name_is_plain_and_its_own() {
        let names = |a: &str, b: &str| with(|v| v["names"] = serde_json::json!([a, b]));
        assert!(refused(&names("paper", "paper")).contains("two inks are named paper"));
        assert!(refused(&names("paper", "line")).contains("named line"));
        assert!(refused(&names("paper", "")).contains("isn't 1 to 64"));
        assert!(refused(&names("paper", "deep sea")).contains("isn't 1 to 64"));
        assert!(refused(&names("paper", "a\"b")).contains("isn't 1 to 64"));
        assert!(refused(&names("paper", "blå")).contains("isn't 1 to 64"));
        assert!(refused(&names("paper", &"a".repeat(65))).contains("isn't 1 to 64"));
        assert!(parse(&names("paper", &"a".repeat(64))).is_ok());
        assert!(parse(&names("Paper_2", "deep-sea")).is_ok());
    }

    #[test]
    fn an_unknown_key_in_curves_is_refused() {
        let mut curves = least_curves();
        curves["tolerence"] = 1.into();
        assert!(refused(&traced(curves)).contains("unknown field `tolerence`"));
        let mut curves = least_curves();
        curves["focus"] = serde_json::json!({"boxes": [], "detail": 2, "least": 1});
        assert!(refused(&traced(curves)).contains("unknown field `least`"));
        let mut curves = least_curves();
        curves["line"] =
            serde_json::json!({"fill": "#000000", "tolerance": 1, "min_area": 1, "ink": 1});
        assert!(refused(&traced(curves)).contains("unknown field `ink`"));
    }

    #[test]
    fn the_curves_numbers_are_bounded() {
        let set = |key: &str, value: serde_json::Value| {
            let mut curves = least_curves();
            curves[key] = value;
            traced(curves)
        };
        assert!(refused(&set("grid", 0.into())).contains("curves.grid is 0"));
        assert!(refused(&set("grid", 257.into())).contains("curves.grid is 257"));
        assert!(parse(&set("grid", 256.into())).is_ok());
        assert!(refused(&set("decimals", 5.into())).contains("curves.decimals is 5"));
        assert!(parse(&set("decimals", 4.into())).is_ok());
        assert!(refused(&set("tolerance", (-0.1).into())).contains("curves.tolerance is -0.1"));
        assert!(refused(&set("tolerance", 1e7.into())).contains("curves.tolerance is 10000000"));
        assert!(parse(&set("tolerance", 0.into())).is_ok());
        assert!(refused(&set("min_area", (-1).into())).contains("curves.min_area is -1"));
        assert!(refused(&set("min_area", 1e13.into())).contains("curves.min_area"));
        assert!(refused(&set("coarseness", (-1).into())).contains("curves.coarseness is -1"));
        assert!(refused(&set("coarseness", 1001.into())).contains("curves.coarseness is 1001"));
        assert!(parse(&set("coarseness", 1000.into())).is_ok());
        // a number JSON can't hold as a float is refused by the parser
        let huge = traced(least_curves()).replace("1.3", "1e999");
        assert!(refused(&huge).contains("out of range"));
    }

    #[test]
    fn a_trace_stays_within_whole_floats() {
        let wide = with(|v| {
            v["names"] = serde_json::json!(["paper", "ink"]);
            v["frame"] = serde_json::json!([4_000_000_000u32, 400]);
            v["curves"] =
                serde_json::json!({"grid": 256, "decimals": 4, "tolerance": 1, "min_area": 1});
        });
        assert!(refused(&wide).contains("units a side"));
    }

    #[test]
    fn a_focus_is_1_to_16_times_finer_in_boxes_within_reach() {
        let focus = |boxes: serde_json::Value, detail: f64| {
            let mut curves = least_curves();
            curves["focus"] = serde_json::json!({"boxes": boxes, "detail": detail});
            traced(curves)
        };
        let boxes = serde_json::json!([[0, 0, 10, 10]]);
        assert!(parse(&focus(boxes.clone(), 1.0)).is_ok());
        assert!(parse(&focus(boxes.clone(), 16.0)).is_ok());
        assert!(refused(&focus(boxes.clone(), 0.5)).contains("detail is 0.5"));
        assert!(refused(&focus(boxes, 16.5)).contains("detail is 16.5"));
        let far = serde_json::json!([[0, 0, 2e6, 10]]);
        assert!(refused(&focus(far, 2.0)).contains("reach more than"));
        // left above right, or top below bottom, or a line
        for b in [[10, 0, 0, 10], [0, 10, 10, 0], [5, 0, 5, 10]] {
            let boxes = serde_json::json!([[0, 0, 10, 10], b]);
            assert!(refused(&focus(boxes, 2.0)).contains("which has no area"));
        }
    }

    #[test]
    fn an_over_layer_needs_its_mask_and_bounded_numbers() {
        let over = serde_json::json!({"fill": "#000000", "tolerance": 1, "min_area": 1});
        let unasked = with(|v| {
            v["names"] = serde_json::json!(["paper", "ink"]);
            v["curves"] = least_curves();
            v["curves"]["line"] = over.clone();
        });
        assert!(refused(&unasked).contains("curves.line traces the line"));
        let set = |layer: &str, key: &str, value: serde_json::Value| {
            let mut curves = least_curves();
            curves[layer] = over.clone();
            curves[layer][key] = value;
            traced(curves)
        };
        assert!(refused(&set("line", "tolerance", (-1).into())).contains("curves.line.tolerance"));
        assert!(refused(&set("spray", "min_area", 1e13.into())).contains("curves.spray.min_area"));
        assert!(refused(&set("spray", "least", (-1).into())).contains("curves.spray.least"));
        assert!(refused(&set("line", "fill", "black".into())).contains("#RRGGBB"));
        assert!(parse(&set("line", "least", 0.into())).is_ok());
    }

    #[test]
    fn a_float_is_read_as_the_double_its_text_names() {
        // Each of the first four is read a unit in the last place off without serde_json's `float_roundtrip`;
        // the rest are floats as Python's `json.dumps` writes them.
        for (text, bits) in [
            ("15.756888081485073", 15.756888081485073_f64.to_bits()),
            ("19.360968037342534", 19.360968037342534_f64.to_bits()),
            ("26.248666599717282", 26.248666599717282_f64.to_bits()),
            ("14.339388634127399", 14.339388634127399_f64.to_bits()),
            ("1.95", 0x3fff333333333333),
            ("0.30000000000000004", 0x3fd3333333333334),
            ("1e-06", 0x3eb0c6f7a0b5ed8d),
            ("11.99952", 0x4027ffc115df6556),
        ] {
            let read = parse(&traced(least_curves()).replace("1.3", text)).unwrap();
            assert_eq!(read.curves.unwrap().tolerance.to_bits(), bits, "{text}");
        }
    }

    #[test]
    fn an_unknown_key_is_refused() {
        assert!(refused(&with(|v| v["median"] = 7.into())).contains("unknown field `median`"));
        assert!(
            refused(&with(|v| v["blocks"]["meadian"] = 7.into()))
                .contains("unknown field `meadian`")
        );
    }

    #[test]
    fn another_version_is_refused() {
        assert!(refused(&with(|v| v["version"] = 2.into())).contains("version 2"));
    }

    #[test]
    fn an_ink_must_be_six_hex_digits() {
        assert!(refused(&with(|v| v["inks"][1] = "#12345".into())).contains("#RRGGBB"));
        assert!(refused(&with(|v| v["inks"][1] = "1B2A4A".into())).contains("#RRGGBB"));
        assert!(refused(&with(|v| v["inks"][1] = "#1B2A4G".into())).contains("#RRGGBB"));
    }

    #[test]
    fn one_ink_is_too_few() {
        assert!(
            refused(&with(|v| v["inks"] = serde_json::json!(["#FFFFFF"]))).contains("2 to 256")
        );
    }

    #[test]
    fn inks_and_blocks_may_be_left_out() {
        let bare = parse(r#"{"version": 1, "frame": [600, 400]}"#).unwrap();
        assert!(bare.inks.is_empty() && bare.blocks.is_none());
        let none = with(|v| v["inks"] = serde_json::json!([]));
        assert!(parse(&none).unwrap().inks.is_empty());
        // what names an ink is still checked against the inks there are
        let only = with(|v| {
            v["inks"] = serde_json::json!([]);
            v["blocks"]["only"] = serde_json::json!([{"ink": 1, "boxes": []}]);
        });
        assert!(refused(&only).contains("blocks.only names ink 1, and there are 0"));
        let spray = r#"{"version": 1, "frame": [600, 400], "key": {"width": 60, "height": 40, "window": 5},
                        "spray": {"threshold": 5, "over": [0]}}"#;
        assert!(refused(spray).contains("spray.over names ink 0, and there are 0"));
    }

    #[test]
    fn a_window_is_odd_or_none() {
        assert!(
            refused(&with(|v| v["blocks"]["median"] = 6.into())).contains("blocks.median is 6")
        );
        assert!(parse(&with(|v| v["blocks"]["median"] = 0.into())).is_ok());
        assert!(parse(&with(|v| v["blocks"]["median"] = 255.into())).is_ok());
        assert!(
            refused(&with(|v| v["blocks"]["mode"] = 257.into()))
                .contains("blocks.mode is 257: a window is at most 255")
        );
        let no_window =
            with(|v| v["key"] = serde_json::json!({"width": 60, "height": 40, "window": 0}));
        assert!(refused(&no_window).contains("key.window is 0: a window is odd"));
    }

    #[test]
    fn the_sizes_worked_at_stop_at_100_megapixels() {
        assert!(
            refused(&with(|v| v["blocks"]["width"] = 16_385.into()))
                .contains("blocks is 16385 × 200")
        );
        let key = |width: u32| {
            with(|v| v["key"] = serde_json::json!({"width": width, "height": 10_000, "window": 5}))
        };
        assert!(parse(&key(10_000)).is_ok());
        // an original that size is read: the sizes worked at have their own, lower limit
        assert!(refused(&key(10_001)).contains("100000000 pixels in all"));
    }

    #[test]
    fn a_line_needs_key() {
        assert!(
            refused(&with(|v| v["line"] = serde_json::json!({"threshold": 9})))
                .contains("needs key")
        );
    }

    #[test]
    fn an_ink_named_must_exist() {
        let text = with(|v| {
            v["key"] = serde_json::json!({"width": 60, "height": 40, "window": 5});
            v["spray"] = serde_json::json!({"threshold": 9, "over": [2]});
        });
        assert!(refused(&text).contains("spray.over names ink 2"));
    }

    #[test]
    fn only_may_keep_every_ink_but_the_paper() {
        let text = with(|v| v["blocks"]["only"] = serde_json::json!([{"ink": 1, "boxes": []}]));
        assert_eq!(parse(&text).unwrap().blocks.unwrap().only[0].ink, 1);
    }

    #[test]
    fn only_is_never_the_paper() {
        let text = with(|v| v["blocks"]["only"] = serde_json::json!([{"ink": 0, "boxes": []}]));
        assert!(refused(&text).contains("names the paper"));
    }

    #[test]
    fn a_region_has_area() {
        let text = with(|v| v["rectify"] = serde_json::json!({"region": [10, 0, 10, 50]}));
        assert!(refused(&text).contains("has no area"));
    }

    #[test]
    fn levels_rise() {
        let text = with(|v| v["rectify"] = serde_json::json!({"levelled": [60, 40]}));
        assert!(refused(&text).contains("must rise"));
    }

    #[test]
    fn levels_differ_by_a_hundredth_of_a_percent() {
        let text = with(|v| v["rectify"] = serde_json::json!({"levelled": [50.001, 50.004]}));
        assert!(refused(&text).contains("at least a hundredth"));
        let text = with(|v| v["rectify"] = serde_json::json!({"levelled": [50, 50.01]}));
        assert!(parse(&text).is_ok());
    }

    #[test]
    fn saturation_is_0_to_1000_percent() {
        for (percent, ok) in [(-1.0, false), (0.0, true), (1000.0, true), (1000.5, false)] {
            let text = with(|v| v["rectify"] = serde_json::json!({ "saturation": percent }));
            assert_eq!(parse(&text).is_ok(), ok, "{percent}");
        }
    }

    fn with_corners(points: serde_json::Value, size: [u32; 2]) -> String {
        with(|v| v["rectify"] = serde_json::json!({"corners": {"points": points, "size": size}}))
    }

    #[test]
    fn corners_are_a_convex_quadrilateral_clockwise() {
        let square = serde_json::json!([[0, 0], [10, 0], [10, 10], [0, 10]]);
        assert!(parse(&with_corners(square, [10, 10])).is_ok());
        let leaning = serde_json::json!([[198, 301], [971, 292], [976, 1285], [200, 1287]]);
        assert!(parse(&with_corners(leaning, [800, 1000])).is_ok());
        for wrong in [
            serde_json::json!([[0, 0], [0, 10], [10, 10], [10, 0]]), // anticlockwise
            serde_json::json!([[0, 0], [10, 10], [10, 0], [0, 10]]), // crossed
            serde_json::json!([[0, 0], [10, 0], [2, 2], [0, 10]]),   // a corner pushed in
            serde_json::json!([[0, 0], [5, 0], [10, 0], [0, 10]]),   // three in a line
            // three in a line as decimals give them, the first turn rounding to 5.6e-17 rather than 0
            serde_json::json!([
                [0.1, 0.30000000000000004],
                [0.2, 0.6000000000000001],
                [1.6, 4.800000000000001],
                [0.0, 500.0]
            ]),
            serde_json::json!([[0, 0], [1000, 0], [2000, 0.5], [0, 1000]]), // a turn of 0.03°
        ] {
            assert!(refused(&with_corners(wrong, [10, 10])).contains("convex quadrilateral"));
        }
    }

    #[test]
    fn corners_stay_within_reach() {
        let far = serde_json::json!([[0, 0], [2e6, 0], [2e6, 10], [0, 10]]);
        assert!(refused(&with_corners(far, [10, 10])).contains("reach more than"));
    }

    #[test]
    fn the_corners_size_stops_at_100_megapixels() {
        let square = serde_json::json!([[0, 0], [10, 0], [10, 10], [0, 10]]);
        assert!(refused(&with_corners(square.clone(), [16_385, 10])).contains("at most 16384"));
        assert!(parse(&with_corners(square.clone(), [10_000, 10_000])).is_ok());
        assert!(refused(&with_corners(square.clone(), [10_001, 10_000])).contains("at most 16384"));
        assert!(refused(&with_corners(square, [0, 10])).contains("has no area"));
    }
}
