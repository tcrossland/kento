//! Sorting the blocks-sized picture into inks: a median, each pixel's nearest ink, the mode of the inks about
//! each pixel, and the inks kept to boxes (`only`). Everything is in integers, bar the Oklab distance, which is
//! IEEE 754's basic operations and `libm`'s `pow` and `cbrt`, the same on every platform.

use std::collections::HashMap;

use crate::raster::{Grey, Rgb};
use crate::settings::{Blocks, Ink, Only, Settings, Space};
use crate::window;

/// What sorting made, a step at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sorted {
    /// The picture after the median.
    pub median: Rgb,
    /// Each pixel's nearest ink, as its index in `inks`.
    pub mapped: Grey,
    /// The mode of the inks about each pixel.
    pub moded: Grey,
    /// With `only`: the same two steps over just the inks that aren't kept to boxes, as indices in `inks`.
    pub free: Option<(Grey, Grey)>,
    /// The ink of each pixel: `moded`, with the inks kept to boxes given up outside their boxes.
    pub grid: Grey,
}

/// The picture sorted into the settings' inks, as `b`, the settings' blocks, says.
pub fn sorted(blocks_sized: Rgb, b: &Blocks, settings: &Settings) -> Sorted {
    let median = window::median(blocks_sized, b.median);
    let mapped = nearest(&median, &settings.inks, settings.space);
    let moded = window::mode(&mapped, b.mode, settings.inks.len());
    if b.only.is_empty() {
        let grid = moded.clone();
        return Sorted {
            median,
            mapped,
            moded,
            free: None,
            grid,
        };
    }
    // The inks that no `only` keeps to boxes, in their order, and each one's index in `inks`.
    let back: Vec<u8> = (0..settings.inks.len())
        .filter(|i| b.only.iter().all(|o| o.ink != *i))
        .map(|i| i as u8)
        .collect();
    let free_inks: Vec<Ink> = back.iter().map(|&i| settings.inks[i as usize]).collect();
    let free_mapped = nearest(&median, &free_inks, settings.space);
    let free_moded = window::mode(&free_mapped, b.mode, free_inks.len());
    let to_inks = |g: &Grey| {
        Grey::new(
            g.width,
            g.height,
            g.data.iter().map(|&i| back[i as usize]).collect(),
        )
    };
    let (free_mapped, free_moded) = (to_inks(&free_mapped), to_inks(&free_moded));
    let grid = kept_to_boxes(&moded, &free_moded, &b.only, settings.frame);
    Sorted {
        median,
        mapped,
        moded,
        free: Some((free_mapped, free_moded)),
        grid,
    }
}

/// Each pixel's nearest ink, as its index in `inks` (at most 256 of them). By squared distance, in sRGB's own
/// values as integers, or in Oklab as `f64`; the first ink wins a tie.
pub fn nearest(picture: &Rgb, inks: &[Ink], space: Space) -> Grey {
    assert!((1..=256).contains(&inks.len()), "1 to 256 inks");
    let linear = linear_table();
    let oklab: Vec<[f64; 3]> = inks.iter().map(|ink| in_oklab(ink.0, &linear)).collect();
    // The colours already seen: a lookup only, so the table's order never shows.
    let mut seen: HashMap<[u8; 3], u8> = HashMap::new();
    let data = picture
        .data
        .as_chunks::<3>()
        .0
        .iter()
        .map(|&pixel| {
            *seen.entry(pixel).or_insert_with(|| match space {
                Space::Srgb => nearest_srgb(pixel, inks),
                Space::Oklab => nearest_oklab(in_oklab(pixel, &linear), &oklab),
            })
        })
        .collect();
    Grey::new(picture.width, picture.height, data)
}

fn nearest_srgb(pixel: [u8; 3], inks: &[Ink]) -> u8 {
    let distance = |ink: &Ink| {
        (0..3)
            .map(|c| {
                let d = i32::from(pixel[c]) - i32::from(ink.0[c]);
                (d * d) as u32
            })
            .sum::<u32>()
    };
    let (mut best, mut least) = (0, distance(&inks[0]));
    for (i, ink) in inks.iter().enumerate().skip(1) {
        let d = distance(ink);
        if d < least {
            (best, least) = (i, d);
        }
    }
    best as u8
}

fn nearest_oklab(pixel: [f64; 3], inks: &[[f64; 3]]) -> u8 {
    let distance = |ink: &[f64; 3]| {
        let (l, a, b) = (pixel[0] - ink[0], pixel[1] - ink[1], pixel[2] - ink[2]);
        l * l + a * a + b * b
    };
    let (mut best, mut least) = (0, distance(&inks[0]));
    for (i, ink) in inks.iter().enumerate().skip(1) {
        let d = distance(ink);
        if d < least {
            (best, least) = (i, d);
        }
    }
    best as u8
}

/// sRGB's decoding to linear light, for each of the 256 values.
pub(crate) fn linear_table() -> [f64; 256] {
    let mut table = [0.0; 256];
    for (v, linear) in table.iter_mut().enumerate() {
        let u = v as f64 / 255.0;
        *linear = if u <= 0.04045 {
            u / 12.92
        } else {
            libm::pow((u + 0.055) / 1.055, 2.4)
        };
    }
    table
}

/// An sRGB colour in Oklab (Ottosson, 2020), with the coefficients and the order of sums of comic-spec's
/// `in_oklab`. Its `** (1 / 3)` is `libm::cbrt` here: a cube root that is the same on every platform.
pub(crate) fn in_oklab(rgb: [u8; 3], linear: &[f64; 256]) -> [f64; 3] {
    let (r, g, b) = (
        linear[rgb[0] as usize],
        linear[rgb[1] as usize],
        linear[rgb[2] as usize],
    );
    let l = libm::cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
    let m = libm::cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
    let s = libm::cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
    [
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    ]
}

/// `grid`, with each pixel whose ink is kept to boxes (`only`) and whose top-left corner lies outside all of its
/// boxes taking `free`'s ink instead. A pixel's corner is `x · frame width / grid width` by `y · frame height /
/// grid height`, in the frame's units; a box holds it when `x0 <= x < x1` and `y0 <= y < y1`.
pub fn kept_to_boxes(grid: &Grey, free: &Grey, only: &[Only], frame: [u32; 2]) -> Grey {
    assert_eq!((grid.width, grid.height), (free.width, free.height));
    // The corner of each column and row: the product is an exact integer, so there is one rounding, in the division.
    let corners = |count: u32, frame: u32| -> Vec<f64> {
        (0..count)
            .map(|i| f64::from(i) * f64::from(frame) / f64::from(count))
            .collect()
    };
    let (xs, ys) = (
        corners(grid.width, frame[0]),
        corners(grid.height, frame[1]),
    );
    let mut boxes: Vec<Option<&[[f64; 4]]>> = vec![None; 256];
    for o in only {
        boxes[o.ink] = Some(&o.boxes);
    }
    let mut data = grid.data.clone();
    for (y, row) in data.chunks_exact_mut(grid.width as usize).enumerate() {
        for (x, ink) in row.iter_mut().enumerate() {
            if let Some(held) = boxes[*ink as usize]
                && !held.iter().any(|[x0, y0, x1, y1]| {
                    *x0 <= xs[x] && xs[x] < *x1 && *y0 <= ys[y] && ys[y] < *y1
                })
            {
                *ink = free.data[y * grid.width as usize + x];
            }
        }
    }
    Grey::new(grid.width, grid.height, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inks(colours: &[[u8; 3]]) -> Vec<Ink> {
        colours.iter().map(|&c| Ink(c)).collect()
    }

    fn one(pixel: [u8; 3], inks: &[Ink], space: Space) -> u8 {
        nearest(&Rgb::new(1, 1, pixel.to_vec()), inks, space).data[0]
    }

    #[test]
    fn srgb_takes_the_least_squared_distance() {
        let bw = inks(&[[0, 0, 0], [255, 255, 255]]);
        // 3 × 127² = 48,387 from black and 3 × 128² = 49,152 from white; one level up it is the other way.
        assert_eq!(one([127, 127, 127], &bw, Space::Srgb), 0);
        assert_eq!(one([128, 128, 128], &bw, Space::Srgb), 1);
    }

    #[test]
    fn the_first_ink_wins_an_srgb_tie() {
        // 5² from each in turn: (5, 0, 0) is as far from (0, 0, 0) as from (10, 0, 0).
        let there = inks(&[[0, 0, 0], [10, 0, 0]]);
        assert_eq!(one([5, 0, 0], &there, Space::Srgb), 0);
        let back = inks(&[[10, 0, 0], [0, 0, 0]]);
        assert_eq!(one([5, 0, 0], &back, Space::Srgb), 0);
    }

    #[test]
    fn oklab_matches_the_known_colours() {
        let table = linear_table();
        // Black is the origin exactly, and white is (1, 0, 0) to the coefficients' ten digits.
        assert_eq!(in_oklab([0, 0, 0], &table), [0.0, 0.0, 0.0]);
        let white = in_oklab([255, 255, 255], &table);
        assert!((white[0] - 1.0).abs() < 1e-8, "{white:?}");
        assert!(white[1].abs() < 1e-8 && white[2].abs() < 1e-6, "{white:?}");
        // Red, worked in Python from comic-spec's `in_oklab`: (0.62796, 0.22486, 0.12585).
        let red = in_oklab([255, 0, 0], &table);
        for (got, want) in red.iter().zip([0.62796, 0.22486, 0.12585]) {
            assert!((got - want).abs() < 1e-4, "{red:?}");
        }
    }

    #[test]
    fn oklab_has_these_exact_bits() {
        // Pinned from a run, so a change in the order of the sums, a fused multiply-add or another cube root
        // fails loudly. Red's three agree with comic-spec's Python to the last bit; for the others Python's
        // `** (1 / 3)` is `pow`, and its values differ from `libm::cbrt`'s in the last bits.
        let table = linear_table();
        for (rgb, want) in [
            (
                [255, 0, 0],
                [0x3fe41835d725ff10, 0x3fccc85012adabec, 0x3fc01bbb44418e76],
            ),
            (
                [27, 42, 74],
                [0x3fd28668d0b7e593, 0xbf7adf2781c38e80, 0xbfafad67c9cf0938],
            ),
            (
                [247, 232, 208],
                [0x3fedf929031343a6, 0x3f7a2bab54f37200, 0x3fa1f6a594d02100],
            ),
            (
                [128, 0, 128],
                [
                    0x3fdaf03fda546398,
                    0x3fc51507d7f5d908,
                    0xbfb9fa0dff34e520u64,
                ],
            ),
        ] {
            let got = in_oklab(rgb, &table).map(f64::to_bits);
            assert_eq!(got, want, "{rgb:?}");
        }
    }

    #[test]
    fn oklab_can_disagree_with_srgb_and_the_first_ink_wins_its_tie() {
        // (128, 0, 128) is 32,513 from red and 32,513 from blue in sRGB, a tie the first, red, wins. In Oklab
        // it is 0.09816 from red and 0.08396 from blue (squared, worked in Python), so blue is nearer.
        let rb = inks(&[[255, 0, 0], [0, 0, 255]]);
        assert_eq!(one([128, 0, 128], &rb, Space::Srgb), 0);
        assert_eq!(one([128, 0, 128], &rb, Space::Oklab), 1);
        // Two inks of one colour are at one distance: the first wins in Oklab too.
        let twins = inks(&[[0, 255, 0], [0, 255, 0]]);
        assert_eq!(one([30, 200, 40], &twins, Space::Oklab), 0);
    }

    #[test]
    fn an_ink_is_its_own_nearest_in_either_space() {
        let set = inks(&[[247, 232, 208], [27, 42, 74], [200, 60, 50]]);
        for space in [Space::Srgb, Space::Oklab] {
            let picture = Rgb::new(3, 1, set.iter().flat_map(|ink| ink.0).collect::<Vec<u8>>());
            assert_eq!(nearest(&picture, &set, space).data, [0, 1, 2], "{space:?}");
        }
    }

    fn only(ink: usize, boxes: &[[f64; 4]]) -> Only {
        Only {
            ink,
            boxes: boxes.to_vec(),
        }
    }

    #[test]
    fn a_box_holds_its_left_and_top_edge_and_not_its_right_and_bottom() {
        // Four columns over a frame 10 wide have corners 0, 2.5, 5 and 7.5; the box runs from 2.5 to 7.5, so
        // it holds the second and third and not the fourth, whose corner is on its right edge.
        let grid = Grey::new(4, 1, vec![1, 1, 1, 1]);
        let free = Grey::new(4, 1, vec![0, 0, 0, 0]);
        let kept = kept_to_boxes(&grid, &free, &[only(1, &[[2.5, 0.0, 7.5, 5.0]])], [10, 5]);
        assert_eq!(kept.data, [0, 1, 1, 0]);
    }

    #[test]
    fn a_box_on_the_whole_pixels_edge_is_exact() {
        // Three columns over 9 have corners 0, 3 and 6, exactly: a box from 3 to 6 holds only the second.
        let grid = Grey::new(3, 1, vec![1, 1, 1]);
        let free = Grey::new(3, 1, vec![0, 0, 0]);
        let kept = kept_to_boxes(&grid, &free, &[only(1, &[[3.0, 0.0, 6.0, 4.0]])], [9, 4]);
        assert_eq!(kept.data, [0, 1, 0]);
        // A frame of 600 over 7 columns: the corners are 600 i / 7, so column 4's is 342.857… and column 5's is
        // 428.571…; a box ending at 428.5 holds column 4 and not column 5.
        let grid = Grey::new(7, 1, vec![1; 7]);
        let free = Grey::new(7, 1, vec![0; 7]);
        let kept = kept_to_boxes(
            &grid,
            &free,
            &[only(1, &[[0.0, 0.0, 428.5, 1.0]])],
            [600, 1],
        );
        assert_eq!(kept.data, [1, 1, 1, 1, 1, 0, 0]);
    }

    #[test]
    fn a_corner_that_is_a_whole_number_is_exactly_so() {
        // 98 columns over a frame 2 wide: column 49's corner is 49 × 2 / 98 = 1 exactly, where 49 × (2 / 98) is
        // 0.9999999999999999, so a box from 1 holds it only if the corner is rounded once.
        let grid = Grey::new(98, 1, vec![1; 98]);
        let free = Grey::new(98, 1, vec![0; 98]);
        let kept = kept_to_boxes(&grid, &free, &[only(1, &[[1.0, 0.0, 2.0, 1.0]])], [2, 1]);
        assert_eq!(kept.data[48], 0);
        assert_eq!(kept.data[49], 1);
        assert_eq!(kept.data[97], 1);
    }

    #[test]
    fn a_box_does_not_hold_the_row_at_its_bottom_edge() {
        // Two rows over a frame 2 high have corners 0 and 1: a box to 1 holds the first only.
        let grid = Grey::new(1, 2, vec![1, 1]);
        let free = Grey::new(1, 2, vec![0, 0]);
        let kept = kept_to_boxes(&grid, &free, &[only(1, &[[0.0, 0.0, 1.0, 1.0]])], [1, 2]);
        assert_eq!(kept.data, [1, 0]);
        let kept = kept_to_boxes(&grid, &free, &[only(1, &[[0.0, 1.0, 1.0, 2.0]])], [1, 2]);
        assert_eq!(kept.data, [0, 1]);
    }

    #[test]
    fn rows_are_judged_by_their_own_corner_and_other_inks_are_left() {
        // 2 × 2 over a frame 4 × 4: the corners are 0 and 2 each way. Ink 1 is kept to the box [0, 2, 4, 4], the
        // bottom row: its pixel in the top row goes to the free run's ink, 0, and its pixel in the bottom row
        // stays. Ink 2 isn't kept to boxes, so it is left wherever it is.
        let grid = Grey::new(2, 2, vec![1, 2, 1, 2]);
        let free = Grey::new(2, 2, vec![0, 0, 0, 0]);
        let kept = kept_to_boxes(&grid, &free, &[only(1, &[[0.0, 2.0, 4.0, 4.0]])], [4, 4]);
        assert_eq!(kept.data, [0, 2, 1, 2]);
    }

    #[test]
    fn a_pixel_in_any_of_its_inks_boxes_stays() {
        let grid = Grey::new(4, 1, vec![1, 1, 1, 1]);
        let free = Grey::new(4, 1, vec![0; 4]);
        let two = only(1, &[[0.0, 0.0, 1.0, 1.0], [3.0, 0.0, 4.0, 1.0]]);
        assert_eq!(
            kept_to_boxes(&grid, &free, &[two], [4, 1]).data,
            [1, 0, 0, 1]
        );
        // An ink kept to no boxes at all is kept nowhere.
        let none = only(1, &[]);
        assert_eq!(kept_to_boxes(&grid, &free, &[none], [4, 1]).data, [0; 4]);
    }

    #[test]
    fn a_single_free_ink_takes_every_pixel_outside_the_boxes() {
        let json = r##"{"version": 1, "frame": [3, 1], "inks": ["#000000", "#ffffff", "#ff0000"],
            "blocks": {"width": 3, "height": 1, "median": 0, "mode": 0,
                       "only": [{"ink": 1, "boxes": []}, {"ink": 2, "boxes": []}]}}"##;
        let settings = crate::settings::parse(json).unwrap();
        let picture = Rgb::new(3, 1, vec![255, 255, 255, 250, 0, 0, 10, 10, 10]);
        let made = sorted(picture, settings.blocks.as_ref().unwrap(), &settings);
        assert_eq!(made.mapped.data, [1, 2, 0]);
        // Black is the only free ink, so it is every pixel's free ink, and each kept ink has no boxes.
        assert_eq!(made.free.unwrap().1.data, [0, 0, 0]);
        assert_eq!(made.grid.data, [0, 0, 0]);
    }

    #[test]
    fn sorting_with_only_runs_the_free_inks_again() {
        // Ink 2 is kept to a box over the left half; a mid-tone pixel nearest it on the right goes to the nearest
        // of the free inks, 0 and 1.
        let json = r##"{"version": 1, "frame": [4, 1], "inks": ["#000000", "#ffffff", "#808080"],
            "blocks": {"width": 4, "height": 1, "median": 0, "mode": 0,
                       "only": [{"ink": 2, "boxes": [[0, 0, 2, 1]]}]}}"##;
        let settings = crate::settings::parse(json).unwrap();
        let picture = Rgb::new(
            4,
            1,
            vec![128, 128, 128, 128, 128, 128, 120, 120, 120, 200, 200, 200],
        );
        let made = sorted(picture, settings.blocks.as_ref().unwrap(), &settings);
        // Mapped: grey, grey, then 120 is nearest #808080 (8 away) and 200 is nearer #ffffff (55) than grey (72).
        assert_eq!(made.mapped.data, [2, 2, 2, 1]);
        // The free run has only black and white: 128 is nearer white (3 × 127² against 3 × 128²), 120 is nearer
        // black, and 200 is nearer white. Its values are indices in `inks`.
        let (free_mapped, free_moded) = made.free.unwrap();
        assert_eq!(free_mapped.data, [1, 1, 0, 1]);
        assert_eq!(free_moded.data, free_mapped.data);
        // The left two pixels are in the box and keep ink 2; the third lies outside it and takes the free ink.
        assert_eq!(made.grid.data, [2, 2, 0, 1]);
    }
}
