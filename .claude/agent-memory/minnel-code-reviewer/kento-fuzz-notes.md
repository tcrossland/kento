---
name: kento-fuzz-notes
description: kento's fuzz crate, fuzz.yml and the ci.yml lock-drift step (claude/fuzz-readers, 2026-12-17): cargo-fuzz defaults, cmin, cache, lock check method
metadata:
  type: project
---

Verified 2026-12-17 on bd6d9b5, re-reviewed on 9948679 (all four first-round Warnings fixed); recheck if `fuzz/`,
`.github/workflows/fuzz.yml`, the "Check the fuzz targets build kento's own versions" step in ci.yml or the fuzz
bullet in docs/architecture.md has moved. See [[kento-wasm-notes]] for the other CI job notes.

- `fuzz/Cargo.lock` must be kento's lock plus the fuzz-only crates (libfuzzer-sys, arbitrary, cc, jobserver,
  shlex, find-msvc-tools, kento-fuzz). Remake offline: `cp Cargo.lock fuzz/Cargo.lock` then
  `cargo metadata --manifest-path fuzz/Cargo.toml`. Checked: `cargo metadata --locked` on the fuzz crate passes.
- The ci.yml drift step compares (name, version) pairs with `comm -13` and `grep -Fwf` on the names. The names
  are quoted in the lock (`"kento"`), so `-w` can't match `"kento-fuzz"`. Re-ran it under `bash -e -o pipefail`
  with BSD awk, gawk and mawk: passes on the fixed lock, fails naming the 3 stale crates on 51a12a8's lock, fails
  naming kento 0.2.0 when the root version is bumped. A root `cargo update` (or Dependabot, none configured)
  now fails CI until the lock is remade, by design; the message gives the command.
- cargo-fuzz 0.13.2 (read from its source): default build is release plus `-Cdebug-assertions` (overflow checks
  and `debug_assert!` fire), ASan on, no `--locked` flag. libFuzzer defaults: `-timeout` 1200 s, `-rss_limit_mb`
  2048, `-max_len` from the largest seed (404 KB), so the 512 MiB / MOST_TRACE_FILE refusals are unreachable.
- `cargo fuzz cmin <target> <corpus> -- args` runs `-merge=1 tmp corpus`, then swaps the dirs; a failed merge
  prints "Failed to minimize corpus" and still exits 0, so the step can't fail on it. It minimises the corpus
  alone (fixtures are not in it), so the cache stops growing.
- `-rss_limit_mb=4096`: the decoder's legal peak is 2.0 GB at 100 MP for 16-bit RGBA PNG (kento-review-notes), so
  about 3 GB at 150 MP by extrapolation, plus ASan; reaching it needs a valid max-size header in <=404 KB.
- Weekly cron plus actions/cache: unused entries are evicted after 7 days, a save needs the job to succeed; the
  cron is now twice a week (`1,4`). A new workflow can't be `workflow_dispatch`ed from a branch, so fuzz.yml also
  has a `pull_request` trigger on `fuzz/**` and itself (the PR's own run is the first real run).
- Licences read from ~/.cargo/registry/src: libfuzzer-sys 0.4.13 `(MIT OR Apache-2.0) AND NCSA` (permissive; dev
  tooling, never linked into kento); arbitrary, cc, jobserver, shlex 2.0.1, find-msvc-tools MIT OR Apache-2.0.
- The nightly name and cargo-fuzz version sit in fuzz.yml env, a fuzz/Cargo.toml comment and the architecture.md
  command; pointer comments now name all three.
- Open nits left (re-review): the architecture.md CI bullet doesn't mention the lock-drift step; the draw target's
  `size = None`/mask paths are unfuzzed on purpose (author's reason: legal runs reach the frame limits' time).
