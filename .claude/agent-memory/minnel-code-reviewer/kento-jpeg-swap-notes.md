---
name: kento-jpeg-swap-notes
description: Review of feat/kento-jpeg (zune-jpeg to kento-jpeg 0.1.0, 2dfe361..31da484): what was checked, memory of a 150 MP progressive JPEG; dated 2026-12-21
metadata:
  type: project
---

- kento-jpeg 0.1.0 licence read from its own Cargo.toml: `Apache-2.0 AND IJG`, no dependencies, `forbid(unsafe_code)`.
  `open(file, Limits)` reads headers only, so kento's wide-open limits then `within` is safe (pixels product is u64).
- Memory: 12000x12500 4:4:4 progressive noise JPEG (88 MiB), `kento rectify --size 100x100`: 1.46 GB, 4.5 s.
  Docs' memory claim (decoder raises none) holds; kento-jpeg's own doc says 6 to 9 B/px progressive, 11 for CMYK.
- Code since bdddfb0 is plan-only, so the recorded checks on bdddfb0 and 54f255b apply.
- Open point raised: `kento-jpeg = "0.1.0"` is a caret range, so `cargo install` without --locked may take a later
  0.1.x; lib.rs doc says every version gives the same pixels, which only its promise backs.
