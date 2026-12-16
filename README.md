# kento

A command-line program that traces a scanned artwork into flat vector shapes, and gives the same bytes on every machine. It is for anyone who needs a trace made on one computer to match a trace made on another.

The name is from Japanese woodblock printing: *kentō* are the registration marks cut into every block, so that each colour prints in exactly the same place.

**Status:** early. `kento pixels` decodes a JPEG or PNG original, rectifies and resizes it, and sorts its pixels into inks, writing the ink grid, and finds the line (the pixels darker than their neighbourhood) and the spray (the lighter ones, over chosen inks). `kento curves` traces those grids as JSON layers of SVG path data; one command for both stages is still to come.

## What it does

Tracing an artwork means redrawing it as flat vector shapes in a few colours. kento does it in two stages:

1. **Pixel work.** Straighten and resize the scan, map each pixel to one of a few **inks** (the flat colours the trace is drawn in), and find the key lines and tones. The result is an **ink grid**, one ink per cell, plus masks for lines, spray and tone.
2. **Curve fitting.** Follow the edges of each ink and mask, and fit them with Bézier curves to give SVG path data.

It will read the tracing settings as JSON and the original image, and write the trace. Either stage can also be run on its own: the pixel stage writes the ink grid and masks as raw bytes, for inspection, for comparing two machines' output, or for a curve fitter of your own.

The pixel stage comes first. Curve fitting follows once the pixel stage gives identical bytes on every platform CI runs on.

## Why it gives the same bytes everywhere

Pixel work usually leans on a general image library such as ImageMagick, and two builds of one library can round a few pixels differently. Along the edges where two close inks meet, those pixels change which ink wins, so two machines draw slightly different traces from one scan. Checking that a stored trace is up to date then needs a tolerance, and a real change smaller than the tolerance passes unseen.

kento owns its operations instead:

- integer arithmetic up to the ink grid, with resize kernels in fixed point and medians and modes on integers;
- where floats remain (Oklab colour, blur, curve fitting), the same operations in the same order, and pure-Rust maths in place of the platform's;
- CI that compares the bytes of every stage on Linux aarch64 and x86_64 for each change, and on macOS aarch64 for each merge.

## What it covers

The operations that decide a trace's bytes:

| Stage | Operations |
|---|---|
| Pixel work | crop, perspective correction, levels, resize, median and mode filters, mapping to the nearest ink, greyscale, thresholding, blur |
| Curve fitting | tracing outlines, finding corners, fitting cubic Bézier curves, writing path data |

Scoring a trace against its original, or surveying a scan's palette, informs a person's choice rather than the output, so it stays out.

It is not a general image library, and it does not use the GPU: floating-point results on a GPU vary by driver and hardware, which is the drift this program exists to remove.

## First user

[comic-spec](https://github.com/tcrossland/comic-spec) draws comic strips from text and can hang a traced artwork in a panel. Its tracer, `scripts/trace_art.py`, is to call kento for its pixel work, and later for the whole trace.

## Licence

[Apache License 2.0](LICENSE).
