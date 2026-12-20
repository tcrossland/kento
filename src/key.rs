//! The line and the spray: the pixels darker, and the pixels lighter, than their neighbourhood in the key picture.
//! The key is made grey (Rec. 709 luma on the encoded values), optionally smoothed with a median, and compared with
//! the median of a wider window about each pixel. A pixel whose difference from it is over the threshold is in the
//! mask. The spray is kept only over some inks of the ink grid.
//!
//! Everything is in integers: the percentage thresholds are read to a hundredth, as `rectify`'s are, and compared
//! against the difference without division, so the same picture gives the same mask on every platform.

use crate::netpbm;
use crate::raster::{Grey, Rgb};
use crate::rectify::hundredths;
use crate::settings::Settings;
use crate::window;
use crate::{File, Stages};

/// What `found` made: the line and the spray asked for, each 0 or 1 a pixel, and the stages if they are kept.
pub(crate) struct Found {
    pub(crate) line: Option<Grey>,
    pub(crate) spray: Option<Grey>,
    pub(crate) stages: Vec<File>,
}

/// The picture as grey: Rec. 709 luma on the encoded values, `0.2126 R + 0.7152 G + 0.0722 B`, rounded half up. The
/// weights are whole in ten-thousandths and sum to 10,000, so white stays 255 and a grey pixel keeps its value.
pub fn grey(picture: &Rgb) -> Grey {
    let data = picture
        .data
        .as_chunks::<3>()
        .0
        .iter()
        .map(|p| {
            let sum = 2126 * u32::from(p[0]) + 7152 * u32::from(p[1]) + 722 * u32::from(p[2]);
            ((sum + 5000) / 10_000) as u8
        })
        .collect();
    Grey::of(picture.width, picture.height, data)
}

/// The median of each `window` × `window` neighbourhood of `picture`, its edge pixels repeated beyond it; a window
/// of 0 leaves it as it is.
pub fn medianed(picture: &Grey, window: u32) -> Grey {
    Grey::of(
        picture.width,
        picture.height,
        window::median_plane(
            &picture.data,
            picture.width as usize,
            picture.height as usize,
            window,
        ),
    )
}

/// By how much `from` is over `by` at each pixel, and 0 where it isn't. The two pictures are the same size.
fn exceeding(from: &Grey, by: &Grey) -> Grey {
    assert_eq!(
        (from.width, from.height),
        (by.width, by.height),
        "pictures of one size"
    );
    let data = from
        .data
        .iter()
        .zip(&by.data)
        .map(|(&a, &b)| a.saturating_sub(b))
        .collect();
    Grey::of(from.width, from.height, data)
}

/// How much darker each pixel is than its neighbourhood `around`, and 0 where it is lighter or the same.
pub fn darker(grey: &Grey, around: &Grey) -> Grey {
    exceeding(around, grey)
}

/// How much lighter each pixel is than its neighbourhood `around`, and 0 where it is darker or the same.
pub fn lighter(grey: &Grey, around: &Grey) -> Grey {
    exceeding(grey, around)
}

/// 1 where `difference` is over `percent` of full scale, and 0 elsewhere. The percentage is read to a hundredth,
/// `t` ten-thousandths of 255, so a difference `d` is over it when `10,000 d > 255 t`: one exactly at the
/// threshold is not, as ImageMagick's `-threshold` takes it.
pub fn thresholded(difference: &Grey, percent: f64) -> Grey {
    let t = 255 * hundredths(percent).clamp(0, 10_000) as u32;
    let data = difference
        .data
        .iter()
        .map(|&d| u8::from(10_000 * u32::from(d) > t))
        .collect();
    Grey::of(difference.width, difference.height, data)
}

/// `mask` where the ink under it in `grid`, which may be coarser or finer, is one of `allowed`, and 0 elsewhere.
/// The ink under pixel (x, y) is `grid[y × grid height / height][x × grid width / width]`, in integer division.
pub fn kept_over(mask: &Grey, grid: &Grey, allowed: &[usize]) -> Grey {
    let (w, h) = (mask.width as usize, mask.height as usize);
    let (gw, gh) = (grid.width as usize, grid.height as usize);
    let mut ok = [false; 256];
    for &ink in allowed {
        ok[ink] = true;
    }
    let mut data = Vec::with_capacity(mask.data.len());
    for y in 0..h {
        let row = &grid.data[y * gh / h * gw..][..gw];
        for x in 0..w {
            let kept = mask.data[y * w + x] != 0 && ok[usize::from(row[x * gw / w])];
            data.push(u8::from(kept));
        }
    }
    Grey::of(mask.width, mask.height, data)
}

/// The line and the spray the settings ask for, from the key's grey and the ink grid, with every intermediate
/// picture as a stage if they are kept. Stages are numbered in the order they are made, and two made from the same
/// pictures share a number. The settings must have `key`, and `line` or `spray`.
pub fn found(key_grey: Grey, settings: &Settings, grid: &Grey, keep: Stages) -> Found {
    let key = settings.key.as_ref().expect("a key to find them in");
    let tone = |name: &str, picture: &Grey| keep.file(name, || netpbm::pgm_of(picture, 255));
    let mut stages: Vec<File> = Vec::new();
    stages.extend(tone("4-key-grey.pgm", &key_grey));
    let smoothed = medianed(&key_grey, key.smooth);
    drop(key_grey);
    stages.extend(tone("5-key-smoothed.pgm", &smoothed));
    let around = medianed(&smoothed, key.window);
    stages.extend(tone("6-key-around.pgm", &around));
    let line = settings.line.as_ref().map(|line| {
        let dark = darker(&smoothed, &around);
        stages.extend(tone("7-key-dark.pgm", &dark));
        thresholded(&dark, line.threshold)
    });
    let spray = settings.spray.as_ref().map(|spray| {
        let light = lighter(&smoothed, &around);
        stages.extend(tone("7-key-light.pgm", &light));
        let flecks = thresholded(&light, spray.threshold);
        stages.extend(keep.file("8-key-flecks.pgm", || netpbm::pgm_of(&flecks, 1)));
        kept_over(&flecks, grid, &spray.over)
    });
    Found {
        line,
        spray,
        stages,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: u32, height: u32, data: &[u8]) -> Grey {
        Grey::of(width, height, data.to_vec())
    }

    #[test]
    fn luma_keeps_black_white_and_every_grey() {
        let all: Vec<u8> = (0..=255).flat_map(|v| [v, v, v]).collect();
        let g = grey(&Rgb::of(256, 1, all));
        assert_eq!(g.data, (0..=255).collect::<Vec<u8>>());
    }

    #[test]
    fn luma_weights_the_channels_as_rec_709() {
        // 255 of a channel alone: 0.2126 × 255 = 54.2 → 54, 0.7152 × 255 = 182.4 → 182, 0.0722 × 255 = 18.4 → 18.
        let g = grey(&Rgb::of(3, 1, vec![255, 0, 0, 0, 255, 0, 0, 0, 255]));
        assert_eq!(g.data, [54, 182, 18]);
    }

    #[test]
    fn luma_rounds_a_half_up() {
        // (44, 3, 0): 2126 × 44 + 7152 × 3 = 93,544 + 21,456 = 115,000, so exactly 11.5, which rounds to 12.
        // (5, 9, 0): 10,630 + 64,368 = 74,998, just under 7.5, which rounds down to 7; (5, 9, 1) adds 722 for
        // 75,720 → 7.572 → 8.
        let g = grey(&Rgb::of(3, 1, vec![44, 3, 0, 5, 9, 0, 5, 9, 1]));
        assert_eq!(g.data, [12, 7, 8]);
    }

    #[test]
    fn a_pixel_darker_than_its_neighbourhood_is_dark_only() {
        let g = picture(3, 1, &[100, 150, 200]);
        let around = picture(3, 1, &[150, 150, 150]);
        // Darker: the neighbourhood less the pixel, 0 where the pixel is as light or lighter.
        assert_eq!(darker(&g, &around).data, [50, 0, 0]);
        assert_eq!(lighter(&g, &around).data, [0, 0, 50]);
    }

    #[test]
    fn a_difference_does_not_wrap_below_zero() {
        let g = picture(2, 1, &[0, 255]);
        let around = picture(2, 1, &[255, 0]);
        assert_eq!(darker(&g, &around).data, [255, 0]);
        assert_eq!(lighter(&g, &around).data, [0, 255]);
    }

    #[test]
    fn a_difference_exactly_at_the_threshold_is_not_over_it() {
        // 10% is 1,000 hundredths, so the bar is 255 × 1,000 = 255,000 against 10,000 d: 25 gives 250,000 (not
        // over) and 26 gives 260,000 (over).
        let d = picture(4, 1, &[25, 26, 51, 52]);
        assert_eq!(thresholded(&d, 10.0).data, [0, 1, 1, 1]);
        // 20% is 2,000 hundredths, a bar of 510,000, which d = 51 meets exactly and so is not over; 52 is.
        assert_eq!(thresholded(&d, 20.0).data, [0, 0, 0, 1]);
        // 0% is anything above 0; 100% is nothing.
        let any = picture(3, 1, &[0, 1, 255]);
        assert_eq!(thresholded(&any, 0.0).data, [0, 1, 1]);
        assert_eq!(thresholded(&any, 100.0).data, [0, 0, 0]);
        // Past either end, a percentage is held to 0% to 100% (the settings refuse such, so this is a guard).
        assert_eq!(thresholded(&any, -5.0).data, [0, 1, 1]);
        assert_eq!(thresholded(&any, 120.0).data, [0, 0, 0]);
    }

    #[test]
    fn a_threshold_is_read_to_a_hundredth_of_a_percent() {
        // d = 51 meets 20% (2,000 hundredths) exactly. 19.99% is 1,999 hundredths, a bar of 509,745, which 51
        // passes; 19.996% reads as 2,000 and 19.994% as 1,999.
        let d = picture(1, 1, &[51]);
        assert_eq!(thresholded(&d, 20.0).data, [0]);
        assert_eq!(thresholded(&d, 19.99).data, [1]);
        assert_eq!(thresholded(&d, 19.996).data, [0]);
        assert_eq!(thresholded(&d, 19.994).data, [1]);
    }

    #[test]
    fn kept_over_with_a_coarser_grid_reads_the_block_under_each_pixel() {
        // A 4 × 2 mask over a 2 × 1 grid: columns 0 and 1 are under block 0, columns 2 and 3 under block 1, and
        // both rows under the one row.
        let mask = picture(4, 2, &[1, 1, 1, 1, 1, 0, 1, 1]);
        let grid = picture(2, 1, &[0, 2]);
        assert_eq!(kept_over(&mask, &grid, &[2]).data, [0, 0, 1, 1, 0, 0, 1, 1]);
        assert_eq!(kept_over(&mask, &grid, &[0]).data, [1, 1, 0, 0, 1, 0, 0, 0]);
        assert_eq!(
            kept_over(&mask, &grid, &[0, 2]).data,
            [1, 1, 1, 1, 1, 0, 1, 1]
        );
        assert_eq!(kept_over(&mask, &grid, &[1]).data, [0; 8]);
    }

    #[test]
    fn kept_over_with_a_finer_grid_reads_every_other_block() {
        // A 2 × 2 mask over a 4 × 4 grid: pixel (x, y) reads grid[2y][2x], so the odd rows and columns of the grid
        // are never read.
        let mask = picture(2, 2, &[1, 1, 1, 1]);
        let grid = picture(
            4,
            4,
            &[
                1, 2, 0, 2, //
                2, 2, 2, 2, //
                0, 2, 1, 2, //
                2, 2, 2, 2,
            ],
        );
        assert_eq!(kept_over(&mask, &grid, &[1]).data, [1, 0, 0, 1]);
        assert_eq!(kept_over(&mask, &grid, &[2]).data, [0; 4]);
    }

    #[test]
    fn kept_over_uses_integer_division_when_the_sizes_do_not_divide() {
        // 3 pixels over 2 blocks: x × 2 / 3 is 0, 0, 1, so the first two pixels are under block 0.
        let mask = picture(3, 1, &[1, 1, 1]);
        let grid = picture(2, 1, &[0, 1]);
        assert_eq!(kept_over(&mask, &grid, &[1]).data, [0, 0, 1]);
    }

    fn settings(key: &str, rest: &str) -> Settings {
        crate::settings::parse(&format!(
            r##"{{"version": 1, "frame": [4, 4], "inks": ["#ffffff", "#000000", "#808080"],
                 "blocks": {{"width": 2, "height": 2, "median": 0, "mode": 0}},
                 "key": {key}, {rest}}}"##
        ))
        .unwrap()
    }

    /// The line or the spray `found` made, by its file's name.
    fn mask<'a>(made: &'a Found, name: &str) -> &'a [u8] {
        let grey = match name {
            "line.pgm" => &made.line,
            _ => &made.spray,
        };
        &grey.as_ref().unwrap().data
    }

    fn named<'a>(files: &'a [File], name: &str) -> &'a [u8] {
        let (_, bytes) = files.iter().find(|(n, _)| n == name).unwrap();
        // A PGM's header is three lines, and the pixels follow.
        let skip = bytes
            .iter()
            .enumerate()
            .filter(|(_, b)| **b == b'\n')
            .nth(2)
            .unwrap()
            .0
            + 1;
        &bytes[skip..]
    }

    /// 5 × 5 of light 200, a dark dot of 20 in the middle, and a lighter fleck of 250 at the top left.
    fn dotted() -> Grey {
        let mut data = vec![200; 25];
        data[12] = 20;
        data[0] = 250;
        Grey::of(5, 5, data)
    }

    #[test]
    fn the_line_is_the_dark_dot_and_the_spray_the_light_fleck() {
        let s = settings(
            r#"{"width": 5, "height": 5, "window": 3}"#,
            r#""line": {"threshold": 10}, "spray": {"threshold": 10, "over": [0]}"#,
        );
        let ink_grid = Grey::of(2, 2, vec![0, 0, 0, 0]);
        let made = found(dotted(), &s, &ink_grid, Stages::Kept);
        // The 3 × 3 median about the dot is 200, so the dot is 180 darker. The corner's window, its edge pixels
        // repeated, holds the fleck four times and 200 five times, so its median is 200 and the fleck is 50
        // lighter, over 10% of 255.
        let line = mask(&made, "line.pgm");
        let mut want = vec![0; 25];
        want[12] = 1;
        assert_eq!(line, want);
        let spray = mask(&made, "spray.pgm");
        let mut want = vec![0; 25];
        want[0] = 1;
        assert_eq!(spray, want);
        assert_eq!(named(&made.stages, "7-key-dark.pgm")[12], 180);
        assert_eq!(named(&made.stages, "7-key-light.pgm")[0], 50);
    }

    #[test]
    fn the_spray_is_dropped_over_an_ink_it_may_not_lie_on() {
        let s = settings(
            r#"{"width": 5, "height": 5, "window": 3}"#,
            r#""spray": {"threshold": 10, "over": [1]}"#,
        );
        let ink_grid = Grey::of(2, 2, vec![0, 0, 0, 0]);
        let made = found(dotted(), &s, &ink_grid, Stages::Kept);
        assert_eq!(mask(&made, "spray.pgm"), vec![0; 25]);
        // The fleck stage is before `kept_over`, so it still holds the fleck.
        assert_eq!(named(&made.stages, "8-key-flecks.pgm")[0], 1);
        // No line was asked for, so there is no line output or dark stage.
        assert!(made.line.is_none());
        assert!(made.stages.iter().all(|(n, _)| n != "7-key-dark.pgm"));
    }

    #[test]
    fn smoothing_removes_a_speck_before_the_line_is_looked_for() {
        // A single dark pixel is gone after a 3 × 3 median, so with smooth 3 it leaves no line.
        let s = settings(
            r#"{"width": 5, "height": 5, "smooth": 3, "window": 3}"#,
            r#""line": {"threshold": 10}"#,
        );
        let ink_grid = Grey::of(2, 2, vec![0; 4]);
        let made = found(dotted(), &s, &ink_grid, Stages::Kept);
        assert_eq!(mask(&made, "line.pgm"), vec![0; 25]);
        assert_eq!(named(&made.stages, "5-key-smoothed.pgm")[12], 200);
        // Without it, the dot is the line.
        let s = settings(
            r#"{"width": 5, "height": 5, "window": 3}"#,
            r#""line": {"threshold": 10}"#,
        );
        let made = found(dotted(), &s, &ink_grid, Stages::Kept);
        assert_eq!(mask(&made, "line.pgm")[12], 1);
        assert_eq!(named(&made.stages, "5-key-smoothed.pgm")[12], 20);
    }
}
