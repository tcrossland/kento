//! What kind of picture an artwork is (`kento measure`): five numbers that comic-spec's `suggested` sorts into a
//! kind, each 0 or more, `colour`, `line` and `spread` at most 1, and `edge` and `texture` at most √2 / 2.
//! The picture is rectified as its settings say, its levels and saturation included: comic-spec measures an
//! original with neither. Every per-pixel step is an integer, the medians and ranks are found from
//! histograms, and each measure becomes a float only at its last division, or for `spread` in a sum of square roots
//! taken in a fixed order, so the same picture gives the same numbers on every platform.

use serde::Serialize;

use crate::key;
use crate::raster::{Grey, Rgb};
use crate::window;

/// A picture's measures, in comic-spec's order.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Measures {
    /// The middle pixel's chroma, max − min of its channels, over full scale: next to none in a woodcut.
    pub colour: f64,
    /// The share of pixels darker than the median of their 9 × 9 neighbourhood by over 9% of full scale: a key
    /// block's line, a woodcut's strokes.
    pub line: f64,
    /// The gradient that one pixel in ten exceeds, over 510 as comic-spec scales it, so at most √2 / 2, about
    /// 0.71: high where flat inks meet at hard edges.
    pub edge: f64,
    /// The middle pixel's gradient, over 510 as `edge` is: high where paint stands in ridges or dots all over.
    pub texture: f64,
    /// The steepest tenth of pixels' share of all gradient: low where texture is everywhere.
    pub spread: f64,
}

/// The line's neighbourhood, a side in pixels, and how much darker than its median a pixel of the line is, in
/// percent of full scale: comic-spec's measure.
const LINE_WINDOW: u32 = 9;
const LINE_PERCENT: f64 = 9.0;

/// The most a gradient's square can be: 255² across and 255² down.
const MOST_SQUARE: usize = 2 * 255 * 255;

/// The measures of `picture`, the rectified original at the size measured. `line` is taken on its grey, and the
/// gradients on the grey of its 3 × 3 median.
pub(crate) fn measured(picture: &Rgb) -> Measures {
    let colour = chroma(picture);
    let line = line(&key::grey(picture));
    let (edge, texture, spread) = gradient(&key::grey(&window::median3(picture)));
    Measures {
        colour,
        line,
        edge,
        texture,
        spread,
    }
}

/// The value at `rank`, counted from 0 in ascending order, of the values `histogram` counts. The rank is under
/// their count.
fn ranked(histogram: &[u64], rank: u64) -> usize {
    let mut before = 0;
    for (value, &count) in histogram.iter().enumerate() {
        before += count;
        if before > rank {
            return value;
        }
    }
    unreachable!("a rank under the count")
}

/// The chroma, max − min of the channels, of the pixel at rank n / 2 among the n, over 255: comic-spec's middle.
fn chroma(picture: &Rgb) -> f64 {
    let mut histogram = [0u64; 256];
    for p in picture.data.as_chunks::<3>().0 {
        let (most, least) = (p.iter().max(), p.iter().min());
        histogram[usize::from(most.unwrap() - least.unwrap())] += 1;
    }
    let n: u64 = histogram.iter().sum();
    ranked(&histogram, n / 2) as f64 / 255.0
}

/// The share of `grey`'s pixels darker than the median of their neighbourhood by over `LINE_PERCENT`, as the key's
/// line finds them.
fn line(grey: &Grey) -> f64 {
    let around = key::medianed(grey, LINE_WINDOW);
    let lined = key::thresholded(&key::darker(grey, &around), LINE_PERCENT);
    let count = lined.data.iter().filter(|&&v| v == 1).count();
    count as f64 / lined.data.len() as f64
}

/// `edge`, `texture` and `spread` of `grey`, from each interior pixel's gradient by central differences, as
/// comic-spec's `gradient` takes them: the gradient at rank n · 9 / 10 and at n / 2 of the n, over 510, and the
/// share of the gradients' sum from rank n · 9 / 10 up. The gradients' squares are integers, counted in a
/// histogram, so the ranks are exact; each sum adds a square's count times its root, in ascending order. A picture
/// under 3 pixels a side has no interior, and its three are 0.
fn gradient(grey: &Grey) -> (f64, f64, f64) {
    let (w, h) = (grey.width as usize, grey.height as usize);
    if w < 3 || h < 3 {
        return (0.0, 0.0, 0.0);
    }
    let g = |i: usize| i32::from(grey.data[i]);
    let mut histogram = vec![0u64; MOST_SQUARE + 1];
    for y in 1..h - 1 {
        for i in y * w + 1..y * w + w - 1 {
            let (across, down) = (g(i + 1) - g(i - 1), g(i + w) - g(i - w));
            histogram[(across * across + down * down) as usize] += 1;
        }
    }
    let n = ((w - 2) * (h - 2)) as u64;
    let steep = n * 9 / 10;
    let root = |square: usize| (square as f64).sqrt();
    let (mut top, mut total) = (0.0, 0.0);
    let mut before = 0;
    for (square, &count) in histogram.iter().enumerate() {
        if count == 0 {
            continue;
        }
        let after = before + count;
        total += count as f64 * root(square);
        let steeper = after - before.max(steep.min(after));
        if steeper > 0 {
            top += steeper as f64 * root(square);
        }
        before = after;
    }
    let edge = root(ranked(&histogram, steep)) / 510.0;
    let texture = root(ranked(&histogram, n / 2)) / 510.0;
    let spread = if total > 0.0 { top / total } else { 0.0 };
    (edge, texture, spread)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn greys(width: u32, height: u32, at: impl Fn(u32, u32) -> u8) -> Rgb {
        let data = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .flat_map(|(x, y)| [at(x, y); 3])
            .collect();
        Rgb::of(width, height, data)
    }

    fn plane(width: u32, height: u32, at: impl Fn(u32, u32) -> u8) -> Grey {
        key::grey(&greys(width, height, at))
    }

    fn chromas(values: &[u8]) -> Rgb {
        let data = values.iter().flat_map(|&c| [100, 100 + c, 100]).collect();
        Rgb::of(values.len() as u32, 1, data)
    }

    #[test]
    fn the_colour_is_the_chroma_at_the_middle_rank() {
        // sorted 0, 10, 20, 30: rank 4 / 2 = 2 is 20
        assert_eq!(chroma(&chromas(&[30, 0, 20, 10])), 20.0 / 255.0);
        // sorted 1, 5, 9: rank 1 is 5
        assert_eq!(chroma(&chromas(&[9, 1, 5])), 5.0 / 255.0);
        // max − min, whichever channels they are
        let one = Rgb::of(1, 1, vec![200, 40, 90]);
        assert_eq!(chroma(&one), 160.0 / 255.0);
    }

    #[test]
    fn the_line_is_the_share_darker_than_its_neighbourhood_by_over_nine_percent() {
        // a column a pixel wide in a flat field: the 9 × 9 median about it is the field
        let line_of = |dark: u8| line(&plane(11, 11, |x, _| if x == 5 { 200 - dark } else { 200 }));
        assert_eq!(line_of(100), 11.0 / 121.0);
        // 9% of 255 is 22.95: 23 darker is over it, 22 is not
        assert_eq!(line_of(23), 11.0 / 121.0);
        assert_eq!(line_of(22), 0.0);
        // lighter is no line
        assert_eq!(
            line(&plane(11, 11, |x, _| if x == 5 { 255 } else { 200 })),
            0.0
        );
    }

    #[test]
    fn an_even_ramp_has_one_gradient_and_a_tenth_of_it_in_the_steepest_tenth() {
        // each step 10, so each central difference across is 20; 10 × 3 interior pixels, the steepest tenth 3
        let ramp = plane(12, 5, |x, _| 10 * x as u8);
        assert_eq!(gradient(&ramp), (20.0 / 510.0, 20.0 / 510.0, 0.1));
        // a 3 × 3 median keeps a ramp, so the picture's measures are the same
        let m = measured(&greys(12, 5, |x, _| 10 * x as u8));
        assert_eq!(
            (m.edge, m.texture, m.spread),
            (20.0 / 510.0, 20.0 / 510.0, 0.1)
        );
        assert_eq!((m.colour, m.line), (0.0, 0.0));
    }

    #[test]
    fn a_step_puts_all_its_gradient_in_the_steepest_tenth() {
        // 20 interior pixels in a row, two of them across the step: the steepest tenth is those two
        let step = plane(22, 3, |x, _| if x >= 11 { 255 } else { 0 });
        assert_eq!(gradient(&step), (0.5, 0.0, 1.0));
        // with 8, the steepest tenth is the one at rank 7, half the gradient
        let step = plane(10, 3, |x, _| if x >= 5 { 255 } else { 0 });
        assert_eq!(gradient(&step), (0.5, 0.0, 0.5));
    }

    #[test]
    fn the_gradients_are_taken_after_a_3_by_3_median_and_the_line_before_it() {
        // one dark pixel in a flat field: the line finds it, and the median clears it before the gradients
        let m = measured(&greys(
            11,
            11,
            |x, y| if (x, y) == (5, 5) { 0 } else { 200 },
        ));
        assert_eq!(m.line, 1.0 / 121.0);
        assert_eq!((m.edge, m.texture, m.spread), (0.0, 0.0, 0.0));
    }

    #[test]
    fn a_picture_with_no_interior_has_no_gradient() {
        for (w, h) in [(1, 1), (2, 5), (5, 2)] {
            assert_eq!(
                gradient(&plane(w, h, |x, y| (x * 50 + y * 90) as u8)),
                (0.0, 0.0, 0.0)
            );
        }
        // and a flat one has none either
        assert_eq!(gradient(&plane(8, 8, |_, _| 128)), (0.0, 0.0, 0.0));
    }

    #[test]
    fn the_ranks_are_comic_specs_sorted_list() {
        let mut state = 7u32;
        let mut noise = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        };
        for (w, h) in [(37, 23), (3, 3), (200, 9)] {
            let values: Vec<u8> = (0..w * h).map(|_| noise()).collect();
            let grey = Grey::of(w, h, values);
            let (w, h) = (w as usize, h as usize);
            let g = |i: usize| f64::from(grey.data[i]);
            let mut mags: Vec<f64> = (1..h - 1)
                .flat_map(|y| y * w + 1..y * w + w - 1)
                .map(|i| {
                    let (across, down) = (g(i + 1) - g(i - 1), g(i + w) - g(i - w));
                    (across * across + down * down).sqrt() / 510.0
                })
                .collect();
            mags.sort_by(f64::total_cmp);
            let n = mags.len();
            let total: f64 = mags.iter().sum();
            let spread = mags[n * 9 / 10..].iter().sum::<f64>() / total;
            let (edge, texture, found) = gradient(&grey);
            assert_eq!(
                (edge, texture),
                (mags[n * 9 / 10], mags[n / 2]),
                "{w} × {h}"
            );
            // the sums are taken in another order, so they agree to rounding
            assert!(
                (found - spread).abs() < 1e-12,
                "{w} × {h}: {found} and {spread}"
            );
        }
    }
}
