---
name: kento-web-notes
description: Stage 2 web/ crate (wasm-bindgen), kento.mjs stand-in, CI web job and lock-agreement guard: what was verified and how, dated 2026-12-17
metadata:
  type: project
---

Reviewed 030f95a..7bf8bcb (browser-page Stage 2), thorough, 2026-12-17. Re-check if `web/src/lib.rs`, the `web` job
or the lock-agreement step in ci.yml have moved. See [[kento-wasm-notes]], [[kento-fuzz-notes]].

- Local re-run recipe (cheap, all cached): `cargo build --locked --release --manifest-path web/Cargo.toml --target
  wasm32-unknown-unknown --target-dir target`, `wasm-bindgen --target nodejs --out-dir web/pkg <wasm>`, then
  `KENTO_WEB=$PWD/web/test/kento.mjs cargo test --locked --release --no-fail-fast --test stages --test curves`. With
  `--no-fail-fast` and no skips exactly 14 tests fail (12 curves, 2 stages), and they are the ci.yml `--skip` list
  (compare by name; `grep -o` on digits drops the `2` in `exits_2`). 19 pass.
- Lock guard: mutated a copy of web/Cargo.lock (serde_json version) and the awk in ci.yml reports it; fuzz still
  clean. `cp Cargo.lock web/Cargo.lock && cargo metadata --offline --manifest-path web/Cargo.toml` reproduces the
  committed web/Cargo.lock byte for byte. Every package in web's lock is in kento's lock (name, version AND
  checksum) but kento-web, so no new licence; all wasm-bindgen crates are `MIT OR Apache-2.0` in the registry.
  web lock has no js-sys. A release version bump must remake web/Cargo.lock too (kento's own version is in it).
- Bindings checks are inside the library (`traced`/`mapped` call `focus_checked`, `measure` calls `measure_checked`,
  `drawn` and `compare` call `size_checked`, `search` checks `finest`, `decode`/`read`/`read_pgm` check lengths),
  so web/src/lib.rs skipping main.rs's pre-read checks is safe. Not in the library, so only main.rs: `--line` and
  `--diff` without a trace are refused ("give the trace"); the binding silently ignores them.
- Open at review: u32 parameters wrap at the JS boundary (width 4294967360 is accepted as 64: verified under Node;
  -1 becomes 4294967295 and is refused for size only). A Stage 3 page must validate, or bind as f64 and check.
- Fresh-bytes risk: `web/pkg/` is gitignored, so a local `KENTO_WEB` run can pass on a stale build; CI rebuilds.
- Panics in wasm32-unknown-unknown trap and leave the instance unusable; no panic hook yet. Stage 3 concern.

## Stage 4: page.yml (75204bb..2ee01f0, thorough, 2026-12-17)

- Checked: action SHAs match their tags (use `gh api repos/<r>/git/matching-refs/tags/<prefix>`; `git/ref/tags/<t>`
  404s here, and `contents/x?ref=` needs quoting in zsh). upload-pages-artifact excludes dotfiles by default and
  wraps upload-artifact; both actions MIT. Pages API: build_type workflow; environment policies: branch `main` only.
- Job-level `permissions` replace the top level, so the deploy job holds only pages and id-token; `needs` a skipped
  build skips deploy, so a dispatch from a non-main ref does nothing.
- Release run is on the tag: environment needs a tag rule `v*` (API: deployment-branch-policies, type `tag`). A
  Warning to set before the first release, not a code fault; a dispatch from main works without it.
- Not guarded: re-publishing an older release deploys the older page over the newer; the deploy runs no tests (CI's
  web job covers main, release.yml covers the tag, independently).
