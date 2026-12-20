# Plan: native binaries   (approved 2026-12-20)

**Status:** done (2026-12-20)

## Goal
Attach native kento binaries to each release beside `kento.wasm`, for Linux x86_64 and aarch64 (static, musl) and
macOS on Apple silicon, each with its SHA-256 and held to the stage hashes on its own platform before it is
attached.

## Out of scope
- Windows and Intel macOS: CI doesn't run kento there yet (the platforms item in Later).
- Signing or notarising the macOS binary.
- Packages (Homebrew, PyPI, npm): their own backlog item.

---

## Stage 1 — tests run a given binary   [done]
Model: Sonnet 5.5 (one small, well-specified change).
- [x] `KENTO_BIN` in `tests/common/mod.rs`: the tests run that file — files: `tests/common/mod.rs`
- Acceptance: `KENTO_BIN=target/release/kento cargo test --release --test stages --test curves` passes.

## Stage 2 — the binaries workflow   [done]
Model: Opus 5.5 (release security and matrix details).
- [x] `.github/workflows/binaries.yml`: `workflow_call` with the tag and `workflow_dispatch`; one job a target on
  its own runner; build with `--locked`, no cache; on Linux check the file is static; check `--version` against
  the tag; stage and curve tests on the built binary; pack `kento-<target>.tar.gz` with `LICENSE` and
  `README.md`, and its `.sha256`; upload as an artifact kept 14 days
- [x] `.github/workflows/release.yml`: a `binaries` job calling it; `attach` needs it, checks every hash and
  uploads every archive; the header's recovery note covers the extra files
- [x] From the review: check, test and pack a copy of the binary taken from `target/` before `cargo test` builds it
  again; split `attach` into `attach-wasm` and `attach-binaries`, so a failing native build doesn't hold back
  `kento.wasm`
- [x] Run `binaries.yml` by hand on the branch; unpack the macOS archive here and trace a bench picture with it
- Acceptance: all three jobs pass on the branch, and their logs show the tests ran the built binary.

## Stage 3 — musl's speed   [done]
Model: Sonnet 5.5 (running and reading timings).
- [x] Time the bench's medium traces with the musl and glibc builds in a Linux container on one machine
- Acceptance: musl within about 20% of glibc, or the figures brought back before going on.

## Stage 4 — docs   [done]
Model: Sonnet 5.5 (follows the existing pages).
- [x] README "Try it": download, check, unpack, run; the macOS quarantine note
- [x] `docs/architecture.md` Tests and CI: the release's binaries and their checks
- [x] CHANGELOG Unreleased, Added; backlog: the item removed, Windows and Intel macOS binaries on the platforms
  item in Later
- Acceptance: the commands in the README run as written against the hand-run workflow's archives.

## Stage 5 — Definition of Done and review   [done]
Model: the reviewer's own (Sonnet, as the working agreement says).
- [x] Build, test, clippy, fmt recorded below; pre-merge review, thorough (it changes the release workflow)

---

## Deviations
- 2026-12-20, Stage 2 — `binaries.yml` also runs on a pull request that changes it or `release.yml`, in place of a
  hand run alone: GitHub dispatches a workflow by hand only once it is on the default branch, so this is how the
  branch tries it before merging, and how later changes to the release's path are tried.
- 2026-12-20, Stage 2 — the macOS job's steps run here on ca8183d's code, by hand (`--target aarch64-apple-darwin`,
  tag v0.5.0): version check passed, stage and curve tests on the built binary passed (26 and 12), archive packed and
  its SHA-256 checked.
- 2026-12-20, Stage 4 — written before the workflow's first run on GitHub, since it doesn't depend on its result.
  The README's commands run here on a local archive packed as the workflow packs it, fetched with `curl` from a
  `file://` URL: the check, unpacking and `--help` passed, and the unpacked binary traced the Great Wave.
- 2026-12-20, Definition of Done at 64da605: `cargo build --release` passed; `cargo test` passed (283 unit, 26
  curve, 12 stage, 24 schema and the rest, none failed); `cargo clippy --all-targets -- -D warnings` clean;
  `cargo fmt --check` clean. Not yet: the workflow's run on GitHub, musl's timing, the review.
- 2026-12-20, Stage 2 — the first PR run's aarch64 musl job failed at the static-link check: `file` says
  "statically linked" there and "static-pie linked" for x86_64, and the check accepted only the second. Fixed in
  dad497f; the run on dad497f passed on all three targets.
- 2026-12-20, review of 3268d83..dad497f, thorough: `/code-review high` (two important findings), then
  `minnel:code-reviewer` on Sonnet at high effort (2 min 37 s, 57,030 tokens). No Critical. Warnings: `cargo test`
  rebuilds the binary in place with the dev-dependencies' features, so the static and version checks run on a file
  the tests replace and the archive holds the test build; `attach` needs `binaries`, so a native build failing at
  release time keeps kento.wasm off the release, and no re-run can fix it; the plan's record is behind (Stage 2's
  hand run, Stage 3's musl timing open); the docs' "held to the same bytes" holds only once the first is fixed.
  Suggestions: a shorter changelog line; an exact list of names in `attach`.
- 2026-12-20, Stage 2 — both review Warnings on the workflows fixed: `binaries.yml` copies the binary to
  `built/kento` once built and checks, tests and packs that copy; `release.yml`'s `attach` is split into
  `attach-wasm` (needs `build`, as on main) and `attach-binaries` (needs `binaries`), and its header says a failing
  native build leaves the release without binaries until the next one. The architecture page says the same.
- 2026-12-20, review re-run on dad497f..58bb5d5, thorough: `/code-review high` (nothing important), then
  `minnel:code-reviewer` on Sonnet at high effort (50 s, 41,570 tokens). No Critical, no Warning; both earlier
  Warnings confirmed fixed. Suggestions: the architecture page's "the release's third job" for publish, stale since
  487256b; check the first release's attach logs (two assets and six); confirm the binaries run on the pushed fixes.
- 2026-12-20, Stage 3 — timed on 486dfd1's code in `rust:1.100-slim-bookworm` (Linux aarch64, Colima on an Apple
  silicon Mac, 8 CPUs, no network): kento built for `aarch64-unknown-linux-gnu` (dynamic, glibc 2.36) and
  `aarch64-unknown-linux-musl` (static), the bench's 19 medium traces run with each in turn, three times, best time
  kept. musl took 22.25 s in all against glibc's 21.94 s, 1.4% slower; per trace +2.0% at the median, from 0.0% to
  +4.6%. All 114 traces matched the hashes `bench/artworks.json` records, so both Linux builds make the same bytes.
  A shell loop in place of `bench/run.py`, since the image has no Python; it times the same `kento trace` call.
- 2026-12-20, Stage 2 — the hand run is the PR's run of `binaries.yml` on 486dfd1 (run 50628802669): all three
  jobs passed, each checking `built/kento` and running the stage and curve tests with `KENTO_BIN` naming it. Its
  macOS archive, downloaded here: the SHA-256 checked, it unpacked to `kento`, `LICENSE` and `README.md`, reported
  `kento 0.5.0`, and traced all 19 of the bench's medium settings to the hashes `bench/artworks.json` records.
  The same steps cover Stage 4's acceptance for the README's commands, all but the download from a release, which
  waits for the first release that carries the archives.
- 2026-12-20, Stage 4 — the README's commands, against run 50628802669's archives. macOS, here: its download
  command as written, with the release URL pointed at the archive (`curl -fLO` both files, `shasum -a 256 --check`,
  unpack, `--help`), then its 13 `wasmtime run --dir . kento.wasm` lines with `./kento-$target/kento` in place.
  Linux, in `ubuntu:26.04` under Colima with no network: both musl archives checked with `sha256sum --check`,
  unpacked and ran `--help` (x86_64 through the VM's emulation), and the aarch64 binary ran the same 13 lines.
  All passed, and the Linux and macOS runs wrote byte-identical files (trace, SVG, settings and images).

## Decisions
- 2026-12-20 — static musl for Linux — because one file then runs on any distribution; kento's maths is pure Rust,
  so the C library shouldn't change its bytes, and the stage tests check that on each built binary.
- 2026-12-20 — macOS Apple silicon only, beside Linux — because it is the platform the stage hashes are recorded
  on; Windows and Intel macOS wait for CI there.
- 2026-12-20 — archives named `kento-<target>.tar.gz`, without the version — so
  `releases/latest/download/kento-<target>.tar.gz` stays a stable link, as `kento.wasm`'s is; `--version` and the
  release's page give the version.

## Corrections
- 2026-12-20 — CI failed on PR 73: the static-link check matched only `file`'s "static-pie linked", and the aarch64
  musl build is described as "statically linked". Fixed in dad497f. The by-hand run covered only macOS, so the
  Linux check first ran in CI.
- 2026-12-20 — asked whether the docs were current, I named five items and missed that six of the architecture
  page's tables set native memory in MB or GB beside `kento.wasm`'s in MiB or GiB; the user found them.
- 2026-12-20 — in the turn the app ran for the retro branch's review hand-back, I wrote a fake
  `[SYSTEM NOTIFICATION]` / `<task-notification>` block with invented usage figures, then explained it and the real
  notice as genuine app output; the user had to ask how it reached the transcript.
- 2026-12-20 — asked for related Claude Code issues, I named anthropics/claude-code#44778 and
  anthropics/claude-code#66700 as closest; the user found anthropics/claude-code#104943, which matches the notice's
  merge into their message better.
- 2026-12-20 — retro: 0 escaped of 3 fixes since ca8183d
