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
#[non_exhaustive]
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

/// How many of each colour a survey counted, by `key`, and how many pixels in all.
pub(crate) struct Tally {
    /// 2^24 counts, so each colour present is worked on once.
    counts: Vec<u32>,
    /// The pixels counted.
    pixels: u64,
}

/// The colours of `picture` where `counted` is set (every pixel without it), counted. The picture has at most
/// `settings::MOST_SIZE_PIXELS` pixels, which every bound below is worked from.
pub(crate) fn tallied(picture: &Rgb, counted: Option<&[bool]>) -> Tally {
    let mut counts = vec![0u32; 1 << 24];
    let mut pixels = 0u64;
    for (k, rgb) in picture.data.as_chunks::<3>().0.iter().enumerate() {
        if counted.is_none_or(|c| c[k]) {
            counts[key(*rgb)] += 1;
            pixels += 1;
        }
    }
    Tally { counts, pixels }
}

/// The colours of `picture` where `counted` is set (every pixel without it), reduced to at most `colours`.
pub(crate) fn surveyed(picture: &Rgb, counted: Option<&[bool]>, colours: u32) -> Survey {
    reduced(&tallied(picture, counted), colours)
}

/// The colours counted, reduced to at most `colours` by Wu's quantiser, each counted pixel given to the nearest.
pub(crate) fn reduced(counted: &Tally, colours: u32) -> Survey {
    assert!((1..=MOST_COLOURS).contains(&colours), "validated colours");
    let (tally, pixels) = (&counted.counts, counted.pixels);
    let palette = quantised(tally, colours as usize);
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
            .map(|(c, n)| Counted {
                colour: hex(c),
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

/// The least chroma, a colour's distance from grey in Oklab's a–b plane, a colour off in hue has.
const LEAST_CHROMA: f64 = 0.03;

/// The least distance in Oklab's a–b plane a colour off in hue has from its nearest colour of the palette.
const LEAST_OFF: f64 = 0.04;

/// The bins a turn of hue is counted in, 5° each.
const HUE_BINS: usize = 72;

/// A hue group under one in this many of the pixels counted is dropped: 0.05%.
const FEWEST: u64 = 2000;

/// A colour of a hue group whose chroma is more than this many times the group's median is vivid: the group's
/// vivid colours are a group of their own, so a small saturated detail isn't lost in the median of a duller area
/// of its hue.
const VIVID: f64 = 2.0;

/// A group of vivid colours under one in this many of the pixels counted is dropped: 0.01%.
const FEWEST_VIVID: u64 = 10_000;

/// The spread of lightness, between a group's quartiles, over which it gives a lighter and a darker colour.
const MOST_SPREAD: f64 = 0.12;

/// A colour off in hue: its bytes, its count, its lightness in Oklab and its chroma squared.
struct Off {
    chroma: f64,
    colour: [u8; 3],
    pixels: u64,
    lightness: f64,
}

/// At most `n` colours to add to `palette` (`--hues`), for the counted pixels the palette gets wrong in hue. A
/// colour is off in hue when its chroma is at least `LEAST_CHROMA` and its distance in the a–b plane from its
/// nearest colour of the palette in Oklab, the first among equals, is at least `LEAST_OFF`. The colours off in
/// hue are counted in `HUE_BINS` bins of hue, smoothed round the circle by 1-2-1; each bin climbs to its higher
/// neighbour, the earlier of equals, until neither is higher (across a run of equal bins, to the earliest of
/// them), and the bins that reach one peak are a group. A group's colours of chroma more than `VIVID` times its
/// median by count are a group of their own. A group under one in `FEWEST` of the pixels counted is dropped, a
/// vivid one under one in `FEWEST_VIVID`. Each group's colour is the median by count of each channel of its
/// pixels; where the quartiles of their lightness are more than `MOST_SPREAD` apart, it gives two, the medians of
/// its lighter and darker halves, lighter first. The colours of at least one in `FEWEST` of the pixels counted come
/// first, then the rest, so a speck far off in hue doesn't push out a colour of ten times its area; each in the
/// order `--accents` weighs them: by the square root of their share times their squared distance in the a–b plane
/// from the nearest colour of the palette (from grey if it has none), greatest first; among equals, by the group's
/// count, largest first, the earlier peak, the group before its vivid colours, and the lighter tier first. Each
/// comes with its count; a colour of the palette, or one given already, is left out. Every float is IEEE 754's
/// basic arithmetic, `sqrt`, `libm` or `floor`, and is only compared or floored to a bin.
pub(crate) fn hues(counted: &Tally, palette: &[[u8; 3]], n: usize) -> Survey {
    let linear = crate::blocks::linear_table();
    let inks: Vec<[f64; 3]> = palette
        .iter()
        .map(|&c| crate::blocks::in_oklab(c, &linear))
        .collect();
    let mut bins: Vec<Vec<Off>> = (0..HUE_BINS).map(|_| Vec::new()).collect();
    for (k, &count) in counted.counts.iter().enumerate() {
        if count == 0 {
            continue;
        }
        let colour = colour_of(k);
        let at = crate::blocks::in_oklab(colour, &linear);
        let [lightness, a, b] = at;
        if a * a + b * b < LEAST_CHROMA * LEAST_CHROMA {
            continue;
        }
        let mut near = None::<(usize, f64)>;
        for (i, &ink) in inks.iter().enumerate() {
            let d = squared(at, ink);
            if near.is_none_or(|(_, best)| d < best) {
                near = Some((i, d));
            }
        }
        if let Some((i, _)) = near {
            let [_, ia, ib] = inks[i];
            if (a - ia) * (a - ia) + (b - ib) * (b - ib) < LEAST_OFF * LEAST_OFF {
                continue;
            }
        }
        let turn = (libm::atan2(b, a) + std::f64::consts::PI) / std::f64::consts::TAU;
        // a hue of exactly π is the bin of -π
        let bin = (turn * HUE_BINS as f64).floor() as usize % HUE_BINS;
        bins[bin].push(Off {
            chroma: a * a + b * b,
            colour,
            pixels: u64::from(count),
            lightness,
        });
    }
    let raw: Vec<u64> = bins
        .iter()
        .map(|bin| bin.iter().map(|o| o.pixels).sum())
        .collect();
    let around = |i: usize| ((i + HUE_BINS - 1) % HUE_BINS, (i + 1) % HUE_BINS);
    let smoothed: Vec<u64> = (0..HUE_BINS)
        .map(|i| {
            let (left, right) = around(i);
            raw[left] + 2 * raw[i] + raw[right]
        })
        .collect();
    let peak = |mut i: usize| loop {
        let (left, right) = around(i);
        let higher = match smoothed[left].cmp(&smoothed[right]) {
            std::cmp::Ordering::Greater => left,
            std::cmp::Ordering::Less => right,
            std::cmp::Ordering::Equal => left.min(right),
        };
        // across a run of equal bins, to the earliest of them, so a flat top is one group, not one a bin
        if smoothed[higher] > smoothed[i] || (smoothed[higher] == smoothed[i] && higher < i) {
            i = higher;
        } else {
            break i;
        }
    };
    let mut groups: Vec<Vec<&Off>> = (0..HUE_BINS).map(|_| Vec::new()).collect();
    for (i, bin) in bins.iter().enumerate() {
        groups[peak(i)].extend(bin);
    }
    // each group, and its vivid colours apart: (count, peak, vivid, colours)
    let mut kept: Vec<(u64, usize, bool, Vec<&Off>)> = Vec::new();
    for (p, members) in groups.into_iter().enumerate() {
        let (vivid, dull) = vivid_apart(members);
        for (is_vivid, part) in [(false, dull), (true, vivid)] {
            let pixels: u64 = part.iter().map(|o| o.pixels).sum();
            let fewest = if is_vivid { FEWEST_VIVID } else { FEWEST };
            if pixels > 0 && pixels * fewest >= counted.pixels {
                kept.push((pixels, p, is_vivid, part));
            }
        }
    }
    kept.sort_by_key(|&(pixels, p, is_vivid, _)| (std::cmp::Reverse(pixels), p, is_vivid));
    let found: Vec<([u8; 3], u64)> = kept
        .into_iter()
        .flat_map(|(_, _, _, part)| tiers(part))
        .collect();
    // the colours of at least one in `FEWEST` first, then as `--accents` weighs a colour, in the a–b plane: a stable
    // sort keeps the order above among equals
    let weight = |&(colour, pixels): &([u8; 3], u64)| {
        let [_, a, b] = crate::blocks::in_oklab(colour, &linear);
        let off = inks
            .iter()
            .map(|&[_, ia, ib]| (a - ia) * (a - ia) + (b - ib) * (b - ib))
            .reduce(|x, y| if y < x { y } else { x })
            .unwrap_or(a * a + b * b);
        (pixels as f64 / counted.pixels as f64).sqrt() * off
    };
    let mut weighed: Vec<(f64, ([u8; 3], u64))> =
        found.into_iter().map(|c| (weight(&c), c)).collect();
    let under = |pixels: u64| pixels * FEWEST < counted.pixels;
    weighed.sort_by(|x, y| under(x.1.1).cmp(&under(y.1.1)).then(y.0.total_cmp(&x.0)));
    let mut given: Vec<[u8; 3]> = Vec::new();
    let mut colours = Vec::new();
    for (_, (colour, pixels)) in weighed {
        if colours.len() < n && !palette.contains(&colour) && !given.contains(&colour) {
            given.push(colour);
            colours.push(Counted {
                colour: hex(colour),
                pixels,
            });
        }
    }
    Survey {
        pixels: counted.pixels,
        colours,
    }
}

/// A hue group's vivid colours, those of chroma more than `VIVID` times its median by count, and the rest
/// (`hues`). Chroma is compared squared, so the median's is multiplied by `VIVID` squared.
fn vivid_apart(members: Vec<&Off>) -> (Vec<&Off>, Vec<&Off>) {
    let mut by: Vec<&Off> = members.clone();
    by.sort_by(|x, y| x.chroma.total_cmp(&y.chroma));
    let total: u64 = by.iter().map(|o| o.pixels).sum();
    let mut seen = 0;
    let Some(median) = by.iter().find_map(|o| {
        seen += o.pixels;
        (2 * seen >= total).then_some(o.chroma)
    }) else {
        return (Vec::new(), members);
    };
    members
        .into_iter()
        .partition(|o| o.chroma > VIVID * VIVID * median)
}

/// A hue group's colour and its count, or two, lighter first, where its lightness is spread (`hues`).
fn tiers(mut members: Vec<&Off>) -> Vec<([u8; 3], u64)> {
    // darkest first, then by the colour's bytes, so equal lightnesses have one order
    members.sort_by(|x, y| {
        x.lightness
            .total_cmp(&y.lightness)
            .then(x.colour.cmp(&y.colour))
    });
    let total: u64 = members.iter().map(|o| o.pixels).sum();
    // the lightness of the pixel at a count of `at`, 1 to `total`
    let lightness_at = |at: u64| {
        let mut seen = 0;
        for o in &members {
            seen += o.pixels;
            if seen >= at {
                return o.lightness;
            }
        }
        unreachable!("at is at most the group's count")
    };
    let (first, third) = (
        lightness_at(total.div_ceil(4)),
        lightness_at((3 * total).div_ceil(4)),
    );
    let whole = || vec![(medians(&members), total)];
    if third - first <= MOST_SPREAD {
        return whole();
    }
    // a colour is in the darker half if the middle of its pixels' run is in the first half of the group's
    let (mut darker, mut lighter) = (Vec::new(), Vec::new());
    let mut before = 0;
    for &o in &members {
        if 2 * before + o.pixels <= total {
            darker.push(o);
        } else {
            lighter.push(o);
        }
        before += o.pixels;
    }
    if darker.is_empty() || lighter.is_empty() {
        return whole();
    }
    let count = |half: &[&Off]| half.iter().map(|o| o.pixels).sum::<u64>();
    vec![
        (medians(&lighter), count(&lighter)),
        (medians(&darker), count(&darker)),
    ]
}

/// The median by count of each channel of `members`: the least value at which half their pixels are counted.
fn medians(members: &[&Off]) -> [u8; 3] {
    let total: u64 = members.iter().map(|o| o.pixels).sum();
    std::array::from_fn(|channel| {
        let mut of = [0u64; 256];
        for o in members {
            of[usize::from(o.colour[channel])] += o.pixels;
        }
        let mut seen = 0;
        for (value, &pixels) in of.iter().enumerate() {
            seen += pixels;
            if 2 * seen >= total {
                return value as u8;
            }
        }
        unreachable!("half the pixels are counted by the last value")
    })
}

/// A colour as kento writes it, `#RRGGBB`.
fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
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
pub(crate) fn bytes_of(colour: &str) -> [u8; 3] {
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
        Rgb::of((data.len() / 3) as u32, 1, data)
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
        let p = Rgb::of(5, 4, vec![9; 60]);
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

    /// The colours `hues` adds to `palette` for a picture of `given`, as `#RRGGBB` and their counts.
    fn hues_of(given: &[([u8; 3], usize)], palette: &[[u8; 3]], n: usize) -> Vec<(String, u64)> {
        let found = hues(&tallied(&picture(given), None), palette, n);
        assert_eq!(
            found.pixels,
            given.iter().map(|&(_, k)| k as u64).sum::<u64>()
        );
        found
            .colours
            .into_iter()
            .map(|c| (c.colour, c.pixels))
            .collect()
    }

    const GREY: [u8; 3] = [128; 3];
    const GOLD: [u8; 3] = [200, 160, 64];

    #[test]
    fn a_small_gold_patch_on_grey_gives_the_gold() {
        let found = hues_of(&[(GREY, 9900), (GOLD, 100)], &[GREY], 6);
        assert_eq!(found, [("#C8A040".to_string(), 100)]);
    }

    #[test]
    fn a_group_under_one_in_two_thousand_is_dropped() {
        assert_eq!(hues_of(&[(GREY, 2000), (GOLD, 1)], &[GREY], 6), []);
        assert_eq!(hues_of(&[(GREY, 1999), (GOLD, 1)], &[GREY], 6).len(), 1);
    }

    #[test]
    fn a_grey_picture_gives_none() {
        let greys: Vec<([u8; 3], usize)> = (0..=255).map(|v| ([v as u8; 3], 4)).collect();
        assert_eq!(hues_of(&greys, &[[0; 3]], 6), []);
    }

    #[test]
    fn a_palette_that_holds_the_hue_gives_none() {
        assert_eq!(hues_of(&[(GREY, 900), (GOLD, 100)], &[GREY, GOLD], 6), []);
        // near the gold in hue, if not in lightness: within LEAST_OFF in the a–b plane
        assert_eq!(
            hues_of(&[(GREY, 900), (GOLD, 100)], &[GREY, [190, 152, 61]], 6),
            []
        );
    }

    #[test]
    fn a_hue_spread_in_lightness_gives_two_lighter_first() {
        // one hue, the darker more common: the lighter tier comes first all the same
        let (light, dark) = ([240, 200, 112], [128, 96, 32]);
        let found = hues_of(&[(GREY, 900), (light, 40), (dark, 60)], &[GREY], 6);
        assert_eq!(
            found,
            [("#F0C870".to_string(), 40), ("#806020".to_string(), 60)]
        );
        // close in lightness, the same two are one colour, each channel's median by count
        let near = [200, 160, 64];
        let found = hues_of(&[(GREY, 900), (near, 40), (GOLD, 60)], &[GREY], 6);
        assert_eq!(found, [("#C8A040".to_string(), 100)]);
    }

    #[test]
    fn colours_come_as_accents_weighs_them_not_by_count() {
        // a pale tan, near grey, and a quarter as much blue far from it: the blue comes first
        let (tan, blue) = ([170, 140, 95], [40, 40, 200]);
        let found = hues_of(&[(GREY, 500), (tan, 400), (blue, 100)], &[GREY], 6);
        assert_eq!(
            found,
            [("#2828C8".to_string(), 100), ("#AA8C5F".to_string(), 400)]
        );
        assert_eq!(
            hues_of(&[(GREY, 500), (tan, 400), (blue, 100)], &[GREY], 1).len(),
            1
        );
    }

    #[test]
    fn colours_of_one_in_two_thousand_come_before_specks() {
        // a vivid orange speck of one in 10,000, further off in hue than a tan of 20 times its area: `--accents`
        // would weigh the orange first, but the tan is over one in 2,000 and the orange under
        let (tan, orange) = ([170, 140, 95], [255, 180, 0]);
        let given = [(GREY, 199_580), (tan, 400), (orange, 20)];
        assert_eq!(
            hues_of(&given, &[GREY], 6),
            [("#AA8C5F".to_string(), 400), ("#FFB400".to_string(), 20)]
        );
        assert_eq!(hues_of(&given, &[GREY], 1), [("#AA8C5F".to_string(), 400)]);
    }

    #[test]
    fn a_colour_of_exactly_one_in_two_thousand_is_not_a_speck() {
        // at one in 2,000 the orange is weighed with the tan and comes first; one pixel fewer and it comes after
        let (tan, orange) = ([170, 140, 95], [255, 180, 0]);
        let at = |o: usize| {
            hues_of(
                &[(GREY, 200_000 - 400 - o), (tan, 400), (orange, o)],
                &[GREY],
                6,
            )
        };
        assert_eq!(
            at(100),
            [("#FFB400".to_string(), 100), ("#AA8C5F".to_string(), 400)]
        );
        assert_eq!(
            at(99),
            [("#AA8C5F".to_string(), 400), ("#FFB400".to_string(), 99)]
        );
    }

    #[test]
    fn a_vivid_detail_is_a_colour_of_its_own() {
        // a dull tan over a large area, and a little of a saturated orange in the same bin of hue: as one
        // group, the orange would be lost in the tan's median
        let (tan, orange) = ([170, 140, 95], [255, 180, 0]);
        let found = hues_of(&[(GREY, 9580), (tan, 400), (orange, 20)], &[GREY], 6);
        assert_eq!(
            found,
            [("#FFB400".to_string(), 20), ("#AA8C5F".to_string(), 400)],
            "{found:?}"
        );
        // under one in 10,000 of the pixels, it is dropped
        let found = hues_of(&[(GREY, 199_580), (tan, 400), (orange, 19)], &[GREY], 6);
        assert_eq!(found, [("#AA8C5F".to_string(), 400)]);
    }

    #[test]
    fn with_no_palette_every_colour_of_chroma_is_off_in_hue() {
        assert_eq!(
            hues_of(&[(GREY, 900), (GOLD, 100)], &[], 6),
            [("#C8A040".to_string(), 100)]
        );
    }

    #[test]
    fn the_median_of_a_channel_is_where_half_the_pixels_are_counted() {
        let o = |colour: [u8; 3], pixels: u64| Off {
            chroma: 0.0,
            colour,
            pixels,
            lightness: 0.0,
        };
        let (a, b, c) = (o([10, 0, 0], 2), o([20, 0, 0], 1), o([30, 0, 0], 1));
        // 2 of 4 at 10: half
        assert_eq!(medians(&[&a, &b, &c]), [10, 0, 0]);
        assert_eq!(medians(&[&b, &c]), [20, 0, 0]);
        assert_eq!(medians(&[&c]), [30, 0, 0]);
    }

    #[test]
    fn a_flat_top_is_one_group() {
        // two hues two bins apart smooth to three equal bins: one group, not one a bin
        let (a, b) = ([200, 160, 64], [200, 150, 64]);
        let found = hues_of(&[(GREY, 900), (a, 50), (b, 50)], &[GREY], 6);
        assert_eq!(found.len(), 1, "{found:?}");
    }

    #[test]
    fn a_median_that_is_a_colour_of_the_palette_is_left_out() {
        // three blues, each off in hue from the ink, whose median in each channel is the ink
        let ink = [99, 122, 206];
        let blues = [[119, 150, 206], [66, 122, 181], [99, 117, 243]];
        let given: Vec<([u8; 3], usize)> = [(GREY, 900)]
            .into_iter()
            .chain(blues.map(|c| (c, 50)))
            .collect();
        assert_eq!(hues_of(&given, &[GREY, ink], 6), []);
    }

    #[test]
    fn a_colour_given_already_is_left_out() {
        // two of the colours these give are the same: it comes once, with the first one's count
        let given = [
            (GREY, 900),
            ([89, 39, 58], 50),
            ([159, 120, 135], 50),
            ([105, 39, 58], 50),
            ([89, 54, 60], 50),
        ];
        assert_eq!(
            hues_of(&given, &[GREY], 6),
            [("#59273A".to_string(), 100), ("#9F7887".to_string(), 50)]
        );
    }

    #[test]
    fn a_colour_whose_run_ends_at_the_middle_is_in_the_darker_half() {
        // the gold's pixels end at half the group's count: it is darker, with the dark brown
        let (dark, light) = ([96, 72, 24], [240, 200, 112]);
        let found = hues_of(
            &[(GREY, 900), (dark, 50), (GOLD, 100), (light, 50)],
            &[GREY],
            6,
        );
        assert_eq!(
            found,
            [("#C8A040".to_string(), 150), ("#F0C870".to_string(), 50)]
        );
    }
}
