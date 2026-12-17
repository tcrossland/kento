//! Filters over a square window of a picture, each channel or label a plane at a time: the median and the mode.
//! Both slide a histogram along each row (the pixel leaving the window comes out, the one entering goes in), in
//! integers only, with the picture's edge pixels repeated beyond it, so the same plane gives the same bytes on
//! every platform.

use crate::raster::Rgb;

/// The most a window may span, a side. At 255 a window holds 65,025 values, which every count here fits.
pub const MOST_WINDOW: u32 = 255;

/// What a filter keeps of the values in the window as it slides, and what it makes of them.
trait Tally {
    /// Empties the window.
    fn clear(&mut self);
    fn add(&mut self, value: u8);
    fn remove(&mut self, value: u8);
    /// What the filter makes of the values in the window.
    fn result(&mut self) -> u8;
}

/// `plane`, `width` × `height` bytes a row at a time, with each pixel replaced by what `tally` makes of the
/// `window` × `window` pixels about it. The window is odd and not 0.
fn slide<T: Tally>(
    plane: &[u8],
    width: usize,
    height: usize,
    window: usize,
    tally: &mut T,
) -> Vec<u8> {
    assert!(window % 2 == 1, "a window is odd");
    assert_eq!(plane.len(), width * height, "a plane's bytes");
    let reach = window / 2;
    // The column `x + d` with the picture's edge repeated, for d from -reach to reach.
    let column = |x: usize, d: isize| (x as isize + d).clamp(0, width as isize - 1) as usize;
    let mut out = Vec::with_capacity(plane.len());
    let mut rows = Vec::with_capacity(window);
    for y in 0..height {
        rows.clear();
        rows.extend((0..window).map(|k| {
            let row = (y as isize + k as isize - reach as isize).clamp(0, height as isize - 1);
            row as usize * width
        }));
        tally.clear();
        for &row in &rows {
            for k in 0..window {
                tally.add(plane[row + column(0, k as isize - reach as isize)]);
            }
        }
        out.push(tally.result());
        for x in 1..width {
            for &row in &rows {
                tally.remove(plane[row + column(x - 1, -(reach as isize))]);
                tally.add(plane[row + column(x, reach as isize)]);
            }
            out.push(tally.result());
        }
    }
    out
}

/// The median: the value at rank (n² − 1) / 2 of the window's n² values. Huang's method: a histogram, and a
/// candidate whose count of smaller values is kept up to date, so each result moves the candidate by a few bins as a rule.
struct Median {
    hist: [u32; 256],
    /// The candidate median.
    at: usize,
    /// How many values in the window are less than `at`.
    below: u32,
    rank: u32,
}

impl Median {
    fn new(window: usize) -> Median {
        Median {
            hist: [0; 256],
            at: 0,
            below: 0,
            rank: ((window * window - 1) / 2) as u32,
        }
    }
}

impl Tally for Median {
    fn clear(&mut self) {
        self.hist = [0; 256];
        self.at = 0;
        self.below = 0;
    }

    fn add(&mut self, value: u8) {
        self.hist[value as usize] += 1;
        if (value as usize) < self.at {
            self.below += 1;
        }
    }

    fn remove(&mut self, value: u8) {
        self.hist[value as usize] -= 1;
        if (value as usize) < self.at {
            self.below -= 1;
        }
    }

    fn result(&mut self) -> u8 {
        // The median is the least value whose count, with those below it, passes the rank.
        while self.below > self.rank {
            self.at -= 1;
            self.below -= self.hist[self.at];
        }
        while self.below + self.hist[self.at] <= self.rank {
            self.below += self.hist[self.at];
            self.at += 1;
        }
        self.at as u8
    }
}

/// The mode among labels `0..labels`: the most frequent in the window, the lowest winning a tie.
struct Mode {
    hist: [u32; 256],
    labels: usize,
}

impl Tally for Mode {
    fn clear(&mut self) {
        self.hist = [0; 256];
    }

    fn add(&mut self, value: u8) {
        debug_assert!((value as usize) < self.labels, "a label out of range");
        self.hist[value as usize] += 1;
    }

    fn remove(&mut self, value: u8) {
        self.hist[value as usize] -= 1;
    }

    fn result(&mut self) -> u8 {
        let mut best = 0;
        for label in 1..self.labels {
            if self.hist[label] > self.hist[best] {
                best = label;
            }
        }
        best as u8
    }
}

/// The median of each `window` × `window` neighbourhood of a plane of `width` × `height` bytes, edge pixels
/// repeated beyond it. The window is odd and at most `MOST_WINDOW`; 0 leaves the plane as it is.
pub fn median_plane(plane: &[u8], width: usize, height: usize, window: u32) -> Vec<u8> {
    assert!(window <= MOST_WINDOW, "a window of at most {MOST_WINDOW}");
    if window == 0 {
        return plane.to_vec();
    }
    slide(
        plane,
        width,
        height,
        window as usize,
        &mut Median::new(window as usize),
    )
}

/// A picture with each channel's median taken in its own plane. A window of 0 returns the picture as it is.
pub fn median(picture: Rgb, window: u32) -> Rgb {
    if window == 0 {
        return picture;
    }
    let (width, height) = (picture.width as usize, picture.height as usize);
    let mut data = vec![0; picture.data.len()];
    for channel in 0..3 {
        let plane: Vec<u8> = picture.data[channel..].iter().step_by(3).copied().collect();
        let filtered = median_plane(&plane, width, height, window);
        for (at, value) in filtered.into_iter().enumerate() {
            data[at * 3 + channel] = value;
        }
    }
    Rgb::new(picture.width, picture.height, data)
}

/// The mode of each `window` × `window` neighbourhood of a grid of labels `0..labels`, edge labels repeated
/// beyond it; the lowest label wins a tie. The window is odd and at most `MOST_WINDOW`; 0 leaves the grid as it is.
pub fn mode(grid: &crate::raster::Grey, window: u32, labels: usize) -> crate::raster::Grey {
    assert!(window <= MOST_WINDOW, "a window of at most {MOST_WINDOW}");
    assert!((1..=256).contains(&labels), "1 to 256 labels");
    if window == 0 {
        return grid.clone();
    }
    let mut tally = Mode {
        hist: [0; 256],
        labels,
    };
    let data = slide(
        &grid.data,
        grid.width as usize,
        grid.height as usize,
        window as usize,
        &mut tally,
    );
    crate::raster::Grey::new(grid.width, grid.height, data)
}

/// `picture` with each channel the median of its 3 × 3 neighbourhood, edge pixels repeated beyond it: what
/// `median` gives for a window of 3, without its histogram.
pub(crate) fn median3(picture: &Rgb) -> Rgb {
    let (width, height) = (picture.width as usize, picture.height as usize);
    let mut data = vec![0u8; picture.data.len()];
    let at = |x: usize, y: usize, c: usize| picture.data[3 * (y * width + x) + c];
    for y in 0..height {
        let rows = [y.saturating_sub(1), y, (y + 1).min(height - 1)];
        for x in 0..width {
            let columns = [x.saturating_sub(1), x, (x + 1).min(width - 1)];
            for c in 0..3 {
                let mut v = [0u8; 9];
                for (i, &yy) in rows.iter().enumerate() {
                    for (j, &xx) in columns.iter().enumerate() {
                        v[3 * i + j] = at(xx, yy, c);
                    }
                }
                data[3 * (y * width + x) + c] = median9(v);
            }
        }
    }
    Rgb::new(picture.width, picture.height, data)
}

/// The median of nine bytes, by Paeth's network of 19 exchanges.
fn median9(mut v: [u8; 9]) -> u8 {
    let mut order = |i: usize, j: usize| {
        let (a, b) = (v[i], v[j]);
        v[i] = a.min(b);
        v[j] = a.max(b);
    };
    for (i, j) in [
        (1, 2),
        (4, 5),
        (7, 8),
        (0, 1),
        (3, 4),
        (6, 7),
        (1, 2),
        (4, 5),
        (7, 8),
        (0, 3),
        (5, 8),
        (4, 7),
        (3, 6),
        (1, 4),
        (2, 5),
        (4, 7),
        (4, 2),
        (6, 4),
        (4, 2),
    ] {
        order(i, j);
    }
    v[4]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster::Grey;

    /// The median by sorting each window: slow, and plainly right.
    fn sorted_median(plane: &[u8], w: usize, h: usize, window: usize) -> Vec<u8> {
        let reach = (window / 2) as isize;
        let at = |x: isize, y: isize| {
            plane[y.clamp(0, h as isize - 1) as usize * w + x.clamp(0, w as isize - 1) as usize]
        };
        let mut out = Vec::new();
        for y in 0..h as isize {
            for x in 0..w as isize {
                let mut values: Vec<u8> = (-reach..=reach)
                    .flat_map(|dy| (-reach..=reach).map(move |dx| (dx, dy)))
                    .map(|(dx, dy)| at(x + dx, y + dy))
                    .collect();
                values.sort_unstable();
                out.push(values[(window * window - 1) / 2]);
            }
        }
        out
    }

    /// Bytes from a linear congruential generator, so the tests need no random source and never vary.
    fn noise(n: usize, mut seed: u32, modulo: u32) -> Vec<u8> {
        (0..n)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((seed >> 16) % modulo) as u8
            })
            .collect()
    }

    #[test]
    fn the_median_of_a_3_by_3_window_is_worked_by_hand() {
        let plane = [1, 2, 3, 4, 5, 6, 7, 8, 9];
        let got = median_plane(&plane, 3, 3, 3);
        // The centre sees 1 to 9: the median is 5. The top left sees rows {0, 0, 1} and columns {0, 0, 1}:
        // 1 1 2, 1 1 2, 4 4 5, which sorted is 1 1 1 1 2 2 4 4 5, and its fifth value is 2.
        assert_eq!(got[4], 5);
        assert_eq!(got[0], 2);
        // The bottom right, by the same count: 5 6 6, 8 9 9, 8 9 9 sorts to 5 6 6 8 8 9 9 9 9 and gives 8.
        assert_eq!(got[8], 8);
    }

    #[test]
    fn the_median_is_the_value_at_rank_n_squared_less_one_over_two() {
        // One bright pixel in a dark field is gone. A 9-wide window on a 9 × 1 row sees each value nine times:
        // with five bright of nine the median is bright, and with four it is dark.
        let mut plane = vec![10u8; 25];
        plane[12] = 200;
        assert_eq!(median_plane(&plane, 5, 5, 3), vec![10; 25]);
        let half = [10, 10, 10, 10, 200, 200, 200, 200, 200];
        assert_eq!(median_plane(&half, 9, 1, 9)[4], 200);
        assert_eq!(
            median_plane(&[10, 10, 10, 10, 200, 200, 200, 200, 10], 9, 1, 9)[4],
            10
        );
    }

    #[test]
    fn the_sliding_median_equals_the_median_by_sorting() {
        for (w, h, window, modulo) in [
            (17, 11, 3, 256),
            (17, 11, 5, 256),
            (9, 14, 7, 4),
            (3, 2, 5, 256),
            (1, 7, 3, 256),
            (6, 1, 9, 256),
            (2, 2, 255, 256),
            (40, 30, 1, 256),
        ] {
            let plane = noise(w * h, (w * 31 + h) as u32, modulo);
            assert_eq!(
                median_plane(&plane, w, h, window as u32),
                sorted_median(&plane, w, h, window),
                "{w} × {h}, window {window}"
            );
        }
    }

    #[test]
    fn the_median_reaches_both_ends_of_the_scale() {
        let plane = [0, 255, 0, 255, 255, 0, 255, 0, 255];
        assert_eq!(
            median_plane(&plane, 3, 3, 3),
            sorted_median(&plane, 3, 3, 3)
        );
        assert_eq!(median_plane(&[0; 9], 3, 3, 3), vec![0; 9]);
        assert_eq!(median_plane(&[255; 9], 3, 3, 3), vec![255; 9]);
    }

    #[test]
    fn a_window_of_none_changes_nothing() {
        let plane = noise(20, 7, 256);
        assert_eq!(median_plane(&plane, 5, 4, 0), plane);
        let picture = Rgb::new(2, 1, vec![1, 2, 3, 4, 5, 6]);
        assert_eq!(median(picture.clone(), 0), picture);
        let grid = Grey::new(2, 1, vec![0, 1]);
        assert_eq!(mode(&grid, 0, 2), grid);
    }

    #[test]
    fn each_channel_has_its_own_median() {
        // Red, green and blue each vary alone; a 3-wide window on a 3 × 1 row sees each pixel three times
        // down, so its median is of the columns {x−1, x, x+1} with the edges repeated.
        let picture = Rgb::new(3, 1, vec![9, 0, 5, 1, 7, 5, 5, 3, 5]);
        let got = median(picture, 3);
        // Red 9 1 5: the left sees {9, 9, 1}, the middle {9, 1, 5}, the right {1, 5, 5}; each three times.
        // Green 0 7 3: {0, 0, 7} → 0, {0, 7, 3} → 3, {7, 3, 3} → 3.
        assert_eq!(got.data, vec![9, 0, 5, 5, 3, 5, 5, 3, 5]);
    }

    #[test]
    fn the_median_of_three_is_the_windows_median() {
        for (seed, width, height) in [(1, 13, 9), (2, 1, 7), (3, 7, 1), (4, 2, 2), (5, 40, 33)] {
            let picture = Rgb::new(
                width,
                height,
                noise((width * height * 3) as usize, seed, 256),
            );
            assert_eq!(median3(&picture), median(picture.clone(), 3), "seed {seed}");
        }
    }

    #[test]
    fn the_mode_is_the_most_frequent_label_and_the_lowest_wins_a_tie() {
        // The centre sees three each of 0, 1 and 2: a three-way tie, which the lowest, 0, wins, though the
        // centre's own label is 1.
        let grid = Grey::new(3, 3, vec![0, 0, 0, 1, 1, 1, 2, 2, 2]);
        assert_eq!(mode(&grid, 3, 3).data[4], 0);
        // The top left sees rows {0, 0, 1} and columns {0, 0, 1}: 0 six times, 1 three times.
        assert_eq!(mode(&grid, 3, 3).data[0], 0);
        // The bottom left sees rows {1, 2, 2} and columns {0, 0, 1}: row 1 gives 1 three times, and row 2, seen
        // twice, gives 2 six times, so 2 wins.
        assert_eq!(mode(&grid, 3, 3).data[6], 2);
    }

    #[test]
    fn the_mode_of_a_flat_grid_is_the_grid() {
        let grid = Grey::new(4, 3, vec![5; 12]);
        assert_eq!(mode(&grid, 7, 6), grid);
    }

    #[test]
    fn the_sliding_mode_equals_counting_each_window() {
        // Shapes include a single row and a single column, and windows run past the picture's size.
        for (w, h, labels) in [
            (13usize, 9usize, 5usize),
            (1, 8, 3),
            (8, 1, 4),
            (3, 2, 2),
            (2, 2, 1),
        ] {
            let grid = Grey::new(
                w as u32,
                h as u32,
                noise(w * h, 11 + w as u32, labels as u32),
            );
            for window in [1usize, 3, 5, 7, 9, 255] {
                let reach = (window / 2) as isize;
                let mut want = Vec::new();
                for y in 0..h as isize {
                    for x in 0..w as isize {
                        let mut counts = vec![0u32; labels];
                        for dy in -reach..=reach {
                            for dx in -reach..=reach {
                                let (cx, cy) = (
                                    (x + dx).clamp(0, w as isize - 1) as usize,
                                    (y + dy).clamp(0, h as isize - 1) as usize,
                                );
                                counts[grid.data[cy * w + cx] as usize] += 1;
                            }
                        }
                        let most = *counts.iter().max().unwrap();
                        want.push(counts.iter().position(|&c| c == most).unwrap() as u8);
                    }
                }
                assert_eq!(
                    mode(&grid, window as u32, labels).data,
                    want,
                    "{w} × {h}, {labels} labels, window {window}"
                );
            }
        }
    }
}
