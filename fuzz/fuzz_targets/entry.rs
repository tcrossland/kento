//! Settings a library caller parsed and then changed, which the engine's entry points check again: any settings
//! must be traced or refused with an `Error`, never panic, and settings `settings::check` refuses must be refused by
//! `pixels` and `curves` with `Error::Settings` before they read anything.
//!
//! The input is settings JSON, then optionally a 0 byte and changes to make once it is parsed: each change a byte
//! naming the field and eight bytes of its value, little-endian, as an integer or a float's bits. Settings that pass
//! the check are traced only when their grids are small, so time goes to the settings rather than the pixels.
#![no_main]

use kento::settings::{self, Blocks, Corners, Curves, Focus, Key, Line, Only, Over, Spray};
use kento::{Error, Settings, Stages};
use libfuzzer_sys::fuzz_target;

/// The original every input is traced from: 200 × 150, a few hundred bytes.
const ORIGINAL: &[u8] = include_bytes!("../../tests/fixtures/discs.png");

/// The most pixels a grid, or the corners' size, may have for settings that pass the check to be traced.
const MOST_TRACED: u64 = 1 << 17;

fuzz_target!(|data: &[u8]| {
    let (text, changes) = match data.iter().position(|&b| b == 0) {
        Some(at) => (&data[..at], &data[at + 1..]),
        None => (data, &[][..]),
    };
    let Ok(text) = std::str::from_utf8(text) else {
        return;
    };
    let Ok(mut s) = settings::parse(text) else {
        return;
    };
    for &[which, ref value @ ..] in changes.as_chunks::<9>().0 {
        changed(&mut s, which, u64::from_le_bytes(*value));
    }
    match settings::check(&s) {
        Err(_) => {
            let refused = |result: Result<(), Error>, what: &str| {
                assert!(
                    matches!(result, Err(Error::Settings(_))),
                    "{what} took settings check refuses: {result:?}"
                );
            };
            refused(
                kento::pixels(ORIGINAL.to_vec(), &s, Stages::Skipped).map(drop),
                "pixels",
            );
            let none = |name: &str| Err(Error::Grid(format!("{name}: none")));
            refused(
                kento::curves(&s, none, Stages::Skipped, false).map(drop),
                "curves",
            );
        }
        Ok(()) if small(&s) => {
            if let Ok(made) = kento::pixels(ORIGINAL.to_vec(), &s, Stages::Skipped) {
                let mut grids = made.outputs;
                let file = |name: &str| match grids.iter().position(|(n, _)| n == name) {
                    Some(at) => Ok(grids.swap_remove(at).1),
                    None => Err(Error::Grid(format!("{name}: none"))),
                };
                let _ = kento::curves(&s, file, Stages::Skipped, false);
            }
        }
        Ok(()) => {}
    }
});

/// Whether the grids and the corners' size are small enough to trace in a fuzzer's time.
fn small(s: &Settings) -> bool {
    let area = |w: u32, h: u32| u64::from(w) * u64::from(h);
    s.blocks
        .as_ref()
        .is_none_or(|b| area(b.width, b.height) <= MOST_TRACED)
        && s.key
            .as_ref()
            .is_none_or(|k| area(k.width, k.height) <= MOST_TRACED)
        && s.rectify
            .corners
            .as_ref()
            .is_none_or(|c| area(c.size[0], c.size[1]) <= MOST_TRACED)
}

/// The settings' blocks, made from their default if they have none.
fn blocks(s: &mut Settings) -> &mut Blocks {
    s.blocks.get_or_insert_with(Blocks::default)
}

/// The settings' key, made from its default if they have none.
fn key(s: &mut Settings) -> &mut Key {
    s.key.get_or_insert_with(Key::default)
}

/// The settings' curves, made from their default if they have none.
fn curves(s: &mut Settings) -> &mut Curves {
    s.curves.get_or_insert_with(Curves::default)
}

/// The curves' focus, made with one box if they have none.
fn focus(s: &mut Settings) -> &mut Focus {
    curves(s).focus.get_or_insert_with(|| {
        let mut f = Focus::default();
        f.boxes.push([0.0; 4]);
        f
    })
}

/// The blocks' first ink kept to boxes, made with one box if they have none.
fn only(s: &mut Settings) -> &mut Only {
    let b = blocks(s);
    if b.only.is_empty() {
        let mut o = Only::default();
        o.boxes.push([0.0; 4]);
        b.only.push(o);
    }
    &mut b.only[0]
}

/// The rectify step's corners, made from their default if it has none.
fn corners(s: &mut Settings) -> &mut Corners {
    s.rectify.corners.get_or_insert_with(Corners::default)
}

/// The curves' line layer, made from its default if they have none.
fn over(s: &mut Settings) -> &mut Over {
    curves(s).line.get_or_insert_with(Over::default)
}

/// Changes the field `which` names to `value`, making the part it is in from its default if it is missing.
fn changed(s: &mut Settings, which: u8, value: u64) {
    let float = f64::from_bits(value);
    let int = value as u32;
    let index = value as usize % 4;
    match which % 36 {
        0 => s.frame[0] = int,
        1 => s.frame[1] = int,
        2 => s.version = int,
        3 => s
            .inks
            .resize(value as usize % 300, settings::Ink([value as u8; 3])),
        4 => s.rectify.saturation = float,
        5 => s.rectify.levelled = Some([float, f64::from_bits(value.rotate_left(32))]),
        6 => s.rectify.region = Some([int, int >> 8, int >> 4, int >> 12]),
        7 => blocks(s).width = int,
        8 => blocks(s).height = int,
        9 => blocks(s).median = int,
        10 => blocks(s).mode = int,
        11 => only(s).ink = value as usize,
        12 => {
            if let Some(b) = only(s).boxes.first_mut() {
                b[index] = float;
            }
        }
        13 => key(s).width = int,
        14 => key(s).height = int,
        15 => key(s).smooth = int,
        16 => key(s).window = int,
        17 => s.line.get_or_insert_with(Line::default).threshold = float,
        18 => s.spray.get_or_insert_with(Spray::default).threshold = float,
        19 => s
            .spray
            .get_or_insert_with(Spray::default)
            .over
            .push(value as usize),
        20 => {
            let names = s.names.get_or_insert_with(Vec::new);
            match value % 2 {
                0 => drop(names.pop()),
                _ => names.push(format!("ink{}", value % 1000)),
            }
        }
        21 => curves(s).grid = int,
        22 => curves(s).decimals = int,
        23 => curves(s).tolerance = float,
        24 => curves(s).min_area = float,
        25 => curves(s).coarseness = float,
        26 => focus(s).detail = float,
        27 => {
            if let Some(b) = focus(s).boxes.first_mut() {
                b[index] = float;
            }
        }
        28 => corners(s).points[index][(value >> 8) as usize % 2] = float,
        29 => corners(s).size = [int, int >> 16],
        30 => over(s).tolerance = float,
        31 => over(s).min_area = float,
        32 => over(s).least = Some(float),
        33 => over(s).speck = Some(float),
        34 => s.key = None,
        _ => s.blocks = None,
    }
}
