---
name: kento-gallery-notes
description: bench/ and gallery (claude/bench-artworks, 01e3dba then d126684): wheel check method, what the fix commit fixed, fetch-retry gaps, stale "held to comic-spec" comments, dated 2026-12-19
metadata:
  type: project
---

Reviewed 2026-12-19, ranges cf53758..01e3dba and 01e3dba..d126684; no Rust changed (cargo checks cite the plan).
See [[kento-review-notes]], [[kento-web-notes]].

- Wheel check without a runner: `python3 -m pip download -d <scratch> --platform manylinux_2_28_<arch>
  --platform manylinux_2_17_<arch> --python-version 3.14 --implementation cp --only-binary :all:
  --require-hashes -r site/requirements.txt` (no `--abi` flags: they gave "from versions: none"). Passed for
  x86_64 and aarch64 on 3.13 and 3.14, 11 files, hashes verified. So "no wheel for PyYAML/MarkupSafe" on
  ubuntu-26.04 was rejected as a finding.
- Page.yml's last timed run (2026-12-17) was 1.6 min against a 20 min limit; the gallery adds a native build, pip
  and about 3-4 min of tracing on a runner (1 min 44 s on an M2).
- Fixed in d126684 (verified by reading the code): `html.escape` on the index's titles; `original()` re-hashes a
  cached file (130 MB, 17 files, 0.11 s here, so cheap) and fetches again; gallery.py warns on a trace mismatch
  and writes a note on the page (`got["same"]`) instead of exiting; docstring says a stopped run leaves a part
  written; web/.gitignore has page/docs/.
- Left over from d126684: `originals.fetched()` retries only `URLError`/`TimeoutError`. Probed with a local
  socket server (scratch script, method: serve a short Content-Length body or SO_LINGER 0 reset): a short body
  returns silently and then fails the SHA-256 check with no retry; a reset mid-body is a raw
  `ConnectionResetError` traceback with no retry; a 404 is retried (sleeps 5 s, 10 s) though it can't change.
- After d126684 no workflow runs `bench/run.py`, so nothing in CI fails on a trace that isn't comic-spec's;
  ci.yml's `gallery` job comment and page.yml's gallery comment still say "held to comic-spec's committed
  trace". Look for this when a check is loosened: grep comments and the plan for the old wording.
- Python deps of the site are not Cargo deps: CLAUDE.md's licence rule names Cargo.toml/LICENSE only. Licences
  from dist-info: BSD/MIT all, but pathspec is MPL-2.0 (build tool only).
- Links to docs/ (README, changelog, page footer) are dead until Page is started on main or a release is
  published: merging does not deploy.
- The plan's Deviations recorded the bench's timing run but not the gallery/zensical/mismatch re-runs after the fix
  commit: the DoD wants each command's result and commit recorded in the plan or PR.
- 2026-12-20, 54470e0..32a418f (an optional bench flag dropped from bench/run.py, README, backlog): clean. Method
  for a feature removal: `git ls-files | xargs grep -il <name>` (only archived plan and memory notes were left, by
  design), check each import is still used (`png` stays: gallery.py uses it), run the script once and the removed
  flag for the argparse refusal. The ruff/pyflakes tools aren't installed here; read imports by hand.
