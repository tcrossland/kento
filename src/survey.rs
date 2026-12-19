//! A first palette for an artwork (`kento survey`): a picture's colours reduced to at most N by Wu's
//! variance-minimising quantiser, each counted pixel then given to its nearest, lightest first. Wu's quantiser
//! works in floats; here every moment is an integer and every comparison is made exactly by cross-multiplying,
//! so the same picture gives the same colours on every platform. Its histogram is finer than Wu's, six bits a
//! channel rather than five, so a grey picture can give 64 colours rather than 32.
//!
//! Xiaolin Wu, "Efficient Statistical Computations for Optimal Color Quantization", Graphics Gems II (1991).

use serde::Serialize;

use crate::raster::Rgb;
use crate::score::Region;

/// The most colours a survey may ask for.
pub const MOST_COLOURS: u32 = 256;

/// A survey: how many pixels were counted, and the colours they were given to, lightest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Survey {
    /// The pixels counted.
    pub pixels: u64,
    /// The colours, lightest first.
    pub colours: Vec<Counted>,
}

/// A colour of a survey, `#RRGGBB`, and the counted pixels nearest it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Counted {
    /// The colour, `#RRGGBB`.
    pub colour: String,
    /// The counted pixels nearest it.
    pub pixels: u64,
}

/// The bits of a channel a cell of the histogram holds the pixels alike in.
const BITS: u32 = 6;

/// The cells a side of the histogram: 64 for the top six bits of a channel, and a 0 before them that the
/// cumulative moments start from. 65^3 cells of moments are 11 MB.
const SIDE: usize = (1 << BITS) + 1;

/// The colours of `picture` where `counted` is set (every pixel without it), reduced to at most `colours`. The
/// picture has at most `settings::MOST_SIZE_PIXELS` pixels, which every bound below is worked from.
pub(crate) fn surveyed(picture: &Rgb, counted: Option<&[bool]>, colours: u32) -> Survey {
    assert!((1..=MOST_COLOURS).contains(&colours), "validated colours");
    // how many of each colour were counted: 2^24 counts, so each colour present is worked on once
    let mut tally = vec![0u32; 1 << 24];
    let mut pixels = 0u64;
    for (k, rgb) in picture.data.as_chunks::<3>().0.iter().enumerate() {
        if counted.is_none_or(|c| c[k]) {
            tally[key(*rgb)] += 1;
            pixels += 1;
        }
    }
    let palette = quantised(&tally, colours as usize);
    let mut given = vec![0u64; palette.len()];
    for (k, &n) in tally.iter().enumerate() {
        if n > 0 {
            given[nearest(&palette, colour_of(k))] += u64::from(n);
        }
    }
    let mut found: Vec<([u8; 3], u64)> = palette
        .into_iter()
        .zip(given)
        .filter(|&(_, n)| n > 0)
        .collect();
    // lightest first, by luma in integers, then by the colour's bytes
    found.sort_by_key(|&(c, _)| (std::cmp::Reverse(luma(c)), c));
    Survey {
        pixels,
        colours: found
            .into_iter()
            .map(|([r, g, b], n)| Counted {
                colour: format!("#{r:02X}{g:02X}{b:02X}"),
                pixels: n,
            })
            .collect(),
    }
}

/// The share of the pixels counted under which a colour is a speck, never chosen as an accent or an ink:
/// comic-spec's `LEAST`.
const LEAST: f64 = 0.002;

/// At most `n` of a survey's colours, chosen to keep a picture's accents (`--accents`), as comic-spec's
/// `far_apart` chooses them: the commonest first, then each time the colour whose weight times its squared
/// distance in Oklab from the nearest colour chosen is greatest, the weight being the square root of its share.
/// A graded ground takes few of them, its tones being near each other, and a small saturated shape takes one. A
/// colour under `LEAST` of the pixels counted is left out, unless that leaves none. The earlier colour wins a tie.
/// Lightest first, as the survey is, each with its count of the survey: the pixels it would take from the colours
/// left out aren't counted.
pub(crate) fn accents(found: &Survey, n: usize) -> Survey {
    let mut pool: Vec<&Counted> = found
        .colours
        .iter()
        .filter(|c| share(found, c) >= LEAST)
        .collect();
    if pool.is_empty() {
        pool = found.colours.iter().collect();
    }
    // the commonest, the earlier of equals: a share's order is its count's
    let mut commonest = None::<usize>;
    for (i, c) in pool.iter().enumerate() {
        if commonest.is_none_or(|k| c.pixels > pool[k].pixels) {
            commonest = Some(i);
        }
    }
    let picks = chosen(found, &pool, &[], commonest, n);
    Survey {
        pixels: found.pixels,
        colours: (0..pool.len())
            .filter(|i| picks.contains(i))
            .map(|i| pool[i].clone())
            .collect(),
    }
}

/// At most `n` more colours of a survey to add to `inks` (`--more`), as comic-spec's `further` chooses them: each
/// time the colour whose weight times its squared distance in Oklab from the nearest ink or colour chosen is
/// greatest, as `accents` weighs them. A colour under `LEAST` of the pixels counted, or one of the inks, is left
/// out. In the order chosen, each with its count of the survey.
pub(crate) fn more(found: &Survey, inks: &[[u8; 3]], n: usize) -> Survey {
    let pool: Vec<&Counted> = found
        .colours
        .iter()
        .filter(|c| share(found, c) >= LEAST && !inks.contains(&bytes_of(&c.colour)))
        .collect();
    let picks = chosen(found, &pool, inks, None, n);
    Survey {
        pixels: found.pixels,
        colours: picks.into_iter().map(|i| pool[i].clone()).collect(),
    }
}

/// The share of the survey's pixels a colour has, as comic-spec divides it: by the count, or by 1 if none.
fn share(found: &Survey, c: &Counted) -> f64 {
    c.pixels as f64 / found.pixels.max(1) as f64
}

/// The indices into `pool` of at most `n` colours, in the order chosen: `first` if given, then each time the
/// colour not yet chosen whose `sqrt(share) × d²` is greatest, `d²` its squared distance in Oklab from the
/// nearest of `inks` and the colours chosen, or 1 while there are none. The earlier colour wins a tie. Every
/// float is IEEE 754's basic arithmetic, `sqrt` or `libm`, and is only compared.
fn chosen(
    found: &Survey,
    pool: &[&Counted],
    inks: &[[u8; 3]],
    first: Option<usize>,
    n: usize,
) -> Vec<usize> {
    let linear = crate::blocks::linear_table();
    let lab = |c: [u8; 3]| crate::blocks::in_oklab(c, &linear);
    let at: Vec<[f64; 3]> = pool.iter().map(|c| lab(bytes_of(&c.colour))).collect();
    let weight: Vec<f64> = pool.iter().map(|c| share(found, c).sqrt()).collect();
    // each colour's squared distance from the nearest ink or colour chosen so far: the least of them, whatever
    // order they were chosen in
    let mut near = vec![f64::INFINITY; pool.len()];
    let nearer = |near: &mut [f64], from: [f64; 3]| {
        for (d, &a) in near.iter_mut().zip(&at) {
            let e = squared(a, from);
            if e < *d {
                *d = e;
            }
        }
    };
    for &ink in inks {
        nearer(&mut near, lab(ink));
    }
    let mut picks: Vec<usize> = Vec::new();
    let most = n.min(pool.len());
    if let Some(i) = first.filter(|_| most > 0) {
        picks.push(i);
        nearer(&mut near, at[i]);
    }
    while picks.len() < most {
        let any = !inks.is_empty() || !picks.is_empty();
        let mut best = None::<(usize, f64)>;
        for i in (0..pool.len()).filter(|i| !picks.contains(i)) {
            let score = weight[i] * if any { near[i] } else { 1.0 };
            if best.is_none_or(|(_, b)| score > b) {
                best = Some((i, score));
            }
        }
        let (i, _) = best.expect("fewer chosen than the pool holds");
        picks.push(i);
        nearer(&mut near, at[i]);
    }
    picks
}

/// The squared distance between two colours in Oklab, its channels summed in order.
fn squared(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = |i: usize| (a[i] - b[i]) * (a[i] - b[i]);
    d(0) + d(1) + d(2)
}

/// A survey's colour as its bytes: kento writes each as `#RRGGBB`.
fn bytes_of(colour: &str) -> [u8; 3] {
    let v = u32::from_str_radix(&colour[1..], 16).expect("a survey's colour is #RRGGBB");
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

/// A mask of the pixels of a picture `width` × `height` in any of `regions`, each set once however many hold it.
pub(crate) fn within(regions: &[Region], width: u32, height: u32) -> Vec<bool> {
    let mut mask = vec![false; width as usize * height as usize];
    for r in regions {
        for y in r.y..r.y + r.height {
            let start = y as usize * width as usize + r.x as usize;
            mask[start..start + r.width as usize].fill(true);
        }
    }
    mask
}

fn key([r, g, b]: [u8; 3]) -> usize {
    (usize::from(r) << 16) | (usize::from(g) << 8) | usize::from(b)
}

fn colour_of(k: usize) -> [u8; 3] {
    [(k >> 16) as u8, (k >> 8) as u8, k as u8]
}

/// Rec. 709's luma times 10,000, as comic-spec orders a survey.
fn luma([r, g, b]: [u8; 3]) -> u32 {
    2126 * u32::from(r) + 7152 * u32::from(g) + 722 * u32::from(b)
}

/// The index of the colour of `palette` nearest `c` by squared distance in sRGB, the first among equals.
fn nearest(palette: &[[u8; 3]], c: [u8; 3]) -> usize {
    let distance = |p: &[u8; 3]| -> u32 {
        (0..3)
            .map(|i| {
                let d = u32::from(p[i].abs_diff(c[i]));
                d * d
            })
            .sum()
    };
    let mut best = (0, u32::MAX);
    for (i, p) in palette.iter().enumerate() {
        let d = distance(p);
        if d < best.1 {
            best = (i, d);
        }
    }
    best.0
}

/// The moments of a set of pixels: how many, the sums of their channels, and the sum of their squares, all
/// three channels together. At 10^8 pixels the largest, `m2`, is under 2 · 10^13.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Moments {
    w: i64,
    r: i64,
    g: i64,
    b: i64,
    m2: i64,
}

impl Moments {
    fn plus(self, o: Moments) -> Moments {
        Moments {
            w: self.w + o.w,
            r: self.r + o.r,
            g: self.g + o.g,
            b: self.b + o.b,
            m2: self.m2 + o.m2,
        }
    }

    fn minus(self, o: Moments) -> Moments {
        Moments {
            w: self.w - o.w,
            r: self.r - o.r,
            g: self.g - o.g,
            b: self.b - o.b,
            m2: self.m2 - o.m2,
        }
    }

    /// The sum of the channels' sums squared, at most 3 · (255 · 10^8)^2, under 2 · 10^21.
    fn squares(self) -> u128 {
        [self.r, self.g, self.b]
            .into_iter()
            .map(|s| {
                let s = s.unsigned_abs() as u128;
                s * s
            })
            .sum()
    }

    /// The set's variance, the sum of its squared distances from its mean, as a fraction `(m2·w − Σs²) / w`.
    /// None has 0.
    fn variance(self) -> Fraction {
        if self.w == 0 {
            return Fraction::ZERO;
        }
        let w = self.w as u128;
        Fraction {
            over: self.m2 as u128 * w - self.squares(),
            under: w as u64,
        }
    }
}

/// A fraction `over / under` of non-negative integers, compared exactly: `under` is at most 2.5 · 10^15, and
/// `over` under 10^30, so a cross product takes `wide`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fraction {
    over: u128,
    under: u64,
}

impl Fraction {
    const ZERO: Fraction = Fraction { over: 0, under: 1 };

    /// Whether `self` is greater than `other`.
    fn exceeds(self, other: Fraction) -> bool {
        wide(self.over, other.under) > wide(other.over, self.under)
    }
}

/// `a × b` exactly, as its bits above the lowest 64 and those 64: a `u128` times a `u64` is under 2^192.
fn wide(a: u128, b: u64) -> (u128, u64) {
    let (high, low) = (a >> 64, a as u64 as u128);
    let b = u128::from(b);
    let below = low * b;
    ((high * b) + (below >> 64), below as u64)
}

/// A box of Wu's histogram: the cells above `lo` and up to `hi` on each axis, red, green and blue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cube {
    lo: [usize; 3],
    hi: [usize; 3],
}

impl Cube {
    fn cells(self) -> usize {
        (0..3).map(|i| self.hi[i] - self.lo[i]).product()
    }
}

/// The cumulative moments of Wu's histogram: at `[r][g][b]`, the moments of every pixel whose cells are at most
/// those.
struct Cumulative(Vec<Moments>);

impl Cumulative {
    fn at(&self, r: usize, g: usize, b: usize) -> Moments {
        self.0[(r * SIDE + g) * SIDE + b]
    }

    /// The moments of the pixels in `cube`.
    fn of(&self, c: Cube) -> Moments {
        let ([r0, g0, b0], [r1, g1, b1]) = (c.lo, c.hi);
        self.at(r1, g1, b1)
            .minus(self.at(r1, g1, b0))
            .minus(self.at(r1, g0, b1))
            .plus(self.at(r1, g0, b0))
            .minus(self.at(r0, g1, b1))
            .plus(self.at(r0, g1, b0))
            .plus(self.at(r0, g0, b1))
            .minus(self.at(r0, g0, b0))
    }
}

/// Wu's histogram of the colours `tally` counts, made cumulative.
fn histogram(tally: &[u32]) -> Cumulative {
    let mut cells = vec![Moments::default(); SIDE * SIDE * SIDE];
    for (k, &n) in tally.iter().enumerate() {
        if n > 0 {
            let [r, g, b] = colour_of(k);
            let at = |v: u8| usize::from(v >> (8 - BITS)) + 1;
            let cell = &mut cells[(at(r) * SIDE + at(g)) * SIDE + at(b)];
            let (n, [r, g, b]) = (i64::from(n), [r, g, b].map(i64::from));
            *cell = cell.plus(Moments {
                w: n,
                r: n * r,
                g: n * g,
                b: n * b,
                m2: n * (r * r + g * g + b * b),
            });
        }
    }
    // a running sum along each axis in turn; integers, so the order of the sums doesn't matter
    for stride in [SIDE * SIDE, SIDE, 1] {
        for k in 0..cells.len() {
            if (k / stride) % SIDE > 0 {
                cells[k] = cells[k].plus(cells[k - stride]);
            }
        }
    }
    Cumulative(cells)
}

/// The colours, at most `most`, that Wu's quantiser makes of the colours `tally` counts: each box's mean,
/// rounded halves up. The boxes are cut in Wu's order: the one of greatest variance next, the earlier first
/// among equals, until there are `most` or none can be cut.
fn quantised(tally: &[u32], most: usize) -> Vec<[u8; 3]> {
    let moments = histogram(tally);
    let mut cubes = vec![Cube {
        lo: [0; 3],
        hi: [SIDE - 1; 3],
    }];
    let mut variances = vec![Fraction::ZERO];
    let mut next = 0;
    while cubes.len() < most {
        match cut(&moments, cubes[next]) {
            Some((kept, other)) => {
                cubes[next] = kept;
                cubes.push(other);
                variances[next] = spread(&moments, kept);
                variances.push(spread(&moments, other));
            }
            None => variances[next] = Fraction::ZERO,
        }
        next = 0;
        for k in 1..cubes.len() {
            if variances[k].exceeds(variances[next]) {
                next = k;
            }
        }
        if !variances[next].exceeds(Fraction::ZERO) {
            break;
        }
    }
    cubes
        .into_iter()
        .map(|c| moments.of(c))
        .filter(|m| m.w > 0)
        .map(|m| [m.r, m.g, m.b].map(|s| ((2 * s + m.w) / (2 * m.w)) as u8))
        .collect()
}

/// A box's variance, or 0 for a box of one cell, which can't be cut.
fn spread(moments: &Cumulative, cube: Cube) -> Fraction {
    if cube.cells() > 1 {
        moments.of(cube).variance()
    } else {
        Fraction::ZERO
    }
}

/// `cube` cut in two where the two halves' variances add to the least, or none if no cut leaves pixels on both
/// sides. Along each axis the earlier cut wins a tie; between axes red wins one, then green.
fn cut(moments: &Cumulative, cube: Cube) -> Option<(Cube, Cube)> {
    let whole = moments.of(cube);
    let best: [(Fraction, Option<usize>); 3] =
        [0, 1, 2].map(|axis| maximised(moments, cube, axis, whole));
    let [(r, cut_r), (g, _), (b, _)] = best;
    let axis = if !g.exceeds(r) && !b.exceeds(r) {
        cut_r?;
        0
    } else if !b.exceeds(g) {
        1
    } else {
        2
    };
    let at = best[axis].1.expect("an axis with a score over 0 has a cut");
    let (mut kept, mut other) = (cube, cube);
    kept.hi[axis] = at;
    other.lo[axis] = at;
    Some((kept, other))
}

/// Along `axis`, the cut of `cube` whose halves score most, `|Σ half|² / w_half + |Σ rest|² / w_rest` (the more,
/// the less the variance left), and that score; the earlier cut wins a tie, and a cut with no pixels on a side
/// is passed over.
fn maximised(
    moments: &Cumulative,
    cube: Cube,
    axis: usize,
    whole: Moments,
) -> (Fraction, Option<usize>) {
    let mut best = (Fraction::ZERO, None);
    for at in cube.lo[axis] + 1..cube.hi[axis] {
        let mut lower = cube;
        lower.hi[axis] = at;
        let half = moments.of(lower);
        let rest = whole.minus(half);
        if half.w == 0 || rest.w == 0 {
            continue;
        }
        // A/B + C/D as (A·D + C·B) / (B·D): B + D is at most 10^8, so B·D is at most 2.5 · 10^15
        let (b, d) = (half.w as u64, rest.w as u64);
        let score = Fraction {
            over: half.squares() * u128::from(d) + rest.squares() * u128::from(b),
            under: b * d,
        };
        if score.exceeds(best.0) {
            best = (score, Some(at));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(colours: &[([u8; 3], usize)]) -> Rgb {
        let data: Vec<u8> = colours
            .iter()
            .flat_map(|&(c, n)| std::iter::repeat_n(c, n).flatten())
            .collect();
        Rgb::new((data.len() / 3) as u32, 1, data)
    }

    fn survey(colours: &[(&str, u64)], pixels: u64) -> Survey {
        Survey {
            pixels,
            colours: colours
                .iter()
                .map(|&(c, n)| Counted {
                    colour: c.into(),
                    pixels: n,
                })
                .collect(),
        }
    }

    /// A graded ground of five dull tones, as comic-spec's tests of `far_apart` have it, in thousandths.
    const GROUND: [(&str, u64); 5] = [
        ("#F0E8D8", 300),
        ("#E0D8C8", 250),
        ("#D0C8B8", 200),
        ("#C0B8A8", 150),
        ("#B0A898", 90),
    ];

    #[test]
    fn accents_keep_a_small_red_a_graded_ground_would_take() {
        // comic-spec's `test_inks_far_apart_keep_an_accent_a_graded_ground_would_take`, its shares as counts
        let mut colours = vec![GROUND[0], GROUND[1], ("#C02020", 8)];
        colours.extend(&GROUND[2..]);
        colours.push(("#101010", 1));
        let found = survey(&colours, 1000);
        // the commonest, the red disc though it is under a hundredth of the picture, and the ground's other end,
        // lightest first with their counts
        assert_eq!(
            accents(&found, 3),
            survey(&[("#F0E8D8", 300), ("#C02020", 8), ("#B0A898", 90)], 1000)
        );
        // a speck is no accent, however many are asked for
        let all = survey(&colours[..colours.len() - 1], 1000);
        assert_eq!(accents(&found, 7), all);
        assert_eq!(accents(&found, 64), all);
        assert_eq!(accents(&found, 1), survey(&[("#F0E8D8", 300)], 1000));
    }

    #[test]
    fn accents_of_few_colours_or_none() {
        assert_eq!(accents(&survey(&[], 0), 4), survey(&[], 0));
        // nothing but specks: all are kept
        let specks = survey(&[("#FFFFFF", 1), ("#000000", 1)], 1000);
        assert_eq!(accents(&specks, 4), specks);
        let level = survey(&[("#808080", 2), ("#C02020", 1), ("#2020C0", 1)], 4);
        assert_eq!(accents(&level, 1), survey(&[("#808080", 2)], 4));
        // the earlier wins a tie
        let tied = survey(&[("#404040", 1), ("#C0C0C0", 1)], 2);
        assert_eq!(accents(&tied, 1), survey(&[("#404040", 1)], 2));
    }

    #[test]
    fn more_inks_are_the_colours_furthest_from_those_had() {
        // comic-spec's `test_the_colours_added_are_the_ones_furthest_from_those_had`, its shares as counts
        let pool = survey(
            &[
                ("#F0E8D0", 500),
                ("#EEE6CE", 200),
                ("#D0402F", 200),
                ("#2F5F9F", 99),
                ("#00FF00", 1),
            ],
            1000,
        );
        let cream = [0xF0, 0xE8, 0xD0];
        // the near cream last of all, in the order chosen
        assert_eq!(
            more(&pool, &[cream], 2),
            survey(&[("#2F5F9F", 99), ("#D0402F", 200)], 1000)
        );
        // a speck is no ink
        assert_eq!(
            more(&pool, &[cream], 9),
            survey(&[("#2F5F9F", 99), ("#D0402F", 200), ("#EEE6CE", 200)], 1000)
        );
        // one it has is not offered
        assert_eq!(
            more(&pool, &[cream, [0xD0, 0x40, 0x2F]], 1),
            survey(&[("#2F5F9F", 99)], 1000)
        );
        // with no inks the first is the commonest
        assert_eq!(more(&pool, &[], 1), survey(&[("#F0E8D0", 500)], 1000));
        assert_eq!(more(&survey(&[], 0), &[cream], 3), survey(&[], 0));
    }

    #[test]
    fn flat_colours_in_their_own_cells_come_back_exactly() {
        let given = [
            ([240, 236, 228], 50),
            ([20, 22, 30], 30),
            ([200, 40, 40], 7),
            ([40, 90, 200], 9),
            ([250, 210, 60], 4),
        ];
        let found = surveyed(&picture(&given), None, 5);
        assert_eq!(
            found,
            survey(
                &[
                    ("#F0ECE4", 50),
                    ("#FAD23C", 4),
                    ("#285AC8", 9),
                    ("#C82828", 7),
                    ("#14161E", 30)
                ],
                100
            )
        );
        // asking for more gives no more, and asking for as many again gives the same
        assert_eq!(surveyed(&picture(&given), None, 256), found);
    }

    #[test]
    fn one_colour_gives_one_and_two_in_a_cell_their_mean() {
        let one = surveyed(&picture(&[([7, 8, 9], 12)]), None, 8);
        assert_eq!(one, survey(&[("#070809", 12)], 12));
        // 200 and 203 share a cell on every channel: one box, its mean (3·200 + 203)/4 = 200.75, rounded to 201
        let two = surveyed(&picture(&[([200; 3], 3), ([203; 3], 1)]), None, 8);
        assert_eq!(two, survey(&[("#C9C9C9", 4)], 4));
        // a mean of exactly a half is rounded up: (200 + 201)/2
        let half = surveyed(&picture(&[([200; 3], 1), ([201; 3], 1)]), None, 8);
        assert_eq!(half, survey(&[("#C9C9C9", 2)], 2));
    }

    #[test]
    fn a_grey_picture_gives_as_many_greys_as_its_cells() {
        // a grey of every fourth level, 64 cells on the diagonal: each comes back
        let given: Vec<([u8; 3], usize)> = (0..64).map(|i| ([4 * i as u8 + 1; 3], 1)).collect();
        let found = surveyed(&picture(&given), None, 256);
        assert_eq!(found.colours.len(), 64);
        assert_eq!(found.colours[0].colour, "#FDFDFD");
        // two levels in one cell are one colour
        let close: Vec<([u8; 3], usize)> = (0..128).map(|i| ([2 * i as u8; 3], 1)).collect();
        assert_eq!(surveyed(&picture(&close), None, 256).colours.len(), 64);
    }

    #[test]
    fn the_colours_are_cut_where_the_variance_left_is_least() {
        // three greys on one axis: one box cut once leaves the two far apart separate and the near pair together
        let given = [([0; 3], 10), ([100; 3], 10), ([120; 3], 10)];
        let found = surveyed(&picture(&given), None, 2);
        assert_eq!(found, survey(&[("#6E6E6E", 20), ("#000000", 10)], 30));
    }

    #[test]
    fn ties_go_to_the_earlier_cut_and_the_earlier_axis() {
        // black and white differ on every axis by the same, so every axis scores the same: red is cut, at its
        // earliest best, and either way the two come back
        let given = [([0; 3], 5), ([255; 3], 5)];
        let moments = histogram(&tally_of(&picture(&given)));
        let whole = Cube {
            lo: [0; 3],
            hi: [SIDE - 1; 3],
        };
        let (kept, other) = cut(&moments, whole).unwrap();
        // every cut from 1 to 63 leaves black below and white above, all scoring the same: the first is kept
        assert_eq!(kept.hi, [1, 64, 64]);
        assert_eq!(other.lo, [1, 0, 0]);
        // green alone differs: green is cut
        let greens = [([10, 0, 10], 5), ([10, 255, 10], 5)];
        let moments = histogram(&tally_of(&picture(&greens)));
        let (kept, _) = cut(&moments, whole).unwrap();
        assert_eq!(kept.hi, [64, 1, 64]);
        // green and blue differ by the same, red not at all: green is cut
        let both = [([10, 0, 0], 5), ([10, 255, 255], 5)];
        let moments = histogram(&tally_of(&picture(&both)));
        let (kept, _) = cut(&moments, whole).unwrap();
        assert_eq!(kept.hi, [64, 1, 64]);
        // nothing to cut: one colour
        let moments = histogram(&tally_of(&picture(&[([10; 3], 5)])));
        assert_eq!(cut(&moments, whole), None);
    }

    fn tally_of(picture: &Rgb) -> Vec<u32> {
        let mut tally = vec![0u32; 1 << 24];
        for rgb in picture.data.as_chunks::<3>().0 {
            tally[key(*rgb)] += 1;
        }
        tally
    }

    #[test]
    fn the_box_of_most_variance_is_cut_next_the_earlier_among_equals() {
        // two pairs, each pair 40 apart; the pair far from the rest has the more pixels, so its box is cut
        let given = [
            ([0, 0, 0], 4),
            ([40, 0, 0], 4),
            ([200, 200, 200], 1),
            ([240, 200, 200], 1),
        ];
        let found = surveyed(&picture(&given), None, 3);
        assert_eq!(
            found,
            survey(&[("#DCC8C8", 2), ("#280000", 4), ("#000000", 4)], 10)
        );
        // the same pairs, as many pixels each: their variances are equal and the earlier box, the darker, is cut
        let even = [
            ([0, 0, 0], 2),
            ([40, 0, 0], 2),
            ([200, 200, 200], 2),
            ([240, 200, 200], 2),
        ];
        let found = surveyed(&picture(&even), None, 3);
        assert_eq!(
            found,
            survey(&[("#DCC8C8", 4), ("#280000", 2), ("#000000", 2)], 8)
        );
    }

    #[test]
    fn each_pixel_goes_to_its_nearest_colour_the_first_among_equals() {
        assert_eq!(nearest(&[[0; 3], [10; 3]], [4; 3]), 0);
        assert_eq!(nearest(&[[0; 3], [10; 3]], [5; 3]), 0);
        assert_eq!(nearest(&[[10; 3], [0; 3]], [5; 3]), 0);
        assert_eq!(nearest(&[[0; 3], [10; 3]], [6; 3]), 1);
    }

    #[test]
    fn the_lightest_come_first_then_by_their_bytes() {
        // pure green is lighter than pure red, and #1F0300 and #000079 have the same luma, so go by their bytes
        assert_eq!(luma([31, 3, 0]), luma([0, 0, 121]));
        let given = [
            ([255, 0, 0], 1),
            ([31, 3, 0], 1),
            ([0, 255, 0], 1),
            ([0, 0, 121], 1),
        ];
        let found = surveyed(&picture(&given), None, 4);
        assert_eq!(
            found
                .colours
                .iter()
                .map(|c| c.colour.as_str())
                .collect::<Vec<_>>(),
            ["#00FF00", "#FF0000", "#000079", "#1F0300"]
        );
    }

    #[test]
    fn only_the_counted_pixels_are_surveyed() {
        let p = picture(&[([0; 3], 3), ([255; 3], 2)]);
        let found = surveyed(&p, Some(&[false, false, true, true, false]), 4);
        assert_eq!(found, survey(&[("#FFFFFF", 1), ("#000000", 1)], 2));
    }

    #[test]
    fn a_pixel_in_two_boxes_is_counted_once() {
        let r = |x, y, width, height| Region {
            x,
            y,
            width,
            height,
        };
        // two 3 × 2 boxes overlapping in a 2 × 1 strip, and one at the picture's far corner
        let mask = within(&[r(0, 0, 3, 2), r(1, 1, 3, 2), r(4, 3, 1, 1)], 5, 4);
        assert_eq!(mask.iter().filter(|&&m| m).count(), 6 + 6 - 2 + 1);
        assert!(mask[5 + 1] && mask[5 * 2 + 3] && mask[5 * 3 + 4] && !mask[4] && !mask[5 * 3]);
        let p = Rgb::new(5, 4, vec![9; 60]);
        assert_eq!(surveyed(&p, Some(&mask), 4), survey(&[("#090909", 11)], 11));
    }

    #[test]
    fn the_most_pixels_overflow_nothing() {
        // 10^8 pixels, the most a picture has, at the cube's corners and on a million colours spread through it:
        // a test build checks every sum and product for overflow
        const MOST: u32 = 100_000_000;
        let mut tally = vec![0u32; 1 << 24];
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        for _ in 0..1_000_000 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            tally[(seed >> 40) as usize] += 1;
        }
        let corners: Vec<usize> = (0..8)
            .map(|k| key([k & 1, k >> 1 & 1, k >> 2 & 1].map(|on| on as u8 * 255)))
            .collect();
        for (k, &corner) in corners.iter().enumerate() {
            tally[corner] += (MOST - 1_000_000) / 8 + u32::from(k == 0) * ((MOST - 1_000_000) % 8);
        }
        assert_eq!(
            tally.iter().map(|&n| u64::from(n)).sum::<u64>(),
            u64::from(MOST)
        );
        assert_eq!(quantised(&tally, MOST_COLOURS as usize).len(), 256);
        // and two colours of half each come back as they are
        let mut tally = vec![0u32; 1 << 24];
        tally[key([0; 3])] = MOST / 2;
        tally[key([255; 3])] = MOST / 2;
        assert_eq!(quantised(&tally, 256), [[0; 3], [255; 3]]);
    }

    #[test]
    fn a_wide_product_is_exact() {
        let mut state = 7u64;
        let mut next = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            state
        };
        for _ in 0..10_000 {
            // within a u128, against u128 arithmetic
            let (a, b) = (next(), next());
            let product = u128::from(a) * u128::from(b);
            assert_eq!(wide(u128::from(a), b), (product >> 64, product as u64));
            // beyond it: (h·2^64 + l)·b is h·b·2^64 + l·b
            let (h, l) = (next() >> 1, next());
            let low = u128::from(l) * u128::from(b);
            let found = wide((u128::from(h) << 64) | u128::from(l), b);
            assert_eq!(found.1, low as u64);
            assert_eq!(found.0, u128::from(h) * u128::from(b) + (low >> 64));
        }
    }

    #[test]
    fn fractions_are_compared_exactly() {
        let f = |over, under| Fraction { over, under };
        assert!(f(1, 3).exceeds(f(1, 4)));
        assert!(!f(2, 6).exceeds(f(1, 3)));
        assert!(!f(1, 3).exceeds(f(2, 6)));
        // two that floats can't tell apart: 3 · 10^28 + 1 is 3 · 10^28 as an f64
        let more = f(3 * 10u128.pow(28) + 1, 3_000_000_000_000_000);
        let less = f(10u128.pow(28), 1_000_000_000_000_000);
        assert!(more.exceeds(less) && !less.exceeds(more));
        assert!(f(1, 1).exceeds(Fraction::ZERO));
        assert!(!Fraction::ZERO.exceeds(f(0, 7)));
    }
}
