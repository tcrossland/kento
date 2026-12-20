//! How far a drawn trace is from the picture it was traced from: the measures that guide a choice of settings
//! (ADR 0003). Each is 0, or for the line's `kept` 1, when the two are the same.
//!
//! - `colour`: the root mean square difference in CIELAB, as ImageMagick stores Lab (L over 100, a and b over
//!   255), times 100.
//! - `structure`: the structural dissimilarity, (1 − SSIM)/2, SSIM taken a channel at a time over Gaussian
//!   windows.
//! - `accents`: `colour` over the reference's most saturated hundredth alone.
//! - `focus`: `colour` and `structure` over the settings' focus boxes, each a picture of its own.
//! - `line`: how much of the original's line the trace's covers, and how much of the trace's lies off it.
//!
//! Per-pixel sums are integers where they can be. Floats use `+ − × ÷` and `sqrt`, and `libm`, and are summed in
//! the order of the pixels, so every platform gives the same bits.

use serde::Serialize;

use crate::blocks::{in_oklab, linear_table};
use crate::error::Error;
use crate::raster::{Grey, Rgb};
use crate::window::median3;

/// A trace's scores, in the order they are written.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Scores {
    /// The root mean square difference in CIELAB, times 100.
    pub colour: f64,
    /// The structural dissimilarity, (1 − SSIM)/2.
    pub structure: f64,
    /// `colour` over the original's most saturated hundredth.
    pub accents: f64,
    /// Over the settings' focus boxes, if they have any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus: Option<Focus>,
    /// Against the original's line, when one is given.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<Line>,
}

/// The scores over the focus boxes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Focus {
    /// As `Scores::colour`, each box a picture of its own.
    pub colour: f64,
    /// As `Scores::structure`, each box a picture of its own.
    pub structure: f64,
}

/// How a trace's line compares with the original's, each a share from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Line {
    /// How much of the original's line lies near the trace's: 1 when the original has none.
    pub kept: f64,
    /// How much of the trace's line lies far from the original's: 0 when the trace has none.
    pub stray: f64,
}

/// The ink grid painted in its inks, scored against the picture it was sorted from: what the inks and the
/// smoothing cost before anything is traced.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Mapped {
    /// As `Scores::colour`.
    pub colour: f64,
    /// Over the settings' focus boxes, if they have any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus: Option<MappedFocus>,
}

/// `Mapped`'s colour over the focus boxes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct MappedFocus {
    /// As `Scores::colour`, each box a picture of its own.
    pub colour: f64,
}

/// A rectangle of a picture, in whole pixels, with area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    /// Its left edge.
    pub x: u32,
    /// Its top edge.
    pub y: u32,
    /// Its width, at least 1.
    pub width: u32,
    /// Its height, at least 1.
    pub height: u32,
}

impl Region {
    /// All of a picture `width` × `height`.
    pub(crate) fn whole(width: u32, height: u32) -> Region {
        Region {
            x: 0,
            y: 0,
            width,
            height,
        }
    }

    fn pixels(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }
}

/// The share of the picture `accents` is scored over: its most saturated hundredth.
const ACCENTS_IN: u64 = 100;

/// A trace drawn at the reference's size, scored against it. `boxes` are the focus boxes in the reference's pixels.
pub(crate) fn scored(reference: &Rgb, drawn: &Rgb, boxes: &[[f64; 4]]) -> Scores {
    assert_eq!(
        (reference.width, reference.height),
        (drawn.width, drawn.height)
    );
    let whole = Region::whole(reference.width, reference.height);
    let linear = linear_table();
    let focus = focused(reference, boxes).map(|regions| {
        let (mut squares, mut structure, mut area) = (0.0, 0.0, 0u64);
        for region in regions {
            let pixels = region.pixels() as f64;
            let c = colour(reference, drawn, region, &linear);
            squares += pixels * (c * c);
            structure += pixels * dissimilarity(reference, drawn, region);
            area += region.pixels();
        }
        let area = area as f64;
        Focus {
            colour: (squares / area).sqrt(),
            structure: structure / area,
        }
    });
    let scores = Scores {
        colour: colour(reference, drawn, whole, &linear),
        structure: dissimilarity(reference, drawn, whole),
        accents: accents(reference, drawn, &linear),
        focus,
        line: None,
    };
    // every division is by a count of at least one, or by SSIM's denominators, which C1 and C2 keep above 0
    debug_assert!(
        [scores.colour, scores.structure, scores.accents]
            .into_iter()
            .chain(focus.into_iter().flat_map(|f| [f.colour, f.structure]))
            .all(f64::is_finite)
    );
    scores
}

/// The distance in Lab, on `lab`'s scale, at which `difference` shows a pixel white: half of black from white. On
/// the curve fixtures' traces against their references, half the pixels are under 0.03, nine in ten under 0.2 and
/// 99 in 100 under 0.56, so the typical error shows dark grey to mid-grey and about one pixel in a hundred is white.
pub const DIFFERENCE_AT: f64 = 0.5;

/// Where a trace drawn at the reference's size differs from it: each pixel the distance in Lab between the two,
/// `round(255 × d / DIFFERENCE_AT)`, and 255 from `DIFFERENCE_AT` on, so black is the same colour. The scale is
/// fixed, not stretched to each picture, so two differences can be compared.
pub(crate) fn difference(reference: &Rgb, drawn: &Rgb) -> Grey {
    assert_eq!(
        (reference.width, reference.height),
        (drawn.width, drawn.height)
    );
    let linear = linear_table();
    let (mut la, mut lb) = (
        Labs {
            linear: &linear,
            last: None,
        },
        Labs {
            linear: &linear,
            last: None,
        },
    );
    let pixels = reference.data.as_chunks::<3>().0.iter();
    let data = pixels
        .zip(drawn.data.as_chunks::<3>().0)
        .map(|(&a, &b)| {
            let d = squared(la.of(a), lb.of(b)).sqrt();
            // rounded once, from under 255.5 since d is under DIFFERENCE_AT, before it is a pixel
            match d < DIFFERENCE_AT {
                true => (255.0 * d / DIFFERENCE_AT).round() as u8,
                false => 255,
            }
        })
        .collect();
    Grey::of(reference.width, reference.height, data)
}

/// The ink grid's picture, `mapped`, scored against `picture`, the two the same size. `boxes` are the focus
/// boxes in the frame, `frame` its size: they are scaled to the picture's.
pub(crate) fn mapped(picture: &Rgb, mapped: &Rgb, boxes: &[[f64; 4]], frame: [u32; 2]) -> Mapped {
    assert_eq!(
        (picture.width, picture.height),
        (mapped.width, mapped.height)
    );
    let linear = linear_table();
    let (kx, ky) = (
        f64::from(picture.width) / f64::from(frame[0]),
        f64::from(picture.height) / f64::from(frame[1]),
    );
    let scaled: Vec<[f64; 4]> = boxes
        .iter()
        .map(|&[x0, y0, x1, y1]| [x0 * kx, y0 * ky, x1 * kx, y1 * ky])
        .collect();
    let focus = focused(picture, &scaled).map(|regions| {
        let (mut squares, mut area) = (0.0, 0u64);
        for region in regions {
            let c = colour(picture, mapped, region, &linear);
            squares += region.pixels() as f64 * (c * c);
            area += region.pixels();
        }
        MappedFocus {
            colour: (squares / area as f64).sqrt(),
        }
    });
    let scores = Mapped {
        colour: colour(
            picture,
            mapped,
            Region::whole(picture.width, picture.height),
            &linear,
        ),
        focus,
    };
    debug_assert!(scores.colour.is_finite() && focus.is_none_or(|f| f.colour.is_finite()));
    scores
}

/// How many times the frame's area, with its windows' margin, the focus boxes may cover in all.
pub const MOST_FOCUS_FRAMES: u64 = 4;

/// Refused if the focus boxes, made whole pixels of a picture at the frame's size and cut to it as `focused` makes
/// them, cover more than `MOST_FOCUS_FRAMES` times the frame's area in all, overlaps counted each time. Each is
/// scored as a picture of its own, and its windows reach `REACH` beyond it every way, so a box and the frame are
/// each counted with that margin: a thin box costs SSIM a row's margin whatever its width.
///
/// # Errors
///
/// `Error::Settings` if the boxes cover too much.
pub fn focus_checked(boxes: &[[f64; 4]], frame: [u32; 2]) -> Result<(), Error> {
    let regions = regions(boxes, frame).unwrap_or_default();
    // counted in a u128, which holds any frame's area with its margin, times any count of boxes a caller can hold
    let margined = |width: u32, height: u32| {
        let reach = 2 * REACH as u128;
        (u128::from(width) + reach) * (u128::from(height) + reach)
    };
    let covered: u128 = regions.iter().map(|r| margined(r.width, r.height)).sum();
    let area = margined(frame[0], frame[1]);
    if covered > u128::from(MOST_FOCUS_FRAMES) * area {
        return Err(Error::Settings(format!(
            "curves.focus.boxes cover {covered} pixels in all, each with {REACH} more every way for SSIM's \
             windows, more than {MOST_FOCUS_FRAMES} times the frame's {area} counted the same way: each box is \
             scored on its own"
        )));
    }
    Ok(())
}

/// The focus boxes as regions of `picture`, or none if there are no boxes or none has a pixel in it. Each box
/// is made whole pixels as comic-spec's `box_pixels` makes it: its left and top rounded, halves to even, and its
/// width and height the rounded right and bottom less them, at least 1. Then it is cut to the picture.
fn focused(picture: &Rgb, boxes: &[[f64; 4]]) -> Option<Vec<Region>> {
    regions(boxes, [picture.width, picture.height])
}

/// `focused` for a picture of `size`.
pub(crate) fn regions(boxes: &[[f64; 4]], size: [u32; 2]) -> Option<Vec<Region>> {
    let cut = |start: f64, end: f64, side: u32| -> Option<(u32, u32)> {
        // boxes from checked settings are within settings::MOST_REACH, scaled at most 16,384 times from the frame
        // to a picture, so each end is a whole number well within an i64; boxes given to `focus_checked` directly
        // may not be: each end saturates at an i64's (a cast does, and NaN casts to 0), and the sum is made in an
        // i128, which holds it
        let from = i128::from(start.round_ties_even() as i64);
        let to = from + (i128::from(end.round_ties_even() as i64) - from).max(1);
        let (from, to) = (from.clamp(0, side.into()), to.clamp(0, side.into()));
        (from < to).then(|| (from as u32, (to - from) as u32))
    };
    let regions: Vec<Region> = boxes
        .iter()
        .filter_map(|&[x0, y0, x1, y1]| {
            let (x, width) = cut(x0, x1, size[0])?;
            let (y, height) = cut(y0, y1, size[1])?;
            Some(Region {
                x,
                y,
                width,
                height,
            })
        })
        .collect();
    (!regions.is_empty()).then_some(regions)
}

/// An sRGB colour in CIELAB, D65, as ImageMagick stores it: L over 100, and a and b over 255. Linear light by
/// `linear`, then XYZ by the sRGB primaries, and CIE's own ε and κ for the cube root's linear part.
fn lab(rgb: [u8; 3], linear: &[f64; 256]) -> [f64; 3] {
    const EPSILON: f64 = 216.0 / 24389.0;
    const KAPPA: f64 = 24389.0 / 27.0;
    let (r, g, b) = (
        linear[rgb[0] as usize],
        linear[rgb[1] as usize],
        linear[rgb[2] as usize],
    );
    let x = (0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047;
    let y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b;
    let z = (0.0193339 * r + 0.1191920 * g + 0.9503041 * b) / 1.08883;
    let f = |t: f64| {
        if t > EPSILON {
            libm::cbrt(t)
        } else {
            (KAPPA * t + 16.0) / 116.0
        }
    };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [
        (116.0 * fy - 16.0) / 100.0,
        500.0 * (fx - fy) / 255.0,
        200.0 * (fy - fz) / 255.0,
    ]
}

/// The Lab of each pixel in turn, remembering the last colour: a drawn trace is long runs of one colour.
struct Labs<'a> {
    linear: &'a [f64; 256],
    last: Option<([u8; 3], [f64; 3])>,
}

impl Labs<'_> {
    fn of(&mut self, rgb: [u8; 3]) -> [f64; 3] {
        match self.last {
            Some((seen, lab)) if seen == rgb => lab,
            _ => {
                let made = lab(rgb, self.linear);
                self.last = Some((rgb, made));
                made
            }
        }
    }
}

/// The squared difference in Lab of two colours, summed over the channels.
fn squared(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (l, aa, bb) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    l * l + aa * aa + bb * bb
}

/// The colour score of `b` against `a` over `region`: the root mean square difference in Lab over its pixels and
/// the three channels, times 100.
fn colour(a: &Rgb, b: &Rgb, region: Region, linear: &[f64; 256]) -> f64 {
    let (mut la, mut lb) = (Labs { linear, last: None }, Labs { linear, last: None });
    let mut sum = 0.0;
    for y in region.y..region.y + region.height {
        for x in region.x..region.x + region.width {
            sum += squared(la.of(a.at(x, y)), lb.of(b.at(x, y)));
        }
    }
    100.0 * (sum / (3 * region.pixels()) as f64).sqrt()
}

/// The Gaussian weights of SSIM's window, σ 1.5, in fixed point: `round(1024 · exp(−i²/4.5))` for i from −5 to
/// 5. A test checks them against `libm::exp`.
const WEIGHTS: [u64; 11] = [4, 29, 139, 421, 820, 1024, 820, 421, 139, 29, 4];

/// The reach of SSIM's window either side of its centre.
const REACH: usize = 5;

/// SSIM's constants, (0.01 · 255)² and (0.03 · 255)², times 10,000, so they are whole.
const C1: u64 = 65_025;
const C2: u64 = 585_225;

/// The structural dissimilarity of `b` against `a` over `region`, (1 − SSIM)/2: SSIM the mean over every pixel
/// of each channel, then over the channels. Each pixel is a window's centre, the region's edge pixels repeated
/// beyond it.
fn dissimilarity(a: &Rgb, b: &Rgb, region: Region) -> f64 {
    let (width, height) = (region.width as usize, region.height as usize);
    let total: u64 = WEIGHTS.iter().sum();
    let w = total * total;
    // C1 · W² and C2 · W², each rounded once to an f64
    let (c1, c2) = ((C1 * w) as f64 * w as f64, (C2 * w) as f64 * w as f64);
    // each row's horizontal sums, a quantity at a time: Σg·x, Σg·y, Σg·x², Σg·y², Σg·xy, at most 3,850 · 255²
    let mut ring = vec![0u32; 5 * 11 * width];
    // a row's five quantities, its edge pixels repeated REACH beyond either end
    let mut padded = vec![0u32; 5 * (width + 2 * REACH)];
    let mut sums = vec![0u64; 5 * width];
    let mut means = [0.0f64; 3];
    for (c, mean) in means.iter_mut().enumerate() {
        let mut row_of = |r: usize, ring: &mut [u32]| {
            let start = 3 * ((region.y as usize + r) * a.width as usize + region.x as usize) + c;
            let (ra, rb) = (&a.data[start..], &b.data[start..]);
            let span = width + 2 * REACH;
            for i in 0..span {
                let xx = 3 * i.saturating_sub(REACH).min(width - 1);
                let (u, v) = (u32::from(ra[xx]), u32::from(rb[xx]));
                for (q, value) in [u, v, u * u, v * v, u * v].into_iter().enumerate() {
                    padded[q * span + i] = value;
                }
            }
            for q in 0..5 {
                let row = &padded[q * span..(q + 1) * span];
                let out = &mut ring[(q * 11 + r % 11) * width..(q * 11 + r % 11 + 1) * width];
                for (x, sum) in out.iter_mut().enumerate() {
                    *sum = WEIGHTS
                        .iter()
                        .zip(&row[x..x + 11])
                        .map(|(&g, &v)| g as u32 * v)
                        .sum();
                }
            }
        };
        for r in 0..=REACH.min(height - 1) {
            row_of(r, &mut ring);
        }
        for y in 0..height {
            if y > 0 && y + REACH < height {
                row_of(y + REACH, &mut ring);
            }
            sums.fill(0);
            for (j, &g) in WEIGHTS.iter().enumerate() {
                let r = (y + j).saturating_sub(REACH).min(height - 1);
                for q in 0..5 {
                    let from = &ring[(q * 11 + r % 11) * width..(q * 11 + r % 11 + 1) * width];
                    for (sum, &h) in sums[q * width..(q + 1) * width].iter_mut().zip(from) {
                        *sum += g * u64::from(h);
                    }
                }
            }
            let (sxs, rest) = sums.split_at(width);
            let (sys, rest) = rest.split_at(width);
            let (sxxs, rest) = rest.split_at(width);
            let (syys, sxys) = rest.split_at(width);
            for x in 0..width {
                let (sx, sy, sxx, syy, sxy) = (sxs[x], sys[x], sxxs[x], syys[x], sxys[x]);
                // the sums are at most 255 · W and 255² · W, W = 3,850², so each product and difference is
                // exact in a u64; each is made an f64 once, and SSIM's four factors, times W² · 10,000, made
                // from them
                let (xy, xx, yy) = (sx * sy, sx * sx, sy * sy);
                let (cov, vx, vy) = (sxy * w, sxx * w - xx, syy * w - yy);
                let covariance = if cov >= xy {
                    (cov - xy) as f64
                } else {
                    -((xy - cov) as f64)
                };
                let n1 = 20_000.0 * xy as f64 + c1;
                let n2 = 20_000.0 * covariance + c2;
                let d1 = 10_000.0 * (xx as f64 + yy as f64) + c1;
                let d2 = 10_000.0 * (vx as f64 + vy as f64) + c2;
                *mean += (n1 * n2) / (d1 * d2);
            }
        }
    }
    let pixels = region.pixels() as f64;
    let ssim = (means[0] / pixels + means[1] / pixels + means[2] / pixels) / 3.0;
    (1.0 - ssim) / 2.0
}

/// `colour` over the reference's most saturated pixels alone, `max(1, round(N / 100))` of them, halves to even:
/// the most chroma in Oklab after a 3 × 3 median, the earlier first among equals.
fn accents(reference: &Rgb, drawn: &Rgb, linear: &[f64; 256]) -> f64 {
    let kept = most_saturated(reference, linear);
    let (mut la, mut lb) = (Labs { linear, last: None }, Labs { linear, last: None });
    let (mut sum, mut count) = (0.0, 0u64);
    for (k, &keep) in kept.data.iter().enumerate() {
        if keep != 0 {
            let (x, y) = (k as u32 % reference.width, k as u32 / reference.width);
            sum += squared(la.of(reference.at(x, y)), lb.of(drawn.at(x, y)));
            count += 1;
        }
    }
    100.0 * (sum / (3 * count) as f64).sqrt()
}

/// How many of `pixels` the accents are: a hundredth, rounded halves to even, and at least 1.
fn accented(pixels: u64) -> u64 {
    let (whole, part) = (pixels / ACCENTS_IN, pixels % ACCENTS_IN);
    let up = 2 * part > ACCENTS_IN || (2 * part == ACCENTS_IN && whole % 2 == 1);
    (whole + u64::from(up)).max(1)
}

/// A mask, 1 for each of `picture`'s accents (`accents`) and 0 for the rest. The colours are counted, and only
/// the colours present are put in Oklab, so no float is held a pixel.
fn most_saturated(picture: &Rgb, linear: &[f64; 256]) -> Grey {
    let smoothed = median3(picture);
    let key =
        |p: &[u8; 3]| (usize::from(p[0]) << 16) | (usize::from(p[1]) << 8) | usize::from(p[2]);
    let mut counts = vec![0u32; 1 << 24];
    for p in smoothed.data.as_chunks::<3>().0 {
        counts[key(p)] += 1;
    }
    let mut present: Vec<(f64, usize)> = counts
        .iter()
        .enumerate()
        .filter(|&(_, &n)| n > 0)
        .map(|(colour, _)| {
            let [_, a, b] = in_oklab(
                [(colour >> 16) as u8, (colour >> 8) as u8, colour as u8],
                linear,
            );
            (a * a + b * b, colour)
        })
        .collect();
    present.sort_by(|p, q| q.0.total_cmp(&p.0));
    let wanted = accented(Region::whole(picture.width, picture.height).pixels());
    // the chroma the wanted count reaches, and how many pixels of it are taken, the earliest
    let mut seen = 0u64;
    let mut least = 0.0;
    for &(chroma, colour) in &present {
        seen += u64::from(counts[colour]);
        if seen >= wanted {
            least = chroma;
            break;
        }
    }
    const BELOW: u32 = 0;
    const AT: u32 = 1;
    const ABOVE: u32 = 2;
    let mut above = 0u64;
    for &(chroma, colour) in &present {
        let class = if chroma > least {
            above += u64::from(counts[colour]);
            ABOVE
        } else if chroma == least {
            AT
        } else {
            BELOW
        };
        counts[colour] = class;
    }
    let mut at_least = wanted - above;
    let data = smoothed
        .data
        .as_chunks::<3>()
        .0
        .iter()
        .map(|p| match counts[key(p)] {
            ABOVE => 1,
            AT if at_least > 0 => {
                at_least -= 1;
                1
            }
            _ => 0,
        })
        .collect();
    Grey::of(picture.width, picture.height, data)
}

/// The line's reach in whole hundredths of a pixel for a mask `width` wide, as comic-spec writes it for
/// ImageMagick's disk, `f"{max(1.0, 1.5 * w / 1000):.2f}"`: 1.5 · w / 1000 as an `f64`, rounded to hundredths
/// from its exact binary value, halves to even, as Python formats it, and at least 1.
fn reach_hundredths(width: u32) -> u64 {
    let r = 1.5 * f64::from(width) / 1000.0;
    if r < 1.0 {
        return 100;
    }
    // r is m · 2^-shift exactly, with m below 2^53 and shift at least 48, as r is under 32
    let bits = r.to_bits();
    let m = u128::from((bits & ((1 << 52) - 1)) | (1 << 52));
    let shift = 1075 - ((bits >> 52) & 0x7ff) as u32;
    let scaled = 100 * m;
    let (whole, part, half) = (
        scaled >> shift,
        scaled & ((1 << shift) - 1),
        1u128 << (shift - 1),
    );
    let up = part > half || (part == half && whole % 2 == 1);
    (whole + u128::from(up)) as u64
}

/// The original's line, `original`, against the trace's, `traced`, two masks of the same size, a pixel set where
/// it isn't 0. A pixel is near a line within r pixels of one of its pixels, r being 1.5 thousandths of the width,
/// at least 1, rounded to hundredths as comic-spec gives it to ImageMagick (`reach_hundredths`), and tested in
/// integers.
pub(crate) fn line(original: &Grey, traced: &Grey) -> Line {
    assert_eq!(
        (original.width, original.height),
        (traced.width, traced.height)
    );
    let r = reach_hundredths(original.width);
    // d ≤ r as 10,000 · d² ≤ r², r in hundredths; ImageMagick's disk keeps d² ≤ ⌊r²⌋, the same for a whole d²
    let near = move |d2: u64| 10_000 * d2 <= r * r;
    // no pixel further than this in a column can be near: r is at most 24.58 for 16,384 pixels a side
    let reach = (r / 100) as u8 + 1;
    let count = |mask: &Grey| mask.data.iter().filter(|&&v| v != 0).count() as u64;
    let (there, drawn) = (count(original), count(traced));
    let kept = within(original, traced, reach, near);
    let lone = drawn - within(traced, original, reach, near);
    Line {
        kept: if there == 0 {
            1.0
        } else {
            kept as f64 / there as f64
        },
        stray: if drawn == 0 {
            0.0
        } else {
            lone as f64 / drawn as f64
        },
    }
}

/// How many of `of`'s pixels lie near one of `to`'s, `near` telling it from the squared distance. Distances are
/// exact squared Euclidean ones, by Felzenszwalb and Huttenlocher's two passes in integers: down each column, the
/// distance to the nearest pixel in it, held to `reach`, past which nothing is near; then along each row, the
/// lower envelope of the parabolas those distances make.
fn within(of: &Grey, to: &Grey, reach: u8, near: impl Fn(u64) -> bool) -> u64 {
    let (width, height) = (to.width as usize, to.height as usize);
    // down the columns, then up them
    let mut column = vec![reach; width * height];
    for y in 0..height {
        for x in 0..width {
            let k = y * width + x;
            column[k] = if to.data[k] != 0 {
                0
            } else if y > 0 {
                column[k - width].saturating_add(1).min(reach)
            } else {
                reach
            };
        }
    }
    for y in (0..height.saturating_sub(1)).rev() {
        for x in 0..width {
            let k = y * width + x;
            column[k] = column[k].min(column[k + width].saturating_add(1));
        }
    }
    // along each row, the lower envelope of the parabolas (x − q)² + column(q)²: each one's vertex q, and where
    // it takes over from the one before, as a fraction (top, under) with under above 0
    let mut found = 0u64;
    let mut vertices = vec![0usize; width];
    let mut starts = vec![(0i64, 1i64); width];
    for y in 0..height {
        let row = &column[y * width..(y + 1) * width];
        let lift = |q: usize| {
            let (g, q) = (i64::from(row[q]), q as i64);
            g * g + q * q
        };
        // where the parabola of p overtakes that of q < p
        let crossing = |q: usize, p: usize| (lift(p) - lift(q), 2 * (p as i64 - q as i64));
        let mut last = 0;
        vertices[0] = 0;
        for p in 1..width {
            let mut start = crossing(vertices[last], p);
            // a parabola overtaken where it would take over is never the lowest
            while last > 0 && start.0 * starts[last].1 <= starts[last].0 * start.1 {
                last -= 1;
                start = crossing(vertices[last], p);
            }
            last += 1;
            vertices[last] = p;
            starts[last] = start;
        }
        let mut k = 0;
        for x in 0..width {
            while k < last && starts[k + 1].0 < x as i64 * starts[k + 1].1 {
                k += 1;
            }
            let (q, g) = (vertices[k], u64::from(row[vertices[k]]));
            let d = x.abs_diff(q) as u64;
            if of.data[y * width + x] != 0 && near(d * d + g * g) {
                found += 1;
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(width: u32, height: u32, rgb: [u8; 3]) -> Rgb {
        Rgb::of(width, height, rgb.repeat((width * height) as usize))
    }

    #[test]
    fn focus_boxes_at_any_reach_and_any_frame_are_refused_or_counted_without_overflow() {
        let far = [
            [-1e300, -1e300, 1e300, 1e300],
            [f64::NAN, 0.0, f64::INFINITY, 1.0],
        ];
        // a box past the reach of checked settings is cut to the frame, so it covers the frame once
        assert!(focus_checked(&far, [100, 100]).is_ok());
        assert!(focus_checked(&[[-1e300, -1e300, 1e300, 1e300]; 5], [100, 100]).is_err());
        // a frame past the size bounds, which `mapped` may be given, is counted without overflow
        assert!(focus_checked(&far, [u32::MAX, u32::MAX]).is_ok());
        assert!(focus_checked(&[[-1e300, -1e300, 1e300, 1e300]; 5], [u32::MAX, u32::MAX]).is_err());
        assert!(focus_checked(&[], [0, 1]).is_ok());
    }

    #[test]
    fn the_same_picture_differs_nowhere_and_black_from_white_everywhere() {
        let white = flat(3, 2, [255, 255, 255]);
        let same = difference(&white, &white);
        assert_eq!((same.width, same.height), (3, 2));
        assert_eq!(same.data, [0; 6]);
        assert_eq!(difference(&flat(3, 2, [0, 0, 0]), &white).data, [255; 6]);
    }

    #[test]
    fn a_difference_is_its_distance_in_lab_on_a_fixed_scale() {
        // black against greys whose L* is 9.8, 16.1, 25.3, 49.6 and 50.03: 255 × L / 50 (49.81, 82.18, 129.12,
        // 253.15), rounded to nearest, and white from half of black to white on, as an independent CIE formula
        // in Python gives them
        let black = flat(1, 1, [0, 0, 0]);
        let against = |v: u8| difference(&black, &flat(1, 1, [v, v, v])).data[0];
        assert_eq!([27, 40, 60, 118, 119].map(against), [50, 82, 129, 253, 255]);
        // it is a distance: the same either way round
        let grey = flat(1, 1, [60, 60, 60]);
        assert_eq!(difference(&grey, &black).data[0], 129);
    }

    /// A pseudo-random byte stream, the same on every run.
    fn noise(seed: u32, n: usize) -> Vec<u8> {
        let mut state = seed;
        (0..n)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state >> 24) as u8
            })
            .collect()
    }

    #[test]
    fn the_weights_are_the_gaussian_rounded() {
        for (i, &g) in WEIGHTS.iter().enumerate() {
            let x = i as f64 - 5.0;
            assert_eq!(
                g as f64,
                (1024.0 * libm::exp(-x * x / 4.5)).round(),
                "at {x}"
            );
        }
    }

    #[test]
    fn a_picture_scored_against_itself_scores_nothing() {
        let picture = Rgb::of(23, 17, noise(7, 23 * 17 * 3));
        let scores = scored(&picture, &picture, &[[2.0, 3.0, 9.0, 12.0]]);
        assert_eq!(
            scores,
            Scores {
                colour: 0.0,
                structure: 0.0,
                accents: 0.0,
                focus: Some(Focus {
                    colour: 0.0,
                    structure: 0.0
                }),
                line: None,
            }
        );
        let mask = Grey::of(23, 17, noise(8, 23 * 17).iter().map(|v| v & 1).collect());
        assert_eq!(
            line(&mask, &mask),
            Line {
                kept: 1.0,
                stray: 0.0
            }
        );
    }

    #[test]
    fn black_against_white_differs_by_the_whole_of_l() {
        // white is L 100 and a, b 0, so each pixel's square is 1 over three channels: to a few millionths, as the
        // sRGB matrix's middle row sums to 1.0000001
        let (black, white) = (flat(4, 3, [0, 0, 0]), flat(4, 3, [255, 255, 255]));
        let colour = colour(&black, &white, Region::whole(4, 3), &linear_table());
        assert!((colour - 100.0 / 3f64.sqrt()).abs() < 1e-5, "{colour}");
    }

    #[test]
    fn flat_greys_have_ssim_of_their_means_alone() {
        // σ is 0, so SSIM is (2μxμy + C1)/(μx² + μy² + C1), C1 (0.01 · 255)²
        let (a, b) = (flat(6, 5, [100, 100, 100]), flat(6, 5, [110, 110, 110]));
        let c1 = 6.5025;
        let ssim = (2.0 * 100.0 * 110.0 + c1) / (100.0 * 100.0 + 110.0 * 110.0 + c1);
        let found = dissimilarity(&a, &b, Region::whole(6, 5));
        assert!((found - (1.0 - ssim) / 2.0).abs() < 1e-15, "{found}");
    }

    #[test]
    fn the_accents_are_a_hundredth_rounded_to_even() {
        let counts: Vec<u64> = [1, 49, 50, 100, 149, 150, 250, 350, 10_000]
            .map(accented)
            .to_vec();
        assert_eq!(counts, [1, 1, 1, 1, 1, 2, 2, 4, 100]);
    }

    #[test]
    fn the_accent_is_the_earliest_of_the_most_saturated() {
        // a 3 × 3 red block in grey: the median keeps its middle and the middles of its sides, all equally red,
        // and the first of them in reading order is (5, 4)
        let mut picture = flat(10, 10, [128, 128, 128]);
        for y in 4..7 {
            for x in 4..7 {
                let k = 3 * (y * 10 + x);
                picture.data[k..k + 3].copy_from_slice(&[220, 30, 30]);
            }
        }
        let mask = most_saturated(&picture, &linear_table());
        let set: Vec<usize> = (0..100).filter(|&k| mask.data[k] == 1).collect();
        assert_eq!(set, [45]);
        // its accents score is that one pixel's colour
        let mut drawn = picture.clone();
        drawn.data[3 * 45..3 * 45 + 3].copy_from_slice(&[128, 128, 128]);
        let one = Rgb::of(1, 1, vec![220, 30, 30]);
        let grey = Rgb::of(1, 1, vec![128, 128, 128]);
        let linear = linear_table();
        assert_eq!(
            accents(&picture, &drawn, &linear),
            colour(&one, &grey, Region::whole(1, 1), &linear)
        );
    }

    #[test]
    fn focus_boxes_are_rounded_cut_and_weighted_by_area() {
        // [0.5, 0, 2.5, 2] rounds halves to even: x from 0, 2 wide; the second box runs off the picture's right
        let picture = flat(8, 4, [10, 20, 30]);
        let regions = focused(&picture, &[[0.5, 0.0, 2.5, 2.0], [6.0, 1.0, 12.0, 3.0]]).unwrap();
        assert_eq!(
            regions,
            [
                Region {
                    x: 0,
                    y: 0,
                    width: 2,
                    height: 2
                },
                Region {
                    x: 6,
                    y: 1,
                    width: 2,
                    height: 2
                }
            ]
        );
        assert_eq!(focused(&picture, &[[9.0, 0.0, 12.0, 2.0]]), None);
        // a box less than a pixel across is a pixel
        assert_eq!(
            super::regions(&[[3.0, 3.0, 3.2, 3.2]], [8, 8]),
            Some(vec![Region {
                x: 3,
                y: 3,
                width: 1,
                height: 1
            }])
        );
        // the boxes may cover the frame four times in all, overlaps counted each time, and no more, each box
        // and the frame with 5 more every way: (8 + 10) · (4 + 10) = 252
        let whole = [0.0, 0.0, 8.0, 4.0];
        assert_eq!(focus_checked(&[whole; 4], [8, 4]), Ok(()));
        assert_eq!(
            focus_checked(&[whole, whole, whole, whole, [0.0, 0.0, 1.0, 1.0]], [8, 4]),
            Err(Error::Settings(
                "curves.focus.boxes cover 1129 pixels in all, each with 5 more every way for SSIM's windows, \
                 more than 4 times the frame's 252 counted the same way: each box is scored on its own"
                    .into()
            ))
        );
        // a box a pixel wide counts 11 · 14 = 154, so six pass and seven don't, though they cover 28 of 32
        let thin = [0.0, 0.0, 1.0, 4.0];
        assert_eq!(focus_checked(&[thin; 6], [8, 4]), Ok(()));
        assert!(focus_checked(&[thin; 7], [8, 4]).is_err());
        // one box the same, the other wholly different: the colour is the different one's, weighted by its share
        let mut drawn = picture.clone();
        for y in 2..4 {
            for x in 4..8 {
                let k = 3 * (y * 8 + x);
                drawn.data[k..k + 3].copy_from_slice(&[200, 200, 200]);
            }
        }
        let boxes = [[0.0, 0.0, 2.0, 2.0], [4.0, 2.0, 8.0, 4.0]];
        let focus = scored(&picture, &drawn, &boxes).focus.unwrap();
        let linear = linear_table();
        let whole = colour(
            &flat(1, 1, [10, 20, 30]),
            &flat(1, 1, [200, 200, 200]),
            Region::whole(1, 1),
            &linear,
        );
        assert!((focus.colour - (8.0 * whole * whole / 12.0).sqrt()).abs() < 1e-12);
        let structure = dissimilarity(
            &picture,
            &drawn,
            Region {
                x: 4,
                y: 2,
                width: 4,
                height: 2,
            },
        );
        assert!((focus.structure - 8.0 * structure / 12.0).abs() < 1e-15);
    }

    fn row_mask(width: u32, height: u32, rows: &[u32], columns: &[u32]) -> Grey {
        let mut data = vec![0u8; (width * height) as usize];
        for y in 0..height {
            for x in 0..width {
                if rows.contains(&y) && columns.contains(&x) {
                    data[(y * width + x) as usize] = 1;
                }
            }
        }
        Grey::of(width, height, data)
    }

    #[test]
    fn a_line_is_kept_within_its_reach_and_stray_beyond_it() {
        let all: Vec<u32> = (0..10).collect();
        let at = |rows: &[u32]| row_mask(10, 10, rows, &all);
        // 10 wide: r is 1, so a line a row off is kept and two rows off is lost
        let kept = |a: &Grey, b: &Grey| line(a, b);
        assert_eq!(
            kept(&at(&[2]), &at(&[3])),
            Line {
                kept: 1.0,
                stray: 0.0
            }
        );
        assert_eq!(
            kept(&at(&[2]), &at(&[4])),
            Line {
                kept: 0.0,
                stray: 1.0
            }
        );
        // a trace's line five rows deep about the original's one row: three rows near it, two stray
        assert_eq!(
            kept(&at(&[2]), &at(&[0, 1, 2, 3, 4])),
            Line {
                kept: 1.0,
                stray: 0.4
            }
        );
        // half the trace's line where the original's is
        assert_eq!(
            kept(&at(&[2]), &at(&[2, 7])),
            Line {
                kept: 1.0,
                stray: 0.5
            }
        );
        // none in the original: all of it kept; none in the trace: none of it stray
        assert_eq!(
            kept(&at(&[]), &at(&[5])),
            Line {
                kept: 1.0,
                stray: 1.0
            }
        );
        assert_eq!(
            kept(&at(&[5]), &at(&[])),
            Line {
                kept: 0.0,
                stray: 0.0
            }
        );
        // a pixel off diagonally is √2 away, beyond r = 1
        let (a, b) = (row_mask(10, 10, &[3], &[3]), row_mask(10, 10, &[4], &[4]));
        assert_eq!(kept(&a, &b).kept, 0.0);
        // 2000 wide: r is 3, so 3 pixels off is near and (3, 1) is not
        let (a, b) = (
            row_mask(2000, 9, &[1], &[100]),
            row_mask(2000, 9, &[4], &[100]),
        );
        assert_eq!(kept(&a, &b).kept, 1.0);
        let b = row_mask(2000, 9, &[4], &[101]);
        assert_eq!(kept(&a, &b).kept, 0.0);
    }

    #[test]
    fn the_reach_is_rounded_to_hundredths_as_python_formats_it() {
        // f"{max(1.0, 1.5 * w / 1000):.2f}" in Python: 1.125 is exact and its half goes to even; 1.995 is
        // just above its half as an f64, 1.1325 just below
        for (width, hundredths) in [
            (1, 100),
            (666, 100),
            (667, 100),
            (750, 112),
            (755, 113),
            (943, 141),
            (1330, 200),
            (1331, 200),
            (2000, 300),
            (16384, 2458),
        ] {
            assert_eq!(reach_hundredths(width), hundredths, "{width}");
        }
        // 1331 wide: r is 2.00, not 1.9965, so a line two rows off is kept
        let all: Vec<u32> = (0..1331).collect();
        let (a, b) = (row_mask(1331, 9, &[2], &all), row_mask(1331, 9, &[4], &all));
        assert_eq!(line(&a, &b).kept, 1.0);
    }

    #[test]
    fn the_ink_grid_is_scored_over_its_boxes_scaled_from_the_frame() {
        // a grid 4 × 2 for a frame 8 × 8: the box [4, 0, 8, 8] is the grid's right half
        let picture = flat(4, 2, [10, 20, 30]);
        let mut mapped = picture.clone();
        for y in 0..2 {
            mapped.data[3 * y * 4..3 * y * 4 + 3].copy_from_slice(&[200, 200, 200]);
        }
        let scores = super::mapped(&picture, &mapped, &[[4.0, 0.0, 8.0, 8.0]], [8, 8]);
        assert!(scores.colour > 0.0);
        assert_eq!(scores.focus, Some(MappedFocus { colour: 0.0 }));
        // the differing column is half of the left box, and a quarter of the grid
        let left = super::mapped(&picture, &mapped, &[[0.0, 0.0, 4.0, 8.0]], [8, 8]);
        let whole = left.focus.unwrap().colour;
        assert!((whole * whole / 2.0 - scores.colour * scores.colour).abs() < 1e-9);
    }

    #[test]
    fn the_distance_transform_agrees_with_every_distance_measured() {
        for (seed, (width, height), reach, r2) in [
            (1, (17, 13), 2, 1),
            (2, (40, 31), 4, 9),
            (3, (31, 40), 6, 25),
            (4, (64, 5), 3, 4),
            (5, (1, 30), 4, 10),
            (6, (30, 1), 4, 10),
        ] {
            let sparse = |s: u32| {
                let data = noise(s, width * height)
                    .iter()
                    .map(|&v| u8::from(v < 24))
                    .collect();
                Grey::of(width as u32, height as u32, data)
            };
            let (of, to) = (sparse(seed), sparse(seed + 100));
            let near = |d2: u64| d2 <= r2;
            let mut expected = 0;
            for y in 0..height {
                for x in 0..width {
                    if of.data[y * width + x] == 0 {
                        continue;
                    }
                    let close = (0..height).any(|yy| {
                        (0..width).any(|xx| {
                            let (dx, dy) = (x.abs_diff(xx) as u64, y.abs_diff(yy) as u64);
                            to.data[yy * width + xx] != 0 && near(dx * dx + dy * dy)
                        })
                    });
                    expected += u64::from(close);
                }
            }
            assert_eq!(within(&of, &to, reach, near), expected, "seed {seed}");
        }
    }
}
