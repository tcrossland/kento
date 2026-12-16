//! The original as the flat picture: its region cropped out, then what a photograph did to it undone, in the order
//! comic-spec's tracer does it: the corners pulled square, the levels stretched, the colour brought back.
//!
//! The settings these read are floats, so each is used through operations IEEE 754 defines exactly or correctly
//! rounded alone (`+ - * /`, `floor`, `round`, `abs`, `clamp`, comparisons and casts), which every platform works
//! the same way. The levels and the saturation are read to a
//! hundredth of a percent and then applied in integers; the corners' map is worked in `f64` and its sampling
//! positions rounded to 1/4096 of a pixel before the pixels are blended in integers.

use crate::error::Error;
use crate::raster::Rgb;
use crate::settings::{Corners, Rectify};

/// The flat picture inside the original. The original is taken, not copied: with nothing to do it is handed back,
/// and each step's picture is dropped as the next is made from it.
pub fn rectified(original: Rgb, how: &Rectify) -> Result<Rgb, Error> {
    let mut picture = original;
    if let Some(region) = how.region {
        picture = cropped(&picture, region)?;
    }
    if let Some(corners) = &how.corners {
        picture = squared(&picture, corners);
    }
    if let Some(points) = how.levelled {
        picture = levelled(&picture, points);
    }
    if hundredths(how.saturation) != 10_000 {
        picture = saturated(&picture, how.saturation);
    }
    Ok(picture)
}

/// The part of `picture` from `x0`, `y0` up to but not including `x1`, `y1`, which must lie inside it.
pub fn cropped(picture: &Rgb, [x0, y0, x1, y1]: [u32; 4]) -> Result<Rgb, Error> {
    if x0 >= x1 || y0 >= y1 || x1 > picture.width || y1 > picture.height {
        return Err(Error::Settings(format!(
            "the region {:?} isn't inside the original, which is {} × {}",
            [x0, y0, x1, y1],
            picture.width,
            picture.height
        )));
    }
    let row = picture.width as usize * 3;
    let (left, right) = (x0 as usize * 3, x1 as usize * 3);
    let data = (y0 as usize..y1 as usize)
        .flat_map(|y| &picture.data[y * row + left..y * row + right])
        .copied()
        .collect();
    Ok(Rgb::new(x1 - x0, y1 - y0, data))
}

/// A percentage read to a hundredth: so many ten-thousandths of the whole.
pub(crate) fn hundredths(percent: f64) -> i64 {
    (percent * 100.0).round() as i64
}

/// `picture` with its black point taken to 0 and its white point to 255, the values between stretched in a
/// straight line and those beyond clamped, as ImageMagick's `-level black%,white%`. Each value `v` becomes
/// `255 × (v/255 − black) / (white − black)`, rounded half up, worked exactly in integers once the points are read
/// to a hundredth of a percent. The points must still differ when so read, as the settings check.
pub fn levelled(picture: &Rgb, [black, white]: [f64; 2]) -> Rgb {
    let (b, w) = (hundredths(black), hundredths(white));
    let span = w - b;
    assert!(span > 0, "the levels rise");
    let table: Vec<u8> = (0..=255i64)
        .map(|v| {
            let above = 10_000 * v - 255 * b;
            (2 * above + span).div_euclid(2 * span).clamp(0, 255) as u8
        })
        .collect();
    let data = picture.data.iter().map(|&v| table[v as usize]).collect();
    Rgb::new(picture.width, picture.height, data)
}

/// `picture` with its colour scaled by `percent`, as ImageMagick's `-modulate 100,percent`, which works in HSL.
/// Keeping hue and lightness `L = (max + min) / 2` while scaling saturation scales each channel's distance from `L`
/// alike, so each value `v` becomes `L + k × (v − L)`, `k` being `percent / 100`, clamped to 0–255 a channel at a
/// time as ImageMagick clamps. Worked exactly in integers, `k` read to a hundredth of a percent, rounded half up.
/// 100% gives the picture back unchanged, so `rectified` skips it.
pub fn saturated(picture: &Rgb, percent: f64) -> Rgb {
    let k = hundredths(percent);
    let data = picture
        .data
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|rgb| {
            let [r, g, b] = rgb.map(i64::from);
            let lightness2 = r.max(g).max(b) + r.min(g).min(b);
            [r, g, b].map(|v| {
                let twice = 10_000 * lightness2 + k * (2 * v - lightness2);
                (twice + 10_000).div_euclid(20_000).clamp(0, 255) as u8
            })
        })
        .collect();
    Rgb::new(picture.width, picture.height, data)
}

/// The projective map from the unit square to a quadrilateral: `(s, t)` goes to `((a s + b t + c) / w,
/// (d s + e t + f) / w)`, where `w = g s + h t + 1`. The square's corners (0, 0), (1, 0), (1, 1) and (0, 1) go to
/// the quadrilateral's, in that order.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Projective {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
    g: f64,
    h: f64,
}

impl Projective {
    /// The map onto the quadrilateral with corners `p`, clockwise from the top left, solved in closed form
    /// (Heckbert, *Fundamentals of Texture Mapping and Image Warping*, 1989, §2.2.3), so the same fixed sequence of
    /// basic operations runs on every platform. The quadrilateral must be convex, as the settings check, or the
    /// division by `det` may be by zero.
    fn onto([[x0, y0], [x1, y1], [x2, y2], [x3, y3]]: [[f64; 2]; 4]) -> Projective {
        let (sx, sy) = (x0 - x1 + x2 - x3, y0 - y1 + y2 - y3);
        let (dx1, dx2, dy1, dy2) = (x1 - x2, x3 - x2, y1 - y2, y3 - y2);
        let det = dx1 * dy2 - dx2 * dy1;
        let g = (sx * dy2 - dx2 * sy) / det;
        let h = (dx1 * sy - sx * dy1) / det;
        Projective {
            a: x1 - x0 + g * x1,
            b: x3 - x0 + h * x3,
            c: x0,
            d: y1 - y0 + g * y1,
            e: y3 - y0 + h * y3,
            f: y0,
            g,
            h,
        }
    }

    /// Where `(s, t)` goes.
    fn at(&self, s: f64, t: f64) -> [f64; 2] {
        let w = self.g * s + self.h * t + 1.0;
        [
            (self.a * s + self.b * t + self.c) / w,
            (self.d * s + self.e * t + self.f) / w,
        ]
    }
}

/// The bits of a pixel a sampling position is rounded to: 1/4096 of a pixel.
const SUBPIXEL: u32 = 12;

/// A sampling position along one axis, in the picture's continuous coordinates (pixel `i` covers `i` to `i + 1`),
/// as the two pixels whose centres lie either side of it and the second one's weight, in 1/4096. Beyond the
/// picture the edge pixels repeat.
fn between(at: f64, size: u32) -> (usize, usize, u32) {
    let last = size as i64 - 1;
    let from_centre = (at - 0.5).clamp(-1.0, size as f64);
    let q = (from_centre * f64::from(1u32 << SUBPIXEL) + 0.5).floor() as i64;
    let i = q >> SUBPIXEL;
    let weight = (q & ((1 << SUBPIXEL) - 1)) as u32;
    (
        i.clamp(0, last) as usize,
        (i + 1).clamp(0, last) as usize,
        weight,
    )
}

/// The quadrilateral of `picture` inside `corners.points` pulled square to `corners.size`, as ImageMagick's
/// `-virtual-pixel edge -distort Perspective` with the points sent to the new picture's corners, though sampled
/// bilinearly rather than with ImageMagick's elliptical filter. Each new pixel's centre is mapped back into
/// `picture`, its position rounded to 1/4096 of a pixel, and the four pixels around it blended in integers, edge
/// pixels repeated beyond the picture.
pub fn squared(picture: &Rgb, corners: &Corners) -> Rgb {
    let map = Projective::onto(corners.points);
    let [width, height] = corners.size;
    let one = 1u64 << SUBPIXEL;
    let row = picture.width as usize;
    let mut data = Vec::with_capacity(width as usize * height as usize * 3);
    for y in 0..height {
        let t = (f64::from(y) + 0.5) / f64::from(height);
        for x in 0..width {
            let s = (f64::from(x) + 0.5) / f64::from(width);
            let [u, v] = map.at(s, t);
            let (x0, x1, wx) = between(u, picture.width);
            let (y0, y1, wy) = between(v, picture.height);
            let (wx, wy) = (u64::from(wx), u64::from(wy));
            let weighed = [
                (y0 * row + x0, (one - wx) * (one - wy)),
                (y0 * row + x1, wx * (one - wy)),
                (y1 * row + x0, (one - wx) * wy),
                (y1 * row + x1, wx * wy),
            ];
            for channel in 0..3 {
                let sum: u64 = weighed
                    .iter()
                    .map(|&(i, w)| u64::from(picture.data[i * 3 + channel]) * w)
                    .sum();
                data.push(((sum + (1 << (2 * SUBPIXEL - 1))) >> (2 * SUBPIXEL)) as u8);
            }
        }
    }
    Rgb::new(width, height, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture whose pixel at x, y is (x, y, x + y), so a crop can be checked by its values alone.
    fn numbered(width: u32, height: u32) -> Rgb {
        let data = (0..height)
            .flat_map(|y| (0..width).flat_map(move |x| [x as u8, y as u8, (x + y) as u8]))
            .collect();
        Rgb::new(width, height, data)
    }

    /// A grey picture, one value a pixel, a row at a time.
    fn grey(width: u32, values: &[u8]) -> Rgb {
        let data = values.iter().flat_map(|&v| [v, v, v]).collect();
        Rgb::new(width, values.len() as u32 / width, data)
    }

    fn one(pixel: [u8; 3]) -> Rgb {
        Rgb::new(1, 1, pixel.to_vec())
    }

    fn corners(points: [[f64; 2]; 4], size: [u32; 2]) -> Corners {
        Corners { points, size }
    }

    #[test]
    fn a_crop_keeps_the_pixels_inside_the_region() {
        let crop = cropped(&numbered(5, 4), [1, 2, 4, 4]).unwrap();
        assert_eq!((crop.width, crop.height), (3, 2));
        assert_eq!(crop.at(0, 0), [1, 2, 3]);
        assert_eq!(crop.at(2, 1), [3, 3, 6]);
    }

    #[test]
    fn the_whole_picture_is_a_region() {
        let picture = numbered(5, 4);
        assert_eq!(cropped(&picture, [0, 0, 5, 4]).unwrap(), picture);
    }

    #[test]
    fn a_region_beyond_the_picture_is_refused() {
        let refused = cropped(&numbered(5, 4), [0, 0, 6, 4]);
        assert!(
            matches!(refused, Err(Error::Settings(why)) if why.contains("isn't inside the original"))
        );
    }

    #[test]
    fn no_rectifying_is_the_whole_original() {
        let picture = numbered(5, 4);
        let held = picture.data.as_ptr();
        let flat = rectified(picture, &Rectify::default()).unwrap();
        assert_eq!(flat, numbered(5, 4));
        assert_eq!(
            flat.data.as_ptr(),
            held,
            "the original is handed back, not copied"
        );
    }

    #[test]
    fn levels_from_0_to_100_change_nothing() {
        let picture = numbered(200, 3);
        assert_eq!(levelled(&picture, [0.0, 100.0]), picture);
    }

    #[test]
    fn levels_stretch_the_values_between_the_points() {
        // 255 × (v/255 − 0.1) / 0.5 = 2v − 51: 26 is 1, 89 is 127, 153 is 255; 0 and 200 are clamped.
        let stretched = levelled(&grey(5, &[0, 26, 89, 153, 200]), [10.0, 60.0]);
        assert_eq!(stretched, grey(5, &[0, 1, 127, 255, 255]));
    }

    #[test]
    fn a_level_halfway_between_two_values_rounds_up() {
        // 255 × (v/255 − 0) / 0.4 = 2.5v: 1 is 2.5, which rounds to 3; 3 is 7.5, to 8.
        assert_eq!(levelled(&grey(2, &[1, 3]), [0.0, 40.0]), grey(2, &[3, 8]));
    }

    #[test]
    fn levels_are_read_to_a_hundredth_of_a_percent() {
        let picture = numbered(200, 2);
        assert_eq!(
            levelled(&picture, [10.004, 59.996]),
            levelled(&picture, [10.0, 60.0])
        );
    }

    #[test]
    fn saturation_leaves_a_grey_grey() {
        let picture = grey(3, &[0, 128, 255]);
        for percent in [0.0, 50.0, 135.0, 1000.0] {
            assert_eq!(saturated(&picture, percent), picture);
        }
    }

    #[test]
    fn full_saturation_changes_nothing() {
        let picture = numbered(200, 3);
        assert_eq!(saturated(&picture, 100.0), picture);
    }

    #[test]
    fn saturation_scales_each_channel_about_the_lightness() {
        // (200, 100, 50): lightness (200 + 50) / 2 = 125, distances 75, −25 and −75.
        assert_eq!(saturated(&one([200, 100, 50]), 0.0), one([125, 125, 125]));
        // × 1.5: 237.5, 87.5 and 12.5, each half rounded up.
        assert_eq!(saturated(&one([200, 100, 50]), 150.0), one([238, 88, 13]));
        // × 2: 275, 75 and −25, clamped a channel at a time.
        assert_eq!(saturated(&one([200, 100, 50]), 200.0), one([255, 75, 0]));
        // An odd sum: lightness (9 + 0) / 2 = 4.5; × 0.5 gives 6.75, 4.5 and 2.25.
        assert_eq!(saturated(&one([9, 0, 0]), 50.0), one([7, 2, 2]));
    }

    #[test]
    fn the_map_sends_the_squares_corners_to_the_points() {
        let points = [[10.0, 20.0], [110.0, 30.0], [100.0, 140.0], [0.0, 100.0]];
        let map = Projective::onto(points);
        for ([s, t], [x, y]) in [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
            .into_iter()
            .zip(points)
        {
            let [u, v] = map.at(s, t);
            assert!((u - x).abs() < 1e-9 && (v - y).abs() < 1e-9, "{s}, {t}");
        }
    }

    #[test]
    fn the_map_sends_the_squares_centre_to_where_the_diagonals_cross() {
        // A projective map keeps straight lines, so the square's diagonals go to the quadrilateral's, and the
        // point where they cross goes to where those cross: p0 + a(p2 − p0) = p1 + b(p3 − p1), solved for a by
        // Cramer's rule.
        let points = [[10.0, 20.0], [110.0, 30.0], [100.0, 140.0], [0.0, 100.0]];
        let [[x0, y0], [x1, y1], [x2, y2], [x3, y3]] = points;
        let (ex, ey, fx, fy) = (x2 - x0, y2 - y0, x3 - x1, y3 - y1);
        let a = ((x1 - x0) * fy - (y1 - y0) * fx) / (ex * fy - ey * fx);
        let [u, v] = Projective::onto(points).at(0.5, 0.5);
        assert!((u - (x0 + a * ex)).abs() < 1e-9);
        assert!((v - (y0 + a * ey)).abs() < 1e-9);
    }

    #[test]
    fn corners_at_the_pictures_own_give_it_back() {
        let picture = numbered(5, 4);
        let whole = corners([[0.0, 0.0], [5.0, 0.0], [5.0, 4.0], [0.0, 4.0]], [5, 4]);
        assert_eq!(squared(&picture, &whole), picture);
    }

    #[test]
    fn doubling_blends_neighbours_and_repeats_the_edges() {
        // New centres 0.5, 1.5, 2.5 and 3.5 sample the old picture at 0.25, 0.75, 1.25 and 1.75: a quarter of a
        // pixel before the first centre (the edge, repeated), between the two centres a quarter and three quarters
        // of the way, and a quarter beyond the last.
        let doubled = squared(
            &grey(2, &[0, 200]),
            &corners([[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [0.0, 1.0]], [4, 1]),
        );
        assert_eq!(doubled, grey(4, &[0, 50, 150, 200]));
    }

    #[test]
    fn a_half_pixel_shift_averages_two_pixels() {
        let shifted = squared(
            &grey(2, &[0, 200]),
            &corners([[0.5, 0.0], [2.5, 0.0], [2.5, 1.0], [0.5, 1.0]], [2, 1]),
        );
        assert_eq!(shifted, grey(2, &[100, 200]));
    }

    #[test]
    fn a_sample_between_four_centres_weighs_them_alike() {
        let middle = squared(
            &grey(2, &[0, 100, 40, 200]),
            &corners([[0.5, 0.5], [1.5, 0.5], [1.5, 1.5], [0.5, 1.5]], [1, 1]),
        );
        assert_eq!(middle, grey(1, &[85]));
    }

    #[test]
    fn corners_far_beyond_the_picture_repeat_its_edges() {
        let picture = grey(2, &[10, 20, 30, 40]);
        let wide = corners(
            [[-50.0, -50.0], [52.0, -50.0], [52.0, 52.0], [-50.0, 52.0]],
            [3, 3],
        );
        // Centres at s = 1/6, 1/2, 5/6 fall at −33, 1 and 35: the left edge, the middle of the picture and the
        // right edge.
        assert_eq!(
            squared(&picture, &wide),
            grey(3, &[10, 15, 20, 20, 25, 30, 30, 35, 40])
        );
    }

    #[test]
    fn rectifying_crops_then_squares_then_levels_then_saturates() {
        let picture = numbered(6, 5);
        let how = Rectify {
            region: Some([1, 1, 5, 4]),
            corners: Some(corners(
                [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]],
                [4, 3],
            )),
            levelled: Some([2.0, 98.0]),
            saturation: 120.0,
        };
        let by_hand = saturated(
            &levelled(&cropped(&picture, [1, 1, 5, 4]).unwrap(), [2.0, 98.0]),
            120.0,
        );
        assert_eq!(rectified(picture, &how).unwrap(), by_hand);
    }
}
