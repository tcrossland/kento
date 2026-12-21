//! The trace: the layers from the bottom up, each a name, a fill and its SVG path data, as compact JSON in a
//! frame `width` by `height`. It is the file comic-spec's renderer reads as a version 1 trace, which names no
//! version.
//!
//! `traced` is comic-spec's `trace`, a subpath for each loop of one grid that is kept, and `document` its
//! `document`.

use std::fmt::Write as _;

use crate::error::Error;
use crate::fit::{self, FocusBox};
use crate::loops::{self, HalfPixels};
use crate::path::write_path;
use crate::raster::Grey;
use crate::settings::Ink;

/// The curve stage's work limits, for one run across all its layers.
pub use crate::fit::{MOST_POINTS, MOST_STAGE_BYTES, MOST_TRACE_BYTES, MOST_VISITS};
/// What fitting a layer took, as `Effort` gives it.
pub use crate::fit::{Times, Work};

/// How one grid's pixels are traced. Areas and tolerances are in the grid's pixels.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Tracing {
    /// How far a curve may stray from the edge of the pixels.
    pub tolerance: f64,
    /// The area under which a patch, or a hole, is left out.
    pub min_area: f64,
    /// Where the trace is finer, in the grid's pixels.
    pub boxes: Vec<FocusBox>,
    /// How many times finer it is there; 1 is no finer, and then `boxes` and `least` change nothing.
    pub detail: f64,
    /// The area a patch with a point in a box is kept from, `min_area` if that is smaller. Without it, `min_area`
    /// over `detail` squared.
    pub least: Option<f64>,
    /// The trace's units to one of the grid's pixels, across and down.
    pub scale: [f64; 2],
    /// The decimal places a coordinate is written to.
    pub decimals: u32,
    /// Whether to time the fit, which reads the clock twice a loop.
    pub timed: bool,
}

impl Tracing {
    /// The boxes a run is fitted closer in: none unless the focus is finer.
    fn focus_boxes(&self) -> &[FocusBox] {
        if self.detail == 1.0 { &[] } else { &self.boxes }
    }

    /// The area a patch with a point in a box is kept from, as Python's `trace` works it out.
    fn least_area(&self) -> f64 {
        self.least.map_or_else(
            || self.min_area / (self.detail * self.detail),
            |least| least.min(self.min_area),
        )
    }

    /// Whether a loop of twice the area `twice` is large enough to keep anywhere, and whether, if not, it is large
    /// enough to keep in a box: the test `traced` takes before it holds a loop's points.
    fn sizes_up(&self, twice: i64, boxes: &[FocusBox], least: f64) -> (bool, bool) {
        let large = loops::at_least(twice, self.min_area);
        (
            large,
            !large && !boxes.is_empty() && loops::at_least(twice, least),
        )
    }
}

/// What one grid at one level came to.
#[derive(Debug, Clone)]
pub(crate) struct Traced {
    /// The path data, to be filled even-odd.
    pub d: String,
    /// The text of each loop, of its sharp corners and of its cubics, a line a loop: every loop, whether or not it
    /// is kept. None unless asked for.
    pub stages: Option<[String; 3]>,
    /// What fitting it took.
    pub effort: Effort,
}

/// What fitting one grid's loops took: how many were fitted, the longest of them in points, the points of every
/// loop taken past the area test, and their work and times summed. With the stages kept, every loop is fitted,
/// those the trace leaves out too, and counted.
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct Effort {
    /// The loops fitted.
    pub loops: u64,
    /// The longest of them, in points.
    pub longest: usize,
    /// The points of the loops whose middles were found: what the run holds grows with them.
    pub points: u64,
    /// The points visited finding the corners and fitting the runs between them.
    pub work: Work,
    /// The time that took, or zero if it wasn't timed.
    pub times: Times,
}

/// The pixels of `grid` valued `level` or more, traced: a subpath per patch and per hole, those under the least
/// area left out. `keep_stages` says whether to keep what was made on the way, which takes every loop being fitted.
/// Each loop's points are charged to `left` before its middles are found, and its fit as it goes: `Over` once a
/// charge doesn't fit.
pub(crate) fn traced(
    grid: &Grey,
    level: u8,
    how: &Tracing,
    keep_stages: bool,
    left: &mut fit::Allowance,
) -> Result<Traced, fit::Over> {
    let (boxes, least) = (how.focus_boxes(), how.least_area());
    let mut d = String::new();
    let mut stages = keep_stages.then(<[String; 3]>::default);
    let mut effort = Effort::default();
    let mut walk = loops::loops(grid, level);
    // a loop longer than a run may hold at all is refused before it is walked whole, whatever its area
    while let Some(corners) = walk.next_within(left.loop_points) {
        let corners = corners.map_err(|_| fit::Over::Loop)?;
        let twice = loops::twice_area(&corners);
        let (large, small) = how.sizes_up(twice, boxes, least);
        if !large && !small && stages.is_none() {
            continue;
        }
        if let Some([found, _, _]) = &mut stages {
            left.stage(loops::line_len(&corners))?;
            loops::line(found, &corners);
        }
        let points = corners.len() as u64;
        left.hold(points)?;
        effort.points += points;
        let middles = loops::midpoints(&corners);
        drop(corners);
        let kept = large || small && fit::in_focus(&middles, boxes);
        if !kept && stages.is_none() {
            continue;
        }
        let outline = fit::outlined(&middles, how.tolerance, boxes, how.detail, how.timed, left)?;
        effort.loops += 1;
        effort.longest = effort.longest.max(middles.len());
        effort.work = effort.work + outline.work;
        effort.times = effort.times + outline.times;
        if let Some([_, sharp, fitted]) = &mut stages {
            left.stage(fit::corners_line_len(outline.corners.as_deref()))?;
            fit::corners_line(sharp, outline.corners.as_deref());
            left.stage(fit::cubics_line_len(&outline.cubics))?;
            fit::cubics_line(fitted, &outline.cubics);
        }
        if kept {
            write_path(&mut d, &outline.cubics, how.scale, how.decimals, left)?;
        }
    }
    Ok(Traced { d, stages, effort })
}

/// A loop of one grid at one level, found once to be traced at many coarsenesses, none finer than the one it was
/// found at (`found`).
#[derive(Debug, Clone)]
pub(crate) enum Found {
    /// A loop held at that coarseness but never kept: a small patch out of every box. Only its points are charged.
    Held { twice: i64, points: u64 },
    /// A loop kept at that coarseness, which a coarser one may leave out: what fitting it at any tolerance takes.
    Kept {
        twice: i64,
        middles: Vec<HalfPixels>,
        /// Whether a point of it is in a box, if there are boxes.
        in_focus: bool,
        sharp: Option<fit::Sharp>,
    },
}

/// The loops of `grid` at `level` that `traced` holds with `floor`, the finest of the coarsenesses they will be
/// traced at, in the order `traced` meets them: a loop it leaves out with `floor` is left out with any coarser
/// tracing, whose areas are no smaller. What finding them takes is charged to `left` as `traced` charges it, the
/// loop cap, each loop's points held and the skeletons of those kept, so finding them is refused where the
/// trace at `floor` would be, or earlier.
pub(crate) fn found(
    grid: &Grey,
    level: u8,
    floor: &Tracing,
    left: &mut fit::Allowance,
) -> Result<Vec<Found>, fit::Over> {
    let (boxes, least) = (floor.focus_boxes(), floor.least_area());
    let mut out = Vec::new();
    let mut walk = loops::loops(grid, level);
    while let Some(corners) = walk.next_within(left.loop_points) {
        let corners = corners.map_err(|_| fit::Over::Loop)?;
        let twice = loops::twice_area(&corners);
        let (large, small) = floor.sizes_up(twice, boxes, least);
        if !large && !small {
            continue;
        }
        let points = corners.len() as u64;
        left.hold(points)?;
        let middles = loops::midpoints(&corners);
        drop(corners);
        let in_focus = !boxes.is_empty() && fit::in_focus(&middles, boxes);
        if !large && !in_focus {
            out.push(Found::Held { twice, points });
            continue;
        }
        let sharp = fit::sharp(&middles, left)?;
        out.push(Found::Kept {
            twice,
            middles,
            in_focus,
            sharp,
        });
    }
    Ok(out)
}

/// The path data `traced` writes for the loops `found` found, traced as `how` says, which must be no finer than
/// the tracing they were found with: each loop charged to `left` as `traced` charges it.
pub(crate) fn refitted(
    found: &[Found],
    how: &Tracing,
    left: &mut fit::Allowance,
) -> Result<String, fit::Over> {
    let (boxes, least) = (how.focus_boxes(), how.least_area());
    let mut d = String::new();
    for loop_ in found {
        let (Found::Held { twice, .. } | Found::Kept { twice, .. }) = *loop_;
        let (large, small) = how.sizes_up(twice, boxes, least);
        if !large && !small {
            continue;
        }
        match loop_ {
            Found::Held { points, .. } => left.hold(*points)?,
            Found::Kept {
                middles,
                in_focus,
                sharp,
                ..
            } => {
                left.hold(middles.len() as u64)?;
                if large || *in_focus {
                    let cubics = fit::outlined_at(
                        middles,
                        sharp.as_ref(),
                        how.tolerance,
                        boxes,
                        how.detail,
                        left,
                    )?;
                    write_path(&mut d, &cubics, how.scale, how.decimals, left)?;
                }
            }
        }
    }
    Ok(d)
}

/// A trace: its frame, `width` by `height` in its units, and its layers from the bottom up. It is made only by the
/// curve stage or read from JSON by [`Trace::from_json`], so it is always in the form `schema/trace.schema.json`
/// defines, and [`Trace::to_json`] writes it as kento writes a trace file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trace {
    pub(crate) width: u64,
    pub(crate) height: u64,
    pub(crate) layers: Vec<Layer>,
}

impl Trace {
    /// The trace whose JSON is `text`, read as untrusted and checked to the schema's form, its path data included,
    /// as `kento draw` and `kento svg` read a trace.
    ///
    /// # Errors
    ///
    /// `Error::Trace` if the text is over `draw::MOST_TRACE_FILE` bytes, can't be read, or isn't in form.
    pub fn from_json(text: &[u8]) -> Result<Trace, Error> {
        crate::draw::formed(text)
    }

    /// The trace as kento writes a trace file: one line of JSON with no spaces, and a newline after it.
    pub fn to_json(&self) -> String {
        document(self.width, self.height, &self.layers)
    }

    /// Its width in its units: the frame's width times the settings' `curves.grid`.
    pub fn width(&self) -> u64 {
        self.width
    }

    /// Its height in its units: the frame's height times the settings' `curves.grid`.
    pub fn height(&self) -> u64 {
        self.height
    }

    /// Its layers, from the bottom up.
    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }

    /// Each layer's fill as an ink.
    pub(crate) fn inks(&self) -> Vec<Ink> {
        self.layers
            .iter()
            .map(|l| Ink::try_from(l.fill.clone()).expect("a trace's fills are #RRGGBB"))
            .collect()
    }
}

/// One layer of a trace.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Layer {
    /// Its name: plain letters, digits, `-` and `_`, as the settings check, so it is written as it stands.
    pub name: String,
    /// Its colour, `#RRGGBB`.
    pub fill: String,
    /// Its path data, to be filled even-odd.
    pub d: String,
}

/// The paper's path: the whole frame.
pub(crate) fn paper(width: u64, height: u64) -> String {
    format!("M0 0h{width}v{height}h-{width}z")
}

/// The length in bytes of the text `document` writes for these layers, worked out without writing it.
pub(crate) fn document_len(width: u64, height: u64, layers: &[Layer]) -> u64 {
    let head = format!(r#"{{"width":{width},"height":{height},"layers":["#).len();
    let each: usize = layers
        .iter()
        .map(|l| l.name.len() + l.fill.len() + l.d.len() + r#"{"name":"","fill":"","d":""}"#.len())
        .sum();
    (head + each + layers.len().saturating_sub(1) + "]}\n".len()) as u64
}

/// The trace's text: one line of JSON with no spaces, and a newline after it. It is written into one `String` of
/// about its own size, so a long path is copied once.
pub(crate) fn document(width: u64, height: u64, layers: &[Layer]) -> String {
    let length: usize = layers
        .iter()
        .map(|l| l.name.len() + l.fill.len() + l.d.len() + r#"{"name":"","fill":"","d":""},"#.len())
        .sum();
    let mut out = String::with_capacity(length + 80);
    let mut put = |text: std::fmt::Arguments| {
        out.write_fmt(text)
            .expect("a String takes what is written to it");
    };
    put(format_args!(
        r#"{{"width":{width},"height":{height},"layers":["#
    ));
    for (n, l) in layers.iter().enumerate() {
        debug_assert!(
            [&l.name, &l.fill, &l.d].iter().all(|text| text
                .bytes()
                .all(|b| (0x20..0x7f).contains(&b) && b != b'"' && b != b'\\')),
            "a layer's text needs no escaping"
        );
        let comma = if n == 0 { "" } else { "," };
        put(format_args!(
            r#"{comma}{{"name":"{}","fill":"{}","d":"{}"}}"#,
            l.name, l.fill, l.d
        ));
    }
    put(format_args!("]}}\n"));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture `width` by `height` of the pixels `set` says.
    fn picture(width: u32, height: u32, set: impl Fn(u32, u32) -> bool) -> Grey {
        let data = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| u8::from(set(x, y)))
            .collect();
        Grey::of(width, height, data)
    }

    /// How far a pixel's middle is from the middle of a picture `size` square.
    fn from_middle(size: u32, x: u32, y: u32) -> f64 {
        let c = f64::from(size) / 2.0;
        let (dx, dy) = (f64::from(x) + 0.5 - c, f64::from(y) + 0.5 - c);
        (dx * dx + dy * dy).sqrt()
    }

    fn disc(size: u32, r: f64, hole: f64) -> Grey {
        picture(size, size, |x, y| {
            (hole..=r).contains(&from_middle(size, x, y))
        })
    }

    /// A disc with a rippled edge and no corners sharp enough to pin a curve: a tolerance shows in its curves.
    fn wavy() -> Grey {
        picture(120, 120, |x, y| {
            let (dx, dy) = (f64::from(x) - 60.0, f64::from(y) - 60.0);
            let r = 45.0 + 5.0 * libm::sin(libm::atan2(dy, dx) * 9.0);
            (dx * dx + dy * dy).sqrt() < r
        })
    }

    /// Two 3 by 3 patches, one in the left half and one in the right.
    fn specks() -> Grey {
        picture(60, 30, |x, y| {
            (10..13).contains(&y) && ((10..13).contains(&x) || (40..43).contains(&x))
        })
    }

    const LEFT: FocusBox = [0.0, 0.0, 30.0, 30.0];

    /// No focus, a unit a pixel and a decimal place.
    fn how(tolerance: f64, min_area: f64) -> Tracing {
        Tracing {
            tolerance,
            min_area,
            boxes: Vec::new(),
            detail: 1.0,
            least: None,
            scale: [1.0, 1.0],
            decimals: 1,
            timed: false,
        }
    }

    fn focused(how: Tracing, boxes: &[FocusBox], detail: f64) -> Tracing {
        Tracing {
            boxes: boxes.to_vec(),
            detail,
            ..how
        }
    }

    fn d(grid: &Grey, how: &Tracing) -> String {
        traced(grid, 1, how, false, &mut fit::Allowance::unlimited())
            .unwrap()
            .d
    }

    fn subpaths(d: &str) -> usize {
        d.matches('M').count()
    }

    /// How many cubics a path draws: the numbers after each `c`, six to a curve.
    fn curves_in(d: &str) -> usize {
        d.split('c')
            .skip(1)
            .map(|run| {
                let run = run.split(char::is_alphabetic).next().unwrap_or_default();
                // a number starts at a minus sign or after a space, or is the run's first; a point after a
                // number that has one starts the next
                let mut numbers = 0;
                let (mut open, mut pointed) = (false, false);
                for ch in run.chars() {
                    let starts = match ch {
                        ' ' => {
                            open = false;
                            false
                        }
                        '-' => true,
                        '.' => !open || pointed,
                        _ => !open,
                    };
                    if starts {
                        numbers += 1;
                        (open, pointed) = (true, false);
                    }
                    pointed |= ch == '.';
                }
                numbers / 6
            })
            .sum()
    }

    // The cases of comic-spec's tests/test_trace.py.

    #[test]
    fn a_ring_keeps_its_hole() {
        let ring = d(&disc(120, 50.0, 20.0), &how(1.0, 12.0));
        assert_eq!((subpaths(&ring), ring.matches('z').count()), (2, 2));
    }

    #[test]
    fn a_patch_under_the_least_area_is_left_out() {
        // a 2 by 2 patch and a 6 by 3 one
        let patches = picture(10, 6, |x, y| (x < 2 && y < 2) || (x >= 4 && y >= 3));
        assert_eq!(subpaths(&d(&patches, &how(1.0, 4.0))), 2);
        assert_eq!(subpaths(&d(&patches, &how(1.0, 5.0))), 1);
        assert_eq!(d(&patches, &how(1.0, 19.0)), "");
    }

    #[test]
    fn a_looser_tolerance_takes_fewer_curves() {
        let grid = wavy();
        assert!(curves_in(&d(&grid, &how(4.0, 12.0))) < curves_in(&d(&grid, &how(0.7, 12.0))));
    }

    #[test]
    fn curves_are_counted_by_their_numbers() {
        assert_eq!(curves_in("M0 0c.5.5-1-1 2 3h4c1 2 3 4 5 6 1 2 3 4 5 6z"), 3);
    }

    #[test]
    fn a_letter_is_written_once_for_a_run() {
        let small = Tracing {
            scale: [0.5, 0.5],
            ..how(1.0, 12.0)
        };
        let d = d(&disc(60, 25.0, 8.0), &small);
        assert!(d.starts_with('M') && d.ends_with('z'));
        assert!(d.chars().all(|c| "Mclhvz-. 0123456789".contains(c)), "{d}");
        let letters: Vec<char> = d.chars().filter(char::is_ascii_alphabetic).collect();
        assert!(letters.windows(2).all(|w| w[0] != w[1]), "{d}");
    }

    #[test]
    fn a_trace_with_no_boxes_or_no_finer_is_the_trace_it_was() {
        let grid = wavy();
        let plain = d(&grid, &how(4.0, 12.0));
        let half = [0.0, 0.0, 60.0, 120.0];
        for same in [
            focused(how(4.0, 12.0), &[half], 1.0),
            focused(how(4.0, 12.0), &[], 4.0),
            // a box the shape isn't in
            focused(how(4.0, 12.0), &[[0.0, 0.0, 5.0, 5.0]], 4.0),
        ] {
            assert_eq!(d(&grid, &same), plain, "{same:?}");
        }
        // no finer, so a least area given changes nothing either
        let least = Tracing {
            least: Some(0.0),
            ..focused(how(1.0, 16.0), &[LEFT], 1.0)
        };
        assert_eq!(d(&specks(), &least), "");
    }

    #[test]
    fn an_edge_in_a_box_is_fitted_closer() {
        let grid = wavy();
        let (plain, fine) = (d(&grid, &how(4.0, 12.0)), d(&grid, &how(1.0, 12.0)));
        // the whole shape in a box: four times finer
        let boxed = d(
            &grid,
            &focused(how(4.0, 12.0), &[[0.0, 0.0, 120.0, 120.0]], 4.0),
        );
        assert_eq!(boxed, fine);
        assert!(curves_in(&plain) < curves_in(&boxed));
    }

    #[test]
    fn a_patch_in_a_box_is_kept_smaller_and_one_outside_is_not() {
        // each patch is of 9 pixels
        let grid = specks();
        let kept = |min_area: f64, detail: f64, least: Option<f64>| {
            let how = Tracing {
                least,
                ..focused(how(1.0, min_area), &[LEFT], detail)
            };
            d(&grid, &how)
        };
        assert_eq!(d(&grid, &how(1.0, 16.0)), "");
        // from 4 pixels in the box: the left one alone
        let left = kept(16.0, 2.0, None);
        assert_eq!(subpaths(&left), 1);
        assert!(left.starts_with("M1"), "{left}");
        // from 9.5: still too small
        assert_eq!(kept(16.0, 1.3, None), "");
        // a least area given: 9 is under 10
        assert_eq!(kept(16.0, 2.0, Some(10.0)), "");
        assert_eq!(subpaths(&kept(16.0, 2.0, Some(9.0))), 1);
        // from 24.75 at 99 over 2 squared, unless a smaller least is given
        assert_eq!(kept(99.0, 2.0, None), "");
        assert_eq!(subpaths(&kept(99.0, 2.0, Some(4.0))), 1);
        // never above the picture's own, and one big enough anywhere stays
        assert_eq!(subpaths(&kept(4.0, 2.0, Some(99.0))), 2);
        assert_eq!(subpaths(&kept(4.0, 2.0, None)), 2);
    }

    #[test]
    fn every_loop_is_in_the_stages_whether_or_not_it_is_kept() {
        let made = traced(
            &specks(),
            1,
            &how(1.0, 16.0),
            true,
            &mut fit::Allowance::unlimited(),
        )
        .unwrap();
        assert_eq!(made.d, "");
        let lines = made.stages.map(|texts| texts.map(|t| t.lines().count()));
        assert_eq!(lines, Some([2, 2, 2]));
        assert_eq!(
            traced(
                &specks(),
                1,
                &how(1.0, 16.0),
                false,
                &mut fit::Allowance::unlimited()
            )
            .unwrap()
            .stages,
            None
        );
    }

    #[test]
    fn a_loops_points_are_held_once_it_passes_the_area_test() {
        let within = |min_area: f64, stages: bool, points: u64| {
            let mut left = fit::Allowance {
                points,
                ..fit::Allowance::unlimited()
            };
            let made = traced(&specks(), 1, &how(1.0, min_area), stages, &mut left);
            (made.map(|m| m.effort.points), left.points)
        };
        // two squares of 3 × 3 pixels, 12 corners round each
        assert_eq!(within(1.0, false, 24), (Ok(24), 0));
        assert_eq!(within(1.0, false, 23), (Err(fit::Over::Points), 11));
        // too small to keep: nothing is held, unless the stages fit every loop
        assert_eq!(within(16.0, false, 0), (Ok(0), 0));
        assert_eq!(within(16.0, true, 24), (Ok(24), 0));
        assert_eq!(within(16.0, true, 0), (Err(fit::Over::Points), 0));
    }

    #[test]
    fn a_loop_past_the_cap_is_refused_though_its_area_would_leave_it_out() {
        // each speck has 12 corners round it and an area of 9, under 16
        let within = |loop_points: u64| {
            let mut left = fit::Allowance {
                loop_points,
                ..fit::Allowance::unlimited()
            };
            traced(&specks(), 1, &how(1.0, 16.0), false, &mut left).map(|m| (m.d, m.effort.loops))
        };
        assert_eq!(within(12), Ok((String::new(), 0)));
        assert_eq!(within(11), Err(fit::Over::Loop));
    }

    #[test]
    fn loops_found_once_trace_as_they_would_at_any_coarser_tracing() {
        // at a least area of 16, 4 in the box: the left speck is kept, the right one only held
        let floor = focused(how(1.0, 16.0), &[LEFT], 2.0);
        let found = found(&specks(), 1, &floor, &mut fit::Allowance::unlimited()).unwrap();
        assert!(matches!(
            found[..],
            [
                Found::Kept { in_focus: true, .. },
                Found::Held { points: 12, .. }
            ]
        ));
        let grid = wavy();
        let wavy_floor = focused(how(1.0, 12.0), &[[0.0, 0.0, 60.0, 120.0]], 3.0);
        let wavy_found = found_all(&grid, &wavy_floor);
        for (tolerance, min_area) in [(1.0, 16.0), (2.5, 30.0), (4.0, 99.0)] {
            for (grid, floor, loops) in [
                (specks(), &floor, &found),
                (wavy(), &wavy_floor, &wavy_found),
            ] {
                let coarser = Tracing {
                    tolerance,
                    min_area,
                    ..floor.clone()
                };
                let (mut a, mut b) = (fit::Allowance::unlimited(), fit::Allowance::unlimited());
                let alone = traced(&grid, 1, &coarser, false, &mut a).unwrap().d;
                assert_eq!(refitted(loops, &coarser, &mut b).unwrap(), alone);
                // and charged alike
                assert_eq!(
                    (a.visits, a.points, a.trace_bytes),
                    (b.visits, b.points, b.trace_bytes)
                );
            }
        }
    }

    fn found_all(grid: &Grey, floor: &Tracing) -> Vec<Found> {
        found(grid, 1, floor, &mut fit::Allowance::unlimited()).unwrap()
    }

    #[test]
    fn the_paper_is_the_frame() {
        assert_eq!(paper(1200, 800), "M0 0h1200v800h-1200z");
    }

    #[test]
    fn a_trace_is_compact_json_and_a_newline() {
        let layers = [
            Layer {
                name: "paper".into(),
                fill: "#F7E8D0".into(),
                d: paper(6, 4),
            },
            Layer {
                name: "deep-sea".into(),
                fill: "#1B2A4A".into(),
                d: "M1 1h2v2h-2z".into(),
            },
        ];
        let text = document(6, 4, &layers);
        assert_eq!(
            text,
            concat!(
                r##"{"width":6,"height":4,"layers":[{"name":"paper","fill":"#F7E8D0","d":"M0 0h6v4h-6z"},"##,
                r##"{"name":"deep-sea","fill":"#1B2A4A","d":"M1 1h2v2h-2z"}]}"##,
                "\n"
            )
        );
        assert_eq!(document_len(6, 4, &layers), text.len() as u64);
        assert_eq!(
            document_len(6, 4, &layers[..1]),
            document(6, 4, &layers[..1]).len() as u64
        );
        assert_eq!(document_len(6, 4, &[]), document(6, 4, &[]).len() as u64);
        // and it is JSON a reader takes
        let read: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(read["layers"][1]["name"], "deep-sea");
    }
}
