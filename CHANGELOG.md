# Changelog

All notable, user-facing changes. Format: Keep a Changelog; versions follow SemVer.

## [Unreleased]

### Added

- `kento pixels <settings.json> <original> -o <dir> --stages`: decodes a JPEG or PNG original and crops its `region`, writing each stage as a netpbm file. A truncated JPEG, a file over 512 MiB, or an original over 16,384 pixels a side or 150 megapixels, is refused.
- `rectify` in the settings: a photograph's `corners` pulled square (bilinear sampling, edge pixels repeated), its `levelled` black and white points, as ImageMagick's `-level`, and its `saturation`, as `-modulate 100,S`. Levels and saturation are read to a hundredth of a percent; the corners must be convex and clockwise, and saturation at most 1,000%.
- The rectified picture resized to the `blocks` size, and to the `key` size when there is one, with a Lanczos3 filter in fixed point, written as the stages `3-blocks-sized.ppm` and `3-key-sized.ppm`. The `blocks` and `key` sizes are refused over 16,384 pixels a side or 100 megapixels.
- `kento pixels` sorts the blocks-sized picture into inks and writes `blocks.pgm`, each pixel's ink as its index in the settings' `inks`, so it no longer needs `--stages` to write anything. The steps are a `blocks.median` window (a median on a sliding histogram, a channel at a time), each pixel's nearest ink (by squared distance in `sRGB` integers or in `Oklab`; the first ink wins a tie), a `blocks.mode` window over the inks (the lowest ink wins a tie) and `blocks.only` (an ink kept to boxes gives its pixels outside them to the nearest free ink). `--stages` adds `4-median.ppm`, `5-mapped.pgm` and `6-mode.pgm`, and with `only`, `5-free-mapped.pgm` and `6-free-mode.pgm`.
- A window in the settings (`blocks.median`, `blocks.mode`, `key.smooth`, `key.window`) is refused over 255.
- `kento pixels` writes `line.pgm` (the pixels darker than their `key.window` median) and `spray.pgm` (the lighter ones, kept over the `spray.over` inks), 0 or 1 at the `key` size, when the settings have `line` or `spray`; their thresholds are read to a hundredth of a percent. `--stages` adds the `key-` pictures, `4-key-grey.pgm` to `8-key-flecks.pgm`.
- `kento curves <settings.json> <dir> -o <trace.json>`, the start of the curve stage: it checks the grids `kento pixels` wrote against the settings and writes a trace holding the paper's layer alone. The settings gain `names` and `curves`, which `kento pixels` ignores.
- `kento curves --stages <dir>` writes each layer's loops, the closed boundaries of its pixels that the outlines will be fitted to, as text: a file a layer (`1-loops-<place>-<name>.txt`), a loop a line, its corners as `x,y`. The loops and their order are those of comic-spec's `trace_art.py`. The trace itself still holds the paper's layer alone.
- Floats in the settings are read as the exact double their text names (`serde_json`'s `float_roundtrip`).
- `kento curves --stages` fits cubic Béziers to each layer's loops, as comic-spec's `trace_art.py` does, and writes their corners (`2-corners-<place>-<name>.txt`) and cubics (`3-cubics-<place>-<name>.txt`), each float as its 16 hexadecimal digits.
- A `curves.focus` box with no area, its left not left of its right or its top not above its bottom, is refused.
