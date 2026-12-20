# ADR 0005 — Releases carry static native binaries, named without a version

**Status:** accepted   **Date:** 2026-12-20

## Context

Until 0.5.0 a release attached only `kento.wasm` (ADR 0002), and crates.io had the source. Running kento took
Wasmtime or a Rust toolchain. A native binary reaches people with neither, and it is what a package such as a
Homebrew formula would install. The plan is `docs/plans/archive/native-binaries.md`.

A binary kento attaches must make the bytes every other build makes. kento's arithmetic is its own and pure Rust,
so neither the C library nor the platform should move a byte, but that has to be checked on the file a release
attaches, not assumed. CI runs kento on Linux aarch64 and x86_64 and on macOS aarch64. It doesn't run on Windows
or Intel macOS, and the stage hashes are recorded on Apple silicon.

## Decision

Each release attaches kento built for three targets, each built and tested on a runner of its own platform by
`.github/workflows/binaries.yml`:

- **Linux, statically linked against musl:** `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`. One
  file runs on any distribution, whatever its C library. The x86_64 build is a static PIE and the aarch64 build a
  plain static executable, Rust's default for each target; both need nothing from the machine.
- **macOS on Apple silicon:** `aarch64-apple-darwin`, unsigned.
- **Held to the stage hashes before it is attached.** The binary is copied out of `target/` as soon as it is built,
  since `cargo test` builds it again there with the dev-dependencies' features added. The copy is checked
  (static on Linux, the tag's version), the stage and curve tests run on it through `KENTO_BIN`, and it is the
  file packed.
- **Named without a version:** `kento-<target>.tar.gz`, holding `kento-<target>/kento`, `LICENSE` and
  `README.md`, beside `kento-<target>.tar.gz.sha256`. `releases/latest/download/kento-<target>.tar.gz` is then a
  link that doesn't change, as `kento.wasm`'s is; `kento --version` and the release's page give the version.
- **Attached apart from `kento.wasm`.** A job of their own, which runs none of kento's code, checks each hash and
  attaches the archives. A native build that fails leaves `kento.wasm` attached and the crate published, and that
  release goes without binaries.

## Consequences

- The README's download command and any script built on it depend on the archive names and their layout. Renaming
  them, or putting the version in, breaks every such link, so it is a change to announce in the changelog.
- musl's allocator costs little here. On the bench's 19 medium traces, on Linux aarch64, the musl build took 1.4%
  longer in all than a glibc build of the same commit, 4.6% at most on one trace, and both wrote the recorded
  bytes.
- A failing native build costs that release its binaries, not its `kento.wasm` or its crate. Every job builds the
  release's commit, so the fix reaches only the next release.
- macOS refuses an unsigned binary downloaded with a browser until its quarantine is cleared, which the README
  explains. Signing and notarising would need an Apple developer account and a secret in the release workflow.
- A new platform gets a binary only once CI runs kento there, since the binary must pass the stage tests on a
  runner of its own platform.

## Alternatives considered

- **Linux builds linked dynamically against glibc.** Rejected: such a file runs only where the glibc is at least
  as new as the one it was built against, so it would have to be built on an old distribution, and it still
  wouldn't run on a musl one such as Alpine. musl's measured cost is small.
- **Archives named with the version, `kento-<version>-<target>.tar.gz`.** Rejected: the link to the latest
  release's archive would change with each release, so the README couldn't give one command that keeps working.
- **A universal macOS binary, Apple silicon and Intel in one file.** Rejected for now: CI doesn't run kento on
  Intel macOS, so half the file would be attached untested.
- **Windows.** Rejected for now for the same reason: CI has never run kento there.
- **One attach job for `kento.wasm` and the binaries.** Rejected: a native build that failed would keep
  `kento.wasm`, which comic-spec pins, off the release, and no re-run could fix it.
