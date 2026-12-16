//! The closed boundaries of a set of pixels, as pixel corners, in the order comic-spec's `loops` gives them.
//!
//! Each edge between a pixel that is in and one that isn't runs with the pixel in on its right, so a patch is
//! walked clockwise on the page and a hole anticlockwise. A corner has two edges leaving it at most, where two
//! pixels touch at it alone, and there the walk turns right: patches that touch at a corner come out as separate
//! loops, and holes that touch at one as one.
//!
//! The order is the trace's, so it is Python's: a loop starts at the first corner, in the order the edges are met
//! (the pixels a row at a time, each one's top, bottom, left and right edge), that still has an edge to leave it,
//! and first takes the edge met last. The edges are held a byte a corner, and the order is met by going over the
//! pixels a second time, so it takes no list of its own.

use std::fmt::Write as _;

use crate::raster::Grey;

/// A corner of a pixel: `[x, y]`, `[0, 0]` the top left of the picture.
pub type Corner = [u32; 2];

/// A point in half pixels: twice its place in the picture, so the middle of a pixel edge is a whole number.
pub type HalfPixels = [u32; 2];

// Where an edge heads, from the corner it leaves: two bits.
const EAST: u8 = 0;
const WEST: u8 = 1;
const NORTH: u8 = 2;
const SOUTH: u8 = 3;

/// The edges leaving one corner, in the order met: how many (bits 4 and 5), the first's heading (bits 0 and 1)
/// and the second's (bits 2 and 3).
#[derive(Debug, Clone, Copy, Default)]
struct Held(u8);

impl Held {
    fn count(self) -> u8 {
        self.0 >> 4
    }

    fn first(self) -> u8 {
        self.0 & 3
    }

    fn second(self) -> u8 {
        (self.0 >> 2) & 3
    }

    fn one(heading: u8) -> Held {
        Held(1 << 4 | heading)
    }

    fn with(self, heading: u8) -> Held {
        match self.count() {
            0 => Held::one(heading),
            _ => Held(2 << 4 | heading << 2 | self.first()),
        }
    }
}

/// The picture as the walk reads it: which pixels are in, and the corners between them.
#[derive(Debug, Clone, Copy)]
struct Mask<'a> {
    grid: &'a Grey,
    level: u8,
}

impl Mask<'_> {
    /// The edge the test `side` (0 to 3: top, bottom, left, right) finds for the pixel at `x`, `y`: the corner it
    /// leaves and where it heads. None if the pixel isn't in, or its neighbour on that side is.
    fn edge(self, x: u32, y: u32, side: u8) -> Option<(Corner, u8)> {
        let (w, h) = (self.grid.width, self.grid.height);
        let is_in =
            |x: u32, y: u32| self.grid.data[y as usize * w as usize + x as usize] >= self.level;
        if !is_in(x, y) {
            return None;
        }
        match side {
            0 => (y == 0 || !is_in(x, y - 1)).then_some(([x, y], EAST)),
            1 => (y == h - 1 || !is_in(x, y + 1)).then_some(([x + 1, y + 1], WEST)),
            2 => (x == 0 || !is_in(x - 1, y)).then_some(([x, y + 1], NORTH)),
            _ => (x == w - 1 || !is_in(x + 1, y)).then_some(([x + 1, y], SOUTH)),
        }
    }

    /// The index of a corner among the `width + 1` by `height + 1` of them.
    fn index(self, [x, y]: Corner) -> usize {
        y as usize * (self.grid.width as usize + 1) + x as usize
    }
}

/// The corner one edge from `from` in `heading`.
fn step([x, y]: Corner, heading: u8) -> Corner {
    match heading {
        EAST => [x + 1, y],
        WEST => [x - 1, y],
        NORTH => [x, y - 1],
        _ => [x, y + 1],
    }
}

/// How sharply `out` turns right of `into`: 1 a turn right, -1 a turn left, 0 straight on or back.
fn turn(into: u8, out: u8) -> i64 {
    let by = |heading: u8| {
        let [x, y] = step([1, 1], heading);
        [i64::from(x) - 1, i64::from(y) - 1]
    };
    let ([dx, dy], [ex, ey]) = (by(into), by(out));
    dx * ey - dy * ex
}

/// The loops of a picture, one at a time.
#[derive(Debug, Clone)]
pub struct Loops<'a> {
    mask: Mask<'a>,
    /// The edges not yet walked, a byte a corner.
    held: Vec<Held>,
    /// The next place to look for a corner to start at: four for each pixel, one for each of its sides.
    next: usize,
}

/// A loop with more corners than a caller allows, found before it was walked to its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooLong;

impl Loops<'_> {
    /// Walks the loop that starts at `start`, which must hold an edge, and takes its edges: `TooLong` as soon as it
    /// has more than `most` corners, the rest of its edges left unwalked.
    fn walk(&mut self, start: Corner, most: u64) -> Result<Vec<Corner>, TooLong> {
        let at = self.mask.index(start);
        let held = self.held[at];
        // the edge met last
        let mut heading = if held.count() == 2 {
            self.held[at] = Held::one(held.first());
            held.second()
        } else {
            self.held[at] = Held::default();
            held.first()
        };
        let mut corners = vec![start];
        let mut here = step(start, heading);
        while here != start {
            if corners.len() as u64 >= most {
                return Err(TooLong);
            }
            corners.push(here);
            let at = self.mask.index(here);
            let held = self.held[at];
            // two patches meet at a corner with two edges: turn right, back round the patch this loop is on (the
            // first of equals, though the two head opposite ways, both square to the way in, so never turn alike)
            heading = if held.count() == 2 {
                let (first, second) = (held.first(), held.second());
                let (taken, left) = if turn(heading, second) > turn(heading, first) {
                    (second, first)
                } else {
                    (first, second)
                };
                self.held[at] = Held::one(left);
                taken
            } else {
                self.held[at] = Held::default();
                held.first()
            };
            here = step(here, heading);
        }
        Ok(corners)
    }

    /// The next loop, or `TooLong` if it has more than `most` corners, which is found holding no more than `most`
    /// of them. After `TooLong` there are no more loops: the one cut short has edges left that would start others.
    pub fn next_within(&mut self, most: u64) -> Option<Result<Vec<Corner>, TooLong>> {
        let width = self.mask.grid.width as usize;
        let places = self.mask.grid.data.len() * 4;
        while self.next < places {
            let pixel = self.next / 4;
            let (x, y) = ((pixel % width) as u32, (pixel / width) as u32);
            match self.mask.edge(x, y, (self.next % 4) as u8) {
                // a corner that holds two edges starts two loops, so it is looked at again
                Some((corner, _)) if self.held[self.mask.index(corner)].count() > 0 => {
                    let walked = self.walk(corner, most);
                    if walked.is_err() {
                        self.next = places;
                    }
                    return Some(walked);
                }
                _ => self.next += 1,
            }
        }
        None
    }
}

impl Iterator for Loops<'_> {
    type Item = Vec<Corner>;

    fn next(&mut self) -> Option<Vec<Corner>> {
        self.next_within(u64::MAX)
            .map(|found| found.expect("no loop has more than 2^64 corners"))
    }
}

/// The closed boundaries of the pixels valued `level` or more, each a list of pixel corners with those pixels on
/// its right.
pub fn loops(grid: &Grey, level: u8) -> Loops<'_> {
    let mask = Mask { grid, level };
    let corners = (grid.width as usize + 1) * (grid.height as usize + 1);
    let mut held = vec![Held::default(); corners];
    for y in 0..grid.height {
        for x in 0..grid.width {
            for side in 0..4 {
                if let Some((corner, heading)) = mask.edge(x, y, side) {
                    let at = mask.index(corner);
                    held[at] = held[at].with(heading);
                }
            }
        }
    }
    Loops {
        mask,
        held,
        next: 0,
    }
}

/// Twice a closed polygon's signed area, so a whole number: positive when it runs clockwise on the page, y down.
pub fn twice_area(corners: &[Corner]) -> i64 {
    let next = corners.iter().cycle().skip(1);
    corners
        .iter()
        .zip(next)
        .map(|(a, b)| i64::from(a[0]) * i64::from(b[1]) - i64::from(b[0]) * i64::from(a[1]))
        .sum()
}

/// Whether a loop of twice the area `twice` has the area `min_area` at least, patch or hole. Nothing is rounded:
/// twice the area of a loop in a grid is far below 2^53, and doubling `min_area` is exact.
pub fn at_least(twice: i64, min_area: f64) -> bool {
    twice.unsigned_abs() as f64 >= 2.0 * min_area
}

/// The middle of each edge of a loop, from each corner to the next: the staircase of pixel edges becomes a run of
/// diagonals.
pub fn midpoints(corners: &[Corner]) -> Vec<HalfPixels> {
    let next = corners.iter().cycle().skip(1);
    corners
        .iter()
        .zip(next)
        .map(|(a, b)| [a[0] + b[0], a[1] + b[1]])
        .collect()
}

/// A loop as a line of text, added to `out`: its corners as `x,y` with a space between.
pub fn line(out: &mut String, corners: &[Corner]) {
    for (n, [x, y]) in corners.iter().enumerate() {
        let space = if n == 0 { "" } else { " " };
        write!(out, "{space}{x},{y}").expect("a String takes what is written to it");
    }
    out.push('\n');
}

/// The length of the line `line` writes: each corner's `x,y` and a space or the newline.
pub fn line_len(corners: &[Corner]) -> u64 {
    corners
        .iter()
        .map(|&[x, y]| crate::fit::digits(x.into()) + 1 + crate::fit::digits(y.into()) + 1)
        .sum::<u64>()
        .max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture from rows of text, `#` for a set pixel.
    fn mask(rows: &[&str]) -> Grey {
        let data = rows
            .iter()
            .flat_map(|row| row.chars().map(|c| u8::from(c == '#')))
            .collect();
        Grey::new(rows[0].len() as u32, rows.len() as u32, data)
    }

    fn found(grid: &Grey, level: u8) -> Vec<Vec<Corner>> {
        loops(grid, level).collect()
    }

    fn areas(grid: &Grey, level: u8) -> Vec<i64> {
        let mut areas: Vec<i64> = loops(grid, level).map(|l| twice_area(&l)).collect();
        areas.sort();
        areas
    }

    // The cases of comic-spec's tests/test_trace.py. Every area there is half the one here.

    #[test]
    fn a_loop_past_the_most_corners_is_refused_before_it_is_whole() {
        // a patch of 2 x 2 pixels has 8 corners round it, and a lone pixel after it 4
        let grid = mask(&["##.", "##.", "..#"]);
        let all: Vec<Vec<Corner>> = loops(&grid, 1).collect();
        assert_eq!(all.iter().map(Vec::len).collect::<Vec<_>>(), [8, 4]);
        let mut within = loops(&grid, 1);
        assert_eq!(within.next_within(8), Some(Ok(all[0].clone())));
        assert_eq!(within.next_within(4), Some(Ok(all[1].clone())));
        assert_eq!(within.next_within(0), None);
        let mut cut = loops(&grid, 1);
        assert_eq!(cut.next_within(7), Some(Err(TooLong)));
        assert_eq!(cut.next_within(8), None);
    }

    #[test]
    fn a_pixel_square_is_one_clockwise_loop_round_its_corners() {
        let square = mask(&["....", ".##.", ".##.", "...."]);
        let [one] = &found(&square, 1)[..] else {
            panic!("expected one loop")
        };
        assert_eq!(
            one,
            &[
                [1, 1],
                [2, 1],
                [3, 1],
                [3, 2],
                [3, 3],
                [2, 3],
                [1, 3],
                [1, 2]
            ]
        );
        assert_eq!(twice_area(one), 8);
    }

    #[test]
    fn a_patch_at_the_images_edge_is_closed_along_it() {
        assert_eq!(areas(&mask(&["##", "##"]), 1), [8]);
    }

    #[test]
    fn a_hole_is_a_loop_of_its_own_running_the_other_way() {
        let ring = mask(&["#####", "#...#", "#...#", "#####"]);
        assert_eq!(areas(&ring, 1), [-12, 40]);
    }

    #[test]
    fn pixels_touching_at_a_corner_are_separate_loops() {
        assert_eq!(areas(&mask(&["#.", ".#"]), 1), [2, 2]);
        assert_eq!(areas(&mask(&[".#", "#."]), 1), [2, 2]);
    }

    #[test]
    fn holes_touching_at_a_corner_are_one_loop() {
        let two_holes = mask(&["####", "#.##", "##.#", "####"]);
        assert_eq!(areas(&two_holes, 1), [-4, 32]);
    }

    #[test]
    fn loops_take_the_pixels_at_or_over_the_level() {
        let grid = Grey::new(3, 2, vec![0, 1, 2, 0, 1, 2]);
        assert_eq!(areas(&grid, 1), [8]);
        assert_eq!(areas(&grid, 2), [4]);
        assert!(found(&grid, 3).is_empty());
    }

    #[test]
    fn a_pixel_alone_starts_at_its_top_left_and_loops_come_in_the_order_met() {
        assert_eq!(
            found(&mask(&["#"]), 1),
            [vec![[0, 0], [1, 0], [1, 1], [0, 1]]]
        );
        // the two share the corner at 1, 1, and the pixel met first gives the first loop
        assert_eq!(
            found(&mask(&["#.", ".#"]), 1),
            [
                vec![[0, 0], [1, 0], [1, 1], [0, 1]],
                vec![[1, 1], [2, 1], [2, 2], [1, 2]]
            ]
        );
    }

    #[test]
    fn an_area_is_tested_without_rounding() {
        assert!(at_least(24, 12.0));
        assert!(at_least(-24, 12.0));
        assert!(!at_least(23, 12.0));
        assert!(at_least(3, 1.5));
        assert!(!at_least(3, 1.5000000000000002));
        assert!(at_least(0, 0.0));
    }

    #[test]
    fn the_middle_of_each_edge_is_in_half_pixels() {
        assert_eq!(
            midpoints(&[[0, 0], [1, 0], [1, 1], [0, 1]]),
            [[1, 0], [2, 1], [1, 2], [0, 1]]
        );
    }

    #[test]
    fn loops_are_written_a_line_each() {
        let text = |grid: &Grey| {
            let mut out = String::new();
            for corners in loops(grid, 1) {
                line(&mut out, &corners);
            }
            out
        };
        assert_eq!(
            text(&mask(&["#.", ".#"])),
            "0,0 1,0 1,1 0,1\n1,1 2,1 2,2 1,2\n"
        );
        assert_eq!(text(&mask(&["."])), "");
    }

    /// Every boundary walked on its own, with no table of edges: along the crack between a pixel in and one out,
    /// looking at the two pixels ahead. Each loop is turned to begin at its least corner sequence.
    fn walked(grid: &Grey, level: u8) -> Vec<Vec<Corner>> {
        let (w, h) = (i64::from(grid.width), i64::from(grid.height));
        let is_in = |x: i64, y: i64| {
            x >= 0 && y >= 0 && x < w && y < h && grid.data[(y * w + x) as usize] >= level
        };
        // headings clockwise: east, south, west, north
        const BY: [[i64; 2]; 4] = [[1, 0], [0, 1], [-1, 0], [0, -1]];
        // the pixels ahead of a corner, right and left, for each heading
        const AHEAD: [[[i64; 2]; 2]; 4] = [
            [[0, 0], [0, -1]],
            [[-1, 0], [0, 0]],
            [[-1, -1], [-1, 0]],
            [[0, -1], [-1, -1]],
        ];
        // whether the edge from x, y in `heading` has a pixel in on its right and one out on its left
        let bounds = |x: i64, y: i64, heading: usize| {
            let [[rx, ry], [lx, ly]] = AHEAD[heading];
            is_in(x + rx, y + ry) && !is_in(x + lx, y + ly)
        };
        let mut done = std::collections::HashSet::new();
        let mut out = Vec::new();
        for y in 0..=h {
            for x in 0..=w {
                for heading in 0..4 {
                    if !bounds(x, y, heading) || done.contains(&(x, y, heading)) {
                        continue;
                    }
                    let (mut cx, mut cy, mut now, mut corners) = (x, y, heading, Vec::new());
                    while done.insert((cx, cy, now)) {
                        corners.push([cx as u32, cy as u32]);
                        (cx, cy) = (cx + BY[now][0], cy + BY[now][1]);
                        let [[rx, ry], [lx, ly]] = AHEAD[now];
                        now = match (is_in(cx + rx, cy + ry), is_in(cx + lx, cy + ly)) {
                            (false, _) => (now + 1) % 4,
                            (true, false) => now,
                            (true, true) => (now + 3) % 4,
                        };
                    }
                    out.push(least_turn(corners));
                }
            }
        }
        out.sort();
        out
    }

    fn least_turn(corners: Vec<Corner>) -> Vec<Corner> {
        (0..corners.len())
            .map(|by| {
                let mut turned = corners.clone();
                turned.rotate_left(by);
                turned
            })
            .min()
            .expect("a loop has corners")
    }

    #[test]
    fn the_loops_are_the_boundaries_walked_one_at_a_time() {
        // xorshift: pictures of many shapes and densities, the same on every run
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        let mut random = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for round in 0..2000 {
            let (w, h) = (1 + random() % 9, 1 + random() % 9);
            let data = (0..w * h).map(|_| (random() % 3) as u8).collect();
            let grid = Grey::new(w as u32, h as u32, data);
            let level = 1 + (round % 2) as u8;
            let mut turned: Vec<_> = loops(&grid, level).map(least_turn).collect();
            turned.sort();
            assert_eq!(turned, walked(&grid, level), "{grid:?} at {level}");
        }
    }
}
