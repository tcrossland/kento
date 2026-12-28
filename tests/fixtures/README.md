# Test pictures

Pictures the tests run the pixel stage on, and what comic-spec's Python makes of them. `stages.sha256` holds the SHA-256 of every file each case writes. The
same hashes must come out on every platform CI runs on; that is the test that kento is deterministic.

## great-wave.jpg

- **Work:** Katsushika Hokusai, *Under the Wave off Kanagawa (Kanagawa oki nami ura)*, also known as *The Great
  Wave*, from the series *Thirty-six Views of Mount Fuji*, c. 1830–32, woodblock print.
- **Source:** The Metropolitan Museum of Art, object 45434 (JP1847),
  <https://www.metmuseum.org/art/collection/search/45434>.
- **Licence:** Public Domain, as the Met's collection page states it, under the Met's Open Access programme.
- **File:** copied unchanged from [comic-spec](https://github.com/tcrossland/comic-spec)'s
  `src/comicspec/art/great-wave.jpg`, whose README gives how it was made from the Met's file. 1200 × 806, baseline
  JPEG with 4:2:0 chroma subsampling, 244,997 bytes, SHA-256
  `9789947aaeda8220f8d9f3242fac45e313a96dfddea18a602bb9044fda4ce4a5`.

## great-wave-progressive.jpg

- **Work, source and licence:** as `great-wave.jpg`.
- **File:** made from `great-wave.jpg` with ImageMagick 7.1.2-38,
  `magick great-wave.jpg -resize 400x -interlace JPEG -quality 85 -strip great-wave-progressive.jpg`: a progressive
  JPEG, 400 × 269, 4:2:0, 36,113 bytes, SHA-256 `9e75213c8d78b1e47abf67b8499331b80e181f2c7e6fda690a4392e02bdd496c`.

## great-wave-444.jpg and great-wave-grey.jpg

- **Work, source and licence:** as `great-wave.jpg`.
- **Files:** made from `great-wave.jpg` with ImageMagick 7.1.2-38, both 201 × 135, baseline:
  - `magick great-wave.jpg -resize 201x -sampling-factor 1x1 -strip great-wave-444.jpg`: colour without chroma
    subsampling, 14,251 bytes, SHA-256 `b4097670c039b5ede707b36de9869e89a94176150037d0dcfc901f355d9f15ee`.
  - `magick great-wave.jpg -resize 201x -colorspace Gray -strip great-wave-grey.jpg`: one grey channel, 9,849
    bytes, SHA-256 `712870a37c6680310e9050abad88068d92f919ccee7ec763e00e172e0021c232`.

## great-wave-444-progressive.jpg

The same coefficients as `great-wave-444.jpg`, coded another way, for `kento decode` to give the same pixels for.

- **Work, source and licence:** as `great-wave.jpg`.
- **File:** made from `great-wave-444.jpg` with libjpeg-turbo 3.2.2's `jpegtran`,
  `jpegtran -progressive -copy none great-wave-444.jpg > great-wave-444-progressive.jpg`: progressive, 201 × 135,
  13,876 bytes, SHA-256 `12a6bf7a9fd35c01e2c8da9e5a20e401ea69c554814160f9e68a9ba27f41658b`.

## great-wave-422.jpg, great-wave-cmyk.jpg and great-wave-restart.jpg

JPEGs that take the decoder's other upsampling, colour and entropy-decoding paths.

- **Work, source and licence:** as `great-wave.jpg`.
- **Files:** made from `great-wave.jpg` with ImageMagick 7.1.2-38 and libjpeg-turbo 3.2.2's `jpegtran`, all
  201 × 135, baseline:
  - `magick great-wave.jpg -resize 201x -sampling-factor 2x1 -strip great-wave-422.jpg`: 4:2:2 chroma, 12,267
    bytes, SHA-256 `862fcadae096b44029db9882bf9709b373f0464646c1568328ed2b12dec9a1d4`.
  - `magick great-wave.jpg -resize 201x -colorspace CMYK -strip great-wave-cmyk.jpg`: four channels with an Adobe
    marker that says YCCK, 18,019 bytes, SHA-256
    `739b572e42b2dd8fbccdc82b8921f9695362f26de255ef106179b151132b1555`. libjpeg-turbo gives no RGB
    for such a file, so its pixels follow zune-jpeg 0.5.17's conversion, as kento-jpeg's brief says.
  - `magick great-wave.jpg -resize 201x -sampling-factor 2x2 -strip w420.jpg`, then
    `jpegtran -restart 3B -copy none w420.jpg > great-wave-restart.jpg`: 4:2:0 with a restart marker every three
    MCUs, so the intervals don't line up with the rows, 11,858 bytes, SHA-256
    `db8db96ff9b3cb46bfa1ae5b802b07bfc194f6c26a195289e97157efef49aac8`. `w420.jpg` isn't kept.

## great-wave-411.jpg

A JPEG with 4:1:1 chroma, a layout kento-jpeg doesn't read. kento read it before it took up kento-jpeg, so the test
holds that it is now refused.

- **Work, source and licence:** as `great-wave.jpg`.
- **File:** made from `great-wave.jpg` with ImageMagick 7.1.2-38,
  `magick great-wave.jpg -resize 201x -sampling-factor 4x1 -strip great-wave-411.jpg`: baseline, 201 × 135,
  `identify` gives its sampling factor as `4x1,1x1,1x1`, 11,291 bytes, SHA-256
  `4dd25daf5f64f6fa1af9a018961ba11e6a4c287e4cc33e51d61ce80718dfddeb`.

## great-wave-16.png, great-wave-alpha.png and great-wave-grey.png

PNGs of the kinds `image` converts to 8-bit RGB each its own way.

- **Work, source and licence:** as `great-wave.jpg`.
- **Files:** made with ImageMagick 7.1.2-38:
  - `magick great-wave.jpg -resize 160x -depth 16 -strip great-wave-16.png`: 16-bit RGB, 160 × 107, resized at 16
    bits so most samples aren't an 8-bit value widened. 94,560 bytes, SHA-256
    `fcf27a69aec70a9a760054d15e5886f7619633c70e7e97f20a174a45c8e99a71`.
  - `magick great-wave-crop.png -alpha set -channel A -fx 'i/w' +channel -strip great-wave-alpha.png`: 8-bit RGBA,
    160 × 120, its alpha rising from transparent at the left edge. 29,677 bytes, SHA-256
    `5ad4abe4d67f5ce4de833e95d899cf0ee6a5953f5b62403a8c6d0e3d385dad05`.
  - `magick great-wave-crop.png -colorspace Gray -strip great-wave-grey.png`: 8-bit grey, 160 × 120, 10,782 bytes,
    SHA-256 `f0e82a3b86f6f1019ee4b71476961d74296d8433aa2e4ac05d37db175b83b710`.

## too-wide.jpg

- **Made for the tests**, not from an artwork: `magick -size 20000x10 xc:gray -strip too-wide.jpg`, a grey JPEG
  wider than kento reads. 1,410 bytes, SHA-256 `d803b62df45503d0de758d4e8a6e4e0af1938d70de6c0050004c46e2961eb569`.
  Not public domain by age: made with ImageMagick for this repository, under its licence.

## great-wave-crop.png

- **Work, source and licence:** as `great-wave.jpg`.
- **File:** made from `great-wave.jpg` with ImageMagick 7.1.2-38,
  `magick great-wave.jpg -crop 160x120+520+300 +repage -strip great-wave-crop.png`: 160 × 120, 26,604 bytes,
  SHA-256 `f85ea773e04254dcac47bddfad2767792425dac533dcddc0ecbf21f959c78728`.

## wheat-field.jpg

- **Work:** Vincent van Gogh, *Wheat Field with Cypresses*, 1889, oil on canvas.
- **Source:** The Metropolitan Museum of Art, object 436535,
  <https://www.metmuseum.org/art/collection/search/436535>, from the museum's original,
  <https://images.metmuseum.org/CRDImages/ep/original/DP-42549-001.jpg>: 4000 × 3184, 8,291,194 bytes, SHA-256
  `b46d02a42fd3bb13b022cefc5beaa997b1d7a28cd7b53e4413d940aa0dc4014d`. The original isn't kept here.
- **Licence:** Public Domain, as the Met's collection API states it (`isPublicDomain: true`, read 2026-12-18),
  under the Met's Open Access programme.
- **File:** made from the original with ImageMagick 7.1.2-38, its canvas's edges cropped away,
  `magick DP-42549-001.jpg -crop 3730x2940+135+132 +repage -resize 1200x -sampling-factor 4:2:0 -quality 85 -strip
  wheat-field.jpg`: a baseline JPEG, 1200 × 946, 4:2:0, 413,692 bytes, SHA-256
  `7fa6b206b6c8af2eb3dc8f38830a0630a3a87b7166bb13b8694e232fe686be4a`. The browser page's second example.

## discs.png

- **Made for the tests**, not from an artwork: `magick -size 200x150 xc:'#F7E8D0' +antialias -fill '#1B2A4A'
  -draw 'circle 60,75 60,20' -fill '#6F9FB5' -draw 'ellipse 145,70 35,48 0,360' -fill '#F7E8D0'
  -draw 'circle 145,70 145,52' -strip discs.png`, with ImageMagick 7.1.2-38: a disc overlapping an ellipse with a
  hole in it, so some of its loops have no corners. 200 × 150, 614 bytes, SHA-256
  `273d656af6ae57c21602e21c99e9468f30b6599ec48499a8f0e9e12e8ab69e9e`. Made with ImageMagick for this repository,
  under its licence.

## curves/

The loops comic-spec's Python finds in the grids `kento pixels` makes from the pictures above, their corners and
the cubics it fits to them, and the traces it writes; `kento curves` must write the same bytes, each cubic's floats
bit for bit in the `--stages` files.
`curves/cases.txt` names each case and its original, `curves/<case>/settings.json` holds its settings, and the
files beside it are its layers' loops (`1-`), corners (`2-`) and cubics (`3-`), a loop a line. Two cases have a
focus, so their runs in its boxes are fitted closer, and `png-discs` has loops with no corner, each fitted as one
run. The originals' works, sources and licences are as above.

Each case also holds four traces: `trace-<decimals>.json` without a focus and `trace-<decimals>-focus.json` with
one, at 0 and 1 decimal places. The focus is the case's own, or else `curves/focus.json`, whose `detail` of 2.3 is
no whole number. `png-line-spray`'s line gives a `least` area, and its spray leaves it to the `detail`.

`png-line-spray`, `png-discs` and `jpeg-only` also hold the traces comic-spec's `within` finds within a budget,
`budget-<n>.json`, which `kento curves --budget` must write, and `curves/budgets.json` lists each search: its case,
the `curves` settings kento is given (the sizes at a coarseness of 1, the case's own coarseness, and a `speck` for
the line and the spray as comic-spec's `layers` works it out), its budget and finest coarseness, and the `by` it
found with its trace, or, where even the coarsest trace is over the budget, that trace's length. Each case is
searched at its coarseness and finest with three budgets: the finest trace's length, halfway to the coarsest's,
and one byte under the coarsest's.

- **Made with:** `loops`, `midpoints`, `corners`, `outline` and `document` of `scripts/trace_art.py` in
  [comic-spec](https://github.com/tcrossland/comic-spec) at e05e3a76d3d34177fbc555e60f78f058f3ba80b6 (the last
  commit with its Python fitter; its `within`, `coarser` and `sizes` are the same on `main` at 8fa5ecc, checked
  2026-12-16), imported by `curves/make.py`, on Python 3.15.3 on macOS aarch64. That trace_art.py squares by
  multiplying (`x*x`), as kento does: Python's `**` calls the platform's `pow`, which on macOS is not always
  correctly rounded; given an earlier one, `make.py` rewrites its squares so. For the traces it hands `document`
  sizes in pixels in place of the ones `sizes` works out from an artwork's shares of its width; for the searches it
  runs `within`, `coarser` and `sizes` themselves, on widths of 1,000, so each share is its size in pixels.
- **Command,** from this repository, with comic-spec checked out beside it:

  ```sh
  cargo build --release
  mkdir -p target/comic-spec
  git -C ../comic-spec show e05e3a7:scripts/trace_art.py > target/comic-spec/trace_art.py
  python3 -I -B tests/fixtures/curves/make.py target/comic-spec/trace_art.py target/release/kento
  ```

Each case's `trace-0.svg` is its `trace-0.json` as comic-spec's `svg` writes it, which `kento svg` must write.

- **Made with:** `svg` of `scripts/trace_art.py` in comic-spec at 4697c93, alone and unchanged, on Python 3.15.3
  on macOS aarch64, 2026-12-17.
- **Command,** from this repository, with comic-spec checked out beside it:

  ```sh
  mkdir -p target/comic-spec
  git -C ../comic-spec show 4697c93:scripts/trace_art.py > target/comic-spec/trace_art-svg.py
  python3 -I -c 'import ast, json, pathlib, sys
  source = pathlib.Path(sys.argv[1]).read_text()
  svg = next(n for n in ast.parse(source).body if isinstance(n, ast.FunctionDef) and n.name == "svg")
  space = {"json": json}
  exec(compile(ast.Module([svg], []), "trace_art.py", "exec"), space)
  for path in map(pathlib.Path, sys.argv[2:]):
      path.with_suffix(".svg").write_text(space["svg"](path.read_text()))
  ' target/comic-spec/trace_art-svg.py tests/fixtures/curves/*/trace-0.json
  ```

`curves/compare.json` lists, for each case, what comic-spec's `difference_pixels` makes of kento's drawings of its
`trace-0.json` and `trace-1.json` at their frame: the SHA-256 of the picture, as a PPM, and the pixels that differ.
`kento compare` must make the same.

- **Made with:** `difference_pixels`, `DIFF_FADE` and `DIFF_MARK` of `scripts/trace_art.py` in comic-spec at
  4697c93, alone and unchanged, on Python 3.15.3 on macOS aarch64, 2026-12-17, given `kento draw`'s pictures.
- **Command,** from this repository, with comic-spec checked out beside it and kento built:

  ```sh
  mkdir -p target/comic-spec
  git -C ../comic-spec show 4697c93:scripts/trace_art.py > target/comic-spec/trace_art-diff.py
  python3 -I -c 'import ast, hashlib, json, pathlib, subprocess, sys
  source, kento = pathlib.Path(sys.argv[1]).read_text(), sys.argv[2]
  wanted = [n for n in ast.parse(source).body
            if (isinstance(n, ast.FunctionDef) and n.name == "difference_pixels")
            or (isinstance(n, ast.Assign) and any(getattr(t, "id", "") in ("DIFF_FADE", "DIFF_MARK") for t in n.targets))]
  space = {}
  exec(compile(ast.Module(wanted, []), "trace_art.py", "exec"), space)
  out = []
  for case in map(pathlib.Path, sys.argv[3:]):
      drawn = []
      for name in ("trace-0.json", "trace-1.json"):
          ppm = subprocess.run([kento, "draw", str(case / name), "-o", "/dev/stdout"], check=True, capture_output=True).stdout
          cut = ppm.index(b"\n255\n") + 5
          drawn.append((ppm[:cut], ppm[cut:]))
      (header, a), (_, b) = drawn
      pane, changed = space["difference_pixels"](a, b)
      out.append({"case": case.name, "a": "trace-0.json", "b": "trace-1.json",
                  "sha256": hashlib.sha256(header + pane).hexdigest(), "changed": changed})
  print(json.dumps(out, indent=1))
  ' target/comic-spec/trace_art-diff.py target/release/kento tests/fixtures/curves/*/ > tests/fixtures/curves/compare.json
  ```
