//! A picture resized with a Lanczos3 filter, separable, its weights worked in `f64` and applied in integers.
//!
//! The filter's meaning is ImageMagick's `-filter Lanczos -resize WxH!`: when shrinking, the filter is widened by
//! the factor; at the picture's edges the window is cut short and its weights renormalised. The weights come from
//! `libm::sin` and IEEE 754's basic operations, so they are the same on every platform, and are then rounded to
//! 1/65,536 with every output pixel's weights summing to exactly one. Both passes sum integers exactly, and the
//! result is rounded once at the end, so the order of the passes doesn't change a byte.

use std::f64::consts::PI;

use crate::decode::MOST_SIDE;
use crate::raster::Rgb;

/// The fixed point the weights are in: 2^16 is one.
const ONE_BITS: u32 = 16;
const ONE: i64 = 1 << ONE_BITS;

/// How far the filter reaches, in source pixels, when it isn't widened.
const LOBES: f64 = 3.0;

/// `sin(πx) / (πx)`, and 1 at 0.
fn sinc(x: f64) -> f64 {
    if x == 0.0 {
        1.0
    } else {
        libm::sin(PI * x) / (PI * x)
    }
}

/// The Lanczos3 filter: `sinc(x) · sinc(x / 3)` within three of the centre, 0 beyond.
fn lanczos3(x: f64) -> f64 {
    if x.abs() < LOBES {
        sinc(x) * sinc(x / LOBES)
    } else {
        0.0
    }
}

/// The source pixels one output pixel is made from: the first one's index and each one's weight, in 1/65,536.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Taps {
    first: usize,
    weights: Vec<i64>,
}

/// The taps of each output pixel along an axis of `from` pixels resized to `to`.
fn taps(from: u32, to: u32) -> Vec<Taps> {
    let factor = f64::from(to) / f64::from(from);
    let narrowing = factor.min(1.0);
    let support = LOBES / narrowing;
    (0..to)
        .map(|i| {
            let centre = f64::from(2 * i + 1) * f64::from(from) / f64::from(2 * to);
            let first = (centre - support + 0.5).floor().max(0.0) as usize;
            let end = ((centre + support + 0.5).floor() as usize).min(from as usize);
            let float: Vec<f64> = (first..end)
                .map(|j| lanczos3((j as f64 + 0.5 - centre) * narrowing))
                .collect();
            let sum: f64 = float.iter().sum();
            assert!(sum > 0.0, "a Lanczos3 window's weights sum above 0");
            let mut weights: Vec<i64> = float
                .iter()
                .map(|w| (w / sum * ONE as f64).round() as i64)
                .collect();
            let heaviest = (0..float.len())
                .reduce(|best, j| if float[j] > float[best] { j } else { best })
                .expect("a window holds a pixel");
            weights[heaviest] += ONE - weights.iter().sum::<i64>();
            Taps { first, weights }
        })
        .collect()
}

/// Which way a picture is resized first. Both give the same bytes; the one that keeps the picture between the
/// passes smaller is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum First {
    Across,
    Down,
}

/// `picture` resized to `width` × `height` with a Lanczos3 filter. A flat picture stays flat, and a picture
/// resized to its own size comes back unchanged. Each side, before and after, must be 1 to `MOST_SIDE`, as the
/// decoder and the settings see to.
pub fn resized(picture: &Rgb, width: u32, height: u32) -> Rgb {
    let across_first = u64::from(width) * u64::from(picture.height)
        <= u64::from(picture.width) * u64::from(height);
    resized_with(
        picture,
        width,
        height,
        if across_first {
            First::Across
        } else {
            First::Down
        },
    )
}

fn resized_with(picture: &Rgb, width: u32, height: u32, first: First) -> Rgb {
    for side in [picture.width, picture.height, width, height] {
        assert!(
            (1..=MOST_SIDE).contains(&side),
            "a side of 1 to {MOST_SIDE}"
        );
    }
    let (across, down) = (taps(picture.width, width), taps(picture.height, height));
    let w = picture.width as usize;
    // Between the passes the sums are kept exact, in 1/65,536. A sum is at most 255 times the sum of its weights'
    // sizes, which stays under 2 × 10^5 even for 16,384 taps (16,384 pixels shrunk to one), so it fits an i32,
    // which halves the memory the picture between the passes takes.
    let exact = |sum: i64| i32::try_from(sum).expect("a first pass's sum fits an i32");
    // The second pass's sums are in 1/2^32, rounded half up once and clamped.
    let half = 1i64 << (2 * ONE_BITS - 1);
    let finished = |sum: i64| ((sum + half) >> (2 * ONE_BITS)).clamp(0, 255) as u8;
    let data = match first {
        First::Across => {
            let between = resize_across(&picture.data, w, &across, exact);
            resize_down(&between, width as usize * 3, &down, finished)
        }
        First::Down => {
            let between = resize_down(&picture.data, w * 3, &down, exact);
            resize_across(&between, w, &across, finished)
        }
    };
    debug_assert_eq!(data.len(), width as usize * height as usize * 3);
    Rgb::new(width, height, data)
}

/// Rows of `width` three-channel pixels, each resized across by `taps`, every weighted sum given to `finish`.
fn resize_across<T: Copy + Into<i64>, U>(
    rows: &[T],
    width: usize,
    taps: &[Taps],
    finish: impl Fn(i64) -> U,
) -> Vec<U> {
    let height = rows.len() / (width * 3);
    let mut out = Vec::with_capacity(height * taps.len() * 3);
    for row in rows.chunks_exact(width * 3) {
        for t in taps {
            for c in 0..3 {
                let sum: i64 = t
                    .weights
                    .iter()
                    .enumerate()
                    .map(|(k, &q)| q * row[(t.first + k) * 3 + c].into())
                    .sum();
                out.push(finish(sum));
            }
        }
    }
    out
}

/// Rows of `length` values, resized down by `taps`, every weighted sum given to `finish`.
fn resize_down<T: Copy + Into<i64>, U>(
    rows: &[T],
    length: usize,
    taps: &[Taps],
    finish: impl Fn(i64) -> U,
) -> Vec<U> {
    let mut out = Vec::with_capacity(taps.len() * length);
    for t in taps {
        for i in 0..length {
            let sum: i64 = t
                .weights
                .iter()
                .enumerate()
                .map(|(k, &q)| q * rows[(t.first + k) * length + i].into())
                .sum();
            out.push(finish(sum));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey(width: u32, values: &[u8]) -> Rgb {
        let data = values.iter().flat_map(|&v| [v, v, v]).collect();
        Rgb::new(width, values.len() as u32 / width, data)
    }

    fn flat(width: u32, height: u32, value: u8) -> Rgb {
        Rgb::new(
            width,
            height,
            vec![value; width as usize * height as usize * 3],
        )
    }

    /// A picture with a different value in every channel of every pixel, so a change anywhere shows.
    fn busy(width: u32, height: u32) -> Rgb {
        let data = (0..width as usize * height as usize * 3)
            .map(|i| (i * 37 % 251) as u8)
            .collect();
        Rgb::new(width, height, data)
    }

    #[test]
    fn the_filter_at_hand_worked_points() {
        assert_eq!(lanczos3(0.0), 1.0);
        // sinc(1/2) · sinc(1/6) = (2/π) · (3/π) = 6/π².
        assert!((lanczos3(0.5) - 6.0 / (PI * PI)).abs() < 1e-15);
        assert!((lanczos3(-0.5) - lanczos3(0.5)).abs() == 0.0);
        assert!(lanczos3(1.0).abs() < 1e-15 && lanczos3(2.0).abs() < 1e-15);
        assert!(lanczos3(1.5) < 0.0 && lanczos3(2.5) > 0.0);
        assert_eq!(lanczos3(3.0), 0.0);
        assert_eq!(lanczos3(-7.0), 0.0);
    }

    #[test]
    fn every_output_pixels_weights_sum_to_one() {
        for (from, to) in [
            (1, 1),
            (1, 7),
            (2, 1),
            (5, 3),
            (7, 300),
            (806, 200),
            (1200, 300),
            (16_384, 1),
            (16_384, 16_383),
        ] {
            for (i, t) in taps(from, to).iter().enumerate() {
                assert_eq!(
                    t.weights.iter().sum::<i64>(),
                    ONE,
                    "{from} → {to}, pixel {i}"
                );
                assert!(t.first + t.weights.len() <= from as usize);
            }
        }
    }

    #[test]
    fn the_window_widens_by_the_shrinking_factor() {
        // Shrinking 8 to 2 widens the reach to 12 pixels, so the first centre, 2, takes in all eight; unwidened it
        // would take in five.
        let t = &taps(8, 2)[0];
        assert_eq!((t.first, t.weights.len()), (0, 8));
        // Enlarging keeps it at 3, and the window is cut at the edges: 1 → 8 has the one pixel in every window.
        let t = &taps(1, 8)[4];
        assert_eq!((t.first, t.weights.len()), (0, 1));
    }

    #[test]
    fn halving_two_pixels_averages_them() {
        // One centre, at 1, with the two pixels at ±0.5, ±0.25 once narrowed: alike.
        assert_eq!(resized(&grey(2, &[0, 200]), 1, 1), grey(1, &[100]));
    }

    #[test]
    fn a_flat_picture_stays_flat() {
        for value in 0..=255 {
            for (w, h) in [(1, 1), (3, 2), (17, 9), (40, 31)] {
                let picture = flat(13, 11, value);
                assert_eq!(
                    resized(&picture, w, h),
                    flat(w, h, value),
                    "{value} at {w} × {h}"
                );
            }
        }
    }

    #[test]
    fn the_same_size_gives_the_picture_back() {
        let picture = busy(23, 17);
        assert_eq!(resized(&picture, 23, 17), picture);
    }

    #[test]
    fn rows_resize_alone_when_the_height_stays() {
        // 4 → 2 across: the first output pixel's centre is at 1 and its reach 6, so it weighs all four pixels, at
        // offsets −0.5, 0.5, 1.5 and 2.5, narrowed by half to −0.25, 0.25, 0.75 and 1.25. The first two weigh
        // alike, so the first takes what rounding leaves over. The second pixel mirrors the first.
        let float = [-0.25, 0.25, 0.75, 1.25].map(lanczos3);
        let sum: f64 = float.iter().sum();
        let mut first = float.map(|w| (w / sum * 65536.0).round() as i64);
        first[0] += ONE - first.iter().sum::<i64>();
        let mut second = first;
        second.reverse();
        let both = taps(4, 2);
        assert_eq!((both[0].first, &both[0].weights[..]), (0, &first[..]));
        assert_eq!((both[1].first, &both[1].weights[..]), (0, &second[..]));
        // Each row resized on its own, then once more by one weight of one down: rounded once.
        let by_hand = |weights: [i64; 4], row: [u8; 4]| {
            let sum: i64 = (0..4).map(|k| weights[k] * i64::from(row[k]) * ONE).sum();
            ((sum + (1 << 31)) >> 32).clamp(0, 255) as u8
        };
        let (top, bottom) = ([0, 0, 255, 255], [255, 255, 0, 0]);
        let picture = grey(4, &[top, bottom].concat());
        let expected = [
            by_hand(first, top),
            by_hand(second, top),
            by_hand(first, bottom),
            by_hand(second, bottom),
        ];
        assert_eq!(resized(&picture, 2, 2), grey(2, &expected));
        // The edge pixel's tap past the picture is cut, so the dark side is not quite 0.
        assert_eq!(
            expected,
            [
                expected[0],
                255 - expected[0],
                255 - expected[0],
                expected[0]
            ]
        );
    }

    #[test]
    fn either_pass_first_gives_the_same_bytes() {
        for ((w, h), (to_w, to_h)) in [
            ((7, 9), (5, 4)),
            ((1, 1), (9, 9)),
            ((300, 17), (1, 1)),
            ((40, 3), (13, 29)),
            ((16, 16), (16, 3)),
        ] {
            let picture = busy(w, h);
            assert_eq!(
                resized_with(&picture, to_w, to_h, First::Across),
                resized_with(&picture, to_w, to_h, First::Down),
                "{w} × {h} to {to_w} × {to_h}"
            );
        }
    }

    #[test]
    fn columns_resize_alone_when_the_width_stays() {
        let picture = busy(3, 8);
        let turned = |p: &Rgb| {
            let (w, h) = (p.width as usize, p.height as usize);
            let data = (0..w)
                .flat_map(|x| (0..h).flat_map(move |y| p.at(x as u32, y as u32)))
                .collect();
            Rgb::new(h as u32, w as u32, data)
        };
        assert_eq!(
            turned(&resized(&picture, 3, 5)),
            resized(&turned(&picture), 5, 3)
        );
    }
}
