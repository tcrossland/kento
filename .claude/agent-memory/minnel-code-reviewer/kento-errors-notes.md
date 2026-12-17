---
name: kento-errors-notes
description: --errors json (Error struct variants, Failed in main.rs): what was checked and the arg-stripping gap; dated 2026-12-17
metadata:
  type: project
---

Reviewed 2026-12-17 at 167b77b (claude/errors-json over df4849b). Recheck if `errors_form` or `Error` has moved.

- `errors_form` in src/main.rs strips `--errors <v>` from the whole argument list before `parsed` runs, so it
  cannot see which option owns a value. `--mask` takes a layer name that may start with `-`, and `--errors` is a
  valid layer name (1-64 of letters, digits, - and _): `draw t.json -o x.pgm --mask --errors` drew the mask on
  df4849b, is refused as "--errors needs text or json" after. Fix: leave the argument after `--mask` alone.
- Text messages checked old (git archive df4849b, own CARGO_TARGET_DIR) against new on 13 refusals: stderr and
  exit code identical, except usage-bearing refusals, whose USAGE text gained the `--errors` paragraph.
- JSON escaping of untrusted layer names/fills (quotes, newlines, U+2028, control chars): serde_json, one line,
  parses back. `Error::layer` is only called on layers `draw::read` has validated by name.
- The architecture page says work lines written before a refusal come first; `curves --work` prints only after
  the trace is written, so none ever precedes a refusal (docs wording only).
- Habit: for a CLI change that pre-scans arguments, ask which options take free-form values.
