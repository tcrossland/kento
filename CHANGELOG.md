# Changelog

All notable, user-facing changes. Format: Keep a Changelog; versions follow SemVer.

## [Unreleased]

### Added

- Every entry point of the library has an example in its documentation, and `examples/` holds three longer ones: `trace`, `score` and `survey`.
- The library's typed forms: `pixels` gives the grids as `Grids`, `curves_from` traces them, and a `Trace` writes and reads its JSON with `to_json` and `from_json`.
- `kento score <settings.json> <original> --picture <drawn.png>` scores a tracer's rendered output, a PNG or JPEG at the frame's size with every pixel opaque, against the original as a trace is scored, `--diff` included.

### Changed

- Starter settings (`kento init`, and `kento trace` without a settings file) find each pixel's nearest ink in Oklab: they write `"space": "Oklab"`.
- The library's `Error` has a new variant, `Picture`, for a picture `--picture` can't score, so a `match` on it needs an arm. With `--errors json` its kind is `picture`.
- The library checks settings again at every entry point, so settings changed after `settings::parse` are refused with `Error::Settings`; `settings::check` makes the same checks.
- `Settings` and the structs inside it are `#[non_exhaustive]` and have a `Default`, so a caller builds one by parsing, or by `Default` and assignment.
- **Breaking:** the library's `Rgb` and `Grey` hide their fields: read them with `width()`, `height()`, `data()` and `into_data()`. `Rgb::new` and `Grey::new` return a `Result`, refusing bytes that don't number the pixels, and so does `netpbm::pgm`, refusing a largest value of 0 or a pixel over it.
- **Breaking:** helpers only kento itself uses are no longer public: in `score`, `scored`, `difference`, `mapped`, `line` and `Region::whole`; in `trace`, `document`, `paper` and `document_len`; `decode::decode_with` and `decode_opaque`; `starter::frame` and `survey_size`; `draw::drawn_layer`; `settings::within_size` and `within_sides`; `Error::trace` and `Error::layer`; `coarsened`; and `Rgb::at`.
- **Breaking:** `Error`, `Limit`, `Choice`, `draw::Picture` and the library's result structs (`Pixels`, `Curved`, `Searched`, `score::Scores`, `score::Mapped`, `survey::Survey`, `measure::Measures`, `starter::Inks`, `draw::Compared` and `trace::Effort`) are `#[non_exhaustive]`: a `match` on an enum needs a wildcard arm, and the structs are made only by kento.
- **Breaking:** `trace`, `Curved::trace` and `Searched::trace` give a `Trace`, not its JSON. `trace::Layer` is `#[non_exhaustive]`.
- **Breaking:** `Pixels::outputs` is now `Pixels::files()`, beside `grids()`.
- **Breaking:** `svg::svg` and `draw::drawn` take a `Trace`; `svg_json` and `drawn_json` take its JSON.

### Fixed

- The library refuses a trace drawn for one frame and then scored with settings of another, with `Error::Asked`, where it panicked. `score::focus_checked` counts focus boxes far out of reach, and frames of any size, without overflow.

## [0.6.0] - 2026-12-20

### Added

- `kento init <original> -o <settings.json> [--inks N]` writes starter settings: the frame from the picture and the inks from a survey of it, the same bytes on every machine.
- `kento trace <original> -o <out>` traces with those starter settings when it is given no settings file.
- Native binaries on each release for Linux (x86_64 and aarch64, static) and Apple-silicon macOS, with their SHA-256s.
- `kento survey --hues N` suggests at most N colours to add to the settings' inks for the pixels they get wrong in hue, so a small saturated subject on a large ground gets an ink of its own.

### Changed

- The library's `Choice` has a new variant, `Hues`, so a `match` on it needs an arm for it.
- `kento trace` writes SVG when `-o` ends in `.svg`, in any case, where it wrote a JSON trace under that name.
- The browser page takes its starter settings and suggested inks from kento's library, so they match `kento init`. It lays the inks lightest first, not commonest first, so edges where two light inks meet no longer darken, and the frame of an EXIF-rotated JPEG now has the shape kento traces.
- On a phone, the browser page keeps the picture and its trace at the top of the screen while you scroll through the settings.

## [0.5.0] - 2026-12-19

### Added

- A gallery, [tcrossland.github.io/kento/docs](https://tcrossland.github.io/kento/docs/), of public-domain paintings and prints beside kento's traces of them at four levels of detail, with each trace's size and scores.
- kento on crates.io: `cargo install kento --locked` installs the command, and `cargo add kento` adds the library, documented on [docs.rs/kento](https://docs.rs/kento).

### Changed

- `kento --help` lists the commands a line each, and `kento help <command>` or `kento <command> --help` gives one with its options; a mistake prints the command's usage alone. A bare `kento` now prints the usage and exits 2, where it printed the help and exited 0; under `--errors json` it is refused as JSON, of kind `usage`.
- The library's internal modules are no longer public: `blocks`, `fit`, `key`, `loops`, `path`, `rectify`, `resize` and `window`. `trace` re-exports what callers used of `fit`: `Work`, `Times` and the work limits such as `MOST_VISITS`; `settings` re-exports `window::MOST_WINDOW`.

## [0.4.0] - 2026-12-19

### Added

- `kento score` takes several traces of one original, printing a line of JSON for each and decoding and rectifying the original once.
- `kento score --diff <picture.pgm>` writes where a trace differs from its original, as distances in CIELAB on a fixed scale.
- `kento compare <a.json> <b.json> -o <picture.ppm>` shows where two traces differ, as comic-spec's `--diffs` pictures do, and prints the pixels that differ and their share.
- A page in the browser, [tcrossland.github.io/kento](https://tcrossland.github.io/kento/), that traces a picture with kento's library on the visitor's machine. It shows the trace beside the picture, where they differ and the scores, and gives the SVG, the settings and the commands that make the same SVG. It also opens a settings file, so settings written elsewhere can be tuned by eye.

## [0.3.0] - 2026-12-17

### Added

- `kento survey --accents N` chooses N of the surveyed colours to keep a picture's small, distinct shapes, and `--more N` chooses N to add to the settings' inks, the same choice on every machine.
- `schema/settings.schema.json`: a JSON Schema for the settings, to check a settings file before running kento.
- `kento svg <trace.json> -o <picture.svg>` writes a trace as a standalone SVG, each layer a path filled even-odd.
- `--errors json` writes a refusal as one line of JSON on standard error: its kind and message, and its layer, limit or sizes where it has them.

### Changed

- A settings file over 1 MiB (`settings::MOST_SETTINGS_FILE`) is refused, and read no further.

## [0.2.0] - 2026-12-17

### Added

- `kento trace <settings.json> <original> -o <trace.json>` runs both stages in one go, the grids kept in memory, and writes the trace `pixels` then `curves` would.
- `schema/trace.schema.json`: the trace's JSON Schema.
- `kento rectify <settings.json> <original> -o <picture.ppm> [--size WxH]` writes the original rectified and resized to any size, the frame's by default; its settings need no `inks` or `blocks`.
- `kento draw <trace.json> -o <picture.ppm> [--size WxH] [--mask <layer>]` draws a trace, or one layer's coverage, the same bytes on every machine.
- `kento score <settings.json> <original> [<trace.json>] [--line <line.pgm>]` scores a trace against its original (colour, structure, accents, focus and line), or the ink grid without one, as a line of JSON.
- `kento survey <settings.json> <original> --colours N [--size WxH] [--focus]` suggests a first palette of at most N colours, each with its count of pixels, as a line of JSON.
- `kento measure <settings.json> <original> [--size WxH]` measures what kind of picture an original is (colour, line, edge, texture and spread), as a line of JSON.
- `kento curves --work` writes what fitting each layer took to standard error, a line of JSON each: the loops fitted, the longest, the points held and visited, and the time spent.
- `kento curves --budget <bytes> [--finest <by>]` writes the finest trace of at most that many bytes, as comic-spec's `within` finds it, and prints the coarseness it chose as `{"by":…}`.
- `curves.coarseness` in the settings traces every layer that many times as loosely, and `speck` on the line or the spray sets the least area kept in a focus at any coarseness.

### Fixed

- `kento curves` and `kento trace` refuse a run past their work limits rather than running for minutes or out of memory; [docs/architecture.md](docs/architecture.md#errors-and-exit-codes) lists them.

### Changed

- `kento.wasm` is built with WebAssembly's fixed-width SIMD (`simd128`): the pixel stage takes about 9% less CPU time on the largest artwork, and its output is unchanged.

## [0.1.0] - 2026-12-16

### Added

- `kento pixels <settings.json> <original> -o <dir> --stages`: decodes a JPEG or PNG original and crops its `region`, writing each stage as a netpbm file. A truncated JPEG, a file over 512 MiB, or an original over 16,384 pixels a side or 150 megapixels, is refused.
- `rectify` in the settings: a photograph's `corners` pulled square (bilinear sampling, edge pixels repeated), its `levelled` black and white points, as ImageMagick's `-level`, and its `saturation`, as `-modulate 100,S`. Levels and saturation are read to a hundredth of a percent; the corners must be convex and clockwise, and saturation at most 1,000%.
- The rectified picture resized to the `blocks` size, and to the `key` size when there is one, with a Lanczos3 filter in fixed point, written as the stages `3-blocks-sized.ppm` and `3-key-sized.ppm`. The `blocks` and `key` sizes are refused over 16,384 pixels a side or 100 megapixels.
- `kento pixels` sorts the blocks-sized picture into inks and writes `blocks.pgm`, each pixel's ink as its index in the settings' `inks`, so it no longer needs `--stages` to write anything. The steps are a `blocks.median` window (a median on a sliding histogram, a channel at a time), each pixel's nearest ink (by squared distance in `sRGB` integers or in `Oklab`; the first ink wins a tie), a `blocks.mode` window over the inks (the lowest ink wins a tie) and `blocks.only` (an ink kept to boxes gives its pixels outside them to the nearest free ink). `--stages` adds `4-median.ppm`, `5-mapped.pgm` and `6-mode.pgm`, and with `only`, `5-free-mapped.pgm` and `6-free-mode.pgm`.
- A window in the settings (`blocks.median`, `blocks.mode`, `key.smooth`, `key.window`) is refused over 255.
- `kento pixels` writes `line.pgm` (the pixels darker than their `key.window` median) and `spray.pgm` (the lighter ones, kept over the `spray.over` inks), 0 or 1 at the `key` size, when the settings have `line` or `spray`; their thresholds are read to a hundredth of a percent. `--stages` adds the `key-` pictures, `4-key-grey.pgm` to `8-key-flecks.pgm`.
- `kento curves <settings.json> <dir> -o <trace.json>`: checks the grids `kento pixels` wrote against the settings and writes a trace, a layer of SVG path data for each ink, the line and the spray, the same text as comic-spec's `trace_art.py`. The settings gain `names` and `curves`, which `kento pixels` ignores.
- `kento curves --stages <dir>` writes each layer's loops, corners and fitted cubics as text (`1-loops-`, `2-corners-`, `3-cubics-`), the same as comic-spec's `trace_art.py`.
- Floats in the settings are read as the exact double their text names (`serde_json`'s `float_roundtrip`).
- A `curves.focus` box with no area, its left not left of its right or its top not above its bottom, is refused.
- Each release carries `kento.wasm`, kento built for WebAssembly (`wasm32-wasip2`), and its SHA-256 in `kento.wasm.sha256`.

[Unreleased]: https://github.com/tcrossland/kento/compare/v0.6.0...HEAD
[0.6.0]: https://github.com/tcrossland/kento/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/tcrossland/kento/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/tcrossland/kento/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/tcrossland/kento/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/tcrossland/kento/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/tcrossland/kento/releases/tag/v0.1.0
