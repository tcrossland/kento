---
name: kento-crate-notes
description: crates.io prep (claude/crate, e78294e..f97f9c9): pins vs library users, unpinned transitive crates, how checked; dated 2026-12-19
metadata:
  type: project
---

Reviewed 2026-12-19 at thorough depth, PR 62. Cargo checks were cited from the plan's recorded pass on f97f9c9
(tree unchanged); I re-ran `cargo package --list`, `cargo doc` (with and without private items), `cargo tree`.
See [[kento-review-notes]].

- `=` pins on image and libm: Cargo allows one semver-compatible version per graph, so a dependent needing a newer
  one gets a resolution error, not two copies (the plan's Decision said the opposite). Probed with a scratch crate:
  `libm = "0.2.17"` beside kento -> "failed to select a version". libm 0.2.16 and image 0.25.10 were the latest then,
  so only a future conflict. kento-jpeg has a caret range on purpose (ADR 0006).
- Pins don't cover the transitive decode path: a library user's fresh resolve (scratch crate with a path dep,
  `cargo generate-lockfile`) can differ from kento's lock there; png, fdeflate, flate2, miniz_oxide and moxcms
  matched on 2026-12-19. The crate docs name the two pins and point to `--locked` for the rest. A CI job that builds
  with the latest semver-compatible dependencies (no lockfile) would show drift.
- Method: `curl -A <generic name> https://index.crates.io/ke/nt/kento`; registry sources are under
  `~/.cargo/registry/src/index.crates.io-*/` for diffing two versions of a crate.
