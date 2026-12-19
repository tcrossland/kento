---
name: kento-gallery-notes
description: bench/ and gallery (claude/bench-artworks, 01e3dba): what was verified, wheel check method, escaping and cache-claim findings, dated 2026-12-19
metadata:
  type: project
---

Reviewed 2026-12-19, range cf53758..01e3dba, no Rust changed (so cargo checks cite the plan's record).
See [[kento-review-notes]], [[kento-web-notes]].

- Wheel check without a runner: `python3 -m pip download -d <scratch> --platform manylinux_2_28_<arch>
  --platform manylinux_2_17_<arch> --python-version 3.14 --implementation cp --only-binary :all:
  --require-hashes -r site/requirements.txt` (no `--abi` flags: they gave "from versions: none"). Passed for
  x86_64 and aarch64 on 3.13 and 3.14, 11 files, hashes verified. So "no wheel for PyYAML/MarkupSafe" on
  ubuntu-26.04 was rejected as a finding. No other workflow uses python/pip, so the runner image's python3 and
  venv were untested until the PR's job ran.
- Page.yml's last timed run (2026-12-17, wasm-bindgen install + page build) was 1.6 min against a 20 min
  limit; gallery adds a native build, pip and about 3-4 min of tracing on a runner (1 min 44 s on an M2).
- `title()` in bench/gallery.py goes unescaped into the index's raw HTML: Seurat's title has double quotes,
  and the built `artworks/index.html` really has the broken `alt="Study for "A Sunday..."`. Confirmed.
- `originals.original()` returns a cached file without re-hashing, while ci.yml's cache step is named "each
  checked against its SHA-256 when it is read". Only the trace hash catches a bad cache today; it matters if
  gallery.py is made to tolerate trace mismatches.
- gallery.py docstring says "or nothing is written" but it rmtrees and copies `target/site` before the check.
- Licences of the site's pip deps from dist-info: BSD/MIT all, but pathspec is MPL-2.0 (build tool only).
- Python deps of the site are not Cargo deps: CLAUDE.md's licence rule names Cargo.toml/LICENSE only.
- Links to docs/ (README, changelog, page footer) are dead until Page is started on main or a release is
  published: merging does not deploy.
