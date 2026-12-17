---
name: kento-settings-size-notes
description: Settings file size bound (settings_at, within_file, MOST_SETTINGS_FILE): what was checked and how, dated 2026-12-17
metadata:
  type: project
---

Verified 2026-12-17 on 90550bf (claude/settings-size); recheck if `settings_at` in src/main.rs or `within_file` in
src/settings.rs has moved.

- `settings_at` reads through `read_at_most(path, MOST_SETTINGS_FILE)` (reads at most 1 MiB + 1), calls
  `within_file` before the UTF-8 check; `parse` calls it again for library callers. `/dev/zero` as a settings file
  gives the size refusal in text and `--errors json`, exit 1, under a 4 GB `ulimit -v`.
- The size message has no file path (same as other `Error::Settings`). Boundary: exactly 1 MiB passes, +1 refused,
  tested in settings.rs (unit) and tests/curves.rs `a_settings_file_over_its_most_bytes_is_refused` (CLI, incl. a
  cut-inside-a-character case).
- "1 MiB holds some 40,000 boxes" is for 5-digit integer boxes (26 bytes each); focus boxes are f64 and may reach
  1,048,576, so decimals fit fewer. An estimate, not a guarantee.
- schema/settings.schema.json's description lists what only the parser checks; it does not mention the file bound
  (JSON Schema can't say it). Optional to add.
- Reviewer shortcut that worked: `git diff <recorded sha> <head> --stat` to show only comments/docs moved, so
  the author's wasm/clippy record could be cited.
