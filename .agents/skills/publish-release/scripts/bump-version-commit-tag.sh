#!/usr/bin/env bash
set -euo pipefail

# Bump [workspace.package] version in Cargo.toml + nsh.json, sync Cargo.lock,
# guarantee monotonic z increment above any existing local or remote vX.Y.* tag
# (never reusing a failed CI tag), commit, push, and create/push annotated tag vX.Y.Z.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
source "$SCRIPT_DIR/conventional-commits.sh"

GIT_CMD="${GIT_WRAPPER:-}"
if [[ -z "$GIT_CMD" ]]; then
  if command -v git-aoife >/dev/null 2>&1; then
    GIT_CMD="git-aoife"
  else
    GIT_CMD="git"
  fi
fi

BUMP_ARG=""
EXPLICIT_VERSION=""
NO_BUMP=0
REQUIRED_BRANCH="main"
DRY_RUN=0
NO_TAG=0
NO_PUSH=0
PUSH_REMOTE="origin"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --bump) BUMP_ARG="$2"; shift 2 ;;
    --version) EXPLICIT_VERSION="$2"; shift 2 ;;
    --no-bump) NO_BUMP=1; shift ;;
    --branch) REQUIRED_BRANCH="$2"; shift 2 ;;
    --dry-run) DRY_RUN=1; shift ;;
    --no-tag) NO_TAG=1; shift ;;
    --no-push) NO_PUSH=1; shift ;;
    --push-remote) PUSH_REMOTE="$2"; shift 2 ;;
    --yes) shift ;;
    *) echo "Unknown argument: $1" >&2; exit 1 ;;
  esac
done

CURRENT_BRANCH="$(git symbolic-ref --quiet --short HEAD || true)"
if [[ "$CURRENT_BRANCH" != "$REQUIRED_BRANCH" ]]; then
  echo "Error: current branch is '${CURRENT_BRANCH:-DETACHED}', expected '$REQUIRED_BRANCH'." >&2
  exit 1
fi

read_workspace_version() {
  python3 - Cargo.toml <<'PY'
import re, sys
from pathlib import Path
in_section = False
for line in Path(sys.argv[1]).read_text(encoding="utf-8").splitlines():
    s = line.strip()
    if s.startswith("["):
        in_section = (s == "[workspace.package]")
        continue
    if in_section:
        m = re.match(r'^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"', s)
        if m:
            print(m.group(1))
            sys.exit(0)
sys.exit(1)
PY
}

highest_existing_patch_for_xy() {
  local major="$1"
  local minor="$2"
  local remote="$3"
  {
    git tag --list "v${major}.${minor}.*" 2>/dev/null || true
    git ls-remote --tags --refs "$remote" "refs/tags/v${major}.${minor}.*" 2>/dev/null | awk '{print $2}' | sed 's|refs/tags/||' || true
  } | python3 -c '
import re, sys
best = -1
for line in sys.stdin:
    m = re.match(r"^v[0-9]+\.[0-9]+\.([0-9]+)$", line.strip())
    if m:
        best = max(best, int(m.group(1)))
print(best)
'
}

CURRENT_VERSION="$(read_workspace_version)"

if [[ -n "$EXPLICIT_VERSION" ]]; then
  NEW_VERSION="$EXPLICIT_VERSION"
elif [[ "$NO_BUMP" -eq 1 ]]; then
  NEW_VERSION="$CURRENT_VERSION"
else
  BUMP="${BUMP_ARG:-auto}"
  BUMP="$(printf '%s' "$BUMP" | tr '[:upper:]' '[:lower:]')"
  case "$BUMP" in
    auto) BUMP="$(infer_semver_bump_from_commits)" ;;
    major) BUMP="x" ;;
    minor) BUMP="y" ;;
    patch) BUMP="z" ;;
  esac
  IFS='.' read -r MAJ MIN PAT <<< "$CURRENT_VERSION"
  case "$BUMP" in
    x) MAJ=$((MAJ + 1)); MIN=0; PAT=0 ;;
    y) MIN=$((MIN + 1)); PAT=0 ;;
    z) PAT=$((PAT + 1)) ;;
    *) echo "Error: invalid bump '$BUMP'" >&2; exit 1 ;;
  esac
  # Monotonic build-number guarantee: never reuse or fall behind any existing local/remote vX.Y.* tag
  HIGHEST_Z="$(highest_existing_patch_for_xy "$MAJ" "$MIN" "$PUSH_REMOTE")"
  if [[ "$HIGHEST_Z" -ge "$PAT" ]]; then
    PAT=$((HIGHEST_Z + 1))
    echo "Monotonic tag guard: advanced patch z to ${PAT} (past existing v${MAJ}.${MIN}.${HIGHEST_Z})" >&2
  fi
  NEW_VERSION="${MAJ}.${MIN}.${PAT}"
fi

TAG="v${NEW_VERSION}"
if git rev-parse -q --verify "refs/tags/${TAG}" >/dev/null 2>&1; then
  echo "Error: local tag ${TAG} already exists. Never reuse a tag; bump z instead." >&2
  exit 1
fi
if git ls-remote --tags --refs "$PUSH_REMOTE" "refs/tags/${TAG}" 2>/dev/null | grep -q "refs/tags/${TAG}"; then
  echo "Error: remote tag ${TAG} already exists on ${PUSH_REMOTE}. Never reuse a tag; bump z instead." >&2
  exit 1
fi

echo "Version: ${CURRENT_VERSION} -> ${NEW_VERSION} (tag: ${TAG}, git: ${GIT_CMD})"

if [[ "$DRY_RUN" -eq 1 ]]; then
  echo "[dry-run] Would update Cargo.toml, nsh.json, Cargo.lock, commit 'chore(release): ${TAG}', push, and tag ${TAG}."
  echo "RELEASE_VERSION=${NEW_VERSION}"
  exit 0
fi

python3 - Cargo.toml nsh.json "$NEW_VERSION" <<'PY'
import json, re, sys
from pathlib import Path

cargo_path, nsh_path, new_ver = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
lines = cargo_path.read_text(encoding="utf-8").splitlines(keepends=True)
in_sec, replaced, out = False, False, []
for line in lines:
    s = line.strip()
    if s.startswith("["):
        in_sec = (s == "[workspace.package]")
    elif in_sec and not replaced:
        m = re.match(r'^(\s*version\s*=\s*")([0-9]+\.[0-9]+\.[0-9]+)(".*)$', line)
        if m:
            line = f"{m.group(1)}{new_ver}{m.group(3)}\n"
            replaced = True
    out.append(line)
assert replaced, "failed to update Cargo.toml [workspace.package] version"
cargo_path.write_text("".join(out), encoding="utf-8")

if nsh_path.exists():
    data = json.loads(nsh_path.read_text(encoding="utf-8"))
    data["version"] = new_ver
    nsh_path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
PY

cargo update --workspace --offline 2>/dev/null || cargo generate-lockfile

COMMIT_MSG="chore(release): ${TAG}"
validate_conventional_commit_header "$COMMIT_MSG"

git add Cargo.toml Cargo.lock
[[ -f nsh.json ]] && git add nsh.json
[[ -f CHANGELOG.md ]] && git add CHANGELOG.md
"$GIT_CMD" commit -m "$COMMIT_MSG"

if [[ "$NO_TAG" -eq 0 ]]; then
  "$GIT_CMD" tag -a "$TAG" -m "XerahS ${NEW_VERSION}"
fi

if [[ "$NO_PUSH" -eq 0 ]]; then
  "$GIT_CMD" push "$PUSH_REMOTE" "$REQUIRED_BRANCH" || "$GIT_CMD" push
  if [[ "$NO_TAG" -eq 0 ]]; then
    "$GIT_CMD" push "$PUSH_REMOTE" "$TAG" || "$GIT_CMD" push --tags
  fi
fi

echo "RELEASE_VERSION=${NEW_VERSION}"
