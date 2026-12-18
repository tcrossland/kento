# ADR 0004 — A browser page runs kento through a wasm-bindgen crate

**Status:** accepted   **Date:** 2026-12-17

## Context

kento runs on the command line, natively or as `kento.wasm` under a WASI runtime (ADR 0002). To see what its
settings do, a person writes JSON, runs a command and opens the pictures it writes. A page in the browser would
let anyone open an image, move the settings and see the trace and its difference from the original change. The
same page would serve someone tuning an artwork by eye. The plan is `docs/plans/archive/browser-page.md`.

The page must run kento in the browser, with no server, so a visitor's image stays on their machine. And what it
shows must be what kento makes everywhere else, the bytes the stage hashes hold, not an approximation.

kento's library takes and returns bytes: `pixels`, `curves`, `trace`, `picture`, `survey`, `score` and
`draw::drawn` read no files. Only the command line in `src/main.rs` reads and writes them.

## Decision

The page calls kento's library through a crate of its own, `web/`, built with wasm-bindgen for
`wasm32-unknown-unknown`.

- **The crate.** It sits beside kento as `fuzz/` does: its own workspace and `Cargo.lock`, so `wasm-bindgen`
  (`MIT OR Apache-2.0`, read from its own `Cargo.toml`) never enters kento's normal dependencies or the build of
  `kento.wasm`. kento's lock already holds `wasm-bindgen` 0.2.130 for a test dependency (`jsonschema`, through
  `getrandom`). The crate pins the version that lock has, and CI holds its lock to kento's, as it holds the fuzz
  crate's.
- **The bindings.** They are thin. Each takes the image or the trace as bytes and the settings as JSON text, and
  calls one library function. A refusal reaches JavaScript as the line `--errors json` writes.
- **The same bytes.** The build uses `+simd128`, as `kento.wasm` does, and never relaxed SIMD. CI runs the stage
  fixtures through the crate's Node build and compares each output with `tests/fixtures/stages.sha256`, the
  hashes the native builds and `kento.wasm` are held to. The page then shows the bytes CI makes.

## Consequences

- There are two WebAssembly builds to keep: `kento.wasm` for comic-spec and the command line, and the `web/`
  crate for the page. Both hold the same hashes, so a change that moves one fails CI.
- The page calls functions and gets bytes back, with no filesystem, so it can redraw as a slider moves.
- `wasm-bindgen` and `wasm-bindgen-cli` must be the same version. CI reads the version from the crate's lock and
  installs the CLI at it, rather than naming it twice.
- A new library function the page needs gets a binding in `web/`, but nothing changes in kento's own crate.

## Alternatives considered

- **The released `kento.wasm`, run in the browser through jco and a WASI shim.** Rejected: kento's command line
  reads and writes files, so the page would fake a filesystem to drive it, and transpiling the component needs a
  Node toolchain. That buys the release binary itself, but the stage hashes already hold both builds to the same
  bytes.
- **The page computing the pictures in JavaScript.** Rejected: it would show an approximation of kento, which is
  what kento exists to replace.
- **wasm-bindgen as a dependency of kento's own crate, behind a feature.** Rejected: it would make wasm-bindgen
  one of kento's own dependencies, which its command line and `kento.wasm` never use. A crate of its own keeps the
  boundary clear, as the fuzz crate does.
