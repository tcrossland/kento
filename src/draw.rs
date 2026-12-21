//! A trace drawn as a picture: each layer's path data filled even-odd, anti-aliased, and laid over the layers below
//! it, as comic-spec's renderer and `rsvg-convert` draw a trace, but in integers throughout, so every platform draws
//! the same bytes.
//!
//! The trace is read as untrusted. Its path data must be the form kento writes (`schema/trace.schema.json`), each
//! number read as an exact whole number of 10^-4 units. Each point is scaled to 1/256 of a pixel with one rounding;
//! each cubic is flattened into lines at fixed steps of its parameter, each point rounded once. Each line is clipped
//! to the canvas and walked a row, then a cell, at a time, adding the area it covers to the cells it crosses
//! (FreeType's cells, in one buffer); a running sum along each row then gives each pixel's area, folded even-odd.
//! A run is held to `MOST_DRAW_STEPS`, counted the same on every platform.
//!
//! The fold is of a pixel's mean winding, as FreeType's is, not of each point's. It is exact where a pixel holds at
//! most two windings next to each other, such as 0 and 1, or 1 and a hole's 0 or 2. Where three meet in one pixel
//! (loops that cross, or a ring thinner than a pixel), that pixel's coverage can be far off. kento's own traces
//! are loops that don't cross, and on the test traces the drawing is within 26 levels of `rsvg-convert`'s, at
//! edges.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Limit};
use crate::fit::MOST_TRACE_BYTES;
use crate::raster::{Grey, Rgb};
use crate::settings::{Ink, within_sides, within_size};
use crate::trace::{Layer, Trace};

/// The longest trace file read: the path data a trace may hold, and a mebibyte for the rest (names and fills).
pub const MOST_TRACE_FILE: u64 = MOST_TRACE_BYTES + (1 << 20);

/// The most steps a drawing may take, each about a nanosecond in `kento.wasm`: a step for each byte of path data
/// and for each pixel of each layer emptied and again laid, `POINT_STEPS` for each point read and scaled,
/// `LINE_STEPS` for each line a path is flattened into, and `CELL_STEPS` for each piece of a line within one cell.
pub const MOST_DRAW_STEPS: u64 = 1 << 32;

/// The steps a point is charged for being read and scaled.
const POINT_STEPS: u64 = 40;

/// The steps a piece of a line within one cell is charged.
const CELL_STEPS: u64 = 6;

/// The steps a line is charged, before its pieces.
const LINE_STEPS: u64 = 12;

/// The longest side a trace may give, in its units, as the schema has it: 2^53.
const MOST_UNITS: u64 = 1 << 53;

/// Subpixels a pixel, a side: points are held in 1/256 of a pixel.
const ONE: i64 = 256;

/// A whole pixel's area in the cells' units: 2 × 256 × 256.
const FULL: u32 = 1 << 17;

/// How far from the canvas a point may lie, in 1/256 of a pixel: 2^32 pixels.
const MOST_REACH: i128 = (ONE as i128) << 32;

/// The most lines a cubic is flattened into.
const MOST_LINES: i128 = 1024;

/// The furthest a flattened cubic strays from its lines, in 1/256 of a pixel: a sixteenth of a pixel.
const TOLERANCE: i128 = 16;

/// The decimal places a number may have; its value is read in units of 10^-4.
const DECIMALS: u32 = 4;

/// A trace's JSON as `schema/trace.schema.json` defines it, version 1, before its parts are checked.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Json {
    width: u64,
    height: u64,
    layers: Vec<JsonLayer>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct JsonLayer {
    name: String,
    fill: String,
    d: String,
}

/// What `drawn` made: the trace in colour, or one layer's coverage.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Picture {
    /// Every layer laid over the one below.
    Colour(Rgb),
    /// One layer's coverage, from 0 to 255 a pixel.
    Mask(Grey),
}

/// Refused unless `size` has area and is at most `decode::MOST_SIDE` a side and `settings::MOST_SIZE_PIXELS` in
/// all, as every size kento makes a picture at is.
///
/// # Errors
///
/// `Error::Asked` if it doesn't.
pub fn size_checked(what: &str, [width, height]: [u32; 2]) -> Result<(), Error> {
    within_size(what, width, height).map_err(Error::Asked)
}

/// The trace drawn at `size`, or at its own width and height in its units if none is given. With `mask`, the layer
/// of that name alone, as its coverage from 0 to 255; without, every layer laid in turn over the one below, a
/// channel at a time, by its coverage.
///
/// # Errors
///
/// `Error::Asked` if `size`, or the trace's own size if none is given, is over its bounds, or the trace has no layer
/// named `mask`; `Error::Trace` if two layers are named `mask`, or a point lies too far from the canvas at that size;
/// `Error::Work` if drawing it would pass `MOST_DRAW_STEPS`.
pub fn drawn(trace: &Trace, size: Option<[u32; 2]>, mask: Option<&str>) -> Result<Picture, Error> {
    if let Some(size) = size {
        size_checked("the size", size)?;
    }
    let needed = mask.map(|name| (name, true));
    drawn_read(trace, &trace.inks(), size, needed, MOST_DRAW_STEPS)?
        .ok_or_else(|| Error::Asked("the trace has no layer of that name".into()))
}

/// `drawn` on the trace whose JSON is `text`, read as untrusted: its path data is checked as it is drawn.
///
/// # Errors
///
/// As [`drawn`], and `Error::Trace` if the trace can't be read or isn't in form.
pub fn drawn_json(
    text: &[u8],
    size: Option<[u32; 2]>,
    mask: Option<&str>,
) -> Result<Picture, Error> {
    drawn_within(text, size, mask, MOST_DRAW_STEPS)
}

/// The layer named `name` alone, at `size`, as `drawn` draws it with a mask, or none if the trace has no layer of
/// that name.
pub(crate) fn drawn_layer(text: &[u8], size: [u32; 2], name: &str) -> Result<Option<Grey>, Error> {
    match drawn_or_none(text, Some(size), Some((name, false)), MOST_DRAW_STEPS)? {
        Some(Picture::Mask(mask)) => Ok(Some(mask)),
        Some(Picture::Colour(_)) => unreachable!("a mask is drawn as one"),
        None => Ok(None),
    }
}

/// `drawn_json` within `most` steps, which the tests make small.
fn drawn_within(
    text: &[u8],
    size: Option<[u32; 2]>,
    mask: Option<&str>,
    most: u64,
) -> Result<Picture, Error> {
    let drawn = drawn_or_none(text, size, mask.map(|name| (name, true)), most)?;
    Ok(drawn.expect("a missing layer is refused when it is needed"))
}

/// `drawn_json` within `most` steps, the mask's layer named with whether it is needed: a layer that is needed and
/// missing is refused, and one that isn't needed and is missing draws nothing.
fn drawn_or_none(
    text: &[u8],
    size: Option<[u32; 2]>,
    mask: Option<(&str, bool)>,
    most: u64,
) -> Result<Option<Picture>, Error> {
    if let Some(size) = size {
        size_checked("the size", size)?;
    }
    let (trace, fills) = read(text)?;
    drawn_read(&trace, &fills, size, mask, most)
}

/// `drawn_or_none` on a trace read, its fills as inks, `size` checked if given.
fn drawn_read(
    trace: &Trace,
    fills: &[Ink],
    size: Option<[u32; 2]>,
    mask: Option<(&str, bool)>,
    most: u64,
) -> Result<Option<Picture>, Error> {
    let size = match size {
        Some(size) => size,
        None => {
            within_sides("the trace's own size", trace.width, trace.height)
                .map_err(Error::Asked)?;
            // within MOST_SIDE, so each fits
            [trace.width as u32, trace.height as u32]
        }
    };
    match mask {
        Some((name, needed)) => {
            let mut canvas = Canvas::new(trace, size, most);
            let mut named = trace.layers.iter().filter(|l| l.name == name);
            let Some(layer) = named.next() else {
                return match needed {
                    true => Err(Error::Asked(format!("the trace has no layer named {name}"))),
                    false => Ok(None),
                };
            };
            if named.next().is_some() {
                return Err(Error::trace(format!("two layers are named {name}")));
            }
            canvas.cover(layer)?;
            let coverage = canvas.coverage(|c| ((255 * c + FULL / 2) >> 17) as u8);
            Ok(Some(Picture::Mask(Grey::of(size[0], size[1], coverage))))
        }
        None => Ok(Some(Picture::Colour(
            coloured(trace, fills, size, most, most)?.0,
        ))),
    }
}

/// The trace drawn in colour at `size`, each layer laid over the one below, with `left` of a run's `most` steps
/// still to spend: the picture, and the steps left after it.
fn coloured(
    trace: &Trace,
    fills: &[Ink],
    size: [u32; 2],
    most: u64,
    left: u64,
) -> Result<(Rgb, u64), Error> {
    let mut canvas = Canvas::new(trace, size, most);
    canvas.left = left;
    // before the first layer, nothing: black, which a trace's paper covers
    let mut picture = vec![0u8; size[0] as usize * size[1] as usize * 3];
    for (layer, &fill) in trace.layers.iter().zip(fills) {
        canvas.cover(layer)?;
        canvas.lay(&mut picture, fill)?;
    }
    Ok((Rgb::of(size[0], size[1], picture), canvas.left))
}

/// How far a pixel the two traces share is faded toward white in `compare`'s picture, as comic-spec's
/// `difference_pixels` fades it: `v + round((255 − v) × FADE)`, the product rounded half to even.
pub const FADE: f64 = 0.7;

/// The colour `compare` marks a pixel the two traces don't share with, as comic-spec's `DIFF_MARK`.
pub const MARK: [u8; 3] = [0xE0, 0x10, 0x2F];

/// What each level becomes where `compare` fades it: `v + round((255 − v) × FADE)`, the product, which is under
/// 256, rounded half to even once, as Python's `round` rounds it.
fn faded() -> [u8; 256] {
    std::array::from_fn(|v| {
        let v = v as u8;
        v + (f64::from(255 - v) * FADE).round_ties_even() as u8
    })
}

/// Two traces compared (`compare`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Compared {
    /// The first trace, faded toward white where the second draws the same pixel, and `MARK` where it doesn't.
    pub picture: Rgb,
    /// The pixels the two draw differently.
    pub changed: u64,
}

/// What `compare` writes: the pixels that differ and their share of the picture.
#[derive(Debug, Serialize)]
struct Changed {
    changed: u64,
    share: f64,
}

impl Compared {
    /// The pixels that differ and their share, as a line of JSON without a newline.
    ///
    /// # Panics
    ///
    /// Never: two numbers are always written as JSON, a share that isn't finite as `null`.
    pub fn line(&self) -> String {
        let pixels = u64::from(self.picture.width) * u64::from(self.picture.height);
        serde_json::to_string(&Changed {
            changed: self.changed,
            // each count is under 2^53, so each is exact, and the quotient is rounded once
            share: self.changed as f64 / pixels as f64,
        })
        .expect("two numbers are written as JSON")
    }
}

/// The traces whose JSON is `a` and `b`, each drawn in colour at `size`, or at their frame if none is given, and
/// compared a pixel at a time, as comic-spec's `difference_pixels` compares them. Any change counts, an
/// anti-aliased edge's included: the same path data in the same inks draws the same pixels. Without a size, traces
/// whose frames differ are refused, since one stretched over the other would differ everywhere. The two drawings
/// share one run's `MOST_DRAW_STEPS`.
///
/// # Errors
///
/// `Error::Asked` if `size` is over its bounds, or none is given and the frames differ; `Error::Trace` if either trace
/// can't be read or isn't in form; `Error::Work` if the two drawings would pass `MOST_DRAW_STEPS`.
pub fn compare(a: &[u8], b: &[u8], size: Option<[u32; 2]>) -> Result<Compared, Error> {
    compare_within(a, b, size, MOST_DRAW_STEPS)
}

/// `compare` within `most` steps, which the tests make small.
fn compare_within(
    a: &[u8],
    b: &[u8],
    size: Option<[u32; 2]>,
    most: u64,
) -> Result<Compared, Error> {
    if let Some(size) = size {
        size_checked("the size", size)?;
    }
    let (first, first_fills) = read(a)?;
    let (second, second_fills) = read(b)?;
    let size = match size {
        Some(size) => size,
        None => {
            let frame = |t: &Trace| [t.width, t.height];
            if frame(&first) != frame(&second) {
                return Err(Error::Asked(format!(
                    "the traces' frames differ, {} × {} and {} × {}: give a size to draw both at",
                    first.width, first.height, second.width, second.height
                )));
            }
            within_sides("the trace's own size", first.width, first.height)
                .map_err(Error::Asked)?;
            // within MOST_SIDE, so each fits
            [first.width as u32, first.height as u32]
        }
    };
    let (old, left) = coloured(&first, &first_fills, size, most, most)?;
    let (new, _) = coloured(&second, &second_fills, size, most, left)?;
    let faded = faded();
    let mut changed = 0;
    let mut picture = old.data;
    let pairs = picture.as_chunks_mut::<3>().0.iter_mut();
    for (pixel, theirs) in pairs.zip(new.data.as_chunks::<3>().0) {
        if pixel == theirs {
            for v in pixel.iter_mut() {
                *v = faded[*v as usize];
            }
        } else {
            pixel.copy_from_slice(&MARK);
            changed += 1;
        }
    }
    Ok(Compared {
        picture: Rgb::of(size[0], size[1], picture),
        changed,
    })
}

/// The trace whose JSON is `text`, read and checked to the schema's form but for its path data, which `walk`
/// reads, and each layer's fill.
fn read(text: &[u8]) -> Result<(Trace, Vec<Ink>), Error> {
    if text.len() as u64 > MOST_TRACE_FILE {
        return Err(Error::trace(format!("it is over {MOST_TRACE_FILE} bytes")));
    }
    let json: Json =
        serde_json::from_slice(text).map_err(|e| Error::trace(shown(&e.to_string(), 160)))?;
    let trace = Trace {
        width: json.width,
        height: json.height,
        layers: (json.layers.into_iter())
            .map(|l| Layer {
                name: l.name,
                fill: l.fill,
                d: l.d,
            })
            .collect(),
    };
    for (what, side) in [("width", trace.width), ("height", trace.height)] {
        if !(1..=MOST_UNITS).contains(&side) {
            return Err(Error::trace(format!(
                "its {what} is {side}: it must be 1 to {MOST_UNITS}"
            )));
        }
    }
    if trace.layers.is_empty() {
        return Err(Error::trace("it has no layers"));
    }
    let mut fills = Vec::with_capacity(trace.layers.len());
    for layer in &trace.layers {
        let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
        if !(1..=64).contains(&layer.name.len()) || !layer.name.bytes().all(plain) {
            return Err(Error::trace(format!(
                "a layer is named \"{}\": a name is 1 to 64 letters, digits, - and _",
                shown(&layer.name, 64)
            )));
        }
        let capital = |b: u8| b.is_ascii_digit() || (b'A'..=b'F').contains(&b);
        let fill = match layer.fill.strip_prefix('#') {
            Some(hex) if hex.len() == 6 && hex.bytes().all(capital) => {
                Ink::try_from(layer.fill.clone())
            }
            _ => Err(String::new()),
        };
        fills.push(fill.map_err(|_| {
            Error::layer(
                &layer.name,
                format!(
                    "its fill is \"{}\": a fill is #RRGGBB, in capitals",
                    shown(&layer.fill, 64)
                ),
            )
        })?);
    }
    Ok((trace, fills))
}

/// The trace whose JSON is `text`, every part of it checked to the schema's form, its path data included: what
/// `drawn_json` reads, without drawing it.
pub(crate) fn formed(text: &[u8]) -> Result<Trace, Error> {
    let (trace, _) = read(text)?;
    for layer in &trace.layers {
        walk(layer, |_| Ok(()))?;
    }
    Ok(trace)
}

/// The trace whose JSON is `text` checked as `formed` checks it, and nothing kept: what `kento score` asks of each
/// trace before it reads the original. What depends on the size it is drawn at is left for the drawing: a point
/// too far from the canvas (`MOST_REACH`), and the drawing's steps (`MOST_DRAW_STEPS`).
///
/// # Errors
///
/// `Error::Trace` if the trace can't be read or isn't in form.
pub fn checked(text: &[u8]) -> Result<(), Error> {
    formed(text).map(drop)
}

/// The first `most` characters of `text`, escaped as Rust escapes a string's, and how long it is if that is not
/// all of it: the trace's own text is untrusted, and may be as long as the file or hold control characters.
fn shown(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        None => text.escape_debug().to_string(),
        Some((end, _)) => format!("{}… ({} bytes)", text[..end].escape_debug(), text.len()),
    }
}

/// A point in 1/256 of a pixel.
type Point = (i64, i64);

/// The cells a layer's lines are added to, and the steps left.
struct Canvas {
    width: i64,
    height: i64,
    /// How a trace's units become 1/256 of a pixel: `x4 × scale[0].0 / scale[0].1`, and likewise for y, `x4` being
    /// the coordinate in 10^-4 units.
    scale: [(i128, i128); 2],
    /// A row at a time, `width + 2` cells a row: each line adds to the cells it crosses and the one after.
    cells: Vec<i32>,
    left: u64,
    most: u64,
}

impl Canvas {
    fn new(trace: &Trace, [width, height]: [u32; 2], most: u64) -> Canvas {
        let to = |pixels: u32, units: u64| {
            (
                i128::from(pixels) * i128::from(ONE),
                i128::from(units) * 10i128.pow(DECIMALS),
            )
        };
        Canvas {
            width: i64::from(width),
            height: i64::from(height),
            scale: [to(width, trace.width), to(height, trace.height)],
            cells: Vec::new(),
            left: most,
            most,
        }
    }

    /// Charges `steps` to the run, refused once they don't fit.
    fn charge(&mut self, steps: u64) -> Result<(), Error> {
        self.left = self.left.checked_sub(steps).ok_or_else(|| Error::Work {
            why: format!(
                "drawing would take more than {} steps, the most a run may",
                self.most
            ),
            layer: None,
            limit: Limit::DrawSteps,
            most: self.most,
        })?;
        Ok(())
    }

    /// The cells emptied, then each line of the layer's path data added to them.
    fn cover(&mut self, layer: &Layer) -> Result<(), Error> {
        let row = self.width as usize + 2;
        self.charge(self.width as u64 * self.height as u64)?;
        self.cells.clear();
        self.cells.resize(row * self.height as usize, 0);
        let bad = |why: String| Error::layer(&layer.name, why);
        self.charge(layer.d.len() as u64)?;
        let (mut start, mut at) = ((0, 0), (0, 0));
        walk(layer, |step| {
            match step {
                Step::Move(p) => {
                    self.charge(POINT_STEPS)?;
                    start = self.scaled(p).map_err(bad)?;
                    at = start;
                }
                Step::Line(p) => {
                    self.charge(POINT_STEPS)?;
                    let end = self.scaled(p).map_err(bad)?;
                    self.line(at, end)?;
                    at = end;
                }
                Step::Cubic([c1, c2, end]) => {
                    self.charge(3 * POINT_STEPS)?;
                    let c1 = self.scaled(c1).map_err(bad)?;
                    let c2 = self.scaled(c2).map_err(bad)?;
                    let end = self.scaled(end).map_err(bad)?;
                    self.cubic([at, c1, c2, end])?;
                    at = end;
                }
                Step::Close => self.line(at, start)?,
            }
            Ok(())
        })
    }

    /// A point in 10^-4 units as 1/256 of a pixel, rounded once, halves away from zero; refused beyond
    /// `MOST_REACH`.
    fn scaled(&self, (x, y): (i128, i128)) -> Result<Point, String> {
        let one = |v: i128, (by, over): (i128, i128)| {
            let far = || "a point lies too far from the canvas".to_string();
            // most points in 64 bits, where the product is several times quicker, and the same
            let product = match (i64::try_from(v), i64::try_from(by)) {
                (Ok(v), Ok(by)) => v.checked_mul(by).map(i128::from),
                _ => None,
            }
            .or_else(|| v.checked_mul(by))
            .ok_or_else(far)?;
            let scaled = rounded(product, over);
            if scaled.abs() > MOST_REACH {
                return Err(far());
            }
            Ok(scaled as i64)
        };
        Ok((one(x, self.scale[0])?, one(y, self.scale[1])?))
    }

    /// A cubic from `p[0]` to `p[3]` as `n` lines at even steps of its parameter, `n` the least power of two that
    /// keeps it within `TOLERANCE` of them by Wang's bound, at most `MOST_LINES`.
    ///
    /// Times `n³`, a point on it is a cubic polynomial in the step with whole coefficients, so it is walked by
    /// forward differences exactly, and each point is rounded once, halves up, by a shift.
    fn cubic(&mut self, p: [Point; 4]) -> Result<(), Error> {
        let p = p.map(|(x, y)| (i128::from(x), i128::from(y)));
        let second = |a: (i128, i128), b: (i128, i128), c: (i128, i128)| {
            (a.0 - 2 * b.0 + c.0).abs() + (a.1 - 2 * b.1 + c.1).abs()
        };
        let d = second(p[0], p[1], p[2]).max(second(p[1], p[2], p[3]));
        // the least n with 4 × TOLERANCE × n² ≥ 3d, the L1 norm being at least the Euclidean
        let need = (3 * d + 4 * TOLERANCE - 1) / (4 * TOLERANCE);
        let n = (least_root(need).clamp(1, MOST_LINES) as u128).next_power_of_two() as i128;
        let from = (p[0].0 as i64, p[0].1 as i64);
        let to = (p[3].0 as i64, p[3].1 as i64);
        if n == 1 {
            return self.line(from, to);
        }
        let shift = 3 * n.trailing_zeros();
        let half = 1i128 << (shift - 1);
        // per axis: f(i) = c3 i³ + 3n c2 i² + 3n² c1 i + n³ P0, and its first, second and third differences at 0
        let axis = |q: fn(&(i128, i128)) -> i128| {
            let (c1, c2) = (q(&p[1]) - q(&p[0]), q(&p[0]) - 2 * q(&p[1]) + q(&p[2]));
            let c3 = q(&p[3]) - 3 * q(&p[2]) + 3 * q(&p[1]) - q(&p[0]);
            let (a, b, c) = (c3, 3 * n * c2, 3 * n * n * c1);
            [n * n * n * q(&p[0]), a + b + c, 6 * a + 2 * b, 6 * a]
        };
        let (mut x, mut y) = (axis(|q| q.0), axis(|q| q.1));
        let mut at = from;
        for _ in 1..n {
            for f in [&mut x, &mut y] {
                f[0] += f[1];
                f[1] += f[2];
                f[2] += f[3];
            }
            let next = (
                ((x[0] + half) >> shift) as i64,
                ((y[0] + half) >> shift) as i64,
            );
            self.line(at, next)?;
            at = next;
        }
        // the last step lands on the end exactly
        self.line(at, to)
    }

    /// A line from `a` to `b`, clipped to the canvas' rows and to its right edge, and moved onto its left edge where
    /// it lies left of the canvas; then walked a row at a time.
    fn line(&mut self, a: Point, b: Point) -> Result<(), Error> {
        self.charge(LINE_STEPS)?;
        let (bottom, right) = (self.height * ONE, self.width * ONE);
        if a.1 == b.1 || (a.1 <= 0 && b.1 <= 0) || (a.1 >= bottom && b.1 >= bottom) {
            return Ok(());
        }
        // the part within the canvas' rows; y is exact at each cut, and x rounded once
        let cut_y = |p: Point, q: Point, y: i64| (along(p.1, p.0, q.1, q.0, y), y);
        let (mut a, mut b) = (a, b);
        for edge in [0, bottom] {
            let (outside_a, outside_b) = if edge == 0 {
                (a.1 < 0, b.1 < 0)
            } else {
                (a.1 > bottom, b.1 > bottom)
            };
            if outside_a {
                a = cut_y(a, b, edge);
            } else if outside_b {
                b = cut_y(a, b, edge);
            }
        }
        // split where it crosses x = 0 and x = right, each cut shared by the pieces either side of it
        let mut pieces = [a; 4];
        let mut count = 1;
        for edge in [0, right] {
            let (from, to) = (a.0.min(b.0), a.0.max(b.0));
            if from < edge && edge < to {
                pieces[count] = (edge, along(a.0, a.1, b.0, b.1, edge));
                count += 1;
            }
        }
        pieces[count] = b;
        count += 1;
        if a.0 > b.0 {
            pieces[1..count - 1].reverse();
        }
        for pair in pieces[..count].windows(2) {
            let (p, q) = (pair[0], pair[1]);
            if p.0.max(q.0) > right || (p.0 == right && q.0 == right) {
                continue;
            }
            if p.0.min(q.0) < 0 {
                // left of the canvas: it covers every pixel right of it, as a line along the left edge
                self.walk((0, p.1), (0, q.1))?;
            } else {
                self.walk(p, q)?;
            }
        }
        Ok(())
    }

    /// A line within the canvas, a row at a time.
    fn walk(&mut self, a: Point, b: Point) -> Result<(), Error> {
        if a.1 == b.1 {
            return Ok(());
        }
        let down = b.1 > a.1;
        let mut from = a;
        loop {
            let row = if down {
                from.1.div_euclid(ONE)
            } else {
                (from.1 - 1).div_euclid(ONE)
            };
            let edge = if down { (row + 1) * ONE } else { row * ONE };
            let to = if (down && edge < b.1) || (!down && edge > b.1) {
                (along(a.1, a.0, b.1, b.0, edge), edge)
            } else {
                b
            };
            self.row(row, from, to)?;
            if to == b {
                return Ok(());
            }
            from = to;
        }
    }

    /// A piece of a line within one row, `row`, a cell at a time.
    fn row(&mut self, row: i64, a: Point, b: Point) -> Result<(), Error> {
        let top = row * ONE;
        let (mut x0, mut y0) = (a.0, a.1 - top);
        let (x1, y1) = (b.0, b.1 - top);
        let right = x1 > x0;
        loop {
            // the next column edge it crosses before its end, if any
            let edge = if right {
                (x0.div_euclid(ONE) + 1) * ONE
            } else {
                (x0 - 1).div_euclid(ONE) * ONE
            };
            let crosses = (right && edge < x1) || (!right && x1 < x0 && edge > x1);
            let (xe, ye) = if crosses {
                (edge, along(x0, y0, x1, y1, edge))
            } else {
                (x1, y1)
            };
            self.cell(row, x0, y0, xe, ye)?;
            if !crosses {
                return Ok(());
            }
            (x0, y0) = (xe, ye);
        }
    }

    /// A piece of a line within one cell: its rise times two added to the cell, less the area right of it, which goes
    /// to the next cell, so a running sum along the row gives each pixel the area left of its lines.
    fn cell(&mut self, row: i64, xa: i64, ya: i64, xb: i64, yb: i64) -> Result<(), Error> {
        self.charge(CELL_STEPS)?;
        let dy = yb - ya;
        if dy == 0 {
            return Ok(());
        }
        let column = xa.min(xb).div_euclid(ONE);
        let (fa, fb) = (xa - column * ONE, xb - column * ONE);
        let area = dy * (fa + fb);
        let at = row as usize * (self.width as usize + 2) + column as usize;
        // within 2^17 each; the sums wrap, which the even-odd fold allows
        self.cells[at] = self.cells[at].wrapping_add((dy * 2 * ONE - area) as i32);
        self.cells[at + 1] = self.cells[at + 1].wrapping_add(area as i32);
        Ok(())
    }

    /// Each pixel's coverage, from 0 to `FULL`, made into a byte by `byte`: the running sum along its row, folded
    /// even-odd. The sum wraps at 2^32, a multiple of the two windings it is folded over, so no number of
    /// crossings changes it.
    fn coverage(&self, byte: impl Fn(u32) -> u8) -> Vec<u8> {
        let (width, row) = (self.width as usize, self.width as usize + 2);
        let mut out = Vec::with_capacity(width * self.height as usize);
        for cells in self.cells.chunks_exact(row) {
            let mut sum = 0i32;
            for &cell in &cells[..width] {
                sum = sum.wrapping_add(cell);
                out.push(byte(folded(sum)));
            }
        }
        out
    }

    /// The layer's fill laid over `picture` by its coverage, a channel at a time, in sRGB.
    fn lay(&mut self, picture: &mut [u8], fill: Ink) -> Result<(), Error> {
        self.charge(self.width as u64 * self.height as u64)?;
        let (width, row) = (self.width as usize, self.width as usize + 2);
        for (cells, pixels) in self
            .cells
            .chunks_exact(row)
            .zip(picture.chunks_exact_mut(width * 3))
        {
            let mut sum = 0i32;
            for (&cell, pixel) in cells[..width].iter().zip(pixels.as_chunks_mut::<3>().0) {
                sum = sum.wrapping_add(cell);
                let c = folded(sum);
                if c == 0 {
                    continue;
                }
                for (below, &ink) in pixel.iter_mut().zip(&fill.0) {
                    *below = ((u32::from(*below) * (FULL - c) + u32::from(ink) * c + FULL / 2)
                        >> 17) as u8;
                }
            }
        }
        Ok(())
    }
}

/// A pixel's area, its cells' running sum, folded even-odd: modulo two whole pixels, mirrored above one.
fn folded(sum: i32) -> u32 {
    let a = (sum as u32) & (2 * FULL - 1);
    if a > FULL { 2 * FULL - a } else { a }
}

/// `n / d` rounded to the nearest whole number, halves away from zero; `d` above zero.
fn rounded(n: i128, d: i128) -> i128 {
    let (m, d) = (n.unsigned_abs(), d as u128);
    let q = match (u64::try_from(m), u64::try_from(d)) {
        // most points: in 64 bits the division is several times quicker, and the same
        (Ok(m), Ok(d)) => i128::from(m / d + u64::from(m % d >= d - m % d)),
        _ => (m / d + u128::from(m % d >= d - m % d)) as i128,
    };
    if n < 0 { -q } else { q }
}

/// The other coordinate where the line from (s0, t0) to (s1, t1) reaches `s`: t0 + (t1 − t0)(s − s0)/(s1 − s0),
/// rounded once. `s` lies between `s0` and `s1`, which differ.
fn along(s0: i64, t0: i64, s1: i64, t1: i64, s: i64) -> i64 {
    // s lies between s0 and s1, so the quotient has the sign of t1 − t0
    let negative = t1 < t0;
    let d = s1.abs_diff(s0);
    // within a row or a cell the product fits in 64 bits, where the division is several times quicker
    let q = match t1.abs_diff(t0).checked_mul(s.abs_diff(s0)) {
        Some(m) => (m / d + u64::from(m % d >= d - m % d)) as i64,
        None => {
            let (m, d) = (
                u128::from(t1.abs_diff(t0)) * u128::from(s.abs_diff(s0)),
                u128::from(d),
            );
            (m / d + u128::from(m % d >= d - m % d)) as i64
        }
    };
    t0 + if negative { -q } else { q }
}

/// The least whole number whose square is at least `n`.
fn least_root(n: i128) -> i128 {
    if n <= 0 {
        return 0;
    }
    let r = (n as u128).isqrt() as i128;
    if r * r < n { r + 1 } else { r }
}

/// A step of a layer's path data, its points in 10^-4 units: a move to a loop's start, a line or a cubic (its two
/// controls and its end) from where the last step ended, and a close back to the start.
enum Step {
    Move((i128, i128)),
    Line((i128, i128)),
    Cubic([(i128, i128); 3]),
    Close,
}

/// Each step of `layer`'s path data given to `step` in turn, the path data read to the form
/// `schema/trace.schema.json` gives it: loops, each `M` and a point, runs of `c`, `l`, `h` and `v` relative to the
/// last point, and `z`.
fn walk(layer: &Layer, mut step: impl FnMut(Step) -> Result<(), Error>) -> Result<(), Error> {
    let bad = |why: String| Error::layer(&layer.name, why);
    let mut path = Path {
        text: layer.d.as_bytes(),
        at: 0,
    };
    let relative =
        |(x, y): (i128, i128), dx: i128, dy: i128| match (x.checked_add(dx), y.checked_add(dy)) {
            (Some(x), Some(y)) => Ok((x, y)),
            _ => Err(bad("a point lies too far from the canvas".into())),
        };
    while !path.done() {
        path.letter(b'M').map_err(bad)?;
        let start = (
            path.number(true).map_err(bad)?,
            path.number(false).map_err(bad)?,
        );
        step(Step::Move(start))?;
        let mut at = start;
        loop {
            let letter = path.next_letter().map_err(bad)?;
            let arity = match letter {
                b'z' => break,
                b'c' => 6,
                b'l' => 2,
                b'h' | b'v' => 1,
                other => return Err(bad(format!("{:?} is no command here", other as char))),
            };
            let mut first = true;
            while first || path.more_numbers() {
                let mut n = [0i128; 6];
                for (k, slot) in n[..arity].iter_mut().enumerate() {
                    *slot = path.number(first && k == 0).map_err(bad)?;
                }
                first = false;
                if letter == b'c' {
                    let c1 = relative(at, n[0], n[1])?;
                    let c2 = relative(at, n[2], n[3])?;
                    at = relative(at, n[4], n[5])?;
                    step(Step::Cubic([c1, c2, at]))?;
                } else {
                    let (dx, dy) = match letter {
                        b'l' => (n[0], n[1]),
                        b'h' => (n[0], 0),
                        _ => (0, n[0]),
                    };
                    at = relative(at, dx, dy)?;
                    step(Step::Line(at))?;
                }
            }
        }
        step(Step::Close)?;
    }
    Ok(())
}

/// Path data being read, to the form `schema/trace.schema.json` gives it.
struct Path<'a> {
    text: &'a [u8],
    at: usize,
}

impl Path<'_> {
    fn done(&self) -> bool {
        self.at == self.text.len()
    }

    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn letter(&mut self, letter: u8) -> Result<(), String> {
        if self.peek() == Some(letter) {
            self.at += 1;
            Ok(())
        } else {
            Err(self.unexpected(&format!("{}", letter as char)))
        }
    }

    fn next_letter(&mut self) -> Result<u8, String> {
        match self.peek() {
            Some(b) if b.is_ascii_alphabetic() => {
                self.at += 1;
                Ok(b)
            }
            _ => Err(self.unexpected("a command")),
        }
    }

    /// Whether another number follows in the run of a command.
    fn more_numbers(&self) -> bool {
        matches!(self.peek(), Some(b' ' | b'-'))
    }

    fn unexpected(&self, wanted: &str) -> String {
        match self.peek() {
            Some(b) => format!(
                "byte {} is {:?}, where {wanted} belongs",
                self.at, b as char
            ),
            None => format!("it ends where {wanted} belongs"),
        }
    }

    /// A number in 10^-4 units: the first after a command's letter, or a later one, which a space parts from the
    /// one before unless it starts with a minus sign. Shortest form only: no leading zero but a lone `0`, no
    /// trailing zero after the point, no `-0`.
    fn number(&mut self, first: bool) -> Result<i128, String> {
        let negative = match self.peek() {
            Some(b'-') => {
                self.at += 1;
                true
            }
            Some(b' ') if !first => {
                self.at += 1;
                false
            }
            _ if first => false,
            _ => return Err(self.unexpected("a space or a minus sign")),
        };
        let start = self.at;
        // in 64 bits, past which a number lies far beyond any canvas kento writes a trace for
        let mut whole: u64 = 0;
        while let Some(b @ b'0'..=b'9') = self.peek() {
            whole = whole
                .checked_mul(10)
                .and_then(|w| w.checked_add(u64::from(b - b'0')))
                .ok_or_else(|| format!("the number at byte {start} is too long"))?;
            self.at += 1;
        }
        let digits = self.at - start;
        let mut part: u64 = 0;
        let mut places = 0;
        if self.peek() == Some(b'.') {
            self.at += 1;
            while let Some(b @ b'0'..=b'9') = self.peek() {
                places += 1;
                if places > DECIMALS {
                    return Err(format!(
                        "the number at byte {start} has more than {DECIMALS} decimal places"
                    ));
                }
                part = part * 10 + u64::from(b - b'0');
                self.at += 1;
            }
            if places == 0 || self.text[self.at - 1] == b'0' {
                return Err(format!(
                    "the number at byte {start} ends its decimals in a zero or has none"
                ));
            }
        }
        let leading_zero = digits > 1 && self.text[start] == b'0';
        let zero_with_part = digits == 1 && self.text[start] == b'0' && places > 0;
        if (digits == 0 && places == 0) || leading_zero || zero_with_part {
            return Err(self.unexpected("a number in its shortest form"));
        }
        let part = part * 10u64.pow(DECIMALS - places);
        let value = match whole
            .checked_mul(10u64.pow(DECIMALS))
            .and_then(|units| units.checked_add(part))
        {
            Some(units) => i128::from(units),
            None => i128::from(whole) * i128::from(10u64.pow(DECIMALS)) + i128::from(part),
        };
        if negative && value == 0 {
            return Err(format!("the number at byte {start} is -0"));
        }
        Ok(if negative { -value } else { value })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A trace of `width` × `height` units with one layer per `(fill, d)` over a white paper.
    fn trace(width: u64, height: u64, layers: &[(&str, &str)]) -> String {
        let mut out = format!(
            r##"{{"width":{width},"height":{height},"layers":[{{"name":"paper","fill":"#FFFFFF","d":"M0 0h{width}v{height}h-{width}z"}}"##
        );
        for (n, (fill, d)) in layers.iter().enumerate() {
            out += &format!(r#",{{"name":"ink{n}","fill":"{fill}","d":"{d}"}}"#);
        }
        out + "]}"
    }

    fn mask(text: &str, size: [u32; 2], name: &str) -> Vec<u8> {
        match drawn_json(text.as_bytes(), Some(size), Some(name)).unwrap() {
            Picture::Mask(grey) => grey.data,
            other => panic!("not a mask: {other:?}"),
        }
    }

    /// Why `draw` refused the trace, which `svg` must refuse with the same words.
    fn refused(text: &str) -> String {
        let said = drawn_json(text.as_bytes(), None, None)
            .unwrap_err()
            .to_string();
        let svg = crate::svg::svg_json(text.as_bytes())
            .unwrap_err()
            .to_string();
        assert_eq!(svg, said, "svg and draw refuse it differently");
        said
    }

    #[test]
    fn a_trace_compared_with_itself_changes_nothing_and_is_faded() {
        let text = trace(4, 3, &[("#000000", "M1 1h2v1h-2z")]);
        let compared = compare(text.as_bytes(), text.as_bytes(), None).unwrap();
        assert_eq!(compared.changed, 0);
        // white stays white; black goes to round(255 × 0.7), which is 178
        assert_eq!(compared.picture.at(0, 0), [255, 255, 255]);
        assert_eq!(compared.picture.at(1, 1), [178, 178, 178]);
        assert_eq!(compared.line(), r#"{"changed":0,"share":0.0}"#);
    }

    #[test]
    fn the_fade_rounds_half_to_even_as_python_does() {
        // Python's [v + round((255 - v) * .7) for v in range(256)]: 255 × 0.7 is just under 178.5 in binary, and
        // 15 × 0.7 is 10.5, which goes to even
        let faded = faded();
        let at = [0, 1, 2, 3, 240, 250, 254, 255].map(|v| faded[v]);
        assert_eq!(at, [178, 179, 179, 179, 250, 254, 255, 255]);
        assert_eq!(faded.iter().map(|&v| u32::from(v)).sum::<u32>(), 55485);
    }

    #[test]
    fn only_the_pixels_a_changed_layer_draws_differently_are_marked() {
        let a = trace(
            4,
            3,
            &[("#000000", "M1 1h2v1h-2z"), ("#FF0000", "M0 0h1v1h-1z")],
        );
        let b = trace(
            4,
            3,
            &[("#000000", "M1 1h2v1h-2z"), ("#FF0000", "M3 2h1v1h-1z")],
        );
        let compared = compare(a.as_bytes(), b.as_bytes(), None).unwrap();
        // the red square moved: where it was and where it is now
        assert_eq!(compared.changed, 2);
        assert_eq!(compared.picture.at(0, 0), MARK);
        assert_eq!(compared.picture.at(3, 2), MARK);
        assert_eq!(compared.picture.at(1, 1), [178, 178, 178]);
        assert_eq!(
            compared.line(),
            r#"{"changed":2,"share":0.16666666666666666}"#
        );
    }

    #[test]
    fn traces_of_different_frames_are_compared_only_at_a_size() {
        let (a, b) = (trace(4, 3, &[]), trace(8, 6, &[]));
        let refused = compare(a.as_bytes(), b.as_bytes(), None).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "the traces' frames differ, 4 × 3 and 8 × 6: give a size to draw both at"
        );
        let compared = compare(a.as_bytes(), b.as_bytes(), Some([2, 2])).unwrap();
        assert_eq!(compared.changed, 0);
    }

    #[test]
    fn a_comparison_refuses_either_trace_out_of_form() {
        let good = trace(4, 3, &[]);
        let bad = trace(4, 3, &[("#000000", "M1 1 L2 2z")]);
        let first = compare(bad.as_bytes(), good.as_bytes(), None).unwrap_err();
        let second = compare(good.as_bytes(), bad.as_bytes(), None).unwrap_err();
        assert_eq!(first.to_string(), refused(&bad));
        assert_eq!(second.to_string(), refused(&bad));
    }

    #[test]
    fn both_drawings_share_one_run_of_steps() {
        let text = trace(4, 3, &[("#000000", "M1 1h2v1h-2z")]);
        // the steps one drawing takes, found from the run that just fits
        let one = (1..100_000u64)
            .find(|&most| drawn_within(text.as_bytes(), None, None, most).is_ok())
            .unwrap();
        assert!(compare_within(text.as_bytes(), text.as_bytes(), None, 2 * one).is_ok());
        let refused = compare_within(text.as_bytes(), text.as_bytes(), None, 2 * one - 1);
        assert!(matches!(refused, Err(Error::Work { .. })), "{refused:?}");
    }

    #[test]
    fn a_square_on_pixel_edges_covers_its_pixels_and_no_others() {
        let text = trace(4, 3, &[("#000000", "M1 1h2v1h-2z")]);
        assert_eq!(
            mask(&text, [4, 3], "ink0"),
            [0, 0, 0, 0, 0, 255, 255, 0, 0, 0, 0, 0]
        );
        match drawn_json(text.as_bytes(), None, None).unwrap() {
            Picture::Colour(rgb) => {
                assert_eq!(rgb.at(0, 0), [255, 255, 255]);
                assert_eq!(rgb.at(1, 1), [0, 0, 0]);
            }
            other => panic!("not colour: {other:?}"),
        }
    }

    #[test]
    fn a_square_half_a_pixel_over_half_covers_its_edges() {
        let text = trace(4, 1, &[("#000000", "M.5 0h2v1h-2z")]);
        // 0.5 of pixel 0, all of 1, 0.5 of 2: 255 × 0.5 rounds to 128
        assert_eq!(mask(&text, [4, 1], "ink0"), [128, 255, 128, 0]);
        // laid in black over white, half each way: (255 × 2^16 + 2^16) >> 17
        match drawn_json(text.as_bytes(), Some([4, 1]), None).unwrap() {
            Picture::Colour(rgb) => assert_eq!(rgb.at(0, 0), [128, 128, 128]),
            other => panic!("not colour: {other:?}"),
        }
    }

    #[test]
    fn a_hole_is_left_uncovered_whichever_way_it_winds() {
        let clockwise = "M0 0h4v4h-4zM1 1h2v2h-2z";
        let anticlockwise = "M0 0h4v4h-4zM1 1v2h2v-2z";
        for d in [clockwise, anticlockwise] {
            let text = trace(4, 4, &[("#000000", d)]);
            let m = mask(&text, [4, 4], "ink0");
            assert_eq!(&m[4..8], [255, 0, 0, 255], "{d}");
            assert_eq!(&m[0..4], [255; 4], "{d}");
        }
    }

    #[test]
    fn a_diagonal_halves_the_pixels_it_crosses() {
        // a right triangle under the diagonal of a 2 × 2 square
        let text = trace(2, 2, &[("#000000", "M0 0l2 2h-2z")]);
        assert_eq!(mask(&text, [2, 2], "ink0"), [128, 0, 255, 128]);
    }

    #[test]
    fn a_band_is_clipped_at_every_edge_of_the_canvas() {
        // a band with sides of slope 2, x = y/2 and 4 + y/2, from y = -2 to 6: its left side crosses the top and the
        // bottom, its right side the top and the right edge
        let text = trace(4, 4, &[("#000000", "M-1-2h4l4 8h-4z")]);
        // a pixel cut by the left side keeps 1 less the side's mean x within it: 0.75 or 0.25
        assert_eq!(
            mask(&text, [4, 4], "ink0"),
            [
                191, 255, 255, 255, 64, 255, 255, 255, 0, 191, 255, 255, 0, 64, 255, 255
            ]
        );
        // moved left by 2: its left side lies left of the canvas from top to bottom, and its right side, x = 2 + y/2,
        // ends at the bottom right corner
        let text = trace(4, 4, &[("#000000", "M-3-2h4l4 8h-4z")]);
        assert_eq!(
            mask(&text, [4, 4], "ink0"),
            [
                255, 255, 64, 0, 255, 255, 191, 0, 255, 255, 255, 64, 255, 255, 255, 191
            ]
        );
        // a triangle under the edge y = (x + 2)/2, which crosses the left edge at y = 1 and the right at y = 3
        let text = trace(4, 4, &[("#000000", "M-2 0l8 4h-8z")]);
        assert_eq!(
            mask(&text, [4, 4], "ink0"),
            [
                0, 0, 0, 0, 191, 64, 0, 0, 255, 255, 191, 64, 255, 255, 255, 255
            ]
        );
    }

    #[test]
    fn a_triangle_drawn_either_way_round_covers_the_same() {
        // its edges cross cells going up and down, left and right, and its hypotenuse is no diagonal of a cell
        let one = trace(7, 5, &[("#000000", "M.3 4.6l6.1-4.2v4.2z")]);
        let other = trace(7, 5, &[("#000000", "M.3 4.6h6.1v-4.2z")]);
        let (a, b) = (mask(&one, [7, 5], "ink0"), mask(&other, [7, 5], "ink0"));
        assert_eq!(a, b);
        // its area, 6.1 × 4.2 / 2, within the rounding of each pixel to a byte
        let area = a.iter().map(|&v| f64::from(v)).sum::<f64>() / 255.0;
        assert!((area - 12.81).abs() < 0.1, "{area}");
    }

    #[test]
    fn a_disc_covers_its_area() {
        // four cubics round a circle of radius 10 about (16, 16), each with the usual 0.5523 control length
        let d = "M26 16c0 5.523-4.477 10-10 10-5.523 0-10-4.477-10-10 0-5.523 4.477-10 10-10 5.523 0 10 4.477 10 10z";
        let text = trace(32, 32, &[("#000000", d)]);
        let total: u64 = mask(&text, [32, 32], "ink0")
            .iter()
            .map(|&v| u64::from(v))
            .sum();
        // π r², less at most what the flattening's sixteenth of a pixel cuts off along the perimeter
        let area = total as f64 / 255.0;
        let (exact, perimeter) = (
            std::f64::consts::PI * 100.0,
            2.0 * std::f64::consts::PI * 10.0,
        );
        assert!(
            area <= exact + 0.5 && area >= exact - perimeter / 16.0,
            "{area}"
        );
    }

    #[test]
    fn a_cubic_reaching_far_off_the_canvas_draws_the_part_on_it() {
        // a loop out 4,000 pixels to the left and back, closed along the left edge
        let text = trace(
            4,
            4,
            &[
                ("#000000", "M0 0c-4000 0-4000 4 0 4z"),
                ("#000000", "M0 0h1v4h-1z"),
            ],
        );
        // nothing of the first is on the canvas: its pixels are those of no layer
        assert_eq!(mask(&text, [4, 4], "ink0"), [0; 16]);
        assert_eq!(mask(&text, [4, 4], "ink1")[0], 255);
    }

    #[test]
    fn a_layer_left_of_the_canvas_still_covers_what_lies_right_of_it() {
        // a rectangle from x = -5 to 2: the canvas sees 0 to 2
        let text = trace(4, 1, &[("#000000", "M-5 0h7v1h-7z")]);
        assert_eq!(mask(&text, [4, 1], "ink0"), [255, 255, 0, 0]);
        // and one past the right edge from 3 on
        let text = trace(4, 1, &[("#000000", "M3 0h97v1h-97z")]);
        assert_eq!(mask(&text, [4, 1], "ink0"), [0, 0, 0, 255]);
    }

    #[test]
    fn any_number_of_windings_folds_even_odd() {
        // the same square 70,001 times, wound alike: an odd count, so covered; 70,000 times, not
        for (times, expected) in [(70_001, 255), (70_000, 0)] {
            let d = "M0 0h1v1h-1z".repeat(times);
            let text = trace(1, 1, &[("#000000", &d)]);
            assert_eq!(mask(&text, [1, 1], "ink0"), [expected], "{times}");
        }
    }

    #[test]
    fn the_size_scales_each_axis_on_its_own() {
        // a 2 × 1 trace drawn 4 × 4: its left half is the left two columns, all four rows
        let text = trace(2, 1, &[("#000000", "M0 0h1v1h-1z")]);
        assert_eq!(mask(&text, [4, 4], "ink0"), [255, 255, 0, 0].repeat(4));
    }

    #[test]
    fn every_fixture_trace_reads() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/curves");
        let mut read = 0;
        for case in std::fs::read_dir(dir).unwrap() {
            let case = case.unwrap().path();
            for name in ["trace-0.json", "trace-1.json"] {
                let Ok(text) = std::fs::read(case.join(name)) else {
                    continue;
                };
                drawn_json(&text, Some([60, 40]), None).unwrap();
                read += 1;
            }
        }
        assert!(read >= 16, "{read}");
    }

    #[test]
    fn path_data_not_in_the_schemas_form_is_refused() {
        for (d, why) in [
            ("M0 0h1", "it ends where a command belongs"),
            ("M0 0H1z", "'H' is no command here"),
            ("M01 0z", "shortest form"),
            ("M0 0h1.50z", "ends its decimals in a zero"),
            ("M0 0h0.5z", "shortest form"),
            ("M0 0h-0z", "is -0"),
            ("M0 0h1.23456z", "more than 4 decimal places"),
            ("M0 0h99999999999999999999z", "is too long"),
            ("M0 0h1 z", "where a number in its shortest form belongs"),
            ("M0  0z", "shortest form"),
            ("M0 0c1 1 1 1 1z", "where a space or a minus sign belongs"),
            ("0 0z", "where M belongs"),
            ("M0,0z", "where a space or a minus sign belongs"),
        ] {
            let said = refused(&trace(4, 4, &[("#000000", d)]));
            assert!(said.contains(why), "{d}: {said}");
            assert!(said.starts_with("trace: layer ink0: "), "{d}: {said}");
        }
        // what the schema allows: a run of one command, negative numbers without a space, a lone 0
        let text = trace(4, 4, &[("#000000", "M0 0l1 0 1 1-.5 2-1.5-3z")]);
        drawn_json(text.as_bytes(), None, None).unwrap();
        crate::svg::svg_json(text.as_bytes()).unwrap();
    }

    #[test]
    fn a_number_reads_whole_up_to_64_bits_of_whole_part() {
        let read = |text: &str| {
            Path {
                text: text.as_bytes(),
                at: 0,
            }
            .number(true)
        };
        // around u64::MAX in 10^-4 units, 18446744073709551615: under, on, and past it, where the sum takes 128 bits
        assert_eq!(read("1844674407370954.9999"), Ok(18446744073709549999));
        assert_eq!(read("1844674407370955.1615"), Ok(18446744073709551615));
        assert_eq!(read("1844674407370955.9999"), Ok(18446744073709559999));
        assert_eq!(read("-1844674407370955.9999"), Ok(-18446744073709559999));
        // a whole part past 64 bits
        assert!(
            read("18446744073709551616")
                .unwrap_err()
                .contains("is too long")
        );
    }

    #[test]
    fn a_refusal_quotes_no_more_than_a_line_of_the_trace() {
        let long = "A".repeat(100_000);
        for text in [
            format!(
                r##"{{"width":4,"height":4,"layers":[{{"name":"{long}","fill":"#000000","d":""}}]}}"##
            ),
            format!(r#"{{"width":4,"height":4,"layers":[{{"name":"a","fill":"{long}","d":""}}]}}"#),
            format!(r#"{{"width":4,"height":4,"{long}":1,"layers":[]}}"#),
        ] {
            let said = refused(&text);
            assert!(said.len() < 300, "{} bytes: {}", said.len(), &said[..300]);
            assert!(said.contains("… (1000"), "{said}");
        }
    }

    #[test]
    fn a_trace_not_in_the_schemas_form_is_refused() {
        let grade = r##"{"width":4,"height":4,"layers":[{"name":"a","grade":"x","d":""}]}"##;
        assert!(refused(grade).contains("unknown field `grade`"));
        let version = r#"{"version":2,"width":4,"height":4,"layers":[]}"#;
        assert!(refused(version).contains("unknown field `version`"));
        assert!(refused(r#"{"width":0,"height":4,"layers":[]}"#).contains("its width is 0"));
        let huge = format!(r#"{{"width":{},"height":4,"layers":[]}}"#, MOST_UNITS + 1);
        assert!(refused(&huge).contains("its width is 9007199254740993"));
        let name = r##"{"width":4,"height":4,"layers":[{"name":"a\nb","fill":"#000000","d":""}]}"##;
        assert!(
            refused(name).contains(r#"a layer is named "a\nb""#),
            "{}",
            refused(name)
        );
        for fill in ["red", "#ffffff", "#FFFFF", "#FFFFFFF"] {
            let text = format!(
                r#"{{"width":4,"height":4,"layers":[{{"name":"a","fill":"{fill}","d":""}}]}}"#
            );
            assert_eq!(
                refused(&text),
                format!("trace: layer a: its fill is {fill:?}: a fill is #RRGGBB, in capitals")
            );
        }
        assert_eq!(
            refused(r#"{"width":4,"height":4,"layers":[]}"#),
            "trace: it has no layers"
        );
        // too far off the canvas, which svg, drawing nothing, takes
        let far = trace(4, 4, &[("#000000", "M0 0h99999999999z")]);
        let said = drawn_json(far.as_bytes(), None, None)
            .unwrap_err()
            .to_string();
        assert!(said.contains("too far from the canvas"), "{said}");
        crate::svg::svg_json(far.as_bytes()).unwrap();
    }

    #[test]
    fn a_mask_names_one_layer() {
        let text = trace(4, 4, &[("#000000", "M0 0h1v1h-1z")]);
        let said = drawn_json(text.as_bytes(), Some([4, 4]), Some("line"))
            .unwrap_err()
            .to_string();
        assert_eq!(said, "the trace has no layer named line");
        let twice = text.replace("\"ink0\"", "\"paper\"");
        let said = drawn_json(twice.as_bytes(), Some([4, 4]), Some("paper"))
            .unwrap_err()
            .to_string();
        assert_eq!(said, "trace: two layers are named paper");
        // a layer that may be missing draws nothing when it is, and as the mask does when it isn't
        assert_eq!(drawn_layer(text.as_bytes(), [4, 4], "line"), Ok(None));
        let layer = drawn_layer(text.as_bytes(), [4, 4], "ink0")
            .unwrap()
            .unwrap();
        assert_eq!(layer.data, mask(&text, [4, 4], "ink0"));
        assert!(drawn_layer(twice.as_bytes(), [4, 4], "paper").is_err());
    }

    #[test]
    fn a_size_out_of_bounds_is_refused() {
        let text = trace(20_000, 4, &[]);
        assert_eq!(
            drawn_json(text.as_bytes(), Some([0, 4]), None)
                .unwrap_err()
                .to_string(),
            "the size is 0 × 4: it has no area"
        );
        let undrawn = |text: &str| {
            drawn_json(text.as_bytes(), None, None)
                .unwrap_err()
                .to_string()
        };
        assert!(undrawn(&text).contains("the trace's own size is 20000 × 4"));
        // a side past a u32 is named as it is
        let large = trace(1 << 40, 4, &[]);
        assert!(
            undrawn(&large).starts_with("the trace's own size is 1099511627776 × 4: it must be"),
            "{}",
            undrawn(&large)
        );
        // a size is a drawing's, so svg, drawing nothing, takes both
        for text in [text, large] {
            crate::svg::svg_json(text.as_bytes()).unwrap();
        }
    }

    #[test]
    fn a_drawing_past_its_steps_is_refused() {
        let text = trace(4, 4, &[("#000000", "M0 0h1v1h-1z")]);
        // each layer: 16 pixels emptied, its 12 bytes of path data, 4 points (the start, then one a segment), 4
        // lines (the last closing it) and 16 pixels laid; and its vertical edges' pieces of cells, the paper's left
        // edge 4 and the square's 2
        let each = 16 + 12 + 4 * POINT_STEPS + 4 * LINE_STEPS + 16;
        let steps = each + 4 * CELL_STEPS + each + 2 * CELL_STEPS;
        assert_eq!(steps, 540);
        let refused = drawn_within(text.as_bytes(), None, None, steps - 1).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "work: drawing would take more than 539 steps, the most a run may"
        );
        assert_eq!(
            refused.json(),
            r#"{"refused":"work","message":"work: drawing would take more than 539 steps, the most a run may","limit":"draw-steps","most":539}"#
        );
        assert!(drawn_within(text.as_bytes(), None, None, steps).is_ok());
    }
}
