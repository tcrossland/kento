//! A trace, which `kento draw`, `kento score` and `kento svg` never trust: any bytes must be drawn or refused with
//! an `Error`, within `draw::MOST_DRAW_STEPS`, and never panic, and written as an SVG or refused the same way.
//! Drawn on a small canvas, so time and memory go to the parser and the drawing's steps rather than to the picture.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = kento::draw::drawn_json(data, Some([64, 48]), None);
    let _ = kento::svg::svg_json(data);
});
