# ADR 0003 — kento takes the measures that guide a person's choices

**Status:** accepted   **Date:** 2026-12-16

## Context

kento has covered only the operations that decide a trace's bytes. comic-spec's tracer, `scripts/trace_art.py`,
does more around them, to help a person choose an artwork's settings:

- the rectified original at a given size: the **reference** every score compares against, and the input of the
  rest of this list;
- the **scores**: how far a trace, drawn as a picture, is from the reference (colour, structure, the most
  saturated pixels, the line, the focus boxes), and how far the picture mapped to a palette is from it;
- the **palette survey**: the picture reduced to a few colours, as a first palette;
- the **measures**: five numbers that suggest which kind of picture an artwork is (`--kind`).

These still run on ImageMagick 7, and each trace is drawn for scoring by `rsvg-convert` (librsvg, over cairo and
pixman). Both libraries vary by build, so:

- a score is reproducible only on one machine, and comic-spec's committed baseline of scores
  (`scripts/trace_art.baseline.csv`) can only be compared within a tolerance;
- `--levels` keeps a finer `high` level only when its structure score is better by more than two builds differ,
  so the levels it writes into an artwork's entry depend on the machine;
- the reference is rectified by ImageMagick while the pixels traced are rectified by kento, so a trace is scored
  against a slightly different picture from the one it was made from.

Checking a committed trace (`--check`) is already exact, since it compares the trace's text.

## Decision

kento takes these measures, under every invariant in `CLAUDE.md`: integers per pixel, floats only where every
platform agrees and rounded or only compared before they touch a pixel, and the same bytes everywhere. It adds a
command for each:

- the rectified picture at any size;
- a trace drawn as a picture, by kento's own rasteriser, in place of `rsvg-convert`;
- the scores of a drawn trace, or of the picture mapped to the inks, against the reference;
- the palette survey, by a colour quantiser kento chooses and documents;
- the kind measures.

Each reads the same settings file as the tracing commands; `inks` and `blocks` are required only by the commands
that sort pixels into inks, since a survey runs before an artwork has a palette. A command's own size or count is
a flag. Scores and measures are written as JSON, with integers where the measure is a count.

Wavelet denoising (`denoise`) stays out until an artwork entry sets it.

## Consequences

- comic-spec can drop ImageMagick and `rsvg-convert` once a kento release carries these commands, and every
  number it reports is the same on every machine. Its baseline can then be compared exactly.
- The numbers are kento's, not ImageMagick's. Structure (DSSIM) follows kento's own definition and will not equal
  ImageMagick's; colour is defined as ImageMagick documents it, and will be near but not equal. comic-spec rewrites
  its baseline when it switches over, and re-checks its bars and kind thresholds against the new numbers.
- Suggested palettes change, since the quantiser is not ImageMagick's.
- kento grows by five commands. It is still not a general image library: each command is a fixed sequence of
  operations, with no chain of filters to compose.
- `--pixels magick`, comic-spec's ImageMagick engine, can go with it; comic-spec keeps refusing `denoise` until
  kento has it.
- Each new command must fit `kento.wasm`'s 4 GiB at its largest size, measured as ADR 0002 describes.
- Added 2026-12-17, once built: on the curve fixtures kento's scores match ImageMagick's `compare` to the precision
  comic-spec prints, structure included, but for two that differ by 0.01. On 24 of comic-spec's artworks the kind
  measures are within 0.005 of ImageMagick's, and 23 suggest the same kind. The architecture page has the figures.
  The baseline still moves a little: the drawing is kento's, not `rsvg-convert`'s, and so is the rectifying.

## Alternatives considered

- Port the measures to pure Python in comic-spec — rejected because per-pixel work in Python is slow at a frame's
  size (a structure score slides a window over every pixel), and the reference would need kento's rectify and
  resize anyway, to be the picture the trace was made from.
- Keep ImageMagick and `rsvg-convert` — rejected because their numbers move with the build, which is the drift
  kento exists to remove.
- numpy or scikit-image — rejected because their vector and BLAS paths vary by platform, the same drift again.
