# The bench

kento traced on real artworks: 19 public-domain paintings and prints, each at four levels of detail, with the
settings [comic-spec](https://github.com/tcrossland/comic-spec) traces them with. It times each trace, records its
size and scores, and checks that it is byte for byte the trace comic-spec has committed.

No original is kept in this repository. Each is fetched once from its museum into `target/bench/originals/`, and
refused if its SHA-256 isn't the one `artworks.json` records, or one `originals.py` lists for another file of the same
picture.

## Running it

Python 3.11 or later, with nothing to install, and kento built:

```bash
cd /path/to/kento && cargo build --release && python3 -I -B bench/run.py
```

It prints a line a trace and writes the table to `target/bench/results.csv`. Name artworks to run only those, and
pass `--repeat N` to time each trace N times (3 by default; the best and the median are kept):

```bash
cd /path/to/kento && python3 -I -B bench/run.py --repeat 1 great-wave wheat-field
```

It exits 1 if any trace differs from comic-spec's.

**What the times cover.** kento's time is a whole `kento trace`: decoding the full original, rectifying it,
sorting its pixels into inks and fitting the curves. The originals run from 2.5 to 127 megapixels; the three
Yoshida prints from the Minneapolis Institute of Art are each about 10,000 × 13,000 pixels. The four levels of
an artwork take about as long as each other, so most of the time goes on the work they share: decoding and the
pixels, not the curves.

## The gallery

`gallery.py` writes [the gallery](https://tcrossland.github.io/kento/docs/artworks/), a page for each artwork with its
original beside its traces, into `target/site/`, and [Zensical](https://zensical.org) builds the site into
`target/site/build/`. The site's own pages and the pinned requirements are in [`site/`](../site/). With kento built:

```bash
cd /path/to/kento && python3 -m venv target/site-venv && target/site-venv/bin/pip install --quiet --require-hashes --only-binary :all: -r site/requirements.txt && python3 -I -B bench/gallery.py && target/site-venv/bin/zensical build --strict -f target/site/zensical.toml
```

Name artworks after `gallery.py` to write only their pages. A trace that differs from comic-spec's is reported and
noted on its page, but doesn't fail the run.

## The artworks

Each artwork's original, its source and its licence are recorded in [`artworks.json`](artworks.json), from
comic-spec's [art README](https://github.com/tcrossland/comic-spec/blob/main/src/comicspec/art/README.md), and its
settings at each level in [`settings/`](settings/).

<!-- artworks: written by export.py -->
| Artwork | Work | Source | Licence |
|---|---|---|---|
| `great-wave` | Katsushika Hokusai, *Under the Wave off Kanagawa (Kanagawa oki nami ura)*, c. 1830–32 | [The Metropolitan Museum of Art](https://www.metmuseum.org/art/collection/search/45434) | Public Domain |
| `mona-lisa` | Leonardo da Vinci, *Mona Lisa*, c. 1503–19 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Mona_Lisa,_by_Leonardo_da_Vinci,_from_C2RMF_retouched.jpg) | Public Domain |
| `takiyasha-left` | Utagawa Kuniyoshi, *Takiyasha the Witch and the Skeleton Spectre*, c. 1844 | [RISD Museum](https://risdmuseum.org/art-design/collection/takiyasha-summons-skeleton-confront-mitsukuni-soma-castle-132336) | CC0 1.0 |
| `takiyasha-centre` | Utagawa Kuniyoshi, *Takiyasha the Witch and the Skeleton Spectre*, c. 1844 | [RISD Museum](https://risdmuseum.org/art-design/collection/takiyasha-summons-skeleton-confront-mitsukuni-soma-castle-132336) | CC0 1.0 |
| `takiyasha-right` | Utagawa Kuniyoshi, *Takiyasha the Witch and the Skeleton Spectre*, c. 1844 | [RISD Museum](https://risdmuseum.org/art-design/collection/takiyasha-summons-skeleton-confront-mitsukuni-soma-castle-132336) | CC0 1.0 |
| `red-fuji` | Katsushika Hokusai, *South Wind, Clear Sky (Gaifū kaisei)*, c. 1830–32 | [The Metropolitan Museum of Art](https://www.metmuseum.org/art/collection/search/36490) | Public Domain |
| `young-woman` | Johannes Vermeer, *Study of a Young Woman*, c. 1665–67 | [The Metropolitan Museum of Art](https://www.metmuseum.org/art/collection/search/437879) | Public Domain |
| `wheat-field` | Vincent van Gogh, *Wheat Field with Cypresses*, 1889 | [The Metropolitan Museum of Art](https://www.metmuseum.org/art/collection/search/436535) | Public Domain |
| `grande-jatte-study` | Georges Seurat, *Study for "A Sunday on La Grande Jatte"*, 1884 | [The Metropolitan Museum of Art](https://www.metmuseum.org/art/collection/search/437658) | Public Domain |
| `rhinoceros` | Albrecht Dürer, *The Rhinoceros*, 1515 | [The Metropolitan Museum of Art](https://www.metmuseum.org/art/collection/search/356497) | Public Domain |
| `madame-x` | John Singer Sargent, *Madame X (Virginie Amélie Avegno Gautreau)*, 1883–84 | [The Metropolitan Museum of Art](https://www.metmuseum.org/art/collection/search/12127) | Public Domain |
| `sudden-shower` | Utagawa Hiroshige, *Sudden Shower over Shin-Ōhashi Bridge and Atake (Ōhashi Atake no yūdachi)*, 1857 | [The Metropolitan Museum of Art](https://www.metmuseum.org/art/collection/search/36461) | Public Domain |
| `glittering-sea` | Yoshida Hiroshi, *Glittering Sea (Hikaru umi)*, 1926 | [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Hiroshi_Yoshida,_Hikaru_umi,_1926.jpg) | Public Domain |
| `sailing-boats-evening` | Yoshida Hiroshi, *Sailing Boats: Evening (Hansen, yū)*, 1926 | [Minneapolis Institute of Art](https://collections.artsmia.org/art/117464) | Public Domain |
| `sailing-boats-night` | Yoshida Hiroshi, *Sailing Boats: Night (Hansen, yoru)*, 1926 | [Minneapolis Institute of Art](https://collections.artsmia.org/art/58666) | Public Domain |
| `sailing-boats-mist` | Yoshida Hiroshi, *Sailing Boats: Mist (Hansen, kiri)*, 1926 | [Minneapolis Institute of Art](https://collections.artsmia.org/art/58315) | Public Domain |
| `harvesters` | Pieter Bruegel the Elder, *The Harvesters*, 1565 | [The Metropolitan Museum of Art](https://www.metmuseum.org/art/collection/search/435809) | Public Domain |
| `mada-primavesi` | Gustav Klimt, *Mäda Primavesi (1903–2000)*, 1912–13 | [The Metropolitan Museum of Art](https://www.metmuseum.org/art/collection/search/436819) | Public Domain |
| `dance-class` | Edgar Degas, *The Dance Class*, 1874 | [The Metropolitan Museum of Art](https://www.metmuseum.org/art/collection/search/438817) | Public Domain |
<!-- end of artworks -->

comic-spec traces eight more works, which are left out here: three in copyright, traced for a strip that parodies
them (soup-can, aneto-caldo, avecrem); four Yoshida prints a museum states are public domain but whose term may
still run in the United States (taj-mahal-mist, hirosaki-castle, yomei-gate, toshogu-shrine); and pop-mona, which
has no URL to fetch it from.

## Exporting the settings again

`export.py` writes `settings/`, `artworks.json` and the table above from comic-spec at one commit. It reads
comic-spec's `scripts/trace_art.py`, `scripts/artworks.toml`, its art README and its committed traces with
`git show`, and makes each settings file with trace_art.py's own functions, so `kento trace` given it writes the
trace comic-spec writes. With comic-spec checked out beside kento:

```bash
cd /path/to/kento && git -C ../comic-spec fetch && python3 -I -B bench/export.py ../comic-spec origin/main
```

`artworks.json` names the commit the files came from.
