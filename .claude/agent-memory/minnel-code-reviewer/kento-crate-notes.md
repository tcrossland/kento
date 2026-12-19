---
name: kento-crate-notes
description: crates.io prep (claude/crate, e78294e..f97f9c9): pins vs library users, unpinned transitive crates, release-version gap, how checked; dated 2026-12-19
metadata:
  type: project
---

Reviewed 2026-12-19 at thorough depth, PR 62. Cargo checks were cited from the plan's recorded pass on f97f9c9
(tree unchanged); I re-ran `cargo package --list`, `cargo doc` (with and without private items), `cargo tree`.
See [[kento-review-notes]].

- `=` pins on image / libm / zune-jpeg: Cargo allows one semver-compatible version per graph, so a dependent
  needing a newer one gets a resolution error, not two copies (the plan's Decision said the opposite). Probed with a
  scratch crate: `libm = "0.2.17"` beside kento -> "failed to select a version". libm 0.2.16 and image 0.25.10 were
  the latest then, so only a future conflict; zune-jpeg 0.5.17 already exists (kento pins 0.5.15).
- Pins don't cover the transitive decode path: a library user's fresh resolve (scratch crate with a path dep,
  `cargo generate-lockfile`) gave zune-core 0.5.5 against kento's locked 0.5.4 (diff is a std-reader fast path,
  unused by `ZCursor`); png, fdeflate, flate2, miniz_oxide, moxcms matched. Crate docs say a build outside the
  lockfile gives the same bytes; only the three crates are pinned. A CI job that builds with the latest
  semver-compatible dependencies (no lockfile) would show drift.
- Cargo.toml still says 0.4.0 and tag v0.4.0 holds the old public API; Unreleased has breaking changes, so the
  publish must be a 0.5.0 cut. The plan only says "the first cargo publish is run by hand after this merges".
- crates.io name `kento`: api and sparse index both 404 on 2026-12-19, so unclaimed (check again before publish).
- Method: `curl -A <generic name> https://index.crates.io/ke/nt/kento`; registry sources are under
  `~/.cargo/registry/src/index.crates.io-*/` for diffing two versions of a crate.
