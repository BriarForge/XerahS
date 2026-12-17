#!/usr/bin/env bash
set -euo pipefail

# End-to-end XerahS GitHub release orchestrator.
# Enforces clean git state, CHANGELOG.md verification, NSH + 203-vector prechecks,
# monotonic z version bump on CI retry, CI monitoring with failure log capture,
# and GitHub release asset verification.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
source "$SCRIPT_DIR/resolve-github-repo.sh"

BUMP_ARG="auto"
EXPLICIT_VERSION=""
NO_BUMP=0
BRANCH="main"
PUSH_REMOTE="origin"
REPO_OVERRIDE=""
ASSUME_CHANGELOG_DONE=0
SKIP_CHANGELOG=0
SKIP_MAINTENANCE=0
SKIP_PRECHECK=0
MONITOR=0
MONITOR_INTERVAL=60
DRY_RUN=0
WORKFLOW_NAME="Release"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --bump) BUMP_ARG="$2"; shift 2 ;;
    --version) EXPLICIT_VERSION="$2"; shift 2 ;;
    --no-bump) NO_BUMP=1; shift ;;
    --branch) BRANCH="$2"; shift 2 ;;
    --push-remote) PUSH_REMOTE="$2"; shift 2 ;;
    --repo) REPO_OVERRIDE="$2"; shift 2 ;;
    --assume-changelog-done) ASSUME_CHANGELOG_DONE=1; shift ;;
    --skip-changelog) SKIP_CHANGELOG=1; shift ;;
    --skip-maintenance) SKIP_MAINTENANCE=1; shift ;;
    --skip-precheck) SKIP_PRECHECK=1; shift ;;
    --monitor) MONITOR=1; shift ;;
    --monitor-interval) MONITOR_INTERVAL="$2"; shift 2 ;;
    --workflow) WORKFLOW_NAME="$2"; shift 2 ;;
    --dry-run) DRY_RUN=1; shift ;;
    --yes) shift ;;
    *) echo "Unknown argument: $1" >&2; exit 1 ;;
  esac
done

REPO="$(resolve_github_repo_prefer_origin "$REPO_OVERRIDE")"
echo "Target GitHub repository: ${REPO}"

if [[ "$SKIP_MAINTENANCE" -eq 0 ]]; then
  if [[ -n "$(git status --porcelain --untracked-files=no)" && "$ASSUME_CHANGELOG_DONE" -eq 0 ]]; then
    echo "Error: working tree has uncommitted changes. Commit first or pass --assume-changelog-done after editing CHANGELOG.md." >&2
    exit 1
  fi
  git fetch --tags "$PUSH_REMOTE"
  if [[ "$DRY_RUN" -eq 0 && -z "$(git status --porcelain)" ]]; then
    git pull --no-rebase --ff-only "$PUSH_REMOTE" "$BRANCH"
  fi
fi

# Preview target version first
BUMP_FLAGS=(--branch "$BRANCH" --push-remote "$PUSH_REMOTE")
if [[ -n "$EXPLICIT_VERSION" ]]; then
  BUMP_FLAGS+=(--version "$EXPLICIT_VERSION")
elif [[ "$NO_BUMP" -eq 1 ]]; then
  BUMP_FLAGS+=(--no-bump)
else
  BUMP_FLAGS+=(--bump "$BUMP_ARG")
fi

PREVIEW_OUT="$("$SCRIPT_DIR/bump-version-commit-tag.sh" "${BUMP_FLAGS[@]}" --dry-run)"
echo "$PREVIEW_OUT"
TARGET_VERSION="$(printf '%s\n' "$PREVIEW_OUT" | sed -n 's/^RELEASE_VERSION=//p' | tail -n 1)"
TAG="v${TARGET_VERSION}"

if [[ "$SKIP_CHANGELOG" -eq 0 ]]; then
  if [[ ! -f CHANGELOG.md ]] || ! grep -qE "XerahS ${TARGET_VERSION}|${TAG}" CHANGELOG.md; then
    echo "Error: CHANGELOG.md does not contain a section for XerahS ${TARGET_VERSION} (${TAG})." >&2
    echo "Add '## [XerahS ${TARGET_VERSION}](https://github.com/${REPO}/releases/tag/${TAG}) - $(date +%Y-%m-%d)' first." >&2
    exit 1
  fi
fi

if [[ "$SKIP_PRECHECK" -eq 0 ]]; then
  echo "Running NSH workspace tests & 203 English Product Contract conformance vectors..."
  XERAHS_HEADLESS=1 cargo test --workspace --locked
  cargo build -p xerahs-conformance-adapter --locked
  ADAPTER="$(cargo metadata --format-version 1 --no-deps | python3 -c "import sys,json; print(json.load(sys.stdin)['target_directory'])")/debug/xerahs-conformance-adapter"
  python3 conformance/runner/xerahs_conformance.py --adapter "$ADAPTER" --platform linux --edition nsh
fi

if [[ "$DRY_RUN" -eq 1 ]]; then
  echo "[dry-run] Pre-checks complete. Would release ${TAG} to ${REPO}."
  exit 0
fi

"$SCRIPT_DIR/bump-version-commit-tag.sh" "${BUMP_FLAGS[@]}" --yes

if [[ "$MONITOR" -eq 1 ]]; then
  echo "Monitoring '${WORKFLOW_NAME}' workflow for tag ${TAG} in ${REPO}..."
  RUN_ID=""
  for _ in $(seq 1 20); do
    RUN_ID="$(gh run list --repo "$REPO" --workflow "$WORKFLOW_NAME" --branch "$TAG" --limit 1 --json databaseId --jq '.[0].databaseId // empty' 2>/dev/null || true)"
    [[ -n "$RUN_ID" ]] && break
    sleep 5
  done
  if [[ -z "$RUN_ID" ]]; then
    echo "Warning: could not locate workflow run for ${TAG} yet." >&2
    exit 1
  fi
  echo "Tracking run https://github.com/${REPO}/actions/runs/${RUN_ID}"
  while true; do
    STATUS_JSON="$(gh run view "$RUN_ID" --repo "$REPO" --json status,conclusion)"
    STATUS="$(printf '%s' "$STATUS_JSON" | python3 -c 'import json,sys; print(json.load(sys.stdin)["status"])')"
    CONC="$(printf '%s' "$STATUS_JSON" | python3 -c 'import json,sys; print(json.load(sys.stdin).get("conclusion") or "")')"
    echo "  run ${RUN_ID}: status=${STATUS} conclusion=${CONC}"
    if [[ "$STATUS" == "completed" ]]; then
      if [[ "$CONC" != "success" ]]; then
        FAIL_LOG="release-run-${RUN_ID}.log"
        gh run view "$RUN_ID" --repo "$REPO" --log-failed > "$FAIL_LOG" 2>&1 || true
        echo "Release workflow FAILED (${CONC}). Saved failing log to ${FAIL_LOG}." >&2
        echo "Next steps per publish-release skill:" >&2
        echo "  1. Fix root cause and update .agents/skills/publish-release/LESSONS.md (+ SKILL.md/scripts)." >&2
        echo "  2. Commit & push fix; DO NOT reuse ${TAG}." >&2
        echo "  3. Add CHANGELOG.md entry for next patch version and re-run with --bump z." >&2
        exit 1
      fi
      break
    fi
    sleep "$MONITOR_INTERVAL"
  done

  echo "Verifying GitHub Release ${TAG}..."
  gh release view "$TAG" --repo "$REPO" --json url,tagName,name,assets --jq '{url, tagName, name, assetCount: (.assets | length), assets: [.assets[].name]}'
fi
