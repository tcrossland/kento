# Design decisions (ADRs)

`docs/design/NNNN-<slug>.md`. Write one only when the decision is costly to reverse and likely
to be questioned later; lighter decisions stay in the plan file's decision log.

- [0001](0001-kento-owns-the-trace-format.md): kento owns the trace format
- [0002](0002-comic-spec-runs-kento-wasm.md): comic-spec runs kento as `kento.wasm`, under the `wasmtime` package
- [0003](0003-kento-takes-the-advisory-measures.md): kento takes the measures that guide a person's choices
- [0004](0004-a-browser-page-runs-kento-through-wasm-bindgen.md): a browser page runs kento through a wasm-bindgen
  crate
- [0005](0005-releases-carry-static-native-binaries.md): releases carry static native binaries, named without a
  version
- [0006](0006-kento-decodes-jpeg-with-its-own-crate.md): kento decodes JPEG with its own crate, kento-jpeg

Skeleton:

```markdown
# ADR NNNN — <title>

**Status:** accepted   **Date:** YYYY-MM-DD
<!-- later: superseded by ADR-NNNN -->

## Context
<the forces at play; what made this decision necessary>

## Decision
<what we chose, stated plainly>

## Consequences
<what this makes easier, what it makes harder, what we are now committed to>

## Alternatives considered
- <option> — rejected because <reason>
```
