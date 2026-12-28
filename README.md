# kento

A command-line program that traces a scanned artwork into flat vector shapes, and gives [the same bytes on every machine](#why-it-gives-the-same-bytes-everywhere). It is for anyone who needs a trace made on one computer to match a trace made on another.

[![The Great Wave as kento traces it, in flat shapes of a few colours](https://tcrossland.github.io/kento/docs/artworks/great-wave/medium.svg)](https://tcrossland.github.io/kento/docs/artworks/great-wave/)

*The Great Wave*, traced by kento. [Its page in the gallery](https://tcrossland.github.io/kento/docs/artworks/great-wave/) shows the original beside it.

The name is from Japanese woodblock printing: *kentō* are the registration marks cut into every block, so that each colour prints in exactly the same place.

**Status:** early. kento runs from the command line, as WebAssembly, in the browser and as a Rust library. A later release [may trace differently](#why-it-gives-the-same-bytes-everywhere).

**In the browser:** [tcrossland.github.io/kento](https://tcrossland.github.io/kento/) runs kento's library on your own machine. Open a picture, move the settings, and see the trace beside the picture, where they differ, and the scores; then take away the SVG and the settings that made it, or open settings written elsewhere to tune them by eye. [The gallery](https://tcrossland.github.io/kento/docs/artworks/) shows paintings and prints traced at four levels of detail.

## What it does

Tracing an artwork means redrawing it as flat vector shapes in a few colours. kento does it in two stages:

1. **Pixel work.** Straighten and resize the scan (**rectify** it), and map each pixel to one of a few **inks**, the flat colours the trace is drawn in. The result is an **ink grid**, one ink per cell, plus masks for the **line** (the pixels darker than their neighbourhood) and the **spray** (the lighter ones, over chosen inks).
2. **Curve fitting.** Follow the edges of each ink and mask, and fit them with Bézier curves to give SVG path data.

It reads the tracing settings as JSON and the original as a JPEG or PNG, and writes the trace. [`schema/settings.schema.json`](https://github.com/tcrossland/kento/blob/main/schema/settings.schema.json) describes the settings, so an editor or a caller can check a file before running kento. Either stage can also be run on its own: the pixel stage writes the ink grid and masks as raw bytes, for inspection, for comparing two machines' output, or for a curve fitter of your own.

## Why it gives the same bytes everywhere

Pixel work usually leans on a general image library such as ImageMagick, and two builds of one library can round a few pixels differently. Along the edges where two close inks meet, those pixels change which ink wins, so two machines draw slightly different traces from one scan. Checking that a stored trace is up to date then needs a tolerance, and a real change smaller than the tolerance passes unseen.

kento owns its operations instead:

- integer arithmetic up to the ink grid, with resize kernels in fixed point and medians and modes on integers;
- where floats remain (resize weights, perspective correction, curve fitting, and [Oklab](https://bottosson.github.io/posts/oklab/), a colour space where distance follows how different two colours look), the same operations in the same order, and pure-Rust maths in place of the platform's;
- [CI](https://github.com/tcrossland/kento/actions/workflows/ci.yml) that compares the bytes of every stage on Linux aarch64 and x86_64 and in WebAssembly (`wasm32-wasip2`) for each change; on macOS aarch64 for each merge; and on Linux x86_64 again with the latest stable Rust in place of the pinned one. [`tests/stages.rs`](https://github.com/tcrossland/kento/blob/main/tests/stages.rs) holds each file a test case writes to its hash in [`stages.sha256`](https://github.com/tcrossland/kento/blob/main/tests/fixtures/stages.sha256).

CI doesn't run on Windows or Intel macOS. Use `kento.wasm` there: WebAssembly defines its arithmetic, so it gives the same bytes on every machine.

The promise holds across machines for one release of kento, not across releases: a later release may trace the same original and settings differently. To keep stored traces stable, pin the release that made them, as [comic-spec](https://github.com/tcrossland/comic-spec), kento's first user, pins `kento.wasm` by its SHA-256, and check a new release against them before taking it.

## What it covers

The operations that decide a trace's bytes:

| Stage | Operations |
|---|---|
| Pixel work | crop, perspective correction, levels, saturation, resize, median and mode filters, mapping to the nearest ink, greyscale, thresholding |
| Curve fitting | tracing outlines, finding corners, fitting cubic Bézier curves, writing path data |

It also makes the measures that guide a person's choice of settings, so that they too are the same on every machine ([ADR 0003](https://github.com/tcrossland/kento/blob/main/docs/design/0003-kento-takes-the-advisory-measures.md)):

| Measure | Operations |
|---|---|
| Reference | the rectified original at any size |
| Drawing | a trace drawn as a picture, each layer filled and laid in turn |
| Comparison | two traces drawn and compared a pixel at a time, as a picture and a count of the pixels that differ |
| Scores | a drawn trace, or the picture mapped to the inks, against the reference: colour, structure, the most saturated pixels, the line and the **focus boxes** (parts of the picture the settings ask to be traced finer), and a picture of where the trace differs |
| Palette survey | the picture reduced to a few colours, as a first palette |
| Kind | the colour, line and gradients that suggest what kind of picture an artwork is |

Each is available, as `kento rectify`, `kento draw`, `kento compare`, `kento score`, `kento survey` and `kento measure`.

It is not a general image library, and it does not use the GPU: floating-point results on a GPU vary by driver and hardware, which is the drift this program exists to remove.

## Try it

| Command | What it writes |
|---|---|
| `kento init` | starter settings for an original, as JSON |
| `kento pixels` | an original's ink grid and masks, as [netpbm](https://netpbm.sourceforge.net/doc/) files: uncompressed pictures, PGM for grey and PPM for colour |
| `kento curves` | the grids `pixels` wrote, traced as JSON layers of SVG path data |
| `kento trace` | both stages in one go: an original to a trace, as JSON or SVG |
| `kento decode` | an original's own pixels, as a PPM |
| `kento rectify` | an original as kento sees it, at any size, as a PPM |
| `kento draw` | a trace drawn as a PPM, or one of its layers as a PGM |
| `kento svg` | a trace as a standalone SVG |
| `kento compare` | where two traces differ, as a PPM and a line of JSON |
| `kento score` | traces, the ink grid or a picture scored against their original, as JSON |
| `kento survey` | a first palette for an original, as JSON |
| `kento measure` | what kind of picture an original is, as JSON |

kento comes as a native binary for Linux and macOS, as `kento.wasm`, one WebAssembly file that runs the same on every machine, or as a crate on crates.io to build with Rust. To try it without installing anything, open [the page](https://tcrossland.github.io/kento/), which also gives the commands that make the same trace here. To see what it makes first, [the gallery](https://tcrossland.github.io/kento/docs/artworks/) shows paintings and prints traced.

**A native binary.** From 0.6.0, releases carry kento built for Linux on x86_64 and aarch64, linked statically so it runs on any distribution, and for macOS on Apple silicon, each held to the same bytes as every other build before it is attached. Download the archive for your machine and its SHA-256 from the [latest release](https://github.com/tcrossland/kento/releases/latest), check it, unpack it and run it:

```bash
target=aarch64-apple-darwin && curl -fLO "https://github.com/tcrossland/kento/releases/latest/download/kento-$target.tar.gz" && curl -fLO "https://github.com/tcrossland/kento/releases/latest/download/kento-$target.tar.gz.sha256" && shasum -a 256 --check "kento-$target.tar.gz.sha256" && tar -xzf "kento-$target.tar.gz" && "./kento-$target/kento" --help
```

On Linux, set `target` to `x86_64-unknown-linux-musl` or `aarch64-unknown-linux-musl`; `sha256sum --check` does the same as `shasum`. The macOS binary isn't signed: macOS refuses one downloaded with a browser until `xattr -d com.apple.quarantine kento-aarch64-apple-darwin/kento` clears its quarantine (`curl` sets none). To run it as `kento`, as the commands below do, put its folder on your `PATH`, here for this shell session:

```bash
export PATH="$PWD/kento-$target:$PATH"
```

**With Wasmtime.** Install [Wasmtime](https://wasmtime.dev), then download `kento.wasm` and its SHA-256 from the [latest release](https://github.com/tcrossland/kento/releases/latest) and check it:

```bash
curl -fLO https://github.com/tcrossland/kento/releases/latest/download/kento.wasm && curl -fLO https://github.com/tcrossland/kento/releases/latest/download/kento.wasm.sha256 && shasum -a 256 --check kento.wasm.sha256
```

On Linux, `sha256sum --check kento.wasm.sha256` does the same. To run it as `kento`, as the commands below do, define a shell function, which lasts for this session:

```bash
kento_wasm="$PWD/kento.wasm" && kento() { wasmtime run --dir . "$kento_wasm" "$@"; } && kento --help
```

Wasmtime lets kento see only the folders you grant it with `--dir`, here the current one, so run it from a folder that holds the settings, the original and the output.

**With Cargo.** With Rust 1.100 or later, this installs the `kento` command:

```bash
cargo install kento --locked
```

`--locked` builds it with the versions of its dependencies that kento is tested with, which the same bytes are promised for. In a clone of this repository, `cargo build --release` builds `target/release/kento` the same way; `export PATH="$PWD/target/release:$PATH"` puts it on your `PATH` for this session.

**A first trace.** With `kento` set up as above, trace *The Great Wave* as an SVG, from the root of a clone of this repository and with no settings file:

```bash
kento trace tests/fixtures/great-wave.jpg -o great-wave.svg
```

With no settings file, `trace` uses the settings `kento init` writes: the **frame** (the size the trace is drawn at) from the picture, at most 1600 pixels on its longest side, and four inks from a survey of it, laid lightest first, the lightest as the paper, each pixel going to its nearest ink in Oklab. `--inks N` asks for another number. To tune them, write them to a file, edit it, and trace with it:

```bash
kento init tests/fixtures/great-wave.jpg -o great-wave-settings.json --inks 6 && kento trace great-wave-settings.json tests/fixtures/great-wave.jpg -o great-wave.svg
```

Then trace it with one of the test settings, which add a line and a spray:

```bash
kento trace tests/fixtures/curves/jpeg-line-spray/settings.json tests/fixtures/great-wave.jpg -o great-wave.json
```

`trace` writes the trace: JSON layers of SVG path data, the same text as comic-spec's Python wrote in `tests/fixtures/curves/jpeg-line-spray/trace-0.json`. [`schema/trace.schema.json`](https://github.com/tcrossland/kento/blob/main/schema/trace.schema.json) describes the format.

**The stages one at a time.** The same trace in two steps, the grids kept in between:

```bash
kento pixels tests/fixtures/curves/jpeg-line-spray/settings.json tests/fixtures/great-wave.jpg -o out && kento curves tests/fixtures/curves/jpeg-line-spray/settings.json out -o great-wave.json
```

`pixels` writes the ink grid and the masks to `out/` as netpbm files (add `--stages` to keep every picture on the way), and `curves` traces them (add `--stages <dir>` for each layer's loops, corners and cubics as text).

**Within a budget.** The coarseness search: `curves` with `--budget` writes the finest trace of at most that many bytes, trying curves coarser than the settings ask for, up to 8 times as coarse, until one fits:

```bash
kento curves tests/fixtures/curves/jpeg-line-spray/settings.json out -o great-wave-small.json --budget 40000
```

It prints how many times coarser than the settings the trace is, here `{"by":1.1204377524096065}` for 38,056 bytes where the settings alone give 46,267. `--finest 0.5` lets it try curves up to twice as fine as the settings', to use a larger budget. A budget even the coarsest trace is over is refused.

**The original's pixels.** The original as kento decodes it, at its own size and with no settings applied, as a binary PPM:

```bash
kento decode tests/fixtures/great-wave.jpg -o great-wave-decoded.ppm && shasum -a 256 great-wave-decoded.ppm
```

The hash is of the pixels, not the file: it stays the same when a server changes a picture's metadata, or codes the same JPEG data another way, and a trace made with the same settings stays the same too. A picture resized, or compressed again with loss (a JPEG saved again, say), has other pixels, and another hash. A colour profile, an EXIF orientation and an alpha channel are left out, since kento ignores them.

**The reference.** The original rectified as `pixels` rectifies it, and resized to 400 × 269 pixels (to the frame's size without `--size`), as a binary PPM:

```bash
kento rectify tests/fixtures/curves/jpeg-line-spray/settings.json tests/fixtures/great-wave.jpg -o great-wave.ppm --size 400x269
```

**The drawing.** The trace drawn at the same size, each layer filled over the ones below it (at the trace's own size without `--size`), and its line alone as a PGM of how much of each pixel it covers:

```bash
kento draw great-wave.json -o great-wave-drawn.ppm --size 400x269 && kento draw great-wave.json -o great-wave-line.pgm --size 400x269 --mask line
```

**The SVG.** The trace as a standalone SVG a browser opens, each layer a path with its fill, filled even-odd:

```bash
kento svg great-wave.json -o great-wave.svg
```

**Two traces compared.** Two of the test traces of the same picture, one with its points rounded to whole units and one to tenths, drawn at 600 × 400 and compared: the first is faded toward white where the second draws the same pixel, and marked in red where it doesn't. It prints the pixels that differ and their share of the whole, here `{"changed":18355,"share":0.07647916666666667}`. Traces of different sizes need `--size`:

```bash
kento compare tests/fixtures/curves/jpeg-line-spray/trace-0.json tests/fixtures/curves/jpeg-line-spray/trace-1.json -o great-wave-compared.ppm --size 600x400
```

**The scores.** The trace from the steps above scored against its original, with its line against the line `pixels` wrote to `out/`; then, with no trace, the ink grid against the picture it was sorted from:

```bash
kento score tests/fixtures/curves/jpeg-line-spray/settings.json tests/fixtures/great-wave.jpg great-wave.json --line out/line.pgm && kento score tests/fixtures/curves/jpeg-line-spray/settings.json tests/fixtures/great-wave.jpg
```

Each prints a line of JSON, every score 0 for the same picture but `kept`, which is 1: `colour`, the root mean square difference times 100 in [CIELAB](https://en.wikipedia.org/wiki/CIELAB_color_space), a colour space made to match how the eye tells colours apart; `structure`, the structural dissimilarity, (1 − SSIM)/2, where [SSIM](https://en.wikipedia.org/wiki/Structural_similarity_index_measure) measures how alike two pictures are, a neighbourhood at a time; `accents`, `colour` over the original's most saturated hundredth; `focus`, over the settings' focus boxes, each scored on its own (the boxes together may cover at most four times the frame, each box and the frame counted with 5 pixels more every way); and `line`, how much of the original's line the trace's covers (`kept`) and how much of the trace's lies off it (`stray`). Given several traces of one original, `score` prints a line for each in the order given, and decodes and rectifies the original once.

**Where the trace differs.** The same score, also writing a picture at the frame's size of where the trace differs from its original: black where they are the same, and lighter as the colours grow apart in CIELAB, white from half of black from white on. The scale is the same for every picture, so two can be compared:

```bash
kento score tests/fixtures/curves/jpeg-line-spray/settings.json tests/fixtures/great-wave.jpg great-wave.json --diff great-wave-diff.pgm
```

**A tracer's rendered output.** `--picture` scores a tracer's rendered output against the original in place of a trace: a PNG or JPEG at the frame's size. Here `rsvg-convert` (from librsvg) renders the SVG from the steps above at the settings' frame, 600 × 400, on white. A picture with any pixel that isn't opaque is refused, since what lies behind it is unknown, so render on a background. The scores are the trace's, but for the renderer's antialiasing, and there is no `line`, since a picture has no layers. `--diff` works with it as with a trace:

```bash
rsvg-convert -w 600 -h 400 -b white great-wave.svg -o great-wave-drawn.png && kento score tests/fixtures/curves/jpeg-line-spray/settings.json tests/fixtures/great-wave.jpg --picture great-wave-drawn.png
```

**A palette survey.** The original's colours at 400 pixels wide, smoothed by a 3 × 3 median and reduced to at most 8, as a first palette to choose inks from; then 8 of 64 colours chosen for being far apart as well as common, so that a small shape in a colour of its own keeps an ink; then 2 colours to add to the settings' inks, chosen the same way from 64 over its focus boxes alone; then up to 4 colours to add to the settings' inks for the pixels they get wrong in hue, so a small subject in a colour of its own gets one:

```bash
kento survey tests/fixtures/curves/jpeg-only/settings.json tests/fixtures/great-wave.jpg --colours 8 --size 400x267 && kento survey tests/fixtures/curves/jpeg-only/settings.json tests/fixtures/great-wave.jpg --colours 64 --size 400x267 --accents 8 && kento survey tests/fixtures/curves/jpeg-only/settings.json tests/fixtures/great-wave.jpg --colours 64 --size 400x267 --focus --more 2 && kento survey tests/fixtures/curves/jpeg-only/settings.json tests/fixtures/great-wave.jpg --colours 64 --size 400x267 --hues 4
```

Each prints a line of JSON: `pixels`, how many were counted, and `colours`, each `#RRGGBB` with its count of the pixels nearest it, lightest first (those `--more` and `--hues` add in the order chosen). The colours come from Wu's quantiser (Xiaolin Wu, *Graphics Gems II*, 1991), which cuts the colour cube where the variance left is least, worked here in integers; colours alike in the top six bits of every channel share a box of the quantiser, though each pixel is counted under the colour nearest it.

**The kind.** The original measured at 600 pixels wide, as comic-spec measures it to suggest which kind of picture it is:

```bash
kento measure tests/fixtures/curves/jpeg-only/settings.json tests/fixtures/great-wave.jpg --size 600x400
```

It prints a line of JSON: `colour`, the middle pixel's chroma (max − min of its channels), over 255; `line`, the share of pixels darker than the median of their 9 × 9 neighbourhood by over 9%; and from the gradients by central differences after a 3 × 3 median, `edge`, the one a tenth of pixels exceed, and `texture`, the middle one, each over 510 as comic-spec scales them, so at most about 0.71; and `spread`, the steepest tenth's share of them all. The picture is rectified as the settings say, levels and saturation included: to measure an original as comic-spec does, give settings with no `rectify.levelled` and a `rectify.saturation` of 100, its default.

**Settings.** A JSON object, with every size in pixels:

- `version`: 1;
- `frame`: the width and height the trace is drawn at;
- `inks`: the flat colours as `#RRGGBB`, the paper first;
- `blocks`: the size the picture is sorted into inks at, and its `median` and `mode` windows (`inks` and `blocks` are needed by `pixels`, `curves` and `trace`, and by `score` without a trace; `rectify`, `survey` and `measure` don't need them, and `decode` and `draw` read no settings);
- optionally `space`, the colour space the nearest ink is found in (`sRGB` or `Oklab`), and `rectify` (crop, perspective, levels, saturation);
- optionally `key` (how the picture is read for the masks), and `line` and `spray`, the masks themselves;
- `names` (each ink's layer name) and `curves` (how finely each layer is traced, and in `focus`, boxes to trace finer still), which `curves` and `trace` read and `pixels` ignores.

`kento init` writes a first set to start from. Unknown keys are refused, as is a file over 1 MiB. Each field is described in [`src/settings.rs`](https://github.com/tcrossland/kento/blob/main/src/settings.rs), and `tests/fixtures/curves/*/settings.json` hold examples.

**Refusals.** A command kento refuses exits 1, or 2 for a mistake in its arguments, and writes `kento: ` and the reason to standard error. With `--errors json`, given anywhere among a command's arguments, it writes the reason as one line of JSON instead: its kind, the message, and where kento knows them, the layer, the limit and the sizes, so a caller needn't read them out of the words. Under WASI 0.2 a program's exit is only success or failure, so this is how a caller running `kento.wasm` tells one refusal from another:

```json
{"refused":"budget","message":"budget: the coarsest trace, 8 times as coarse, is 1066 bytes, over the budget of 1065","coarsest":1066,"budget":1065}
```

The kinds and their fields are listed in [the architecture page](https://github.com/tcrossland/kento/blob/main/docs/architecture.md#refusals-as-json).

## As a library

`cargo add kento` adds the tracing engine to a Rust project. This traces an original and writes it as an SVG:

```rust,no_run
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let settings = kento::settings::parse(&std::fs::read_to_string("settings.json")?)?;
    let trace = kento::trace(std::fs::read("original.jpg")?, &settings)?;
    std::fs::write("trace.svg", kento::svg::svg(&trace))?;
    Ok(())
}
```

`kento::starter` writes settings to begin from. The two stages, the coarseness search and the measures are functions too, each documented with an example at [docs.rs/kento](https://docs.rs/kento). Bad input is refused with an `Error`. [`examples/`](https://github.com/tcrossland/kento/tree/main/examples) holds three longer ones, run in a clone with `cargo run --release --example trace` (or `score`, or `survey`).

kento is a tracer, not a general image library, so its image operations are not public. It pins the exact versions of `image`, which decodes PNGs, and `libm`, which decides its floats, so a project that needs a newer version of either can't add kento until a release moves the pin. JPEGs are decoded by [kento-jpeg](https://github.com/tcrossland/kento-jpeg), kento's own crate, which isn't pinned.

## First user

[comic-spec](https://github.com/tcrossland/comic-spec) draws comic strips from text and can hang a traced artwork in a panel. Its tracer, `scripts/trace_art.py`, runs both stages through `kento.wasm` in process, with the `wasmtime` Python package ([ADR 0002](https://github.com/tcrossland/kento/blob/main/docs/design/0002-comic-spec-runs-kento-wasm.md)).

## Licence

[Apache License 2.0](https://github.com/tcrossland/kento/blob/main/LICENSE).

A built kento includes [kento-jpeg](https://github.com/tcrossland/kento-jpeg), whose licence is `Apache-2.0 AND IJG`: this software is based in part on the work of the Independent JPEG Group.
