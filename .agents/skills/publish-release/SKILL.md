---
name: publish-release
description: Publish a requested XerahS release from BriarForge/XerahS: update CHANGELOG.md, bump Cargo.toml + nsh.json version, tag vX.Y.Z, monitor CI, monotonically bump z on CI failure, self-improve this skill on every lesson learned, verify release assets, and apply channel policy. Local builds or packaging do not authorize publishing.
---

# XerahS Publish Release

Use this skill only when explicitly asked to publish a XerahS release. Local builds or packaging requests do not authorize bumping versions, pushing tags, or publishing GitHub releases.

Release asset names, titles, and release-body format are documented in [references/artifact-naming.md](references/artifact-naming.md).
Accumulated operational lessons live in [LESSONS.md](LESSONS.md) — **always read `LESSONS.md` before starting a release**.

> [!NOTE]
> `.github/workflows/release.yml` (`name: Release`) verifies all 203 English Product Contract conformance vectors and builds Linux, macOS, and Windows release archives on `v*.*.*` tags. For dry-run CI testing without publishing a GitHub release, dispatch `release.yml` with `dry_run=true`.

## Mandatory Rules

1. **Monotonic Build/Patch Number on CI Failure (Never Reuse Tags):**
   - If the `Release` workflow fails for tag `vX.Y.Z`, **NEVER delete, move, or reuse `vX.Y.Z`**.
   - Download the failing job log (`release-run-<run-id>-job-<job-id>.log`), fix the root cause in code or workflow, commit and push the fix, and retry with the **strictly next patch version** (`z + 1`, i.e., `--bump z`).
   - `bump-version-commit-tag.sh` automatically checks BOTH local and remote tags (`git ls-remote --tags`) and guarantees `z` strictly increases above any existing `vX.Y.*` tag!
2. **Self-Improving Skill Loop (Modify This Skill For Next Time):**
   - Every time a release encounters a CI failure, packaging quirk, runner dependency gap, asset naming mismatch, or manual step that slowed it down, you MUST update this skill in the same fix commit:
     1. Append a dated entry to [LESSONS.md](LESSONS.md) naming the failure, root cause, and permanent prevention.
     2. Update `SKILL.md`, `references/artifact-naming.md`, or `scripts/*.sh` so future releases avoid the issue automatically.
3. **Git Identity Wrapper (`AGENTS.md`):**
   - Use the repository's configured per-person git wrapper (`GIT_WRAPPER`, defaulting to `git-aoife` when on `PATH`) for all commits, tags, and pushes.

## Release Sequence

1. **Step 1 — Read `LESSONS.md` & Git Safety:**
   Verify clean working tree on `main`, fetch tags from `origin`, and fast-forward pull (`git pull --ff-only`).
2. **Step 2 — Changelog (`CHANGELOG.md`):**
   Resolve target version (`Cargo.toml` `[workspace.package] version` + `--bump auto|x|y|z` or `--version X.Y.Z`) and insert `## [XerahS X.Y.Z](https://github.com/BriarForge/XerahS/releases/tag/vX.Y.Z) - YYYY-MM-DD` into `CHANGELOG.md`.
3. **Step 3 — Pre-check, Version Bump, Commit, and Tag (`scripts/bump-version-commit-tag.sh`):**
   - Run pre-checks: `XERAHS_HEADLESS=1 cargo test --workspace --locked`, `cargo build --workspace --locked`, and `python3 conformance/runner/xerahs_conformance.py` (all 203 vectors).
   - Update `[workspace.package] version = "X.Y.Z"` in `Cargo.toml`, `"version": "X.Y.Z"` in `nsh.json`, and sync `Cargo.lock`.
   - Verify `vX.Y.Z` does not exist locally or remotely; if retrying after CI failure (`--bump z`), advance `z` strictly past the highest existing `vX.Y.*` tag.
   - Commit `chore(release): vX.Y.Z`, push `main`, and create + push annotated tag `vX.Y.Z`.
4. **Step 4 — Monitor Release Workflow (`--monitor`):**
   Poll the tag-triggered `Release` workflow until completion.
5. **Step 5 — Failure Recovery & Self-Improvement:**
   On failure: capture failing job log, fix root cause, **update this skill (`LESSONS.md` + `SKILL.md`/`scripts/`)**, commit & push fix, add new `CHANGELOG.md` heading for `vX.Y.(Z+1)`, and re-run with `--bump z`.
6. **Step 6 — Verify Assets & Channel Policy:**
   Confirm `XerahS X.Y.Z` GitHub release exists with all expected platform assets (`linux-x64`, `macos-arm64`, `windows-x64`), changelog link, and sorted `| File | SHA256 |` table. Stable tags (`vX.Y.Z`) are `--latest`; prerelease tags (`vX.Y.Z-rc1`) are `--prerelease`.

## Primary Commands

Standard release:
```bash
./.agents/skills/publish-release/scripts/run-release-sequence.sh \
  --assume-changelog-done \
  --monitor \
  --bump auto \
  --yes
```

Retry after a failed CI run (strictly increments `z` in `X.Y.Z`):
```bash
./.agents/skills/publish-release/scripts/run-release-sequence.sh \
  --assume-changelog-done \
  --monitor \
  --bump z \
  --yes
```

Dry-run preview (zero edits, commits, tags, or pushes):
```bash
./.agents/skills/publish-release/scripts/run-release-sequence.sh \
  --skip-maintenance \
  --skip-changelog \
  --skip-precheck \
  --bump z \
  --dry-run \
  --yes
```
