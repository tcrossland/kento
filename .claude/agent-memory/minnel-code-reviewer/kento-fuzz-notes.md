---
name: kento-fuzz-notes
description: kento's fuzz crate and weekly fuzz.yml (claude/fuzz-readers, 2026-12-17): lock drift, cargo-fuzz defaults, cache eviction, workflow_dispatch limit, doc flags
metadata:
  type: project
---

Verified 2026-12-17 on bd6d9b5 (claude/fuzz-readers); recheck if `fuzz/`, `.github/workflows/fuzz.yml` or the
fuzz bullet in docs/architecture.md has moved. See [[kento-wasm-notes]] for the other CI job notes.

- `fuzz/Cargo.lock` was resolved alone, so zune-jpeg, zune-core and zlib-rs differ from the root `Cargo.lock`
  (fuzzed decoders are not the shipped ones). Fix that works offline: `cp Cargo.lock fuzz/Cargo.lock` then
  `cargo metadata --manifest-path fuzz/Cargo.toml`; it keeps the root's pins and adds only libfuzzer-sys, arbitrary,
  cc, jobserver, shlex, find-msvc-tools. The `--locked` lint in ci.yml fails on a root version bump (tried 0.2.1:
  "cannot update the lock file ... because --locked"), but not when only root `cargo update` drifts the shared
  pins, so drift is undetected. The release ritual needs `cargo update -p kento --manifest-path fuzz/Cargo.toml`.
- cargo-fuzz 0.13.2 (read from its source): default build is release plus `-Cdebug-assertions` (so overflow checks
  and `debug_assert!` fire), ASan on, no `--locked` flag exists. libFuzzer defaults: `-timeout` 1200 s,
  `-rss_limit_mb` 2048, `-max_len` from the largest seed (404 KB here), so the 512 MiB / MOST_TRACE_FILE size
  refusals are unreachable by fuzzing; header-declared sizes are reachable.
- `-rss_limit_mb=2048` is under the decoder's legal peak at 150 MP (kento-review-notes: 2.0 GB for 16-bit RGBA PNG at
  100 MP); reaching it needs a valid max-size file within max_len, so remote. Suggest 4096 (the project's bound).
- Weekly cron plus actions/cache: entries unused for 7 days are evicted, and a save happens only if the job
  succeeds, so a weekly cron sits at the edge (any later-than-last-week start loses the corpus). Twice a week fixes it.
- A new workflow file can't be started by `workflow_dispatch` from a branch until it is on the default branch
  (GitHub docs); the author's plan to run it by hand once pushed would fail. First real run is after merge.
- Licences read from ~/.cargo/registry/src: libfuzzer-sys 0.4.13 `(MIT OR Apache-2.0) AND NCSA` (permissive; dev
  tooling, never linked into kento); arbitrary, cc, jobserver, shlex 2.0.1, find-msvc-tools MIT OR Apache-2.0.
- The nightly name sits in three places (fuzz.yml NIGHTLY, fuzz/Cargo.toml comment, architecture.md command).
