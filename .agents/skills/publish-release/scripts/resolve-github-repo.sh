#!/usr/bin/env bash
# Shared GitHub owner/name resolver for publish-release scripts.

resolve_github_repo_from_remote_url() {
  local remote_url="${1:-}"
  local repo=""
  [[ -n "$remote_url" ]] || return 1

  remote_url="${remote_url%%$'\n'*}"
  remote_url="${remote_url%%$'\r'*}"

  if [[ "$remote_url" =~ ^https?://github\.com/([A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+)(\.git)?/?$ ]]; then
    repo="${BASH_REMATCH[1]}"
  elif [[ "$remote_url" =~ ^git@github\.com:([A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+)(\.git)?/?$ ]]; then
    repo="${BASH_REMATCH[1]}"
  elif [[ "$remote_url" =~ ^git@github-[A-Za-z0-9_-]+:([A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+)(\.git)?/?$ ]]; then
    repo="${BASH_REMATCH[1]}"
  elif [[ "$remote_url" =~ (^|[@:/])([A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+)(\.git)?/?$ ]]; then
    repo="${BASH_REMATCH[2]}"
  else
    return 1
  fi

  repo="${repo%.git}"
  [[ "$repo" =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]] || return 1
  echo "$repo"
}

resolve_github_repo_prefer_origin() {
  local override="${1:-}"
  if [[ -n "$override" ]]; then
    echo "$override"
    return 0
  fi
  local url
  url="$(git remote get-url origin 2>/dev/null || true)"
  if resolve_github_repo_from_remote_url "$url"; then
    return 0
  fi
  [[ -n "${GH_REPO:-}" ]] && { echo "$GH_REPO"; return 0; }
  return 1
}
