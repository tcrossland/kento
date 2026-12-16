# ADR 0002 — comic-spec runs kento as `kento.wasm`, under the `wasmtime` package

**Status:** accepted   **Date:** 2026-12-16

## Context

comic-spec's tracer, `scripts/trace_art.py`, is to hand kento an artwork's grids and read back the trace. It
already runs `kento pixels` behind `--pixels kento`, as a subprocess, from a binary named by `$KENTO` or found on
the `PATH`. Before the curve stage is hooked up the same way, this records how comic-spec runs kento, since the
answer decides what kento releases and what every machine that traces must install.

The options are a native binary run as a subprocess, `kento.wasm` run by the `wasmtime` Python package, and kento
built as a Python extension with PyO3. Since the curve-fitting plan's Stage 5, CI builds kento for
`wasm32-wasip2` and holds `kento.wasm` to the same hashes and expected files as the native builds on Linux and
macOS.

Measured on macOS aarch64 on 2026-12-16, on comic-spec's largest artwork, *Sailing Boats — Night* (a 125.3 MP
original), at its `high` level: blocks 1,200 × 1,704, a key of 2,400 × 3,408, a line and a spray, from the
settings comic-spec's tracer gives. Times are the second of two runs; memory is the largest resident set.

| | native | `kento.wasm`, `wasmtime` CLI 51.0.1 | `kento.wasm`, `wasmtime` package 51.0.0 |
|---|---|---|---|
| `kento pixels` | 2.75 s, 0.87 GiB | 4.98 s, 0.98 GiB | 4.91 s, 1.05 GiB (the Python process) |
| `kento curves` | 0.20 s, 23 MiB | 0.29 s, 39 MiB | 0.28 s, 100 MiB (the Python process) |
| compiling the module | | 0.10 s, cached by the CLI | 0.09 s in each process, unless kept with `Component.serialize` |

All three made the same grids and the same 52,489-byte trace. Near kento's limits (a 12,000 × 12,500 original,
blocks and key both 10,000 × 10,000, 16 inks, a line and a spray), `kento pixels` took 27.8 s and 2.70 GiB
natively and 31.4 s and 2.90 GiB in Wasm, with the same grids: about 1.1 GiB under wasm32's 4 GiB of memory.

The `wasmtime` package (Bytecode Alliance; `Apache-2.0 WITH LLVM-exception` in its own PyPI metadata) installed
and ran on Python 3.15.3, though its classifiers stop at 3.14. Its wheels are about 9 MB for each of macOS
aarch64, Linux x86_64 and Linux aarch64. It runs `kento.wasm` as a WASI 0.2 component: `add_wasip2` on a
component linker, the folder granted with `WasiConfig.preopen_dir`, and the CLI's `wasi:cli/run` export called.

## Decision

comic-spec runs `kento.wasm` in process, through the `wasmtime` package, for both stages. It takes `kento.wasm`
from a kento release, pinned by SHA-256 as an original is, and grants kento only the folder it works in.
`$KENTO` naming a native binary stays, for working on kento itself.

## Consequences

- One file serves every machine, and it is the build CI's Wasm job checks against the same hashes as the native
  ones. No machine that traces needs Rust, and no native binary is shipped, signed or kept for each platform.
- The pixel stage takes about 1.8 times as long and the curve stage about 1.45 times: 5 s rather than 2.75 s for
  the largest artwork's pixels. A `--levels` run, which fits each try, pays the curve stage's share on each.
- comic-spec gains a dependency of about 9 MB, `wasmtime`, whose releases follow Wasmtime's own. It must be
  pinned, and a new version checked against the hashes before it is taken.
- Memory is capped at 4 GiB. Inputs near kento's own limits fit with about 1.1 GiB to spare; a later change that
  raises the limits, or the memory a stage needs, must be measured in Wasm as well.
- WASI 0.2 carries only success or failure out of kento, so comic-spec reads why from kento's stderr, not from
  an exit code. An I/O error's message names WASI's error number (`os error 44`, not 2).
- kento must publish releases with `kento.wasm` attached: the backlog's first release becomes the first thing
  this needs.

## Alternatives considered

- A native binary, run as a subprocess — rejected as the default because every machine that traces would need
  Rust, or a binary per platform from each release, signed for macOS, and the binary it runs would not be the
  one CI hashed. It stays as the `$KENTO` override.
- `kento.wasm` under the `wasmtime` CLI, as a subprocess — rejected because it asks every machine to install the
  CLI as well, and gives nothing the package doesn't.
- PyO3 — rejected because it adds Python bindings to kento and a wheel per platform to build, for a workload of
  seconds whose start-up cost is already negligible.
