//! Cubic Béziers fitted to a loop, as comic-spec's `corners`, `fit` and `outline` fit them: the loop's sharp
//! corners found on its Douglas-Peucker skeleton, then each run between two corners fitted by Schneider's least
//! squares (Graphics Gems, 1990), split where it strays furthest until every piece is within the tolerance.
//!
//! The arithmetic is Python's, step for step, so each cubic is the same double for double: the same order of
//! operations, no fused multiply-add, and the same tie rules. Python's `math.hypot` and `math.dist` become the
//! square root of a sum of squares. Every length here is between two points on the half-pixel lattice, so each
//! square and the sum are exact and `sqrt` rounds the sum correctly; that it is then the double `hypot` gives is
//! tested for differences up to 2,000 pixels, and was sampled to 16,384. A square is `x*x`: Python's `x**2` calls
//! the platform's `pow`, which on macOS is not always correctly rounded, so comic-spec must square by multiplying
//! for the two to agree. The one function from outside IEEE 754 is `acos`, from `libm`, which can differ from the
//! platform's in its last bit; it is only compared with 55°, so that matters only for a turn within a unit in the
//! last place of 55°.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use crate::loops::HalfPixels;

/// A point in pixels.
pub type Point = [f64; 2];

/// A cubic Bézier: its start, its two control points and its end.
pub type Cubic = [Point; 4];

/// A box `[x0, y0, x1, y1]` in a grid's pixels, edges included.
pub type FocusBox = [f64; 4];

/// What fitting took: the points visited, the measure a work budget would count. The skeleton visits each point
/// between the ends of every segment it searches, and the first point's furthest; the fit visits each point of a
/// run on every pass it makes over it (the chord lengths, each least-squares fit, each search for the worst point
/// and each Newton step). The counts are the same on every machine.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Work {
    /// The points the skeleton visited, in `corners`.
    pub skeleton: u64,
    /// The points the fit visited.
    pub fit: u64,
}

impl std::ops::Add for Work {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Work {
            skeleton: self.skeleton + other.skeleton,
            fit: self.fit + other.fit,
        }
    }
}

/// The time fitting took, when it was asked for, and zero when it wasn't. It differs from run to run, so it isn't
/// compared, and never reaches a trace.
#[derive(Debug, Clone, Copy, Default)]
pub struct Times {
    /// The time spent in `corners`.
    pub corners: Duration,
    /// The time spent fitting the runs.
    pub fit: Duration,
}

impl std::ops::Add for Times {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Times {
            corners: self.corners + other.corners,
            fit: self.fit + other.fit,
        }
    }
}

/// A count of points as a count of visits: `usize` is at most 64 bits on every target.
fn visits(points: usize) -> u64 {
    points as u64
}

/// The most points one run of `kento curves` or `kento trace` may visit fitting, across all its layers: the
/// skeleton's and the fit's, as `Work` counts them. The largest of comic-spec's runs needs 14,497,848.
pub const MOST_VISITS: u64 = 1_000_000_000;

/// The most points one run may take past the area test, across all its layers, and the most corners one loop may
/// have. The most any of comic-spec's runs holds is 733,512, and 2,476,424 with `--stages`, which takes every loop.
pub const MOST_POINTS: u64 = 1 << 24;

/// The most bytes of path data one run may write, across all its layers. The trace's text is a copy of it, so the
/// two take twice this. comic-spec's largest trace is 329,138 bytes.
pub const MOST_TRACE_BYTES: u64 = 256 << 20;

/// The most bytes of stage text one run may write with `--stages`, across all its layers and files.
pub const MOST_STAGE_BYTES: u64 = 512 << 20;

/// What a run may still spend: points to visit, points to hold, and bytes of path data and of stage text to write.
/// Each is charged before the work it pays for, path data a segment at a time, so a run that would pass a limit
/// stops at the same place on every machine, and one that doesn't is unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Allowance {
    pub visits: u64,
    pub points: u64,
    pub trace_bytes: u64,
    pub stage_bytes: u64,
    /// The most corners one loop may have, not spent: a loop is found whole before it can be charged, so it is
    /// refused as soon as it has more, which bounds what finding it takes.
    pub loop_points: u64,
}

/// The limit a run reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Over {
    Visits,
    Points,
    Trace,
    Stages,
    Loop,
}

impl Allowance {
    /// A run's allowance.
    pub fn run() -> Allowance {
        Allowance {
            visits: MOST_VISITS,
            points: MOST_POINTS,
            trace_bytes: MOST_TRACE_BYTES,
            stage_bytes: MOST_STAGE_BYTES,
            loop_points: MOST_POINTS,
        }
    }

    /// No limit, for fitting one loop on its own in the tests.
    #[cfg(test)]
    pub fn unlimited() -> Allowance {
        Allowance {
            visits: u64::MAX,
            points: u64::MAX,
            trace_bytes: u64::MAX,
            stage_bytes: u64::MAX,
            loop_points: u64::MAX,
        }
    }

    /// `n` more points visited, or `Over::Visits` and nothing spent if that is more than is left.
    pub fn visit(&mut self, n: u64) -> Result<(), Over> {
        self.visits = self.visits.checked_sub(n).ok_or(Over::Visits)?;
        Ok(())
    }

    /// `n` more points held, or `Over::Points` and nothing spent if that is more than is left.
    pub fn hold(&mut self, n: u64) -> Result<(), Over> {
        self.points = self.points.checked_sub(n).ok_or(Over::Points)?;
        Ok(())
    }

    /// `n` more bytes of path data, or `Over::Trace` and nothing spent if that is more than is left.
    pub fn trace(&mut self, n: u64) -> Result<(), Over> {
        self.trace_bytes = self.trace_bytes.checked_sub(n).ok_or(Over::Trace)?;
        Ok(())
    }

    /// `n` more bytes of stage text, or `Over::Stages` and nothing spent if that is more than is left.
    pub fn stage(&mut self, n: u64) -> Result<(), Over> {
        self.stage_bytes = self.stage_bytes.checked_sub(n).ok_or(Over::Stages)?;
        Ok(())
    }
}

/// A run's direction at a point is taken to the point this many along: nearer ones follow the pixels' steps.
const TANGENT: usize = 5;

/// How far a point may lie from the skeleton, in pixels, before it is kept in it.
const SKELETON: f64 = 1.3;

/// The turn, in degrees, over which a point of the skeleton is a corner.
const SHARP: f64 = 55.0;

/// Radians to degrees, as Python's `math.degrees` multiplies.
const DEGREES: f64 = 180.0 / std::f64::consts::PI;

/// A point in half pixels as pixels: exact, since a half-pixel is far below 2^53.
fn pixels([x, y]: HalfPixels) -> Point {
    [f64::from(x) / 2.0, f64::from(y) / 2.0]
}

/// The length of `(x, y)`, a difference of two points in half pixels: Python's `math.hypot`, the same double.
fn length(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

/// The distance between two points in half pixels: Python's `math.dist`.
fn distance(a: Point, b: Point) -> f64 {
    length(a[0] - b[0], a[1] - b[1])
}

/// Python's `min(a, b)`: `b` only if it is less, so `a` on a tie or a NaN.
fn least(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

/// Python's `max(a, b)`: `b` only if it is greater, so `a` on a tie or a NaN.
fn most(a: f64, b: f64) -> f64 {
    if b > a { b } else { a }
}

/// `(x, y)` scaled to length 1, or left as it is if it has none: Python's `_unit`.
fn unit(x: f64, y: f64) -> Point {
    let l = length(x, y);
    let l = if l == 0.0 { 1.0 } else { l };
    [x / l, y / l]
}

/// A stretch of a closed loop's points, `len` of them from `start`, going round past the end to the beginning:
/// the slices Python copies, held as a place in the loop.
#[derive(Debug, Clone, Copy)]
struct Run<'a> {
    loop_: &'a [HalfPixels],
    start: usize,
    len: usize,
}

impl Run<'_> {
    fn at(&self, i: usize) -> Point {
        pixels(self.loop_[(self.start + i) % self.loop_.len()])
    }

    fn last(&self) -> Point {
        self.at(self.len - 1)
    }

    /// `len` points from the `from`th.
    fn part(&self, from: usize, len: usize) -> Self {
        Run {
            start: self.start + from,
            len,
            ..*self
        }
    }

    fn points(&self) -> impl Iterator<Item = Point> + '_ {
        (0..self.len).map(|i| self.at(i))
    }
}

/// Douglas-Peucker on `point(lo..=hi)`: the indices of the points further than `SKELETON` from the line kept so
/// far. The order they are found in doesn't matter: they are sorted. Returns the points it visited, each segment
/// charged to `left` before it is searched.
fn simplify(
    point: impl Fn(usize) -> Point,
    lo: usize,
    hi: usize,
    keep: &mut Vec<usize>,
    left: &mut Allowance,
) -> Result<u64, Over> {
    let mut visited = 0;
    let mut stack = vec![(lo, hi)];
    while let Some((lo, hi)) = stack.pop() {
        let cost = visits((hi - lo).saturating_sub(1));
        left.visit(cost)?;
        visited += cost;
        let ([ax, ay], [bx, by]) = (point(lo), point(hi));
        let (dx, dy) = (bx - ax, by - ay);
        let l = length(dx, dy);
        let l = if l == 0.0 { 1.0 } else { l };
        let (mut worst, mut at) = (SKELETON, None);
        for i in lo + 1..hi {
            let [x, y] = point(i);
            let d = ((x - ax) * dy - (y - ay) * dx).abs() / l;
            if d > worst {
                (worst, at) = (d, Some(i));
            }
        }
        if let Some(at) = at {
            keep.push(at);
            stack.extend([(lo, at), (at, hi)]);
        }
    }
    Ok(visited)
}

/// The indices, in order, at which a closed loop of points turns by more than 55°, judged on its Douglas-Peucker
/// skeleton so that the pixels' own steps don't count: Python's `corners`. The skeleton starts from the first
/// point and the one furthest from it, the first of equals. With them, the points the skeleton visited, charged to
/// `left` as it goes.
pub fn corners(pts: &[HalfPixels], left: &mut Allowance) -> Result<(Vec<usize>, u64), Over> {
    let n = pts.len();
    let point = |i: usize| pixels(pts[i % n]);
    let first = point(0);
    left.visit(visits(n - 1))?;
    let (mut far, mut furthest) = (0, 0.0);
    for i in 1..n {
        let d = distance(point(i), first);
        if d > furthest {
            (far, furthest) = (i, d);
        }
    }
    let mut kept = vec![0, far];
    let mut visited = visits(n - 1);
    visited += simplify(point, 0, far, &mut kept, left)?;
    // round from the far point to the first again, as Python's copy with the first point added at the end
    visited += simplify(point, far, n, &mut kept, left)?;
    for k in &mut kept {
        *k %= n;
    }
    kept.sort_unstable();
    kept.dedup();
    let m = kept.len();
    let mut out = Vec::new();
    for j in 0..m {
        let (a, b, c) = (
            point(kept[(j + m - 1) % m]),
            point(kept[j]),
            point(kept[(j + 1) % m]),
        );
        let (ux, uy, vx, vy) = (b[0] - a[0], b[1] - a[1], c[0] - b[0], c[1] - b[1]);
        let (lu, lv) = (length(ux, uy), length(vx, vy));
        if lu != 0.0 && lv != 0.0 {
            let cos = most(-1.0, least(1.0, (ux * vx + uy * vy) / (lu * lv)));
            if libm::acos(cos) * DEGREES > SHARP {
                out.push(kept[j]);
            }
        }
    }
    Ok((out, visited))
}

/// The cubic `c` at `t`.
fn bezier(c: &Cubic, t: f64) -> Point {
    let s = 1.0 - t;
    let (a, b, d, e) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
    [
        a * c[0][0] + b * c[1][0] + d * c[2][0] + e * c[3][0],
        a * c[0][1] + b * c[1][1] + d * c[2][1] + e * c[3][1],
    ]
}

/// The cubic from the run's first point to its last, leaving along `t1` and arriving against `t2`, that best fits
/// the points at parameters `u`; an even curve, its control points a third of the chord along, if the fit runs
/// away.
fn least_squares(run: Run, u: &[f64], t1: Point, t2: Point) -> Cubic {
    let (p0, p3) = (run.at(0), run.last());
    let (mut c00, mut c01, mut c11, mut x0, mut x1) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (p, &t) in run.points().zip(u) {
        let s = 1.0 - t;
        let (b0, b1, b2, b3) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
        let (a1x, a1y, a2x, a2y) = (t1[0] * b1, t1[1] * b1, t2[0] * b2, t2[1] * b2);
        c00 += a1x * a1x + a1y * a1y;
        c01 += a1x * a2x + a1y * a2y;
        c11 += a2x * a2x + a2y * a2y;
        let tx = p[0] - (p0[0] * (b0 + b1) + p3[0] * (b2 + b3));
        let ty = p[1] - (p0[1] * (b0 + b1) + p3[1] * (b2 + b3));
        x0 += a1x * tx + a1y * ty;
        x1 += a2x * tx + a2y * ty;
    }
    let det = c00 * c11 - c01 * c01;
    let chord = distance(p0, p3);
    let (mut left, mut right) = (0.0, 0.0);
    if det.abs() > 1e-12 {
        (left, right) = ((x0 * c11 - x1 * c01) / det, (c00 * x1 - c01 * x0) / det);
    }
    if left < 1e-6 * chord || right < 1e-6 * chord || left > 4.0 * chord || right > 4.0 * chord {
        // a near-straight or looping run
        (left, right) = (chord / 3.0, chord / 3.0);
    }
    [
        p0,
        [p0[0] + t1[0] * left, p0[1] + t1[1] * left],
        [p3[0] + t2[0] * right, p3[1] + t2[1] * right],
        p3,
    ]
}

/// Each point's parameter: how far along the run it lies, by the lengths of the steps to it.
fn by_chord(run: Run) -> Vec<f64> {
    let mut u = Vec::with_capacity(run.len);
    u.push(0.0);
    for i in 1..run.len {
        u.push(u[i - 1] + distance(run.at(i - 1), run.at(i)));
    }
    let total = u[run.len - 1];
    let total = if total == 0.0 { 1.0 } else { total };
    for x in &mut u {
        *x /= total;
    }
    u
}

/// The largest squared distance from a point to the curve at its parameter, and that point's index, the first of
/// equals: the middle point if none is off the curve.
fn worst(run: Run, c: &Cubic, u: &[f64]) -> (f64, usize) {
    let (mut worst, mut at) = (0.0, run.len / 2);
    for (i, (p, &t)) in run.points().zip(u).enumerate() {
        let q = bezier(c, t);
        let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
        let d = dx * dx + dy * dy;
        if d > worst {
            (worst, at) = (d, i);
        }
    }
    (worst, at)
}

/// Each parameter moved one Newton step towards its point's nearest place on the curve, within 0 to 1.
fn reparameterise(run: Run, c: &Cubic, u: &mut [f64]) {
    let d1: [Point; 3] =
        std::array::from_fn(|i| [3.0 * (c[i + 1][0] - c[i][0]), 3.0 * (c[i + 1][1] - c[i][1])]);
    let d2: [Point; 2] = std::array::from_fn(|i| {
        [
            2.0 * (d1[i + 1][0] - d1[i][0]),
            2.0 * (d1[i + 1][1] - d1[i][1]),
        ]
    });
    for (p, t) in run.points().zip(u) {
        let (q, s) = (bezier(c, *t), 1.0 - *t);
        let tt = *t;
        let q1 = [
            s * s * d1[0][0] + 2.0 * s * tt * d1[1][0] + tt * tt * d1[2][0],
            s * s * d1[0][1] + 2.0 * s * tt * d1[1][1] + tt * tt * d1[2][1],
        ];
        let q2 = [s * d2[0][0] + tt * d2[1][0], s * d2[0][1] + tt * d2[1][1]];
        let (ex, ey) = (q[0] - p[0], q[1] - p[1]);
        let num = ex * q1[0] + ey * q1[1];
        let den = q1[0] * q1[0] + q1[1] * q1[1] + ex * q2[0] + ey * q2[1];
        if den.abs() > 1e-12 {
            *t = least(1.0, most(0.0, tt - num / den));
        }
    }
}

/// Cubics through a run of points, from its first to its last, leaving along `t1` and arriving against `t2`, none
/// straying more than `tolerance` from the points: Python's `fit`. A run that strays further is split at its worst
/// point, the two halves sharing a tangent there, and the earlier half is fitted first. With them, the points it
/// visited, each pass charged to `left` before it is made. The cubics are added to `out`, so a loop's runs share
/// one list.
fn fit(
    out: &mut Vec<Cubic>,
    run: Run,
    t1: Point,
    t2: Point,
    tolerance: f64,
    left: &mut Allowance,
) -> Result<u64, Over> {
    let mut visited = 0;
    let err = tolerance * tolerance;
    let mut stack = vec![(run, t1, t2)];
    while let Some((run, a, b)) = stack.pop() {
        debug_assert!(run.len >= 2, "a run has two points at least");
        if run.len == 2 {
            let (p, q) = (run.at(0), run.at(1));
            let d = distance(p, q) / 3.0;
            out.push([
                p,
                [p[0] + a[0] * d, p[1] + a[1] * d],
                [q[0] + b[0] * d, q[1] + b[1] * d],
                q,
            ]);
            continue;
        }
        // the chord lengths, the least-squares fit and the search for the worst point, and on each try those
        // last two again and the Newton step
        let pass = 3 * visits(run.len);
        left.visit(pass)?;
        visited += pass;
        let mut u = by_chord(run);
        let mut c = least_squares(run, &u, a, b);
        let (mut e, mut at) = worst(run, &c, &u);
        let mut tries = if e < err * 16.0 { 4 } else { 0 };
        while e >= err && tries > 0 {
            left.visit(pass)?;
            visited += pass;
            reparameterise(run, &c, &mut u);
            c = least_squares(run, &u, a, b);
            (e, at) = worst(run, &c, &u);
            tries -= 1;
        }
        if e < err {
            out.push(c);
            continue;
        }
        let at = at.clamp(1, run.len - 2);
        let k = TANGENT.min(at).min(run.len - 1 - at);
        let (p, q) = (run.at(at - k), run.at(at + k));
        let tc = unit(p[0] - q[0], p[1] - q[1]);
        // pushed first, so the earlier half comes out first
        stack.push((run.part(at, run.len - at), [-tc[0], -tc[1]], b));
        stack.push((run.part(0, at + 1), a, tc));
    }
    Ok(visited)
}

/// The direction a run leaves its first point in, or arrives at its last against.
fn end_tangent(run: Run, last: bool) -> Point {
    let k = TANGENT.min(run.len - 1);
    let (a, b) = if last {
        (run.last(), run.at(run.len - 1 - k))
    } else {
        (run.at(0), run.at(k))
    };
    unit(b[0] - a[0], b[1] - a[1])
}

/// Whether any of the run's points is in any of the boxes, edges included.
fn boxed(run: Run, boxes: &[FocusBox]) -> bool {
    run.points().any(|[x, y]| {
        boxes
            .iter()
            .any(|&[x0, y0, x1, y1]| x0 <= x && x <= x1 && y0 <= y && y <= y1)
    })
}

/// Whether any point of a loop, given as `outline` takes it, is in any of the boxes, edges included: the test a
/// small patch in a focus is kept by.
pub fn in_focus(pts: &[HalfPixels], boxes: &[FocusBox]) -> bool {
    let whole = Run {
        loop_: pts,
        start: 0,
        len: pts.len(),
    };
    boxed(whole, boxes)
}

/// A loop fitted: its sharp corners, and its cubics end to end.
#[derive(Debug, Clone)]
pub struct Outline {
    /// The indices of its points at which it turns sharply; none looked for in a loop of ten points or fewer,
    /// which is drawn straight from point to point.
    pub corners: Option<Vec<usize>>,
    pub cubics: Vec<Cubic>,
    /// What finding the corners and fitting the runs took.
    pub work: Work,
    /// The time they took, if it was asked for.
    pub times: Times,
}

/// A closed loop, given by the middles of its edges (`loops::midpoints`), as cubics end to end: sharp where the
/// loop turns a corner, smooth between: Python's `outline`. A run between two corners with a point in one of
/// `boxes`, in the loop's pixels, is fitted to `tolerance / detail` along its whole length.
#[cfg(test)]
pub fn outline(pts: &[HalfPixels], tolerance: f64, boxes: &[FocusBox], detail: f64) -> Outline {
    outlined(
        pts,
        tolerance,
        boxes,
        detail,
        false,
        &mut Allowance::unlimited(),
    )
    .expect("an unlimited allowance is never spent")
}

/// `outline`, which also times finding the corners and fitting the runs if `timed`, and charges what it visits to
/// `left`: `Over` once a charge doesn't fit, before that work is done. The clock isn't read unless `timed`.
pub fn outlined(
    pts: &[HalfPixels],
    tolerance: f64,
    boxes: &[FocusBox],
    detail: f64,
    timed: bool,
    left: &mut Allowance,
) -> Result<Outline, Over> {
    let now = || timed.then(Instant::now);
    if pts.len() <= 2 * TANGENT {
        return Ok(Outline {
            corners: None,
            cubics: straight(pts),
            work: Work::default(),
            times: Times::default(),
        });
    }
    let started = now();
    let (at, skeleton) = corners(pts, left)?;
    let cornered = now();
    let mut cubics = Vec::new();
    let fitted = fitted(&mut cubics, pts, &at, tolerance, boxes, detail, left)?;
    let times = match (started, cornered) {
        (Some(started), Some(cornered)) => Times {
            corners: cornered - started,
            fit: cornered.elapsed(),
        },
        _ => Times::default(),
    };
    Ok(Outline {
        corners: Some(at),
        cubics,
        work: Work {
            skeleton,
            fit: fitted,
        },
        times,
    })
}

/// A loop of `2 * TANGENT` points or fewer, drawn straight from point to point.
fn straight(pts: &[HalfPixels]) -> Vec<Cubic> {
    let whole = Run {
        loop_: pts,
        start: 0,
        len: pts.len(),
    };
    (0..pts.len())
        .map(|i| {
            let (p, q) = (whole.at(i), whole.at(i + 1));
            [p, p, q, q]
        })
        .collect()
}

/// The runs of a loop of more than `2 * TANGENT` points between its sharp corners `at`, fitted and added to
/// `cubics`: the points visited, each pass charged to `left` before it is made.
fn fitted(
    cubics: &mut Vec<Cubic>,
    pts: &[HalfPixels],
    at: &[usize],
    tolerance: f64,
    boxes: &[FocusBox],
    detail: f64,
    left: &mut Allowance,
) -> Result<u64, Over> {
    let n = pts.len();
    let whole = Run {
        loop_: pts,
        start: 0,
        len: n,
    };
    let close = |run: Run| {
        if !boxes.is_empty() && boxed(run, boxes) {
            tolerance / detail
        } else {
            tolerance
        }
    };
    if at.is_empty() {
        // smooth all the way round: one run from the first point back to it, with one tangent there
        let (p, q) = (whole.at(TANGENT), whole.at(n - TANGENT));
        let t = unit(p[0] - q[0], p[1] - q[1]);
        let round = Run {
            len: n + 1,
            ..whole
        };
        return fit(cubics, round, t, [-t[0], -t[1]], close(whole), left);
    }
    let ends = at.iter().skip(1).copied().chain([at[0] + n]);
    let mut visited = 0;
    for (&a, b) in at.iter().zip(ends) {
        let run = whole.part(a, b - a + 1);
        visited += fit(
            cubics,
            run,
            end_tangent(run, false),
            end_tangent(run, true),
            close(run),
            left,
        )?;
    }
    Ok(visited)
}

/// A loop's sharp corners, found once to be fitted at many tolerances, which don't change them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sharp {
    /// Their indices among the loop's points, in order: under 2^32, as a loop has at most `MOST_POINTS`.
    at: Vec<u32>,
    /// The points the skeleton visited finding them.
    visited: u64,
}

/// The sharp corners of a loop, as `outlined` finds them, its visits charged to `left`: None for a loop of
/// `2 * TANGENT` points or fewer, which has none looked for.
pub fn sharp(pts: &[HalfPixels], left: &mut Allowance) -> Result<Option<Sharp>, Over> {
    if pts.len() <= 2 * TANGENT {
        return Ok(None);
    }
    assert!(
        pts.len() as u64 <= u64::from(u32::MAX),
        "a loop is refused past MOST_POINTS corners before it is fitted"
    );
    let (at, visited) = corners(pts, left)?;
    Ok(Some(Sharp {
        at: at.into_iter().map(|i| i as u32).collect(),
        visited,
    }))
}

/// `outlined`'s cubics from the corners `sharp` found, as `sharp` gave them for `pts`, the skeleton's visits
/// charged to `left` again as `corners` charges them: all of them, or `Over::Visits` and none if they don't fit,
/// which is where `corners` would have stopped.
pub fn outlined_at(
    pts: &[HalfPixels],
    sharp: Option<&Sharp>,
    tolerance: f64,
    boxes: &[FocusBox],
    detail: f64,
    left: &mut Allowance,
) -> Result<Vec<Cubic>, Over> {
    let Some(sharp) = sharp else {
        return Ok(straight(pts));
    };
    left.visit(sharp.visited)?;
    let at: Vec<usize> = sharp.at.iter().map(|&i| i as usize).collect();
    let mut cubics = Vec::new();
    fitted(&mut cubics, pts, &at, tolerance, boxes, detail, left)?;
    Ok(cubics)
}

/// A frame's boxes in a grid's pixels, for a grid `size` and a frame `frame`: each side scaled by the grid's size
/// over the frame's, as Python's `focused` does it.
pub fn in_grid(boxes: &[FocusBox], size: [u32; 2], frame: [u32; 2]) -> Vec<FocusBox> {
    let kx = f64::from(size[0]) / f64::from(frame[0]);
    let ky = f64::from(size[1]) / f64::from(frame[1]);
    boxes
        .iter()
        .map(|&[x0, y0, x1, y1]| [x0 * kx, y0 * ky, x1 * kx, y1 * ky])
        .collect()
}

/// Corner indices as a line of text, a space between: `-` for a loop that had none looked for.
pub fn corners_line(out: &mut String, corners: Option<&[usize]>) {
    match corners {
        None => out.push('-'),
        Some(corners) => {
            for (n, k) in corners.iter().enumerate() {
                let space = if n == 0 { "" } else { " " };
                write!(out, "{space}{k}").expect("a String takes what is written to it");
            }
        }
    }
    out.push('\n');
}

/// The digits of `v` in decimal.
pub fn digits(v: u64) -> u64 {
    v.checked_ilog10().map_or(1, |d| u64::from(d) + 1)
}

/// The length of the line `corners_line` writes.
pub fn corners_line_len(corners: Option<&[usize]>) -> u64 {
    match corners {
        None => 2,
        Some(corners) => corners
            .iter()
            .map(|&k| digits(k as u64) + 1)
            .sum::<u64>()
            .max(1),
    }
}

/// The length of the line `cubics_line` writes: each cubic is eight floats of 16 digits, seven commas and a space
/// or the newline.
pub fn cubics_line_len(cubics: &[Cubic]) -> u64 {
    (cubics.len() as u64 * (8 * 16 + 7 + 1)).max(1)
}

/// Cubics as a line of text, a space between: each its eight floats as their 16 hexadecimal digits, big end
/// first, with a comma between.
pub fn cubics_line(out: &mut String, cubics: &[Cubic]) {
    for (n, c) in cubics.iter().enumerate() {
        if n > 0 {
            out.push(' ');
        }
        for (m, v) in c.iter().flatten().enumerate() {
            let comma = if m == 0 { "" } else { "," };
            write!(out, "{comma}{:016x}", v.to_bits())
                .expect("a String takes what is written to it");
        }
    }
    out.push('\n');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loops::{loops, midpoints};
    use crate::raster::Grey;

    /// A picture from rows of text, `#` for a set pixel.
    fn mask(rows: &[String]) -> Grey {
        let data = rows
            .iter()
            .flat_map(|row| row.chars().map(|c| u8::from(c == '#')))
            .collect();
        Grey::new(rows[0].len() as u32, rows.len() as u32, data)
    }

    /// A picture `size` square of the pixels whose middles are from `hole` to `r` from its middle.
    fn disc(size: u32, r: f64, hole: f64) -> Grey {
        let c = f64::from(size) / 2.0;
        let data = (0..size * size)
            .map(|i| {
                let d = length(f64::from(i % size) + 0.5 - c, f64::from(i / size) + 0.5 - c);
                u8::from(hole <= d && d <= r)
            })
            .collect();
        Grey::new(size, size, data)
    }

    /// The one loop of a picture's set pixels, as the middles of its edges.
    fn only_loop(grid: &Grey) -> Vec<HalfPixels> {
        let found: Vec<_> = loops(grid, 1).collect();
        assert_eq!(found.len(), 1);
        midpoints(&found[0])
    }

    /// Points along each cubic, `steps` to a cubic.
    fn flattened(cubics: &[Cubic], steps: u32) -> Vec<Point> {
        cubics
            .iter()
            .flat_map(|c| (0..steps).map(move |k| bezier(c, f64::from(k) / f64::from(steps))))
            .collect()
    }

    /// A polygon's area, clockwise on the page positive.
    fn area(pts: &[Point]) -> f64 {
        let next = pts.iter().cycle().skip(1);
        pts.iter()
            .zip(next)
            .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
            .sum::<f64>()
            / 2.0
    }

    #[test]
    fn a_rectangle_keeps_its_four_corners() {
        let mut rows = vec![".".repeat(40)];
        rows.extend(std::iter::repeat_n(
            format!("{}{}{}", ".".repeat(5), "#".repeat(30), ".".repeat(5)),
            20,
        ));
        rows.push(".".repeat(40));
        let pts = only_loop(&mask(&rows));
        let at: Vec<Point> = corners(&pts, &mut Allowance::unlimited())
            .unwrap()
            .0
            .iter()
            .map(|&i| pixels(pts[i]))
            .collect();
        assert_eq!(at.len(), 4);
        for corner in [[5.0, 1.0], [35.0, 1.0], [35.0, 21.0], [5.0, 21.0]] {
            assert!(
                at.iter().any(|&p| distance(p, corner) <= 1.0),
                "{corner:?} in {at:?}"
            );
        }
        let fitted = outline(&pts, 1.0, &[], 1.0);
        assert_eq!(fitted.corners.as_ref().map(Vec::len), Some(4));
        let drawn = area(&flattened(&fitted.cubics, 16));
        assert!((drawn - 600.0).abs() <= 12.0, "{drawn}");
    }

    #[test]
    fn a_disc_is_a_smooth_closed_path_of_few_curves() {
        let pts = only_loop(&disc(120, 50.0, 0.0));
        let fitted = outline(&pts, 1.0, &[], 1.0);
        assert_eq!(fitted.corners, Some(vec![]));
        let cubics = &fitted.cubics;
        assert!(cubics.len() <= 12, "{}", cubics.len());
        // end to end, and closed
        let next = cubics.iter().cycle().skip(1);
        assert!(cubics.iter().zip(next).all(|(a, b)| a[3] == b[0]));
        let along = flattened(cubics, 16);
        let round = std::f64::consts::PI * 2500.0;
        assert!((area(&along) - round).abs() <= 0.02 * round);
        assert!(
            along
                .iter()
                .all(|&[x, y]| (length(x - 60.0, y - 60.0) - 50.0).abs() < 1.5)
        );
    }

    #[test]
    fn a_looser_tolerance_takes_fewer_curves() {
        let data = (0..200 * 120)
            .map(|i| {
                let (x, y) = (f64::from(i % 200), f64::from(i / 200));
                u8::from(length(x - 100.0, (y - 60.0) * 2.0) < 80.0 + 6.0 * libm::sin(x / 5.0))
            })
            .collect();
        let pts = only_loop(&Grey::new(200, 120, data));
        let curves = |tolerance| outline(&pts, tolerance, &[], 1.0).cubics.len();
        assert!(curves(4.0) < curves(0.7));
    }

    #[test]
    fn a_loop_of_ten_points_or_fewer_is_drawn_straight() {
        let pts = only_loop(&mask(&["##".into(), "#.".into()]));
        assert_eq!(pts.len(), 8);
        let fitted = outline(&pts, 1.0, &[], 1.0);
        assert_eq!(fitted.corners, None);
        assert_eq!(fitted.cubics.len(), 8);
        for (n, c) in fitted.cubics.iter().enumerate() {
            let (p, q) = (pixels(pts[n]), pixels(pts[(n + 1) % 8]));
            assert_eq!(*c, [p, p, q, q]);
        }
    }

    #[test]
    fn a_run_in_a_focus_box_is_fitted_closer_and_one_outside_is_not() {
        let pts = only_loop(&disc(120, 50.0, 0.0));
        let plain = outline(&pts, 2.0, &[], 1.0).cubics;
        // a box over the disc's left edge, and one that misses it
        let near = outline(&pts, 2.0, &[[5.0, 50.0, 15.0, 70.0]], 4.0).cubics;
        let away = outline(&pts, 2.0, &[[200.0, 200.0, 300.0, 300.0]], 4.0).cubics;
        assert!(near.len() > plain.len());
        assert_eq!(away, plain);
    }

    #[test]
    fn a_point_on_a_boxs_edge_is_in_it() {
        let pts = only_loop(&disc(120, 50.0, 0.0));
        let whole = Run {
            loop_: &pts,
            start: 0,
            len: pts.len(),
        };
        // boxes that hold one point of the loop, on an edge or a corner, and boxes that stop short of it: the
        // nearest other point is half a pixel away
        let [x, y] = pixels(pts[0]);
        let on = [
            [x - 0.25, y - 0.25, x, y],
            [x, y, x + 0.25, y + 0.25],
            [x - 0.25, y, x, y + 0.25],
            [x, y - 0.25, x + 0.25, y],
        ];
        let off = [
            [x - 0.25, y - 0.25, x - 0.125, y],
            [x + 0.125, y, x + 0.25, y + 0.25],
            [x - 0.25, y + 0.125, x, y + 0.25],
            [x, y - 0.25, x + 0.25, y - 0.125],
        ];
        let plain = outline(&pts, 2.0, &[], 1.0).cubics;
        for b in on {
            assert!(boxed(whole, &[b]), "{b:?}");
            // the disc is one run, so the whole loop is fitted closer
            assert_ne!(outline(&pts, 2.0, &[b], 8.0).cubics, plain, "{b:?}");
        }
        for b in off {
            assert!(!boxed(whole, &[b]), "{b:?}");
            assert_eq!(outline(&pts, 2.0, &[b], 8.0).cubics, plain, "{b:?}");
        }
    }

    #[test]
    fn a_frames_boxes_are_scaled_to_the_grid_as_python_scales_them() {
        // 140 / 600 is no exact double: the box is multiplied by it, not by 140 and then divided by 600
        let k = 140.0 / 600.0;
        let scaled = in_grid(&[[33.3, 10.0, 77.7, 61.1]], [140, 100], [600, 400]);
        assert_eq!(scaled, [[33.3 * k, 10.0 * 0.25, 77.7 * k, 61.1 * 0.25]]);
        assert_ne!(scaled[0][2], 77.7 * 140.0 / 600.0);
    }

    #[test]
    fn the_worst_point_is_the_first_of_equals_or_else_the_middle() {
        let run = |pts| Run {
            loop_: pts,
            start: 0,
            len: pts.len(),
        };
        let at_origin = [[0.0, 0.0]; 4];
        let u = [0.0, 0.25, 0.5, 1.0];
        // (1, 0) and (0, 1) are as far from the origin
        let pts = [[0, 0], [2, 0], [0, 2], [0, 0]];
        assert_eq!(worst(run(&pts), &at_origin, &u), (1.0, 1));
        let pts = [[0, 0]; 4];
        assert_eq!(worst(run(&pts), &at_origin, &u), (0.0, 2));
    }

    #[test]
    fn the_skeleton_visits_each_point_between_the_ends_of_each_segment() {
        // in a line, no point is further than `SKELETON` from it, so one segment is searched
        let line: Vec<Point> = (0..20).map(|i| [f64::from(i), 0.0]).collect();
        let mut kept = Vec::new();
        assert_eq!(
            simplify(|i| line[i], 0, 19, &mut kept, &mut Allowance::unlimited()).unwrap(),
            18
        );
        assert!(kept.is_empty());
        // a tent: the peak is kept, and each side is searched again
        let tent: Vec<Point> = (0..21)
            .map(|i| [f64::from(i), f64::from(10 - (i - 10i32).abs())])
            .collect();
        assert_eq!(
            simplify(|i| tent[i], 0, 20, &mut kept, &mut Allowance::unlimited()).unwrap(),
            19 + 9 + 9
        );
        assert_eq!(kept, [10]);
    }

    #[test]
    fn the_fit_visits_a_run_three_times_a_pass() {
        let pts: Vec<HalfPixels> = (0..12).map(|i| [2 * i, 0]).collect();
        let run = Run {
            loop_: &pts,
            start: 0,
            len: 12,
        };
        // a straight run is fitted on the first pass
        let mut cubics = Vec::new();
        let visited = fit(
            &mut cubics,
            run,
            [1.0, 0.0],
            [-1.0, 0.0],
            1.0,
            &mut Allowance::unlimited(),
        )
        .unwrap();
        assert_eq!(cubics.len(), 1);
        assert_eq!(visited, 3 * 12);
        // two points are joined without a pass, after what is there
        let visited = fit(
            &mut cubics,
            run.part(0, 2),
            [1.0, 0.0],
            [-1.0, 0.0],
            1.0,
            &mut Allowance::unlimited(),
        )
        .unwrap();
        assert_eq!((visited, cubics.len()), (0, 2));
    }

    #[test]
    fn a_stage_lines_length_is_known_before_it_is_written() {
        let pts = only_loop(&disc(120, 50.0, 0.0));
        let fitted = outline(&pts, 1.0, &[], 1.0);
        let short = outline(&pts[..4], 1.0, &[], 1.0);
        for corners in [
            None,
            Some(&[][..]),
            Some(&[0, 9, 10, 12_345][..]),
            fitted.corners.as_deref(),
        ] {
            let mut out = String::from("before");
            corners_line(&mut out, corners);
            assert_eq!(
                out.len() as u64 - 6,
                corners_line_len(corners),
                "{corners:?}"
            );
        }
        for cubics in [&[][..], &short.cubics, &fitted.cubics] {
            let mut out = String::new();
            cubics_line(&mut out, cubics);
            assert_eq!(out.len() as u64, cubics_line_len(cubics));
        }
        let corners: Vec<[u32; 2]> = vec![[0, 0], [9, 10], [16_384, 99], [u32::MAX, 1]];
        for n in 0..=corners.len() {
            let mut out = String::new();
            crate::loops::line(&mut out, &corners[..n]);
            assert_eq!(out.len() as u64, crate::loops::line_len(&corners[..n]));
        }
        assert_eq!(
            [digits(0), digits(9), digits(10), digits(u64::MAX)],
            [1, 1, 2, 20]
        );
    }

    #[test]
    fn an_allowance_is_spent_only_when_the_charge_fits() {
        let mut left = Allowance {
            visits: 10,
            points: 5,
            ..Allowance::unlimited()
        };
        assert_eq!(left.visit(10), Ok(()));
        assert_eq!(left.visit(1), Err(Over::Visits));
        assert_eq!(left.visits, 0);
        assert_eq!(left.hold(6), Err(Over::Points));
        assert_eq!(left.points, 5);
        assert_eq!(left.hold(5), Ok(()));
        assert_eq!(left.points, 0);
    }

    #[test]
    fn the_skeleton_stops_before_a_segment_it_cant_pay_for() {
        let tent: Vec<Point> = (0..21)
            .map(|i| [f64::from(i), f64::from(10 - (i - 10i32).abs())])
            .collect();
        let searched = |visits: u64| {
            let mut left = Allowance {
                visits,
                ..Allowance::unlimited()
            };
            (
                simplify(|i| tent[i], 0, 20, &mut Vec::new(), &mut left),
                left.visits,
            )
        };
        // the whole tent is 19 + 9 + 9
        assert_eq!(searched(37), (Ok(37), 0));
        assert_eq!(searched(40), (Ok(37), 3));
        // the whole and the first side are paid for, the second isn't, and what is left stays
        assert_eq!(searched(36), (Err(Over::Visits), 8));
        assert_eq!(searched(27), (Err(Over::Visits), 8));
        assert_eq!(searched(18), (Err(Over::Visits), 18));
    }

    #[test]
    fn the_fit_stops_before_a_pass_it_cant_pay_for() {
        let pts = only_loop(&disc(120, 50.0, 0.0));
        let whole = outline(&pts, 0.5, &[], 1.0);
        let spent = whole.work.skeleton + whole.work.fit;
        let within = |visits: u64| {
            outlined(
                &pts,
                0.5,
                &[],
                1.0,
                false,
                &mut Allowance {
                    visits,
                    ..Allowance::unlimited()
                },
            )
        };
        // exactly enough fits the loop as an unlimited allowance does
        let exact = within(spent).unwrap();
        assert_eq!((exact.cubics, exact.work), (whole.cubics, whole.work));
        assert_eq!(within(spent - 1).unwrap_err(), Over::Visits);
        // the skeleton alone is paid for, the fit isn't
        assert_eq!(within(whole.work.skeleton).unwrap_err(), Over::Visits);
        let mut left = Allowance::unlimited();
        outlined(&pts, 0.5, &[], 1.0, false, &mut left).unwrap();
        assert_eq!(u64::MAX - left.visits, spent);
        assert_eq!(left.points, u64::MAX);
    }

    #[test]
    fn a_loops_work_is_counted_and_a_short_loop_takes_none() {
        let short = only_loop(&mask(&["##".into(), "#.".into()]));
        assert_eq!(outline(&short, 1.0, &[], 1.0).work, Work::default());
        let pts = only_loop(&disc(120, 50.0, 0.0));
        let work = outline(&pts, 1.0, &[], 1.0).work;
        // the first point's furthest, then at least the two halves of the loop
        assert!(work.skeleton >= 2 * visits(pts.len() - 1) - 2, "{work:?}");
        // the whole loop is one run, at least one pass over it
        assert!(work.fit >= 3 * visits(pts.len() + 1), "{work:?}");
        assert_eq!(outline(&pts, 1.0, &[], 1.0).work, work);
    }

    #[test]
    fn a_fit_is_timed_only_when_asked() {
        let pts = only_loop(&disc(120, 50.0, 0.0));
        let plain = outline(&pts, 1.0, &[], 1.0);
        assert_eq!(plain.times.corners + plain.times.fit, Duration::ZERO);
        let timed = outlined(&pts, 1.0, &[], 1.0, true, &mut Allowance::unlimited()).unwrap();
        assert!(timed.times.corners + timed.times.fit > Duration::ZERO);
        assert_eq!((timed.work, &timed.cubics), (plain.work, &plain.cubics));
    }

    #[test]
    fn nothing_here_is_fused() {
        // Python rounds every product before it adds it: a fused multiply-add here would change the cubics
        let fused = concat!("mul", "_add");
        assert!(!include_str!("fit.rs").contains(fused));
    }

    #[test]
    fn python_clamps_as_min_and_max_do() {
        assert_eq!(most(0.0, f64::NAN), 0.0);
        assert_eq!(least(1.0, f64::NAN), 1.0);
        assert!(most(0.0, -0.0).is_sign_positive());
        assert!(least(-0.0, 0.0).is_sign_negative());
    }

    #[test]
    fn stage_lines_are_corner_indices_and_floats_as_hex() {
        let mut text = String::new();
        corners_line(&mut text, None);
        corners_line(&mut text, Some(&[]));
        corners_line(&mut text, Some(&[0, 14, 17]));
        assert_eq!(text, "-\n\n0 14 17\n");
        let mut text = String::new();
        let c = [[0.5, 1.0], [-0.0, 2.0], [1.0 / 3.0, 3.0], [4.0, 5.0]];
        cubics_line(&mut text, &[c, c]);
        let one = "3fe0000000000000,3ff0000000000000,8000000000000000,4000000000000000,\
                   3fd5555555555555,4008000000000000,4010000000000000,4014000000000000";
        assert_eq!(text, format!("{one} {one}\n"));
    }

    /// Python's `math.hypot` against kento's square root of the sum of squares, over every pair of half-pixel
    /// differences from 0 to 2,000 (Python's `hypot` takes their sizes first, so the signs add nothing): the
    /// SHA-256 of the 4,001 × 4,001 lengths, each as its 8 bytes big end first, in the order Python ran them,
    /// as Python 3.15.3 gave it on macOS aarch64 (see the curve-fitting plan's Deviations).
    #[test]
    fn lengths_on_the_half_pixel_lattice_are_pythons_hypot() {
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        let mut row = Vec::with_capacity(4001 * 8);
        for a in 0..=4000u32 {
            row.clear();
            for b in 0..=4000u32 {
                row.extend(length(f64::from(a) / 2.0, f64::from(b) / 2.0).to_be_bytes());
            }
            hash.update(&row);
        }
        let hex: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            hex,
            "4857f01b5fe9a73ee29d57bcc6c099333e8e4d0a1b84891e29762de449c211ae"
        );
    }
}
