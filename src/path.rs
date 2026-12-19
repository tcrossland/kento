//! SVG path data from a loop's cubics, as comic-spec's `path_data` writes it: one closed subpath, `M` then relative
//! segments then `z`.
//!
//! Each coordinate is scaled and then rounded, halves to even, to a whole number of `10^-decimals`; everything
//! after that is integers. Segments are differences of those whole numbers, so each starts where the last one's
//! rounded end fell and rounding doesn't drift.
//!
//! The integers are `i128`, as far as the settings' limits need. A cubic's ends are inside the picture, so within
//! 2^53 units (`settings::MOST_UNITS`). A control point is within four chords of an end, a chord at most the grid's
//! diagonal, and units are scaled by the frame over the grid's own width: on a grid 1 pixel wide and 16,384 tall,
//! about 2^69 units, past what an `i64` holds. A product of such an offset and an end's is under 2^124.

use std::fmt::Write as _;

use crate::fit::{Allowance, Cubic, Over, Point};

/// `units` of `10^-decimals` as the shortest SVG number, added to `out`: `-.5`, `12`, `3.2`.
fn number(out: &mut String, units: i128, decimals: u32) {
    let one = 10u128.pow(decimals);
    let (whole, part) = (units.unsigned_abs() / one, units.unsigned_abs() % one);
    let mut put = |text: std::fmt::Arguments| {
        out.write_fmt(text)
            .expect("a String takes what is written to it");
    };
    if units < 0 {
        put(format_args!("-"));
    }
    if whole != 0 || part == 0 {
        put(format_args!("{whole}"));
    }
    if part != 0 {
        put(format_args!(".{part:0width$}", width = decimals as usize));
        out.truncate(out.trim_end_matches('0').len());
    }
}

/// Numbers set side by side, a space only where the next has no minus sign to part them.
fn joined(out: &mut String, numbers: &[i128], decimals: u32) {
    for (n, &units) in numbers.iter().enumerate() {
        if n > 0 && units >= 0 {
            out.push(' ');
        }
        number(out, units, decimals);
    }
}

/// Whether a cubic from the origin, its control points and end given in whole units as `[x1, y1, x2, y2, x, y]`,
/// draws the line to its end exactly: both control points on the chord, in order along it.
fn straight([x1, y1, x2, y2, x, y]: [i128; 6]) -> bool {
    if x1 * y - y1 * x != 0 || x2 * y - y2 * x != 0 {
        return false;
    }
    if x == 0 && y == 0 {
        // back where it began: a point if its control points are there too, a loop if not
        return x1 == 0 && y1 == 0 && x2 == 0 && y2 == 0;
    }
    let (first, second) = (x1 * x + y1 * y, x2 * x + y2 * y);
    0 <= first && first <= second && second <= x * x + y * y
}

/// The cubics, end to end, as one closed subpath scaled by `[sx, sy]` and rounded to `decimals` places. A segment
/// that is exactly a line once rounded is written as `h`, `v` or `l`, the rest as `c`; one that goes nowhere is
/// left out, and a command's letter is written once for a run of it. Nothing is left of a subpath that never leaves
/// its start.
#[cfg(test)]
pub fn path_data(curves: &[Cubic], scale: [f64; 2], decimals: u32) -> String {
    let mut out = String::new();
    write_path(
        &mut out,
        curves,
        scale,
        decimals,
        &mut Allowance::unlimited(),
    )
    .expect("an unlimited allowance is never spent");
    out
}

/// `path_data`, added to `out`, each segment charged to `left` before it is written (the start with the first), so
/// `out` grows by no more than was left: `Over` once a segment doesn't fit, and the run ends.
pub fn write_path(
    out: &mut String,
    curves: &[Cubic],
    [sx, sy]: [f64; 2],
    decimals: u32,
    left: &mut Allowance,
) -> Result<(), Over> {
    let Some(start) = curves.first().map(|c| c[0]) else {
        return Ok(());
    };
    let one = 10u64.pow(decimals) as f64;
    let snap = |[x, y]: Point| {
        [
            (x * sx * one).round_ties_even() as i128,
            (y * sy * one).round_ties_even() as i128,
        ]
    };
    let [mut x, mut y] = snap(start);
    // the start, written only once a segment leaves it
    let mut head = String::from("M");
    joined(&mut head, &[x, y], decimals);
    let mut segment = String::new();
    let mut last = 'M';
    for c in curves {
        let [[x1, y1], [x2, y2], [x3, y3]] = [c[1], c[2], c[3]].map(snap);
        let units = [x1 - x, y1 - y, x2 - x, y2 - y, x3 - x, y3 - y];
        (x, y) = (x3, y3);
        let [.., dx, dy] = units;
        let (command, written) = if !straight(units) {
            ('c', &units[..])
        } else if dx == 0 && dy == 0 {
            continue;
        } else if dy == 0 {
            ('h', &units[4..5])
        } else if dx == 0 {
            ('v', &units[5..])
        } else {
            ('l', &units[4..])
        };
        segment.clear();
        // a letter again only when the command changes; after `M` more numbers would be absolute line-tos
        if command != last {
            segment.push(command);
        } else if written[0] >= 0 {
            segment.push(' ');
        }
        joined(&mut segment, written, decimals);
        left.trace((head.len() + segment.len()) as u64)?;
        out.push_str(&head);
        head.clear();
        out.push_str(&segment);
        last = command;
    }
    if last == 'M' {
        // nothing left the start, so nothing is written
        return Ok(());
    }
    left.trace(1)?;
    out.push('z');
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cubic from four points.
    fn c(a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64)) -> Cubic {
        [a, b, c, d].map(|(x, y)| [x, y])
    }

    /// A cubic that is a line, its control points at its ends.
    fn line(a: (f64, f64), b: (f64, f64)) -> Cubic {
        c(a, a, b, b)
    }

    fn plain(curves: &[Cubic], decimals: u32) -> String {
        path_data(curves, [1.0, 1.0], decimals)
    }

    fn written(units: i128, decimals: u32) -> String {
        let mut out = String::new();
        number(&mut out, units, decimals);
        out
    }

    #[test]
    fn path_data_is_charged_as_it_is_written() {
        let square = [
            line((0.0, 0.0), (4.0, 0.0)),
            line((4.0, 0.0), (4.0, 4.0)),
            line((4.0, 4.0), (0.0, 4.0)),
            line((0.0, 4.0), (0.0, 0.0)),
        ];
        let text = plain(&square, 0);
        let within = |curves: &[Cubic], trace_bytes: u64| {
            let mut out = String::from("M9 9z");
            let mut left = Allowance {
                trace_bytes,
                ..Allowance::unlimited()
            };
            let done = write_path(&mut out, curves, [1.0, 1.0], 0, &mut left);
            (done, out, left.trace_bytes)
        };
        let all = text.len() as u64;
        assert_eq!(within(&square, all), (Ok(()), format!("M9 9z{text}"), 0));
        // a segment at a time, each charged before it is written, so what is written never passes the limit
        for less in 0..all {
            let (done, out, left) = within(&square, less);
            assert_eq!(done, Err(Over::Trace));
            assert!(text.starts_with(&out[5..]), "{out}");
            assert_eq!(out.len() as u64 - 5 + left, less, "{out}");
        }
        assert_eq!(within(&square, 0).0, Err(Over::Trace));
        // a subpath that goes nowhere is neither written nor charged
        let nowhere = [line((1.0, 1.0), (1.0, 1.0))];
        assert_eq!(within(&nowhere, 0), (Ok(()), "M9 9z".to_string(), 0));
        assert_eq!(within(&[], 0), (Ok(()), "M9 9z".to_string(), 0));
    }

    #[test]
    fn a_number_is_its_shortest_form() {
        for (units, decimals, text) in [
            (0, 0, "0"),
            (0, 2, "0"),
            (12, 0, "12"),
            (-12, 0, "-12"),
            (100, 0, "100"),
            (32, 1, "3.2"),
            (30, 1, "3"),
            (-5, 1, "-.5"),
            (5, 2, ".05"),
            (-105, 2, "-1.05"),
            (1000, 3, "1"),
            (10500, 4, "1.05"),
            (-1, 4, "-.0001"),
            (1_200_000, 4, "120"),
        ] {
            assert_eq!(written(units, decimals), text, "{units} at {decimals}");
        }
    }

    #[test]
    fn numbers_are_parted_only_where_no_minus_sign_does_it() {
        let mut out = String::new();
        joined(&mut out, &[1, -2, 3, 0], 1);
        assert_eq!(out, ".1-.2 .3 0");
    }

    #[test]
    fn a_cubic_is_a_line_only_with_both_control_points_in_order_on_its_chord() {
        assert!(straight([1, 0, 2, 0, 3, 0]));
        assert!(straight([0, 0, 3, 6, 3, 6]));
        assert!(straight([0, 0, 0, 0, 0, 0]));
        assert!(straight([1, 0, 1, 0, 3, 0])); // both control points at one place on the chord
        for units in [
            [1, 1, 2, 0, 3, 0],  // off the chord
            [-1, 0, 2, 0, 3, 0], // behind the start
            [2, 0, 1, 0, 3, 0],  // out of order
            [1, 0, 4, 0, 3, 0],  // past the end
            [3, 1, 3, -1, 0, 0], // a loop back to its start
        ] {
            assert!(!straight(units), "{units:?}");
        }
        // the largest the settings' limits allow: control points of 2^70 units from the start, an end of 2^53
        let (far, end) = (1 << 70, 1 << 53);
        assert!(straight([end / 4, end / 4, end / 2, end / 2, end, end]));
        assert!(!straight([far, far, far, far, end, end])); // past the end
        assert!(!straight([far, -far, far, -far, end, end]));
    }

    #[test]
    fn a_control_point_past_an_i64_is_written_whole() {
        // 2^70, exact as a float
        let far = 1_180_591_620_717_411_303_424.0;
        let curves = [
            c((0.0, 0.0), (far, 0.0), (-far, 1.0), (1.0, 1.0)),
            line((1.0, 1.0), (0.0, 0.0)),
        ];
        assert_eq!(
            plain(&curves, 0),
            "M0 0c1180591620717411303424 0-1180591620717411303424 1 1 1l-1-1z"
        );
    }

    // The cases of comic-spec's tests/test_trace.py.

    #[test]
    fn path_data_is_relative_scaled_and_rounded_without_drift() {
        let curves = [
            c((0.0, 0.0), (1.0, 1.0), (2.0, 0.0), (3.3, 0.0)),
            c((3.3, 0.0), (4.0, 1.0), (3.3, 2.0), (3.3, 3.3)),
            c((3.3, 3.3), (2.0, 3.3), (1.0, 2.0), (0.0, 0.0)),
        ];
        assert_eq!(
            plain(&curves, 0),
            "M0 0c1 1 2 0 3 0 1 1 0 2 0 3-1 0-2-1-3-3z"
        );
        assert_eq!(
            path_data(&curves, [2.0, 2.0], 0),
            "M0 0c2 2 4 0 7 0 1 2 0 4 0 7-3 0-5-3-7-7z"
        );
        let one = [c((0.26, -0.5), (0.5, 0.0), (10.0, 0.0), (12.5, 0.04))];
        assert_eq!(plain(&one, 1), "M.3-.5c.2 .5 9.7 .5 12.2 .5z");
    }

    #[test]
    fn halves_are_rounded_to_even() {
        let curves = [
            line((0.5, 1.5), (2.5, -0.5)),
            line((2.5, -0.5), (-1.5, 3.5)),
        ];
        // 0, 2 then 2, -0 then -2, 4
        assert_eq!(plain(&curves, 0), "M0 2l2-2-4 4z");
    }

    #[test]
    fn a_segment_that_is_a_line_once_rounded_is_written_as_one() {
        let square = [
            c((0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (3.0, 0.0)),
            line((3.0, 0.0), (3.0, 4.0)),
            c((3.0, 4.0), (2.0, 4.0), (1.0, 4.0), (0.0, 4.0)),
            c((0.0, 4.0), (0.0, 3.0), (0.0, 1.0), (0.0, 0.0)),
        ];
        assert_eq!(plain(&square, 0), "M0 0h3v4h-3v-4z");
        let slanted = [
            c((0.0, 0.0), (1.0, 2.0), (2.0, 4.0), (3.0, 6.0)),
            line((3.0, 6.0), (5.0, 5.0)),
            line((5.0, 5.0), (0.0, 0.0)),
        ];
        // the letter once for the run
        assert_eq!(plain(&slanted, 0), "M0 0l3 6 2-1-5-5z");
        // a control point off the chord by less than the rounding is on it once rounded
        let nearly = [
            c((0.0, 0.0), (1.0, 0.04), (2.0, -0.04), (3.0, 0.0)),
            c((3.0, 0.0), (2.0, 3.0), (1.0, 3.0), (0.0, 0.0)),
        ];
        assert_eq!(plain(&nearly, 1), "M0 0h3c-1 3-2 3-3 0z");
    }

    #[test]
    fn a_curve_that_only_looks_like_a_line_stays_a_curve() {
        for (name, one) in [
            (
                "off the chord",
                c((0.0, 0.0), (1.0, 1.0), (2.0, 0.0), (3.0, 0.0)),
            ),
            (
                "behind the start",
                c((0.0, 0.0), (-1.0, 0.0), (2.0, 0.0), (3.0, 0.0)),
            ),
            (
                "out of order",
                c((0.0, 0.0), (2.0, 0.0), (1.0, 0.0), (3.0, 0.0)),
            ),
            (
                "past the end",
                c((0.0, 0.0), (1.0, 0.0), (4.0, 0.0), (3.0, 0.0)),
            ),
            ("a loop", c((0.0, 0.0), (3.0, 1.0), (3.0, -1.0), (0.0, 0.0))),
        ] {
            let back = c(one[3].into(), (5.0, 5.0), (5.0, 6.0), one[0].into());
            let d = plain(&[one, back], 0);
            // one `c` for both, of twelve numbers
            assert!(d.starts_with("M0 0c") && d.ends_with('z'), "{name}: {d}");
            assert!(
                !d[5..d.len() - 1].contains(char::is_alphabetic),
                "{name}: {d}"
            );
        }
    }

    #[test]
    fn a_segment_that_goes_nowhere_is_left_out_and_so_is_a_subpath_of_them() {
        let curves = [
            c((0.0, 0.0), (1.0, 1.0), (2.0, 0.0), (3.0, 0.0)),
            line((3.0, 0.0), (3.0, 0.0)),
            c((3.0, 0.0), (2.0, 3.0), (1.0, 3.0), (0.0, 0.0)),
        ];
        assert_eq!(plain(&curves, 0), "M0 0c1 1 2 0 3 0-1 3-2 3-3 0z");
        let still = [line((0.1, 0.1), (0.2, 0.2)), line((0.2, 0.2), (0.1, 0.1))];
        assert_eq!(plain(&still, 0), "");
        assert_eq!(plain(&[], 1), "");
    }
}
