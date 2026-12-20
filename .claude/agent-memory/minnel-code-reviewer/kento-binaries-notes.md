---
name: kento-binaries-notes
description: binaries.yml / release.yml attach (native binaries, PR 73): what was verified, the cargo-test-rebuilds-the-binary trap, release-coupling risk, dated 2026-12-20
metadata:
  type: project
---

Reviewed 2026-12-20, thorough, 3268d83..dad497f. See [[kento-publish-notes]].

- Verified: `cargo build --release` then `cargo test --no-run --test stages --test curves` changes the hash of
  `target/release/kento` (resolver 2 unifies dev-dependency features while tests are built). The CI logs show a
  second "Compiling kento" in the test step. So any step that checks a cargo-built binary BEFORE `cargo test` checks
  a different file from the one after; and `KENTO_BIN=<that same path>` adds no check over CARGO_BIN_EXE_kento.
  Fix is to copy the binary out of `target/` first. Look for the same shape in any later workflow.
- `file` says "static-pie linked" (x86_64 musl) and "statically linked" (aarch64 musl); regex
  `(statically|static-pie) linked` takes both and not "dynamically linked".
- Archive layout checked from the run's artifacts: `kento-<target>/{kento,LICENSE,README.md}`, no `._` files,
  `shasum -c` OK. First real run, v0.6.0 (Release run 50639607978, 2026-12-20): attach-wasm attached 2 files and
  attach-binaries 6, each `sha256sum --check` OK, and every asset's GitHub digest equals the hash its build job
  printed (`gh release view <tag> --json assets` gives `digest`; no download needed).
- Coupling (fixed in 58bb5d5): `attach` was split into `attach-wasm` (needs build) and `attach-binaries` (needs
  binaries); `publish` needs only `build`. binaries.yml's pull_request `paths` are the two workflow files only; ci.yml has no musl target.

Re-review 2026-12-20, thorough, dad497f..58bb5d5: no Critical or Warning. Copy to `built/kento` is used by the
static, version, test (KENTO_BIN, only read in tests/common/mod.rs) and pack steps; globs in `attach-binaries`
(`*.tar.gz`, `*.sha256`) no longer meet kento.wasm.sha256 since the wasm artifact is downloaded only in
`attach-wasm`. Neither attach job runs on a PR (only a published release exercises them).
