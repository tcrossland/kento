---
name: kento-publish-notes
description: release.yml publish job (crates.io trusted publishing, claude/trusted-publishing): what was verified, the settings outside the repo that carry the security, dated 2026-12-20
metadata:
  type: project
---

Reviewed 2026-12-20, thorough, 69e17ef..dcf485c. See [[kento-crate-notes]].

- Verified from the action's own source (rust-lang/crates-io-auth-action at 3268eb4, tag v1.0.6 is a lightweight
  tag on that commit): main step masks the token with `setSecret`, the `post` step revokes it with a DELETE (so
  "revoked when the job ends" holds; a failed revoke fails the job). Runs on node24. package.json says MIT, the repo
  has LICENSE-APACHE and LICENSE-MIT.
- The security rests on settings outside the repo: GitHub's `release` environment did not exist on 2026-12-20
  (`gh api repos/tcrossland/kento/environments` listed only github-pages; `rulesets` was empty). A workflow that
  names a missing environment makes it with no rules. A `release` event runs the workflow file from the TAGGED
  commit, and crates.io checks only owner/repo/workflow filename/environment, not the ref: so crates.io's
  Environment field set to `release`, a required reviewer and a `v*` tag rule (plus a tag ruleset) are what stop a
  write-access user tagging a doctored release.yml. Same shape as page.yml's github-pages `v*` rule, which earlier
  reviews left to the maintainer.
- Check next time: whether `release` exists and has a reviewer (`gh api repos/tcrossland/kento/environments`);
  whether the workflow header says what to set (crates.io fields, environment) as page.yml's header does.
- Build and publish both check out `tag_name`, not `github.sha`; a tag moved during the approval wait would publish
  a tree the build never tested. `github.sha` on a release event is the tagged commit at event time.
- `cargo publish --locked --no-verify` is right for a no-build job; CI's `cargo publish --dry-run --locked` (ci.yml,
  "Package the crate as crates.io would take it") is the verifying build. `.cargo/config.toml` holds only wasm
  rustflags, so cargo in the publish job reads nothing that runs code.

Re-run 2026-12-20, thorough, 61d2b05..69ea016 (PR 65, header paragraph + `github.sha` checkout):
- Read back with gh api: environment `release` (reviewer tcrossland, prevent_self_review false, `can_admins_bypass`
  true, one tag policy `v*`), ruleset "Release tags" 30010855 (tag, active, refs/tags/v*, creation/update/deletion,
  admin bypass always). All match the header. v0.5.0 Release run 50549612162 had head_sha = tagged commit.
- Left over: the build job (and the attach job's TAG) still check out `tag_name`, so only publish is pinned to the
  event's commit; moot while only an admin can move a v* tag. `can_admins_bypass` is not in the header.
- rust-toolchain.toml sets profile minimal, so dropping `--profile minimal` from rustup is a no-op.
- Pre-existing >120-col line in release.yml (Wasmtime step name) is not from this PR.
