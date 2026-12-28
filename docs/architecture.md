# Architecture

kento traces a scanned artwork into flat vector shapes, and gives the same bytes for the same original and settings
on every machine. This page describes how the code is laid out and how each step keeps its output the same across
platforms. For what kento does and how to run it, see the [README](../README.md). The rules every change must keep
are under Invariants in [`CLAUDE.md`](../CLAUDE.md). The reasons behind the larger choices are in the
[design decisions](design/README.md) and in the Decisions sections of the archived plans: the
[pixel stage](plans/archive/pixel-stage.md), [curve fitting](plans/archive/curve-fitting.md), the
[coarseness search](plans/archive/coarseness-search.md) and the
[advisory measures](plans/archive/advisory-measures.md).

Last updated 2026-12-28, with both stages, `kento trace`, the coarseness search, `kento rectify`, `kento draw`,
`kento svg`, `kento compare`, `kento score`, `kento survey` and `kento measure` complete, hashed, and checked in
Wasm too: the measures that guide a person's choice of settings ([ADR 0003](design/0003-kento-takes-the-advisory-measures.md)).
`kento init` writes starter settings, which `kento trace` uses when it is given no settings file, and `kento decode`
writes an original's own pixels.

## Two stages

Tracing runs in two stages, and each can be run on its own; `kento trace` runs both in one process:

1. **Pixel work** turns the original into an **ink grid**, each pixel one of a few flat colours (the
   **inks**), and masks for the key line and the spray. This is `kento pixels`.
2. **Curve fitting** follows the edges of each ink and mask and fits them with Bézier curves, giving SVG path
   data. This is `kento curves`, which writes the trace.

`kento trace <settings.json> <original> -o <trace.json>` hands the pixel stage's grids to the curve stage in
memory, as the same PGM bytes `pixels` writes, so its trace is the one `pixels` then `curves` write; the stage test
checks that on every curve case. It checks that the settings have `curves` and `names` before it decodes the
original, and keeps no stages: run the two commands for those. Given only an original, `kento trace <original> -o
<out>` traces it with the settings `kento init` would write (see [Starter settings](#starter-settings)), and with
`-o` ending in `.svg`, in any case, it writes the trace as `kento svg` would; otherwise it writes the trace's JSON.

Every command reads one settings file, version 1, which `settings::parse` reads and checks before any pixel work. Each library entry point checks its settings again with `settings::check`, for a caller who changed them after `parse`.
[`schema/settings.schema.json`](../schema/settings.schema.json) describes it, so a caller can check a file before
running kento. The schema says what JSON Schema can: each key, its type and bounds, and what one key needs of
another. Its description lists what only the parser checks, such as an index naming an ink that isn't there or
corners that aren't convex.

The trace's format is kento's ([ADR 0001](design/0001-kento-owns-the-trace-format.md)), and
[`schema/trace.schema.json`](../schema/trace.schema.json) defines it: a width and a height, and layers from the
bottom up, each a name, a `#RRGGBB` fill and SVG path data.

## Starter settings

`kento init <original> -o <settings.json> [--inks N]` writes settings to start from, as the browser page makes
them when it opens a picture: the page asks the library for them (`kento::starter`), so the two agree.
`src/starter.rs` chooses them:

- **The frame** is the decoded picture's size, its longest side at most 1,600 pixels (`starter::LONGEST`) and the
  other scaled to keep its shape. The size is kento's decoded one, so an EXIF orientation is ignored, as
  everywhere else.
- **The inks** are a survey of the picture, as `kento survey` makes one with no `rectify`, at most 400 pixels
  wide in the frame's shape, with N colours (4 if `--inks` isn't given, 2 to 256). They are laid lightest
  first, as the survey lists them, so the lightest is the paper. Each ink's layer covers every ink laid after
  it, so where two inks meet, the edges of the layers between them fall there too, and anti-aliasing blends
  those inks into the edge. Laid by lightness, they lie between the two in tone; laid by how common they are, a
  dark ink between two light ones would darken the edge where the light ones meet. A picture with fewer
  colours gets fewer inks, and one with fewer than two is refused. They are named `paper`, `ink-1`, `ink-2` and
  on.
- **The colour space** is Oklab (`"space": "Oklab"`): each pixel goes to its nearest ink in Oklab, not in sRGB. In a
  trial on 33 pictures, the bench's artworks and 16 photographs, it scored better than sRGB on 21 at no more bytes,
  on 12 of the 16 photographs, and level on the artworks, at the same time and a median 1.5% more bytes.
- **The blocks** are at most 300 pixels wide in the frame's shape, with a median and a mode of 3; **the curves**
  have a grid of 2, a tolerance of 1.3 and a smallest patch of 12.

Every size is a whole number of pixels, a side scaled as `(2 × side × to + from) / (2 × from)` in integers, so
halves round up and no float decides it; the survey is integer throughout. The settings are written as the page
writes them, JSON indented by two spaces with a newline at the end, so the same original gives the same bytes on
every machine. What `init` writes passes the checks `trace` makes. The original is decoded once for them; a
`trace` without a settings file decodes it again to trace it.

The page's control for the number of inks asks the library for the same choice, `kento::starter_inks`, at the
frame it has and its `rectify`.

## The original's pixels

`kento decode <original> -o <picture.ppm>` writes the original as kento decodes it, before any setting is applied:
8-bit RGB at its own size, as a binary PPM. These are the bytes of `1-decoded.ppm`, which `pixels --stages` writes, and
the stage test checks that on every pixel case. It takes no settings, and holds the original to the same limits as
every other command.

It is for telling whether two files are the same picture. A server may send a picture with other metadata, or with the
same data coded another way (a baseline JPEG made progressive, say), and the files' hashes then differ where the PPMs'
don't. Everything kento makes from an original it makes from these pixels, so two files with one PPM give the same
trace from the same settings. The PPM's header holds the size, so a hash of the whole file covers that too.

What kento ignores, the PPM leaves out: a colour profile, an EXIF orientation and a PNG's alpha channel. Two files that
differ only in those give one PPM, though a viewer may show them differently. A JPEG's Adobe marker is different: it
says how the colour is coded, so a file that loses it can have other pixels. A picture resized, or compressed again
with loss (a JPEG saved again, say), has other pixels too, and another PPM.

A hash of the PPM can be stored. A JPEG's pixels are fixed by kento-jpeg's reference and not by a release of kento: for
a grey, YCbCr or RGB file the PPM is the one libjpeg-turbo 3.2.2's `djpeg -rgb -ppm` writes. An 8-bit PNG's are the
file's own. Only a 16-bit PNG's could move, with the pinned `image` that reduces them to 8 bits. kento writes no hash
itself: a caller has a program or a library for that, and the PPM can also be compared or looked at.

## The measures

Beside the two stages, kento makes the measures that guide a person's choice of settings, each the same bytes on
every machine ([ADR 0003](design/0003-kento-takes-the-advisory-measures.md)).

`kento rectify <settings.json> <original> -o <picture.ppm> [--size WxH]` decodes and rectifies the original as the
pixel stage does, and resizes it to the size asked for, or the frame's, with the same Lanczos3: at the blocks'
size it writes the bytes of `3-blocks-sized.ppm`, which the stage test checks on every pixel case. It is the
**reference** a trace is measured against. Its settings need neither `inks` nor `blocks`, which the pixel and
curve stages refuse to go without before they read anything; the size is held to the bounds of the settings'
sizes before the original is read. See [Making the reference](#making-the-reference).

`kento draw <trace.json> -o <picture.ppm> [--size WxH] [--mask <layer>]` draws a trace as a picture: the other
half of every score. It reads the trace as untrusted, in the form the schema above gives and kento writes, and
fills each layer even-odd, anti-aliased, over the layers below it, at the size asked for or the trace's own width
and height. Each axis is scaled on its own, so the picture is the size asked for exactly. With `--mask` it writes
one layer's coverage alone, 0 to 255, as a PGM. Every step is integer, so it draws the same bytes everywhere; on
the curve fixtures it differs from `rsvg-convert`'s drawing by less than 0.2 levels in 255 on average, at the
edges. See [Drawing a trace](#drawing-a-trace).

`kento svg <trace.json> -o <picture.svg>` writes a trace as a standalone SVG: each layer a path with its fill and
`fill-rule="evenodd"`, in a view box of the trace's width and height. The bytes are those comic-spec's `svg`
wrote, so it can stand in for it. It reads the trace as `draw` does, path data included (`draw::formed`), and
refuses with the same message what a plain `draw` refuses as out of form (`draw --mask` reads only its layer's
path data). In that form no fill or path data holds a byte
XML would need escaped, and names aren't written. It draws nothing, so the bounds that are a drawing's (the size,
`MOST_DRAW_STEPS`, a point's reach) don't apply.

`kento compare <a.json> <b.json> -o <picture.ppm> [--size WxH]` draws two traces as `draw` does and compares them
a pixel at a time, as comic-spec's `--diffs` pictures do: what a change of settings did to a trace. See
[Comparing two traces](#comparing-two-traces).

`kento score <settings.json> <original> [<trace.json>...] [--line <line.pgm>] [--diff <picture.pgm>]` scores a
trace against the original it was traced from, as a line of JSON on standard output: the trace drawn at the frame's
size against the reference at it. The trace is drawn, and its line compared, before the original is read. Given
several traces of one original, it scores each against one reference, a line each in the order given, the original
decoded and rectified once. Every trace's form, its path data included, is checked before the original is read,
and the first is drawn before it too. What depends on the size a trace is drawn at, a point too far from the canvas
and the drawing's steps, is found for a later trace only after the original is read. It holds one drawing
at a time and writes nothing unless every trace is scored, and a refusal about one of several names it. With
`--diff`, which takes one trace, it also writes where the two differ, as a picture. Without a trace it scores the ink
grid `pixels` sorts, painted in its inks, against the picture it was sorted from: what the inks and the smoothing
cost before anything is traced. See [Scoring a trace](#scoring-a-trace).

`kento survey <settings.json> <original> --colours N [--size WxH] [--focus] [--accents N | --more N | --hues N]`
suggests a first palette, as a line of JSON on standard output: the reference at the size asked for, the frame's if
none is, smoothed by a 3 × 3 median and reduced to at most N colours, each with the count of pixels nearest it,
lightest first. With `--focus` only the pixels in the settings' focus boxes are counted. `--accents` writes some of
those colours, chosen to keep the picture's accents, `--more` some to add to the settings' inks, and `--hues`
colours to add to the inks for the pixels they get wrong in hue. Its settings need no inks or blocks, but for
`--more`. See [Surveying a palette](#surveying-a-palette).

`kento measure <settings.json> <original> [--size WxH]` measures what kind of picture an original is, as a line of
JSON on standard output: five numbers of the reference at the size asked for, the frame's if none is, its levels
and saturation included. Its settings need no inks or blocks. See [Measuring a picture](#measuring-a-picture).

The sections below take the two stages, then the measures in the order above; the modules, the errors and
limits, how each step stays the same everywhere, and the tests come last.

## The pixel stage

`kento pixels <settings.json> <original> -o <dir>` reads its settings, decodes the original, and makes the ink
grid from it, and the line and the spray when the settings ask for them. Each step's picture is a **stage**;
`--stages` writes them all, numbered in the order they are made, and two made from the same picture share a
number. Without it no copies are made to write, which saves their memory.

### The ink grid

```text
original (JPEG or PNG)
  │ decode
  ▼
1-decoded.ppm
  │ rectify: crop, corners,
  │ levels, saturation
  ▼
2-rectified.ppm
  │ resize, Lanczos3
  ▼
3-blocks-sized.ppm
  │ median
  ▼
4-median.ppm
  │ nearest ink
  ▼
5-mapped.pgm
  │ mode
  ▼
6-mode.pgm
  │ inks kept to boxes
  ▼
blocks.pgm
```

When the settings keep some inks to boxes (`only`), the nearest-ink and mode steps run a second time over the
other inks (`5-free-mapped.pgm`, `6-free-mode.pgm`). Outside its boxes, a kept ink's pixels take their ink from
that second grid.

Without `only`, the ink grid is a copy of the mode's grid, kept so that `6-mode.pgm` can be written. Dropping it, by
moving the mode's grid into the ink grid in `blocks::sorted`, was measured on 2026-12-17 on macOS aarch64, at the
largest blocks the bounds allow: 16,384 × 6,103 blocks, 256 inks, median 7 and mode 7, from `great-wave.jpg`.
Natively it lowers the maximum resident size from 1,103 MB to 1,003 MB, the copy's 100 MB, so the copy sits at the
peak. `kento.wasm` needs 832–896 MiB of linear memory either way, so its peak is elsewhere. The copy stays: the
saving is native only, and it is 9% of a peak well below the 2.53 GB that rectifying a 150-megapixel PNG takes
(see [Making the reference](#making-the-reference)).

### The line and the spray

When the settings have a `key`, the rectified picture is also resized to the key's size. When they also have a
`line` or a `spray`, that picture is compared with its own neighbourhood:

```text
3-key-sized.ppm
  │ grey, Rec. 709 luma
  ▼
4-key-grey.pgm
  │ median, key.smooth
  ▼
5-key-smoothed.pgm
  │ median, key.window
  ▼
6-key-around.pgm
  │ smoothed against around,
  │ each way, 0 if not over
  ▼
7-key-dark.pgm      7-key-light.pgm
  │ threshold         │ threshold
  ▼                   ▼
line.pgm            8-key-flecks.pgm
                      │ kept over the
                      │ spray's inks
                      ▼
                    spray.pgm
```

The **line** is the pixels darker than their neighbourhood by more than `line.threshold`. The **spray** is the
pixels lighter than it by more than `spray.threshold`, kept only where the ink grid under them is one of
`spray.over`.

### The outputs

`blocks.pgm` holds one byte a pixel, each the ink's index in the settings' `inks`, the first being the paper.
`line.pgm` and `spray.pgm`, when asked for, are masks at the key's size, each pixel 0 or 1. The library gives
the three as `Grids`, pictures in memory, and `Pixels::files` writes them as these files.

## The curve stage

`kento curves <settings.json> <dir> -o <trace.json>` reads the grids one at a time and traces a layer from each
level of `blocks.pgm` (each ink after the paper, covering every later ink too) and from each mask. The paper's
layer is the frame's rectangle. Each other layer starts as **loops**: the closed boundaries of its pixels, as pixel
corners, with the pixels on the right, so a patch runs clockwise and a hole anticlockwise. Where two patches meet
at a corner the walk turns right, which keeps them separate loops. The loops and their corners come in the order
comic-spec's Python fitter gives them, because it is the order of the trace's subpaths.

Each loop is then fitted with cubic Béziers, by a port of the same fitter. The loop's **corners** are the points of
its Douglas-Peucker skeleton where it turns by more than 55°; each run between two corners is fitted by Schneider's
least squares and split where it strays furthest, until every piece is within the tolerance. A loop of ten points
or fewer is drawn straight from point to point, and a run with a point in a focus box is fitted `detail` times
closer.

A loop under the layer's least area is left out, unless it has a point in a focus box and is at least the focus's
smaller area. Each loop kept is written as one closed subpath of **path data**: coordinates rounded once, halves to
even, to whole numbers of the last decimal place, then relative segments, with `h`, `v` or `l` for a cubic that is
exactly a line once rounded. The layers, each a name, a fill and its path data, are written as compact JSON.

`--stages <dir>` writes each layer's loops, the indices of their corners and their cubics as text, a file each
and a loop a line, with each cubic's floats as their 16 hexadecimal digits so two fitters can be compared bit for
bit. Every loop is written, whether or not the trace keeps it.

`--work` writes to standard error what fitting each layer took, a line of JSON each: the loops fitted, the longest
in points, the points held (those of every loop taken past the area test), the points the skeleton and the fit
visited, and the seconds spent in each. The counts are the same on every machine, and are what the work limits
count (see [Errors and exit codes](#errors-and-exit-codes)); the seconds are not, and never reach the trace.
The clock is read only when `--work` asks for it. With `--stages` too, every loop is fitted, those the trace leaves
out as well, and counted.

`curves.coarseness` (1 if not given) traces every layer that many times as loosely: each tolerance used is the
setting times the coarseness, and each area the setting times it twice, in that order, as comic-spec's `sizes`
works them out, so kento's doubles are Python's. In a focus, the line's or the spray's `speck` is the least area
kept at any coarseness: a patch there is kept from the area over the focus's `detail` squared, or the speck if
that is larger, as comic-spec's `layers` takes it. `least`, the other way to set that area, is used as given.

### The coarseness search

`kento curves ... --budget <bytes> [--finest <by>]` writes the finest trace of at most `<bytes>`, as comic-spec's
`within` finds it, and prints `{"by":…}`, how many times coarser than the settings it is. It tries the coarsest,
eight times the settings' coarseness (refused if even that is over the budget), then the finest, `--finest` times
it (1 if not given, and from 0.001 to 8), kept if it fits; then it halves the range seven times by the geometric
mean, a correctly rounded square root, keeping the finest try that fits. `tests/fixtures/curves/budgets.json`
holds twelve searches made by comic-spec's own `within`, which kento matches trace for trace and `by` bit for bit.

The tries differ only in their tolerances and areas, so the grids are read and each layer's loops found once, at
the finest coarseness the search can try (every try is at least that coarse, and every area threshold grows with
the coarseness), and each try fits them at its own. What is kept of a loop is its area, its midpoints, whether
it touches a focus box, and its sharp corners, which no tolerance changes; of a small patch outside every box,
which no try keeps, only its area and its count of points. The best try so far is kept as layers, and the trace
written once at the end.

## Making the reference

`kento rectify` runs the pixel stage's first steps, decoding, rectifying and resizing, and writes the picture.
Its time and memory grow with the original and the size asked for, each held to its bounds. At the largest,
measured as the scores are below:

| Run | Native | `kento.wasm` |
|---|---|---|
| A 100-megapixel JPEG of noise at 10,000 × 10,000 | 4.5 s, 1.97 GB | 5.7 s, 2.01 GB |
| The same at 16,384 × 6,103, the widest size allowed | 4.0 s, 1.50 GB | 5.1 s, 1.54 GB |
| A flat 16-bit RGBA PNG of 150 megapixels at 10,000 × 10,000 | 3.2 s, 2.53 GB | 4.2 s, 3.15 GB |

## Drawing a trace

`src/draw.rs` draws a trace in five steps, each in integers:

1. **Reading.** The file is refused over `MOST_TRACE_FILE` (the path data a trace may hold, 256 MiB, and a
   mebibyte more), and read no further. The JSON must be the schema's: at least one layer, its names plain, its
   fills in capitals, and its numbers in their shortest form with at most four decimals, each read as a whole
   number of 10^-4 units. A number past 64 bits is refused as too long. `read` checks the JSON and `walk` the path
   data's grammar, a step at a time, which `kento svg` uses too.
2. **Scaling.** Each point is scaled to 1/256 of a pixel, `x × W × 256 / (width × 10^4)`, rounded once. A point,
   control points included, more than 2^32 pixels from the canvas is refused.
3. **Flattening.** A cubic becomes n lines at even steps of its parameter, n the least power of two that keeps
   it within 1/16 of a pixel of them by Wang's bound, at most 1,024. Times n³, each point is a polynomial in the
   step with whole coefficients, walked by forward differences exactly and rounded by a shift.
4. **Coverage.** Each line is clipped to the canvas' rows, cut where it crosses its left and right edges, the part
   to the left moved onto the left edge and the part to the right dropped, then walked a row and a cell at a
   time, as FreeType's rasteriser does. Each piece adds the area it covers to its cell, and the rest of its rise
   to the next, in one buffer of `i32` a pixel. A running sum along each row gives each pixel's area in units of
   2^-17 of a pixel, folded even-odd: modulo two whole pixels, mirrored above one. The buffer wraps, which the fold
   allows, as 2^32 is a multiple of 2^18. The fold is of a pixel's mean winding, as FreeType's is, so it is exact
   where a pixel holds at most two windings next to each other, such as a loop's 1 and its hole's 0 or 2. Where
   three meet in one pixel, as where loops cross or a ring is thinner than a pixel, that pixel can be far off.
   kento's own loops don't cross.
5. **Laying.** Each layer's fill is laid over what is below it a channel at a time in sRGB, as cairo lays it,
   `(below × (2^17 − c) + fill × c + 2^16) >> 17`, over black before the paper.

A run is held to `MOST_DRAW_STEPS`, 2^32 steps, counted the same on every platform: a step for each byte of path
data and for each pixel of each layer emptied and again laid, 40 for each point read and scaled, 12 for each line
and 6 for each piece of a line within a cell. Each step is about a nanosecond in `kento.wasm`, whatever the work,
so the limit bounds a drawing's time. Reading the file and its JSON is left out of the count, and bounded by the
file's length: 0.2 s for one long path, and 1.6 s in `kento.wasm` for the most layers a file can hold, 7.2 million
empty ones. A refusal quotes at most 64 characters of the trace's own text, escaped. Measured on macOS aarch64 with
the release binary and `kento.wasm` under Wasmtime:

| Run | Steps | Native | `kento.wasm` |
|---|---|---|---|
| 21 layers each covering 100 megapixels | 98% | 3.1 s, 702 MB | 3.8 s, 777 MB |
| One layer of long diagonals across 100 megapixels | 99% | 2.4 s, 703 MB | 4.8 s, 722 MB |
| 256 MiB of path data, unit squares on a small canvas | 92% | 1.8 s, 539 MB | 4.8 s, 558 MB |
| 256 MiB of path data, segments that go nowhere | 88% | 1.7 s, 539 MB | 3.6 s, 558 MB |
| Cubics of 1,024 lines each, off a small canvas | refused | 1.5 s, 18 MB | 4.0 s, 37 MB |
| 250 MiB of path data on 100 megapixels | refused | 1.6 s, 926 MB | 3.9 s, 1,245 MB |
| 7.2 million empty layers on 100 megapixels | refused | 2.8 s, 1,453 MB | 3.4 s, 1,614 MB |

The last row is the most memory a drawing holds: every layer is parsed and held before the first is drawn, and
the shortest layer is 37 bytes. That is about 38% of `kento.wasm`'s 4 GiB. `kento compare` holds more, as
[Comparing two traces](#comparing-two-traces) says.

### Comparing two traces

`draw::compare` draws two traces in colour at one size, the size asked for or else their frame, and compares the
drawings a pixel at a time. Without a size, traces whose frames differ are refused, since one stretched over the
other would differ everywhere. Any change counts, an anti-aliased edge's included: the same path data in the same
inks draws the same pixels, so a pixel that differs is one the change moved. The picture is the first drawing,
each pixel the two share faded toward white, `v + round((255 − v) × 0.7)` with the product rounded half to even,
and each pixel they don't share marked `#E0102F`. That is comic-spec's `difference_pixels` (`--diffs`), and the
test checks the picture's bytes against what it makes of kento's drawings of each case's two traces. Its line of
JSON gives the pixels that differ, `changed`, and their share of the whole, `share`.

Both traces are read as `draw` reads one, each from a file of at most `MOST_TRACE_FILE`, and the two drawings
share one run of `MOST_DRAW_STEPS`: the second has only the steps the first left.

Both files and both parsed traces are held before either is drawn, so the most a comparison holds is two files of
7,283,351 empty layers each: 37 bytes a layer, as many as `MOST_TRACE_FILE` holds. The first drawing is refused
after its 21st layer at 100 megapixels, before the second is begun. Measured on macOS
aarch64 with the release binary and `kento.wasm` under Wasmtime, the Wasm memory being the least
`max-memory-size` the run needs, to 64 MiB (67 MB):

| Run | Native | `kento.wasm` |
|---|---|---|
| `draw`, one such file at 10,000 × 10,000 | 1.45 GB | 1.61 GB |
| `compare`, two such files at 10,000 × 10,000 | 2.50 GB | 2.42 GB |

On the largest inputs the limits allow, that is the most memory drawing traces takes, some 56% of `kento.wasm`'s
4 GiB. `kento score` can hold more, since it also decodes an original: see [Scoring a trace](#scoring-a-trace).

## Scoring a trace

`src/score.rs` measures how far one picture is from another, each score 0, or for the line's `kept` 1, when the
two are the same. Floats use `+ − × ÷`, `sqrt` and `libm`, in the order of the pixels.

- **`colour`** is the root mean square difference in CIELAB, times 100. Each pixel goes to linear light by a
  table made with `libm::pow`, to XYZ by the sRGB primaries, and to Lab against D65 white, with `libm::cbrt` and
  CIE's own ε and κ. Its channels are scaled as ImageMagick stores Lab, L over 100 and a and b over 255, and the
  mean is over the three channels and every pixel.
- **`structure`** is the structural dissimilarity, (1 − SSIM)/2. SSIM is taken a channel at a time on the 8-bit
  values, with k1 0.01 and k2 0.03, over Gaussian windows of 11 × 11 with σ 1.5, its weights
  `round(1024 · exp(−i²/4.5))`. Every pixel is a window's centre, the picture's edge pixels repeated beyond it.
  The windows' sums are integers, and so are their products, each made an `f64` once. The mean is over every pixel
  of each channel, then over the channels. Identical windows give exactly 1.
- **`accents`** is `colour` over the reference's most saturated hundredth of its pixels (rounded halves to even,
  at least one), by Oklab chroma after a 3 × 3 median, the earlier pixel first among equals. The colours are
  counted, and only those present are put in Oklab.
- **`focus`** scores each of the settings' focus boxes as a picture of its own, its ends rounded halves to even
  and cut to the picture: `colour` as the root of the area-weighted mean square, `structure` as the
  area-weighted mean. Without a trace, the boxes are first scaled to the ink grid's size. Settings whose boxes
  cover more than four times the frame's area in all, overlaps counted each time, are refused
  (`score::MOST_FOCUS_FRAMES`), as each box adds its area to the work. A box and the frame are each counted with
  5 pixels more every way, the reach of SSIM's windows, since a box's structure costs a row's margin whatever its
  width: boxes a pixel wide would otherwise cost three times four whole boxes.
- **`line`** compares the original's line, a mask such as `pixels` writes, with the trace's `line` layer drawn at
  the mask's size, a pixel set where it covers at least half: the trace is read and drawn a second time, its own
  `MOST_DRAW_STEPS` again. A pixel is near a line within r = 1.5 thousandths of the width, at least 1, as
  comic-spec gives it to ImageMagick's disk: `f"{max(1.0, 1.5 * w / 1000):.2f}"`, the `f64` rounded to hundredths
  from its exact binary value, halves to even. With r in hundredths the test is `10,000 · d² ≤ r²`, which keeps
  what ImageMagick's disk keeps, `d² ≤ ⌊r²⌋`. `d²` comes from an exact squared Euclidean distance transform in
  integers, Felzenszwalb and Huttenlocher's two passes, so its time doesn't grow with r. `kept` is the share of the
  original's line near the trace's, and `stray` the share of the trace's far from the original's.

With `--diff`, `score::difference` writes where the trace differs from the reference, a PGM at the frame's size:
each pixel the distance in Lab between the two, on `colour`'s scale, as `round(255 × d / 0.5)`, and 255 from 0.5
on (`score::DIFFERENCE_AT`, half of black from white). The scale is fixed rather than stretched to each picture,
so two differences can be compared. On the curve fixtures' 16 traces against their references, half the pixels
are under 0.03, nine in ten under 0.2 and 99 in 100 under 0.56: the typical error shows dark grey to mid-grey,
and about one pixel in a hundred is white. The picture adds a byte a pixel to the score's memory, and its PGM
another while it is written.

With `--picture`, a tracer's rendered output is scored against the original in place of a trace: an SVG, say,
rendered at the frame's size. The frame and the focus boxes are checked first, then `traced_picture` reads the
picture as an original is read, through `decode` and its limits: a PNG or JPEG, its file at most 512 MiB, its sides
and pixels checked from its header. Once decoded, it is refused if any pixel isn't opaque (`decode::decode_opaque`),
since what lies behind it is unknown, and unless it is the frame's size. All of this comes before the original is
read, its refusals of kind `picture`. Its pixels then stand where a trace's drawing would, so `--diff` works with
it, and it has no `line`. Its decoding comes before the original's and is bounded as the original's is, so a
picture's score takes no more memory than the original's decoding allows. On the `png-line-spray` fixture,
`rsvg-convert` 2.63.5's drawing of `trace-1.json`'s SVG scores 0.0016 above the trace's own `colour` and 0.00003
above its `structure`, and the same `accents`.

On the curve fixtures kento's scores match ImageMagick's `compare` (RMSE in Lab, DSSIM, and comic-spec's accents
and line sums) on the same two pictures to the precision comic-spec prints, but for two that differ by 0.01.

A score's time and memory grow with the frame and the focus boxes, both bounded by the settings' limits. At the
largest, measured on macOS aarch64 with the release binary and `kento.wasm` under Wasmtime, the Wasm memory being
the least `max-memory-size` the run needs, to 64 MiB (67 MB):

| Run | Native | `kento.wasm` |
|---|---|---|
| A trace on a 100-megapixel frame from a JPEG of noise, four focus boxes each over all of it, and a 100-megapixel line | 62.4 s, 2.67 GB | 144.5 s, 2.48 GB |
| The same from a flat 16-bit RGBA PNG of 150 megapixels | 44.3 s, 4.10 GB | 57.6 s, 3.62 GB |
| The ink grid at 100 megapixels from the JPEG, four focus boxes each over all of it | 38.3 s, 2.55 GB | 116.7 s, 2.01 GB |
| The ink grid at 100 megapixels from the PNG | 9.6 s, 4.00 GB | 11.9 s, 3.15 GB |

The JPEG is 10,000 × 10,000 pixels of noise, the most colours the accents can count, and its runs are the slowest.
Each box over the whole frame adds about 10 s natively and 25 s in `kento.wasm` to a trace's score, and about 4 s
and 19 s to the ink grid's, which scores only its colour. The PNG is 12,000 × 12,500, the most pixels kento
decodes, in PNG's widest form, and its runs hold the most memory: 3.62 GB of `kento.wasm`'s 4 GiB (4.29 GB), most
of it the decoded original.

Boxes as thin as the bound allows cost less than four whole ones. With the JPEG's trace and line, 3,640 boxes
1 pixel wide and 10,000 tall take 36.2 s natively and 68.9 s in `kento.wasm`; as many 10,000 wide and 1 tall
take 24.3 s; and 3,312,400 boxes of 1 pixel take 22.3 s.

## Surveying a palette

`src/survey.rs` reduces a picture's colours to at most N, as comic-spec's `surveyed` and `focus_surveyed` reduce
them with ImageMagick's `-colors`, for a person to choose inks from.

Which to ask for:

| To | Ask for |
|---|---|
| Start a palette from nothing | `--colours N` |
| Keep a few colours, a small shape in a colour of its own among them | `--colours 64 --accents N` |
| Add to the settings' inks the colours furthest from them | `--colours 64 --more N` |
| Add to the settings' inks colours of the hues they miss, such as a small saturated subject on a large ground | `--colours 64 --hues N` |

`--accents` and `--more` weigh a colour by its area as well as its distance, so a colour of a few pixels can lose to
a darker or lighter grey; `--hues` looks only at the pixels whose hue the inks get wrong. The rest of this section is
how each is made.

- **The picture** is the reference at the size asked for, smoothed by a 3 × 3 median per channel, the median the
  accents use. With `--focus`, the focus boxes are scaled from the frame to the size and made whole pixels as the
  scores make them, and a pixel in any box is counted once. Boxes that cover more than four times the picture
  in all, overlaps counted each time, are refused before the original is read: they are bounded at the size
  asked for, where the mask is made, since a box that rounds away in the frame may still cover the picture.
- **The colours** come from Wu's variance-minimising quantiser over a histogram of six bits a channel, 65³ cells
  of moments: the count, the channels' sums and the sum of their squares, made cumulative. The box of greatest
  variance is cut next, at the cut that leaves the least variance, until there are N or none can be cut. Wu
  works in floats; here the moments are integers and each comparison is exact, variances and cuts' scores alike
  cross-multiplied in 192 bits. Ties go to the earlier box, the earlier cut, and red, then green. Each
  colour is its box's mean, rounded halves up. Colours alike in the top six bits of every channel share a box,
  so a grey picture gives at most 64 colours, though their pixels may still be counted under two.
- **The counts** give each counted pixel to its nearest colour by squared distance in sRGB, the first among
  equals, worked once for each colour present. Colours left with no pixel are dropped, and the rest go lightest
  first, by luma in ten-thousandths, then by their bytes.
- **The choice**, with `--accents N`, keeps at most N of the colours, as comic-spec's `far_apart` keeps them: the
  commonest first, then each time the colour whose weight times its squared distance in Oklab from the nearest
  colour chosen is greatest, its weight the square root of its share of the pixels counted. A graded ground
  takes few of them and a small saturated shape takes one. A colour under 0.2% of the pixels is a speck and left
  out, unless every colour is. The earlier colour wins a tie, and those kept stay lightest first with their
  counts. `--more N`, as comic-spec's `further`, chooses the same way with the settings' inks counted as chosen
  from the start and never offered, specks always left out, and writes the colours in the order chosen.
  Oklab is the nearest ink's, with `libm`'s `pow` and `cbrt`, a share is one integer divided by another, and its
  weight that share's `sqrt`; each score is only compared. On the curve fixtures, at 1 to 20 accents and 1 to 4
  more inks, every choice is the one comic-spec's Python makes from the same colours.
- **The hues**, with `--hues N`, are at most N colours to add to a palette, the settings' inks or, if they have
  none, the colours found, for the pixels it gets wrong in hue. The quantiser is ruled by area, so a small
  saturated subject on a large ground can get no colour of its own, and in Oklab a grey of another lightness can
  be further from it than its own hue is. Each colour present goes to its nearest ink in Oklab, the first among
  equals, and is off in hue when its chroma is at least 0.03 and its distance from that ink in the a–b plane at
  least 0.04. Those colours are counted in 72 bins of hue, `libm`'s `atan2` floored to a bin, smoothed round the
  circle by 1-2-1 in integers. Each bin climbs to its higher neighbour, the earlier of equals, and across a run of
  equal bins to the earliest: the bins that reach one peak are a group. A group's colours of chroma more than
  twice its median are a group of their own, so a small vivid detail isn't lost in a duller area of its hue. A
  group under 0.05% of the pixels counted is dropped, a vivid one under 0.01%. A group's colour is the median by
  count of each channel; where the quartiles of its lightness are more than 0.12 apart it gives two, the medians
  of its lighter and darker halves. The colours of at least 0.05% of the pixels counted come first, then the rest,
  so a speck far off in hue can't push out a colour of ten times its area. Within each, they come in the order
  `--accents` weighs them, the square root of their share times their squared distance in the a–b plane from the
  nearest ink, greatest first, the groups' order (largest first, the earlier peak) keeping ties; a colour already
  an ink is left out. Each float is `libm`'s, IEEE 754's basic arithmetic or `sqrt`, and is only compared or
  floored to a bin. In trials on public-domain photographs it found the colours of small subjects the quantiser
  missed, such as a gold foil, a flag's red and a robe's embroidery, and none in greyscale pictures.

On the curve fixtures at 400 pixels wide and 8 colours, each of kento's colours is on average 1.8 to 5.2 ΔE from
the nearest of ImageMagick's on the same picture. ImageMagick's quantiser is its own, and the shares differ more
than the colours do.

A survey's time and memory grow with its size, at most the frame's bounds, and with the colours present, each given
to its nearest of at most 256. Its focus boxes add at most four times the picture's fills. At the largest, measured
as the scores are:

| Run | Native | `kento.wasm` |
|---|---|---|
| 256 colours from a 100-megapixel frame of a JPEG of noise | 7.6 s, 2.05 GB | 16.3 s, 2.01 GB |
| The same with `--focus` and four boxes over all of it | 7.3 s, 2.05 GB | 16.3 s, 2.01 GB |
| The same with `--hues 256`, without `--focus` | 13.9 s, 2.12 GB | 30.3 s, 2.01 GB |
| 256 colours from a 100-megapixel PNG of uniform noise, which holds nearly every colour | 5.2 s, 1.88 GB | 13.8 s, 2.15 GB |
| The same with `--hues 256` | 12.0 s, 1.91 GB | 27.5 s, 2.15 GB |
| The same with `--hues 256` and black and white inks, so nearly every colour is off in hue | 6.5 s, 2.30 GB | 16.4 s, 2.15 GB |
| 256 colours from a flat 16-bit RGBA PNG of 150 megapixels | 5.4 s, 3.39 GB | 12.8 s, 3.15 GB |

## Measuring a picture

`src/measure.rs` takes the five numbers comic-spec's `suggested` sorts into a kind, as its `measured` took them
with ImageMagick and its own `gradient`.

- **`colour`** is the chroma, max − min of the channels, of the pixel at rank n / 2, over 255.
- **`line`** is the share of pixels the key's own line test finds: the grey darker than the median of its 9 × 9
  neighbourhood by over 9% (`key::grey`, `medianed`, `darker` and `thresholded`).
- **`edge`, `texture` and `spread`** come from each interior pixel's gradient by central differences on the grey
  of the 3 × 3 median: the gradient at rank n · 9 / 10 and at n / 2, over 510, and the steepest tenth's share of
  their sum. 510 is comic-spec's divisor, so `edge` and `texture` are at most √2 / 2. A picture under 3 pixels a
  side has no interior, and these are 0.

Every per-pixel step is an integer. The gradients' squares are counted in a histogram, so the ranks are exact and
the root is taken once, at the end. `spread` adds each square's count times its root in ascending order, so its
sums take the same steps everywhere. Each measure becomes a float at its last division.

On 24 of comic-spec's artworks, each of kento's measures is within 0.005 of ImageMagick's, and 23 of the 24
suggest the same kind. The Deviations of the [advisory-measures plan](plans/archive/advisory-measures.md) have the
table.

A measure's time and memory grow with its size, at most the frame's bounds. At the largest, measured as the scores
are:

| Run | Native | `kento.wasm` |
|---|---|---|
| A 100-megapixel frame of a JPEG of noise | 8.8 s, 2.27 GB | 17.7 s, 2.01 GB |
| A flat 16-bit RGBA PNG of 150 megapixels | 8.9 s, 3.80 GB | 16.6 s, 3.15 GB |

## The browser page

`web/page/` is a page that runs kento in the browser
([ADR 0004](design/0004-a-browser-page-runs-kento-through-wasm-bindgen.md)): plain HTML, CSS and JavaScript modules,
with no framework and no bundler. `web/build.sh` builds it: the `web/` crate for `wasm32-unknown-unknown`, its
bindings with `wasm-bindgen --target web` into `web/page/pkg/`, and the example pictures and their settings into
`web/page/examples/`. The pictures, Hokusai's Great Wave and Van Gogh's *Wheat Field with Cypresses*, come from
the test fixtures. Their settings are the page's own, in `web/examples/`, each frame at its picture's own size,
where the test fixtures' are sized for a fast test. The Great Wave's key is at its size too, and its blocks at
half. The wheat field's blocks are 800 wide, the most Detail goes to, and it has comic-spec's fourteen inks for
the painting and no line. Neither built folder is tracked; serve `web/page` as it is.

- **Nothing leaves the machine.** The picture is read from a file, a drop, or an address the page fetches itself, and
  its bytes go to kento's own decoder under the same limits as the command line's. Its settings, unless a settings
  file is opened with it, are kento's starter settings (see [Starter settings](#starter-settings)), and until kento
  has made them the picture open before stays open. An address whose host doesn't allow
  cross-origin reads (CORS) is refused with a message that says to download the picture and open the file, and a
  Vimeo address with one that says it is a video's page, not a picture. A YouTube video's address opens the video's
  thumbnail, the still YouTube shows for it, which `i.ytimg.com` lets other pages read. A file that isn't a JPEG or
  PNG, a video's among them, is refused from its first 12 bytes, named where they tell what it is, rather than once
  all of it has come. These messages show under the address, where it was given.
- **kento runs in a Web Worker** (`worker.js`), so the page stays responsive. The page compiles the module once and
  hands it to each worker. A run rectifies the picture (before), runs the pixel stage, traces it with `curves`, or
  with `search` under a budget, and draws the trace (after). It then scores the trace with its diff, and compares it
  with a pinned trace if there is one. Each picture is posted as RGBA as soon as it is made. The worker keeps the
  grids and the picture before between runs: a change to the curves alone redoes neither.
- **A newer run supersedes one still going** by replacing the worker. A binding can't be stopped part way, and a
  trap leaves an instance unusable, so the page starts a new one in either case.
- **The frame starts at most 1,600 pixels on its longest side**, as the starter settings make it. Scoring dominates a run's time. Measured under Node 24
  on an Apple M2 with the command-line stand-in, its start included: a trace of the Great Wave took 0.16 s at any
  frame, and scoring with the diff 0.65 s at 1,024 pixels, 1.4 s at 1,600 and 2.9 s at 2,400. At 1,600 the trace
  shows within a fraction of a second and its scores follow.
- **Every number is checked before it reaches a binding.** wasm-bindgen wraps a JavaScript number into a `u32`
  modulo 2^32, and a `u64` takes only a BigInt, so a check in kento would come too late. The settings themselves
  reach kento as JSON text, which it checks as it checks a file's.
- **Settings can be given back.** A settings file opened or dropped on the page is checked with `checked` in the
  worker, as `kento trace` checks it, before the page takes it. Settings kento refuses are named under the open
  controls, and the page keeps its own. Settings it takes trace the picture open, and those the page has no control
  for (`rectify`, `only`, `focus` and the like) pass through as given.
- **What it offers to take away** is the SVG, the settings, and the commands that make the same SVG from them:
  `kento trace` and `kento svg`, or with a budget `kento pixels`, `kento curves --budget` and `kento svg`. The page
  runs kento's own library, so the SVG is the command line's, byte for byte.
- **Publishing.** `.github/workflows/page.yml` builds the page with `web/build.sh` and deploys it to GitHub Pages,
  from the tag when a release is published and from `main` when started by hand, never from a pull request. The build
  job holds a read-only token; only the deploy job may write to Pages. A release whose tag differs from the version
  in `Cargo.lock` isn't deployed. The page names its build in its footer: the release's version, or `main`'s version
  and commit. The `github-pages` environment must let both `main` and tags `v*` deploy. The same run builds the
  gallery into the page, under `docs/` (see [The gallery](#the-gallery)).

## The gallery

The [gallery](https://tcrossland.github.io/kento/docs/artworks/) shows the bench's artworks, public-domain paintings
and prints, beside kento's traces of them at four levels of detail. `bench/gallery.py` fetches each original from its
museum, checks its SHA-256, traces it with the native binary and writes its page, with the hand-written pages in
`site/`, into `target/site/`; Zensical builds the site from there. A trace that isn't byte for byte the one comic-spec
has committed is noted on its page. [`bench/README.md`](../bench/README.md) says how to run it.

## Modules

The crate is a library, `src/lib.rs`, with a thin command line in front, `src/main.rs`.

| Module | What it holds |
|---|---|
| `lib.rs` | `pixels`, which runs the steps in order and returns the grids, and the stages if asked as named bytes; `curves`, which asks for each grid's file by name, and `curves_from`, which takes the grids, each checking a grid against the settings and tracing each layer, and returning the `Trace`, and the loops, corners and cubics as stages if asked; `search`, the coarseness search over the loops found once; `trace`, the two stages in turn; `picture`, the original rectified and resized, which `rectify` writes; `traced`, `score` and `mapped`, which draw a trace and score it, or score the ink grid, and `score_and_difference`, which also makes the difference picture; `survey`, a first palette; `measure`, the kind measures; and `starter` and `starter_inks`, starter settings and their inks |
| `draw.rs` | A trace, or its JSON read as untrusted, drawn: its path data parsed, flattened and filled even-odd by coverage, and its layers laid, or one layer's mask; and two traces drawn and compared |
| `svg.rs` | A trace, or its JSON read as `draw` reads it, written as a standalone SVG |
| `score.rs` | The scores: colour in Lab, structure by SSIM, the accents, the focus boxes and the line; and the difference picture |
| `starter.rs` | Starter settings: the frame, the survey's size, the inks in the order they are laid and their names, and the JSON text |
| `survey.rs` | A palette survey: Wu's quantiser in integers, each pixel counted to its nearest colour, and the accents or more inks chosen from it |
| `measure.rs` | The kind measures: chroma, the line's share, and the gradients' ranks and spread |
| `main.rs` | Argument parsing, reading and writing files, messages and exit codes |
| `settings.rs` | The settings every command reads, which `schema/settings.schema.json` describes, and `parse`, which refuses an unknown key and checks every value before any pixel work |
| `decode.rs` | JPEG, through kento-jpeg, and PNG to 8-bit RGB, with the size limits |
| `rectify.rs` | The crop, the corners pulled square, the levels and the saturation |
| `resize.rs` | Lanczos3 resizing in fixed point |
| `window.rs` | The median and the mode over a square window, and a 3 × 3 median without a histogram for the accents, the survey and the measures |
| `blocks.rs` | Sorting into inks: calls the median and the mode, finds the nearest ink in sRGB or Oklab, and keeps inks to boxes |
| `key.rs` | The line and the spray: the key's grey, its neighbourhood, the thresholds, and the spray kept over its inks |
| `loops.rs` | The loops round a layer's pixels, one at a time, their areas and the middles of their edges, all in integers |
| `fit.rs` | A loop's corners and the cubics fitted to it, Python's arithmetic step for step |
| `raster.rs` | The two picture types: `Rgb`, three bytes a pixel, and `Grey`, one byte a pixel |
| `netpbm.rs` | Writing pictures as binary PPM and PGM, and reading a PGM back as a grid |
| `path.rs` | A loop's cubics as SVG path data, in integers once rounded |
| `trace.rs` | One grid traced, a subpath for each loop kept; a grid's loops found once and traced again at a coarser tracing, for the search; and the `Trace`, which only the curve stage makes or `Trace::from_json` reads in form, written as compact JSON |
| `error.rs` | `Error`: bad settings, an original that can't be read, a picture to score that can't be, a trace or a grid that can't be, a run past its work limits, a size or layer asked for that isn't there, or a search with no trace within its budget |

The library does no input or output of its own: `pixels` takes the original's bytes and the parsed settings, and
returns the grids. `curves` is handed a function that gives a grid's bytes by its name, and returns the trace and the
stages; `curves_from` takes the grids themselves, and `trace` hands it the ones `pixels` returned. The command line
writes the files. That keeps the library testable without a file system, and lets the hashes cover exactly what a
caller gets.

### The public API

The functions of `lib.rs` are the engine's entry points. Beside them, `settings`, `svg`, `draw`, `score`, `survey`,
`measure`, `starter`, `trace`, `decode`, `netpbm`, `raster` and `error` are public for the types those functions take
and give, the limits they hold to, and reading and writing a trace or a picture. The image operations (`blocks`,
`key`, `rectify`, `resize`, `window`) and the fitter (`loops`, `fit`, `path`) are private.

Every entry point that takes settings calls `settings::check` first, whether or not they came from `parse`, and gives
`Error::Settings` if they fail. A test breaks each bound after `parse` against every one of them, and fails if a new
public function of `lib.rs` is missing from its table. Then each checks what else it is given:

| Entry point | What it checks after the settings |
|---|---|
| `pixels` | that there are inks and `blocks` (`Error::Settings`); the original's size and form (`Error::Decode`) |
| `curves`, `curves_from` | that there are `curves`, `names`, inks and `blocks` (`Error::Settings`); each grid's size and values (`Error::Grid`); the work limits (`Error::Work`) |
| `search` | as `curves`, and the finest coarseness and the budget (`Error::Budget`) |
| `trace` | as `pixels` and `curves_from`; the settings' `curves` and `names` before the original is decoded |
| `picture_size`, `picture` | the size asked for (`Error::Asked`); for `picture`, the original (`Error::Decode`) |
| `traced` | how much the focus boxes cover (`Error::Settings`); the frame's size and the line's (`Error::Asked`); the trace's form (`Error::Trace`); the drawing's steps (`Error::Work`) |
| `traced_picture` | the focus boxes and the frame, as `traced`; that the picture decodes, is opaque and is the frame's size (`Error::Picture`) |
| `score`, `score_and_difference` | the focus boxes and the frame, as `traced`; that the trace was drawn at this frame's size (`Error::Asked`); the original (`Error::Decode`) |
| `scored_against` | as `score`, with the reference's size (`Error::Asked`) in place of the original |
| `mapped` | that there are inks and `blocks`, and how much the focus boxes cover (`Error::Settings`); the original (`Error::Decode`) |
| `survey_checked`, `survey` | the size, the count of colours, the choice and the focus boxes (`Error::Asked`); for `survey`, the original (`Error::Decode`) |
| `measure_checked`, `measure` | the size (`Error::Asked`); for `measure`, the original (`Error::Decode`) |
| `starter`, `starter_inks` | the count of inks and that the picture has two colours (`Error::Asked`); the original (`Error::Decode`). `starter` takes no settings |

One setting can be checked only against the original: every function that rectifies one refuses a `rectify.region` that
isn't inside it with `Error::Settings`, once the original is decoded.

`traceable`, `sortable` and `focus_boxes` read a part of the settings out, and check no more than that it is there.
`Error` and the result structs are `#[non_exhaustive]`, so a new refusal or a new result doesn't break a caller.

## Errors and exit codes

A settings file over 1 MiB (`settings::MOST_SETTINGS_FILE`) is refused, and no more of it is read than it takes to
know that. Settings are a few KB but for their boxes (`blocks.only`, `curves.focus`), which have no count limit, and
1 MiB holds some 40,000 of them. Settings are checked in full by `settings::parse`, and again by each library entry
point with `settings::check`, before any pixel is decoded, and the sizes they resize to are held to 16,384 pixels a
side and 100 megapixels. An original is refused from its header
if it is over 16,384 pixels a side or 150 megapixels, and refused when decoding finds it cut short. A JPEG that is
damaged, or of a kind kento-jpeg doesn't read, such as one with 4:1:1 chroma, is refused with its reason. A file over
512 MiB is refused too, and the command line reads no more of it than it takes to know that. Each of these ends in an
`Error`. The command line adds failures to read or write a file, and prints every one as a message.

The curve stage trusts its grids no more than an original. A PGM that is over 100,001,024 bytes, cut short, of
another size than the settings give, or holding a pixel that is no ink (in a mask, anything but 0 or 1) is refused
before it is traced, and then no file is written.

A grid that passes can still be built to be slow or large to trace: finding a loop's corners and fitting it are
quadratic in the worst case, and a grid of many small loops makes path data in gigabytes. So a run of `curves` or
`trace` is held to four limits, all its layers together, in `src/fit.rs`. Each is a count, not a timeout, so a run
is refused at the same place on every platform:

| Limit | Counts | Largest of comic-spec's 92 runs |
|---|---|---|
| `MOST_VISITS`, 10^9 | points the skeleton and the fit visit, as `--work` counts them | 14,497,848 |
| `MOST_POINTS`, 2^24 | points of the loops taken past the area test (every loop with `--stages`) | 733,512; 2,476,424 with `--stages` |
| `MOST_TRACE_BYTES`, 256 MiB | path data written | 329,138 bytes in the largest trace |
| `MOST_STAGE_BYTES`, 512 MiB | text written with `--stages` | not measured |

Each is charged before the work it pays for (path data a segment at a time, stage text a line at a time), and the
first charge that doesn't fit ends the run with an `Error` naming the layer and the limit. A run within the limits
is unchanged, with one exception. A loop is found whole before it can be charged, so finding one stops once it
has more than `MOST_POINTS` corners, and the run is refused even if `min_area` would have left that loop out:
finding it is the cost the limit caps. 10^9 visits take about 4 s in `kento.wasm`.

The limits are there to keep `kento.wasm` below 4 GiB, where an allocation traps rather than giving an `Error`.
Measured on macOS aarch64 with the release binary and `kento.wasm` under Wasmtime, on grids built for each:

| Run | Native | `kento.wasm` |
|---|---|---|
| Passes with one loop of exactly `MOST_POINTS` corners (a Hilbert curve 1 pixel wide, tolerance 0) | 3.4 s, 1,527 MB | 5.7 s, 2,470 MB |
| Passes at 94% of the path-data limit (15 layers of small discs, tolerance 0) | 4.0 s, 522 MB | 8.0 s, 572 MB |
| Passes at 95% of the stage-text limit (`--stages`, its cubics in one file) | 2.5 s, 797 MB | 4.8 s, 1,115 MB |
| Refused for a loop over `MOST_POINTS` (a 100-megapixel comb, one loop of 133M corners) | 0.5 s, 338 MB | 0.8 s, 488 MB |
| Refused at `MOST_VISITS` (a 2,048-wide comb, one loop under `MOST_POINTS`) | 1.4 s, 296 MB | 2.2 s, 313 MB |

With `--stages`, the stage text grows faster than the path data (at least 136 bytes a cubic against about 50), so
it reaches its limit first. The first row is the worst case a run that passes can reach. `MOST_POINTS` counts every
loop of the run together, so at most one loop has that many points, and fitting it holds about 128 bytes a point:
its corners and middles, their parameters, and up to a cubic a point while the list of cubics grows. That is
about 2.1 GB at the limit, plus the grids, which leaves about 1.6 GB below `kento.wasm`'s 4 GiB.

A search is held to the same limits. Each try has a run's allowance of its own and is charged as a lone run at
its coarseness is, so a try is refused where that run would be, and a search makes at most nine. Finding the
loops is charged to a run's allowance too: the loop cap, the points the finest try holds and its skeletons'
visits, so the loops kept between tries hold no more than 2^24 points. A search that fails there would fail as
comic-spec's does, though it may name another limit first. What the kept loops cost, measured as above on
100-megapixel grids built to keep the most a run may:

| Search, nine tries unless said | Native | `kento.wasm`, linear memory needed |
|---|---|---|
| 4,194,172 single pixels, 16,776,688 points (the most loops, so the most kept per point) | 2.3 s, 726 MB (a lone run 289 MB) | 537–604 MB (a lone run 403–470 MB) |
| 2,042,041 squares of 2 × 2 pixels, 16,336,328 points | 4.7 s, 681 MB (a lone run 304 MB) | 482 MB resident |
| One Hilbert curve of exactly 2^24 corners, tolerance 0, two tries | 6.8 s, 2,660 MB (a lone run 1,527 MB) | 2,147–2,416 MB (a lone run 2,416–2,550 MB) |
| The same at tolerance 0.3 | 17.1 s, 3,582 MB (a lone run 887 MB) | 1,180 MB resident, under 1,342 MB (a lone run over 1,342 MB) |

Many small loops cost a search more than a lone run, which fits each loop and drops it: the kept loops hold
about 100 bytes a loop beyond their points, some 400 MB in the first row. A search frees the grid and its edges
before its first try, where a lone run holds them while it fits, so in Wasm the first row needs only 67–201 MB
more. One long loop costs a search nothing more. Natively the resident size grows with the tries on a loop this
long, though the heap a try holds is a lone run's: counted by a wrapping allocator, the last row's search holds
at most 1,013 MB live, against 1,006 MB for a lone run. macOS's allocator doesn't reuse the gigabyte of cubics
one try frees for the next.

| Exit code | Meaning |
|---|---|
| 0 | Success: the files were written, or the help or the version was printed |
| 1 | Bad settings, a size asked for that is out of bounds or a layer that isn't there, an original, a picture to score, a trace or a grid that can't be read, a run past its work limits, a search with no trace within its budget, or a file that can't be written |
| 2 | A mistake on the command line, or `kento` with no arguments: it prints the usage and where to read more |

### Refusals as JSON

With `--errors json`, given anywhere among a command's arguments, a refusal's line on standard error is one JSON
object in place of `kento: ` and its message. Under WASI 0.2 a program's exit is only success or failure, so the
line is how a caller running `kento.wasm` tells one refusal from another without reading the words. A refusal is
always the last line: `--work`'s lines are written only by a run that succeeds. The exit codes are as above.
Without the flag, or with `--errors text`, the messages are unchanged. `--mask`'s value is a layer's name, so
`--mask --errors` masks a layer named `--errors`.

Each line has `refused`, the kind, and `message`, the text `kento: ` is followed by in the text form; for `usage`,
the reason without the usage. The keys come in the order below, and those a refusal hasn't are left out.

| `refused` | When | Also |
|---|---|---|
| `settings` | The settings are bad | |
| `original` | The original can't be decoded | |
| `picture` | A picture given with `--picture` can't be decoded, isn't opaque, or isn't the frame's size | |
| `trace` | A trace can't be read, or isn't in the schema's form | `trace`, the trace's path, when `score` was given several and the message begins with it; `layer`, when it is one layer's fill or path data; a bad name is quoted only in the message |
| `grid` | A grid can't be read, or isn't the one the settings describe | |
| `work` | A run would pass a work limit | `trace`, as for `trace`; `layer` (the curve stage's), `limit` (`visits`, `points`, `loop-points`, `trace-bytes`, `stage-bytes` or `draw-steps`) and `most`, the limit |
| `asked` | A size or layer asked for is out of bounds or missing | |
| `budget` | A search can't give what it was asked for | `coarsest` and `budget`, in bytes, when the coarsest trace is over the budget |
| `file` | A file can't be read or written | |
| `usage` | The arguments can't be parsed (exit 2) | |

`Error` (`src/error.rs`) carries the particulars beside its message, and `Error::json` writes the line, through
serde, so it is the same bytes everywhere. A panic is not a refusal, and isn't written this way.

## How each step stays the same everywhere

Two builds of an image library can round a few pixels differently, and along the edge where two close inks meet,
those pixels change which ink wins. kento avoids this by owning each operation and choosing arithmetic that every
platform does alike.

- **Decoding** a JPEG is done by [kento-jpeg](https://github.com/tcrossland/kento-jpeg), a crate of kento's own
  ([ADR 0006](design/0006-kento-decodes-jpeg-with-its-own-crate.md)). It is scalar and in integers, and gives
  libjpeg-turbo 3.2.2's pixels or refuses the file. A unit test holds each JPEG fixture's pixels to zune-jpeg's, a
  dev-dependency. PNG goes through the `image` crate, the one decoder kento doesn't write. The stage hashes check both
  on each platform.
- **Rectify** reads its float settings to a hundredth of a percent and applies the levels and the saturation in
  integers. The corners' map is worked in `f64` with IEEE 754's basic operations only, and each sampling position
  is rounded to 1/4096 of a pixel before the four pixels around it are blended in integers.
- **Resize** works its Lanczos3 weights in `f64`, with `libm::sin`, then rounds them to 1/65,536 so that each
  output pixel's weights sum to exactly one. Both passes sum integers exactly and round once, so the order of the
  passes changes nothing.
- **The median and the mode** slide a histogram along each row, in integers. The key's medians use the same
  code.
- **The nearest ink** is found by integer distance in sRGB, or by distance in Oklab. Oklab uses IEEE 754's basic
  operations and `libm`'s `pow` and `cbrt`, and its distances are only compared, never written.
- **The loops** are integer throughout, and their order comes from the order the pixels are read in, never from
  a hash table's.
- **The fit** is floats throughout, so it repeats Python's arithmetic: the same order of operations, no fused
  multiply-add, and the same tie rules. Every length is between points on the half-pixel lattice, so its sum of
  squares is exact and `sqrt` gives the double Python's `hypot` gives; a test holds that over every pair up to
  2,000 pixels apart. A square is `x*x`, never a call to `pow`, whose result on macOS is not always correctly
  rounded. The one function outside IEEE 754 is `libm`'s `acos`, whose result is only compared with 55°.
- **No NaN** forms in the fit, which matters because Wasm leaves a NaN's bits to the machine. Every coordinate is
  a finite half-pixel; every division is by a constant or by a length, determinant or derivative first checked
  to be non-zero or above a bound; and `acos` is given a cosine clamped to −1 to 1. A NaN anywhere else could
  change no output byte: comparisons with one don't depend on its bits, and Rust's `as` casts it to zero on every
  target. The fit's cubics, written in hexadecimal by `--stages`, are the only floats written as bits.
- **The path data** rounds each scaled coordinate once, with `round_ties_even`, and writes its numbers from the
  whole units, so no float is formatted.
- **The line and the spray** are integer throughout. The grey's weights are whole ten-thousandths, and each
  threshold is read to a hundredth of a percent and compared without division.
- **Drawing** is integer throughout: each number read as a whole number of units, each point scaled and each
  flattened point rounded once, and each pixel's area summed and laid in integers.
- **Scores** use integers for every window sum and count, and floats only as above, summed in the order of the
  pixels. JSON's numbers are written by `serde_json`, whose shortest round-trip formatting (`ryu`) is pure Rust.
- **The survey** is integer throughout: the quantiser's moments are integers and each comparison is made exactly
  in 192 bits, and its JSON holds only integers and colours. The accents and more inks are chosen in floats
  that are only compared, worked by IEEE 754's basic operations, `sqrt` and `libm`.
- **Starter settings** scale each size in integers, take their inks from the survey, and are written by
  `serde_json` from integers, strings and one constant, 1.3.
- **The measures** are integers per pixel, their ranks found exactly from histograms; each becomes a float at its
  last division, and `spread` sums square roots in ascending order of the squares.
- **Writing** uses the shortest netpbm header the format allows, so a picture is always the same bytes.

The standard library's `f64::sin`, `exp`, `powf` and the like call the platform's maths library, whose results
can differ in the last bit between macOS and Linux. `clippy.toml` refuses them, and points to the `libm` crate,
which is pure Rust.

## Tests and CI

- **Unit tests** sit beside the code in each module. They check each operation on small pictures, some against a
  slower version written for clarity.
- **The stage test**, `tests/stages.rs`, runs the `kento` binary on each case: a fixture in `tests/fixtures/`
  with its settings. It hashes every file written, stages included, and compares each with
  `tests/fixtures/stages.sha256`. After a change meant to alter the output, run
  `KENTO_BLESS=1 cargo test --test stages` to rewrite the file, then look at what moved.
- **The curve cases** among them are the cases in `tests/fixtures/curves/`, each run through `kento pixels`, then
  `kento curves` at 0 and 1 decimals, and `kento trace` on the original, which must write the bytes `curves`
  wrote at 1 decimal. Their stage files and traces must also equal the ones comic-spec's Python
  made from the same grids, kept beside the case, and that is checked while blessing too, so the hashes can't
  drift from Python unnoticed. `tests/curves.rs` adds each case without and with a focus, and the refusals.
- **The decode cases:** each pixel case's `1-decoded.ppm` must equal what `kento decode` writes. A JPEG with a comment
  added, a JPEG re-coded without loss as progressive, and a PNG of a JPEG's pixels must each give the PPM of the file
  they were made from, and a PNG a pixel apart another.
- **The rectify cases** rectify the Great Wave with no inks or blocks, at the frame's size, larger and smaller,
  then with a photograph's settings and from a crop with corners, and hash each picture. Each pixel case's
  `3-blocks-sized.ppm` must also equal what `kento rectify` writes at the blocks' size.
- **The drawing cases** draw each curve case's `trace-1.json` at its own size and at 333 × 250, and the line and
  the spray alone where it has them, and hash each picture.
- **The scoring cases** score each curve case's `trace-1.json` against its original, with `--line` where `pixels`
  finds a line, and its ink grid without a trace, and hash each line of JSON.
- **The survey cases** survey each curve case's original at 400 pixels wide, with 8 and with 64 colours and 8
  accents of 64, and where it has focus boxes with 64 over them and 2 more inks of those, and hash each line of
  JSON. A choice must be some of the colours it was chosen among, with their counts.
- **The init cases** run `kento init` on a JPEG, a grey JPEG and two PNGs, and once with 8 inks, and hash the
  settings, and the trace `kento trace` makes from the original alone. The inks must be `kento survey`'s at the
  starter's size, in the survey's order; the trace must be the one made with the settings `init` wrote; and `trace -o`
  to a `.SVG` must write what `kento svg` makes of it.
- **The measure cases** measure each curve case's original at 600 pixels wide, as comic-spec does, and hash each
  line of JSON.
- **The library test**, `tests/library.rs`, holds the typed forms to the byte forms on every curve case: the trace
  `curves_from` makes of the grids is the one `curves` makes of their files, its JSON has the recorded hash, and read
  back it is the same trace, written as SVG and drawn alike.
- **The examples**, in `examples/`, are three programs that use the library as a caller would: `trace`, `score` and
  `survey`. `cargo test` builds them, and runs the examples in the library's documentation.
- **The schema test**, `tests/schema.rs`, checks both schemas against JSON Schema 2020-12. Every fixture trace
  must pass the trace's schema, and it must refuse what kento never writes. The settings' schema must take every
  settings `settings::parse` reads among the fixtures and the test's own, and name every key the parser knows and
  no other. A table of refused settings holds it to the parser: those both refuse, and those only the parser
  refuses, which the schema must pass.
- **The README test**, `tests/readme.rs`, runs the README's budget and comparison examples as it gives them, and
  looks there for the figures they print and the sizes of the traces they write, so a change that moves one can't
  leave the README behind.
- **The fuzz targets**, in `fuzz/`, feed arbitrary bytes to the three readers of untrusted input: `decode`
  (an original, JPEG or PNG), `draw` (a trace, drawn at 64 × 48, so the time goes to the parser and the
  drawing's steps, and written as an SVG) and `read_pgm` (a grid). A fourth, `entry`, parses settings, changes
  fields as a library caller might, and runs `pixels` and `curves` on a small fixture: settings
  `settings::check` refuses must be refused with `Error::Settings`, and the rest are traced when their grids are
  small. Each target ignores any other `Result`, so only a panic, a broken assertion, an input that takes over
  10 seconds, or memory over 4 GiB fails. cargo-fuzz builds them optimised, with overflow checks and
  debug assertions on and AddressSanitizer. They are a crate of their own, so `libfuzzer-sys` stays out of
  kento's dependencies; CI checks that its `Cargo.lock` pins kento's own versions of the crates they share, and
  says how to remake it after a release or a dependency update. `.github/workflows/fuzz.yml` pins the nightly
  compiler and cargo-fuzz's version. It fuzzes each target for five minutes every Monday and Thursday, on a pull
  request that changes the fuzzing (a release's version bump in `fuzz/Cargo.lock` alone doesn't count), and on a
  run started by hand, seeded with `tests/fixtures/` and the minimised corpus earlier runs grew, with a dictionary
  for each target (`fuzz/<target>.dict`) of the tokens its reader compares against, and uploads the input that
  failed. Inputs are bounded by the largest seed, so the file-size refusals are left to the unit tests. To fuzz one
  target for five minutes locally, from the repository's root:

  ```bash
  rustup toolchain install nightly-2026-12-17 --profile minimal && cargo install cargo-fuzz --locked --version 0.13.2 && mkdir -p fuzz/corpus/decode && cargo +nightly-2026-12-17 fuzz run decode fuzz/corpus/decode tests/fixtures -- -max_total_time=300 -rss_limit_mb=4096 -timeout=10 -dict=fuzz/decode.dict
  ```
- **CI** (`.github/workflows/ci.yml`) runs format, lint (the fuzz targets' included), the release build, and the
  tests in debug and in release. It runs on Linux aarch64 and x86_64 for each pull request, and adds macOS
  aarch64 on each push to `main` and on a run started by hand. Every job compares against the same hash file,
  so the platforms that ran made the same bytes. The hashes are recorded on macOS, so a pull request's run
  doesn't check macOS itself; the run on `main` does.
- **The stable job** runs the tests in release on Linux x86_64 with the latest stable Rust in place of the version
  `rust-toolchain.toml` pins, since the README promises the same bytes from any Rust from 1.100 on and
  `cargo install` doesn't read the pin. It skips lint and format, whose new rules in a newer release don't change
  what kento writes.
- **The Wasm job** builds kento for `wasm32-wasip2`, a machine unlike the others: a 32-bit `usize` and no
  maths from a platform. `.cargo/config.toml` builds it with Wasm's fixed-width SIMD
  (`simd128`), whose results are as exact as scalar code's: the compiler's vectorised loops, `memchr` and
  `simd-adler32` use it. Never relaxed SIMD, whose results may differ between hosts. It runs the unit tests under
  Wasmtime as Cargo's runner, then the stage and curve tests natively with `KENTO_WASM` naming `kento.wasm`, so
  they start it under `wasmtime` in place of the native binary and hold it to the same hashes and expected files.
  WASI 0.2 imposes two limits, which those tests allow for: a program's exit is only success or failure, so under
  Wasmtime a command-line mistake exits 1, not 2; and arguments are strings, so a path that isn't UTF-8 is refused
  before kento starts.
- **The web job** builds the browser page's crate, `web/` ([ADR
  0004](design/0004-a-browser-page-runs-kento-through-wasm-bindgen.md)), for `wasm32-unknown-unknown` with the same
  `simd128` and never relaxed SIMD, and makes its Node bindings with `wasm-bindgen-cli` at the version
  `web/Cargo.lock` pins for `wasm-bindgen`. The crate has a binding for each command, thin over the library: each
  takes bytes and the settings' text and gives back the bytes the command line would write, its folder's files and
  the line it would print, or throws the line `--errors json` writes. One more, `checked`, only checks settings as
  `kento trace` does before it reads a picture, for the page to check a settings file it is given. Its lock is held to kento's, as the fuzz
  crate's is. `web/test/kento.mjs` stands in for the command line over it under Node, reading and writing the files,
  and with `KENTO_WEB` naming it the stage and curve tests start it in place of the binary, so the page's build is
  held to the same hashes and expected files. The tests of the command line's own behaviour are skipped, its exit
  codes, what it reads before what, its messages about files and `--work`: the page has none of them, and `std::time`
  has no clock on `wasm32-unknown-unknown`, so the fit is never timed there. To run it locally, from the repository's
  root, with Node and the target installed:

  ```bash
  cargo install wasm-bindgen-cli --locked --version "$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/"/, "", $3); print $3 }' web/Cargo.lock)" && cargo build --locked --release --manifest-path web/Cargo.toml --target wasm32-unknown-unknown --target-dir target && wasm-bindgen --target nodejs --out-dir web/pkg target/wasm32-unknown-unknown/release/kento_web.wasm && KENTO_WEB="$PWD/web/test/kento.mjs" cargo test --locked --release --test stages every_stage
  ```
- **The gallery job** builds the gallery as a deploy does, with Zensical's warnings as errors. A trace that differs
  from comic-spec's is a warning here; `bench/run.py`, run by hand, is the check that fails.
- **A release**, once published, builds `kento.wasm` from its tag with no cache (`.github/workflows/release.yml`),
  checks that the tag names the version it reports, and runs the stage and curve tests on that file, with a
  read-only token. A second job, which runs none of kento's code, attaches the file with `kento.wasm.sha256`;
  its hash check guards only the handover between the jobs. comic-spec pins the file by that hash, and the pin is
  what rejects a bad module ([ADR 0002](design/0002-comic-spec-runs-kento-wasm.md)).
  CI and the release install Wasmtime through one local action, checked against its SHA-256.
- **The native binaries** ([ADR 0005](design/0005-releases-carry-static-native-binaries.md)) are built by
  `.github/workflows/binaries.yml`, which the release calls with its tag: for `x86_64-unknown-linux-musl` and
  `aarch64-unknown-linux-musl`, linked statically, and `aarch64-apple-darwin`, each
  on a runner of that platform, with no cache and a read-only token. Each job copies the binary out of `target/` as
  soon as it is built, since `cargo test` builds it again there with the dev-dependencies' features added, and every
  later step uses the copy. It checks a Linux file is static and the binary reports the tag's version, then runs the
  stage and curve tests with `KENTO_BIN` naming the copy, so they start it in place of the binary Cargo built for the
  tests and hold the file to be attached to the same hashes and expected files. It packs the copy with `LICENSE` and
  `README.md` as `kento-<target>.tar.gz`, beside its SHA-256. A release job of their own checks each hash and
  attaches them, apart from `kento.wasm`'s, so a native build that fails leaves `kento.wasm` attached. The workflow
  also runs on a pull request that changes it or `release.yml`, so the release's path is tried before it merges.
- **The crate** is published to crates.io by the release's publish job, once the build has passed and the `release`
  environment's reviewer has approved it. It uses crates.io's trusted publishing: the job's GitHub OIDC token is
  swapped for a crates.io token that lasts 30 minutes, so no token is stored in the repository. The job builds
  nothing, since any step of it could mint a token; CI's `cargo publish --dry-run` builds the same package from
  each pull request. The approval holds only with three settings outside the repository, which `release.yml`'s
  header lists: crates.io's trusted publisher names the environment `release`, the environment has a required
  reviewer, whom an admin can bypass, and deploys only from tags `v*`, and a tag ruleset keeps those tags to an
  admin.

The fixtures are public-domain scans, or files made for the tests; `tests/fixtures/README.md` gives each one's
source and how it was made.
