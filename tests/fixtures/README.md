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

## too-wide.jpg

- **Made for the tests**, not from an artwork: `magick -size 20000x10 xc:gray -strip too-wide.jpg`, a grey JPEG
  wider than kento reads. 1,410 bytes, SHA-256 `d803b62df45503d0de758d4e8a6e4e0af1938d70de6c0050004c46e2961eb569`.
  Not public domain by age: made with ImageMagick for this repository, under its licence.

## great-wave-crop.png

- **Work, source and licence:** as `great-wave.jpg`.
- **File:** made from `great-wave.jpg` with ImageMagick 7.1.2-38,
  `magick great-wave.jpg -crop 160x120+520+300 +repage -strip great-wave-crop.png`: 160 × 120, 26,604 bytes,
  SHA-256 `f85ea773e04254dcac47bddfad2767792425dac533dcddc0ecbf21f959c78728`.

## loops/

The loops comic-spec's Python finds in the grids `kento pixels` makes from the pictures above; `kento curves`
must find the same ones, in the same order. `loops/cases.txt` names each case and its original,
`loops/<case>/settings.json` holds its settings, and the files beside it are its layers' loops, a loop a line.
The originals' works, sources and licences are as above.

- **Made with:** `loops` and `read_pgm` of `scripts/trace_art.py` in
  [comic-spec](https://github.com/tcrossland/comic-spec) at 15e0d665853ab7b4cf95c2f61089f5d00a84a2a3, imported by
  `loops/make.py`, on Python 3.15.3.
- **Command,** from this repository, with comic-spec checked out beside it:

  ```sh
  cargo build --release
  mkdir -p target/comic-spec
  git -C ../comic-spec show 15e0d66:scripts/trace_art.py > target/comic-spec/trace_art.py
  python3 -I -B tests/fixtures/loops/make.py target/comic-spec/trace_art.py target/release/kento
  ```
