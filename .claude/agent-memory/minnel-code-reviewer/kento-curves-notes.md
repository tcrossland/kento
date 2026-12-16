---
name: kento-curves-notes
description: Verified facts about kento's curve stage boundary (read_pgm, kento curves, curves settings, float_roundtrip), fuzz and memory checks, dated 2026-12-16
metadata:
  type: project
---

Verified 2026-12-16 on 6790a9c (feat/curves-boundary, curve plan Stage 1); recheck if src/netpbm.rs `read_pgm`,
`curves` in src/lib.rs or `curves` in src/main.rs has moved.

- `read_pgm`: fuzzed through the binary (4,000 mutations of a 3 x 2 blocks.pgm header and body): no panic, exit 0 or
  1 only, nothing written on a refusal, every acceptance agreed with an independent regex reader. It refuses a
  vertical tab as header white space (Rust `is_ascii_whitespace`) and ends a comment at LF only (netpbm says CR or
  LF too); neither matters for ImageMagick or Python output. `/dev/zero` as blocks.pgm is refused by size, not read.
- Memory with three 100 MP grids (blocks, line, spray, each 100,000,017 bytes, all at the limit): 502 MB RSS. That is
  3 file buffers + `lib.rs` `let _blocks = grid(..)` kept alive to the end of `curves` + one transient `to_vec` copy.
  Measure with `/usr/bin/time -l` on a scratch dir of `python3 -I`-written files. Small beside `pixels` (GBs).
- `float_roundtrip`: the unit test `a_float_is_read_as_the_double_its_text_names` really guards it (it fails on the
  first value with the feature removed, checked in a `git archive` copy built `--offline`). No new crate: Cargo.lock
  unchanged; serde_json 1.0.157 is `MIT OR Apache-2.0`.
- comic-spec claims in the plan/ADR hold (2026-12-16): 108 `src/comicspec/art/*.trace.json.gz`, 98 distinct layer
  names all `[A-Za-z0-9_-]{1,64}`, every fill upper-case, every file byte-equal to
  `json.dumps(d, separators=(",", ":")) + "\n"`, keys only width, height, layers.
- Settings: `inks` is 2 to 256 (so `inks.len() - 1 as u8` is safe); `focus.boxes` are not checked for x0 < x1, as
  `blocks.only` boxes are not either; the `expect("a line or a spray has a key")` in `curves` is backed by
  `checked` (a `curves.line` needs `line`, which needs `key`).
- The reviewer's DoD commands all passed when re-run (121 + 8 + 7 + 9 tests, debug and release, `--locked`).
- Open at review: `kento curves` reads blocks.pgm before it checks the settings have `curves` (wrong directory
  reported first); `parsed` in main.rs takes `flags: &[&str]` that only ever holds `--stages`; no test drives the
  `read_at_most` cap through the binary (a sparse file over the limit would do); "1 names and 2 inks" grammar.
