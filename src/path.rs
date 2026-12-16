//! SVG path data from a loop's cubics, as comic-spec's `path_data` writes it: one closed subpath, `M` then relative
//! segments then `z`.
//!
//! Each coordinate is scaled and then rounded, halves to even, to a whole number of `10^-decimals`; everything
//! after that is integers. Segments are differences of those whole numbers, so each starts where the last one's
//! rounded end fell and rounding doesn't drift. A fitted control point may stray a few sides past the picture, so
//! past 2^53 units at the widest frame the settings allow; `i64` holds it, and `i128` the products of two.

use std::fmt::Write as _;

use crate::fit::{Cubic, Point};

/// `units` of `10^-decimals` as the shortest SVG number, added to `out`: `-.5`, `12`, `3.2`.
fn number(out: &mut String, units: i64, decimals: u32) {
    let one = 10u64.pow(decimals);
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
fn joined(out: &mut String, numbers: &[i64], decimals: u32) {
    for (n, &units) in numbers.iter().enumerate() {
        if n > 0 && units >= 0 {
            out.push(' ');
        }
        number(out, units, decimals);
    }
}

/// Whether a cubic from the origin, its control points and end given in whole units as `[x1, y1, x2, y2, x, y]`,
/// draws the line to its end exactly: both control points on the chord, in order along it.
fn straight(units: [i64; 6]) -> bool {
    let [x1, y1, x2, y2, x, y] = units.map(i128::from);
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
pub fn path_data(curves: &[Cubic], [sx, sy]: [f64; 2], decimals: u32) -> String {
    let Some(start) = curves.first().map(|c| c[0]) else {
        return String::new();
    };
    let one = 10u64.pow(decimals) as f64;
    let snap = |[x, y]: Point| {
        [
            (x * sx * one).round_ties_even() as i64,
            (y * sy * one).round_ties_even() as i64,
        ]
    };
    let [mut x, mut y] = snap(start);
    let mut out = String::from("M");
    joined(&mut out, &[x, y], decimals);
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
        // a letter again only when the command changes; after `M` more numbers would be absolute line-tos
        if command != last {
            out.push(command);
        } else if written[0] >= 0 {
            out.push(' ');
        }
        joined(&mut out, written, decimals);
        last = command;
    }
    if last == 'M' {
        return String::new();
    }
    out.push('z');
    out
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

    fn written(units: i64, decimals: u32) -> String {
        let mut out = String::new();
        number(&mut out, units, decimals);
        out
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
        for units in [
            [1, 1, 2, 0, 3, 0],  // off the chord
            [-1, 0, 2, 0, 3, 0], // behind the start
            [2, 0, 1, 0, 3, 0],  // out of order
            [1, 0, 4, 0, 3, 0],  // past the end
            [3, 1, 3, -1, 0, 0], // a loop back to its start
        ] {
            assert!(!straight(units), "{units:?}");
        }
        // products past what an `i64` holds
        let big = 1 << 56;
        assert!(straight([big, big, 2 * big, 2 * big, 3 * big, 3 * big]));
        assert!(!straight([
            big,
            big + 1,
            2 * big,
            2 * big,
            3 * big,
            3 * big
        ]));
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
