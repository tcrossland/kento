# Test pictures

Pictures the tests run the pixel stage on. `stages.sha256` holds the SHA-256 of every file each case writes. The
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

## great-wave-crop.png

- **Work, source and licence:** as `great-wave.jpg`.
- **File:** made from `great-wave.jpg` with ImageMagick 7.1.2-38,
  `magick great-wave.jpg -crop 160x120+520+300 +repage -strip great-wave-crop.png`: 160 × 120, 26,604 bytes,
  SHA-256 `f85ea773e04254dcac47bddfad2767792425dac533dcddc0ecbf21f959c78728`.
