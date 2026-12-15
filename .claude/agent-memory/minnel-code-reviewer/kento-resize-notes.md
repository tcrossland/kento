---
name: kento-resize-notes
description: Verified facts about kento's Stage 3 resize (src/resize.rs, libm), memory at the limits, and review method; dated 2026-12-15
metadata:
  type: project
---

Verified 2026-12-15 on the uncommitted Stage 3 tree over origin/main 9d1f05a; recheck if src/resize.rs has moved.

- Local `main` in this worktree was stale (7f632f0) while the caller's base was 9d1f05a: diff against the
  hash the caller names, or `git fetch` first. A diff against the stale `main` shows Stage 2 as new.
- libm 0.2.16 (MIT in Cargo.toml; LICENSE.txt "MIT", contributions dual MIT/Apache-2.0). `libm::sin` has no arch
  dispatch (`pub use self::sin::sin`); `sin`, `k_sin`, `k_cos` and `rem_pio2` (medium case, args up to 3 pi here) use
  only + - x and constants, so the `arch` feature changes nothing for it. `floor` appears only in
  `rem_pio2_large` (huge arguments). aarch64 release disassembly (`otool -tv`): the only fused multiply-adds in
  the binary are in `image`'s cicp code, none in kento or libm.
- Window sums are positive everywhere checked (min normalised sum 0.47, at 2 -> 16384, first pixel); sum|q| at most
  about 103k over 1..80 squared and 3000 random pairs up to 16384, so the i32 pass-1 bound has a factor of 80
  to spare. A window is never longer than the picture's side (16,384), not the 98,304 the code comment names.
- Pass order independence checked on 9 size pairs (both axes changing) by resizing the transposed picture:
  identical. The unit tests only cover it with one axis left at its size.
- Against ImageMagick 7.1.2-38 `-filter Lanczos -resize WxH!` on great-wave.jpg's stage 2: max 1 level at
  300x200, 1000x700, 20x13; identical at 17x5 and 1x1. Window bounds match resize.c (start/stop, bisect).
- Quantisation at 1/65,536 is visible only at extreme shrinks: 16384 -> 1 up to 0.4 level on a noise row;
  16384 -> 2 moves the heaviest tap by 396/65536 through the dumped remainder. 10000 -> 1600 gives 0.01.
- Memory at the limits: pass 1 holds height x out_width x 3 x 4 bytes. 6000x16000 PNG with blocks and key both
  16384x5859: 5.5 GB peak RSS (7.2 GB footprint), 18 s, against 1.2 GB for the same original at 300x200. The plan's
  "1.2 to 2 GB" Decision does not hold for large output sizes. Down-first would cut the intermediate to 0.4 GB.
- Unit tests of `taps` do not pin the support's widening: 4 -> 2 gives a four-tap window with or without it; 8 -> 2
  (8 taps widened, 5 not) would.
- zsh does not word-split an unquoted `$spec`; split with `${spec%,*}` and `${spec#*,}`. numpy was absent: make test
  PNGs with PIL `Image.frombytes('RGB', size, row * h)`.
