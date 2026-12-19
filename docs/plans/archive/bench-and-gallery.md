# Plan: a bench and a gallery of public-domain artworks   (approved 2026-12-19)

**Status:** done (2026-12-19)

## Goal

kento traced on real artworks, not only its test pictures: a bench that times kento and records its traces'
sizes and scores, and a gallery that shows each scan beside its traces. The artworks are the public-domain ones
comic-spec traces, with comic-spec's own settings for each, so every trace can be checked against the one
comic-spec has committed. No original goes into git: each is fetched from its museum, checked against its
SHA-256 and cached under `target/`.

## Out of scope

- The works comic-spec traces that are in copyright (soup-can, aneto-caldo, avecrem), the Yoshida prints whose
  term may still run in the United States (taj-mahal-mist, hirosaki-castle, yomei-gate, toshogu-shrine), and
  pop-mona, which has no URL.
- Timings on the gallery: CI machines vary, so the site shows only what is the same everywhere.
- A quality score for VTracer's output: `kento score` reads traces, not SVG.

---

## Stage 1 — The bench   [done]
Suggested model: Opus 5.5. The export reads comic-spec's code, and a wrong reading shows only as a hash that
doesn't match.

- [x] `bench/export.py` writes `bench/settings/<artwork>-<level>.json` (four levels each) and
  `bench/artworks.json` from comic-spec's `trace_art.py`, `artworks.toml` and art README at one commit, as
  `tests/fixtures/curves/make.py` imports trace_art.py — files: `bench/export.py`, `bench/settings/`,
  `bench/artworks.json`
- [x] `bench/originals.py` fetches and checks each original; `bench/run.py` times `kento trace` on each, and
  records bytes, scores and whether the trace matches comic-spec's; `--vtracer` times VTracer on the same
  picture — files: `bench/originals.py`, `bench/run.py`
- [x] `bench/README.md`: what is measured, how to run and re-export, each artwork's source and licence
- Acceptance: every one of the traces has comic-spec's committed SHA-256. A full run's table is recorded under
  Deviations.

## Stage 2 — The gallery   [done]
Suggested model: Opus 5.5 for the site's look; Sonnet 5.5 could write the generator.

- [x] A Zensical site in `site/`, pinned with hashes; `bench/gallery.py` generates each artwork's page and
  pictures into `target/site/` (the scan by `kento rectify`, each level's trace by `kento trace` and `kento svg`,
  bytes and scores, the settings to open in the tracing page, the credits) — files: `site/`, `bench/gallery.py`
- [x] `page.yml` builds the site into the page's artifact under `docs/`; a `gallery` job in `ci.yml` builds it on
  every pull request, the originals cached by the manifest's hash — files: `.github/workflows/`
- [x] The README, the tracing page's footer and CLAUDE.md link or name it; CHANGELOG gains it under Unreleased
- Acceptance: `zensical build --strict` passes locally and in CI; the gallery looks right at desktop width and at
  375 px; an original and a settings file opened in the tracing page give the gallery's trace.

---

## Deviations

- **19 artworks, not 20.** The approved plan's count was wrong; its own list names 19. Four levels each give 76
  settings files.
- **The export reads comic-spec's commit itself.** `export.py` takes a checkout and a commit and reads every file
  with `git show`, in place of three extracted files. trace_art.py reads `artworks.toml` beside it when loaded, so
  both are written to `target/comic-spec/<commit>/scripts/` first. CC0 1.0 counts as public domain (the Takiyasha
  sheets), and a section that refers to another ("as for `great-wave.jpg`") is followed.
- **page.yml has no cache of the originals.** Its build is made from the commit and pinned inputs only, as its
  comment says; each original is fetched and checked against its SHA-256. CI's gallery job caches them.
- **The tracing page opens the original, not the scan.** The scan is already rectified, so the settings would
  rectify it twice. Each artwork's page says to save the museum's original and open it with a level's settings.
  Opening it by address fails for the Met: its GET has no CORS header (its HEAD does).
- **No timings on the site, and no page on how the bench works:** the site links `bench/README.md`, so the bench
  is described in one place.
- **Recorded checks**, on the branch's working tree at cf53758 plus the uncommitted changes:
  - `python3 -I -B bench/export.py ../comic-spec origin/main` (comic-spec f4e0f8b): 19 artworks, 76 settings files.
  - `python3 -I -B bench/run.py --repeat 1`: 76 traces, every one comic-spec's committed trace byte for byte.
  - `python3 -I -B bench/run.py` (`--repeat 3`) on an Apple M2: 76 of 76 the same, 83.8 s at best in all. Each
    artwork's four levels are within 0.06 s of each other: from 0.32 s (grande-jatte-study, 2.6 megapixels) to
    3.06 s (sailing-boats-night, 125 megapixels).
  - `--vtracer` with a missing path is refused with exit 2.
  - `bench/run.py --repeat 1 --vtracer` with VTracer 1.0.0 (`cargo install vtracer-cli`, MIT OR Apache-2.0, its
    default settings and the level's inks as `--palette`) on an Apple M2: kento 84.2 s and 10.7 MB of trace for
    all 76; VTracer 157.0 s and 254 MB of SVG. At rough and low VTracer took 9.9 s a level for all 19 and was
    faster on 12 and 13 artworks. At medium and high it took 68 s a level and was faster on 6. Its slowest was
    wheat-field at medium, 11.5 s against kento's 0.56 s. kento's time includes decoding the full original and
    rectifying it, and VTracer's covers only its trace of kento's rectified picture, so this favours VTracer.
  - `cargo build --release`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`:
    all pass (318 tests), no Rust changed.
  - `python3 -I -B bench/gallery.py` (1 min 44 s), then `zensical build --strict`: no issues, 23 MB.
  - In the browser pane, the page and the gallery served together as Pages serves them: the index's grid and an
    artwork's page at desktop width and at 375 px, no overflow, no console errors from the gallery; the Great
    Wave's original and `great-wave-low.json` opened in the tracing page gave an SVG with the gallery's SHA-256
    (`d8ca2832…`).
- **Pre-merge review, 2026-12-19,** on cf53758..01e3dba at thorough depth: the branch changes two workflows and
  adds scripts. `/code-review high` found four important issues. `minnel:code-reviewer` (Sonnet, high effort,
  3 min 29 s, 84,299 tokens) found no Critical issues and rated three Warnings:
  - **gallery.py refused a trace that isn't comic-spec's.** A deliberate change to kento's output would have
    blocked CI and the page's deploy until comic-spec traced with an unreleased kento. The gallery now reports
    the mismatch and says so on the artwork's page; `bench/run.py` stays the check that fails.
  - **The index's titles weren't escaped in HTML,** so the Seurat card's alt text broke on its quotes. They are
    escaped now.
  - **A cached original was used without its SHA-256 being checked,** and a fetch had one try. Now a cached file
    is hashed and fetched again if it differs, a fetch has three tries, and the user agent names the repository.

  It rejected `/code-review`'s `--only-binary` finding: every pinned wheel resolves for Python 3.13 and 3.14 on
  x86_64 and aarch64. It lowered the deploy-timeout finding to a Suggestion: about 10–12 minutes against 20 is
  likely, but the first run should be watched. Of its Suggestions, the docstring no longer claims nothing is
  written on a failure, and `web/.gitignore` ignores `page/docs/`.
- **Re-run of the review, 2026-12-19,** on 01e3dba..d126684 at thorough depth. `/code-review high` found no
  important issues. `minnel:code-reviewer` (Sonnet, high effort, 1 min 14 s, 47,173 tokens) found no Critical
  issues and confirmed the three fixes. It rated three new Warnings, fixed after it (no further re-run is due):
  - **The workflows' comments still said each trace is held to comic-spec's.** They now say it is compared, and
    a trace that differs is noted on its page. No workflow runs `bench/run.py`, so the check that fails on a
    difference is a manual one, run before re-exporting or releasing.
  - **The retry missed a connection reset or a short body, and retried a 404.** Now `read()` is inside the try,
    `OSError` and `http.client.HTTPException` are retried, a short body counts as a failed try through its hash,
    and a refusal below 500 other than 408 or 429 isn't retried.
  - **The checks after the fixes weren't recorded:** they are below.

  It also suggested that the page's note on a differing trace name no cause. The note now reads "This trace
  differs from the one comic-spec has committed for these settings."
- **Checks after the review's fixes**, on d126684's tree and then the next commit's:
  - On d126684, `python3 -I -B bench/gallery.py` (all 19) and `zensical build --strict`: no issues. The built
    index has `alt="Study for &quot;A Sunday on La Grande Jatte&quot;, traced"`.
  - On d126684, with great-wave low's hash altered in the manifest: a stderr warning, exit 0 and the note on
    the page; the manifest was then restored, and git shows it unchanged.
  - On d126684, a cached original truncated by hand was hashed, fetched again, and then matched.
  - On the next commit, `originals.fetched` against a server on localhost: a short body and a reset each failed
    three times, a 404 once, and two 503s then a good body succeeded on the third try. Then `bench/gallery.py`
    (all 19) and `zensical build --strict`: no issues; both workflows parse.

## Corrections
- 2026-12-20 — retro: 0 escaped of 3 fixes since ad8b393, up to b2be467
