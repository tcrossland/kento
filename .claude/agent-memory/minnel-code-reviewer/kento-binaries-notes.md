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
  `shasum -c` OK. The attach job's glob/count logic had never run on a real release (only on a release can it).
- Coupling: `attach` needs `binaries`, so a musl/macOS-only break blocks kento.wasm, while `publish` needs only
  `build`. binaries.yml's pull_request `paths` are the two workflow files only; ci.yml has no musl target.
- Plan hygiene to check at merge: plan Status line, Stage 3 (musl timing, acceptance 20% of glibc) and the
  Definition-of-Done record were still open on dad497f.
