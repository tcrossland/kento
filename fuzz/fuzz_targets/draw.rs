//! A trace, which `kento draw` and `kento score` never trust: any bytes must be drawn or refused with an `Error`,
//! within `draw::MOST_DRAW_STEPS`, and never panic. Drawn on a small canvas, so time and memory go to the
//! parser and the drawing's steps rather than to the picture.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = kento::draw::drawn(data, Some([64, 48]), None);
});
