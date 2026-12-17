# Publish Release Lessons (Self-Improving Ledger)

Append-only operational log updated whenever a release run reveals a CI, packaging, asset, or tooling improvement. Every entry here should be paired with a corresponding update to `SKILL.md`, `references/artifact-naming.md`, or `scripts/*.sh`.

| Date | Release / Tag | Issue Observed | Root Cause | Permanent Prevention Applied |
|---|---|---|---|---|
| 2026-12-17 | Initial setup | Legacy `contract.yml` tried to build deleted `platforms/linux/linux-qt` CMake project | Repo pivoted to unified Pure Rust NSH workspace (BXIP002) | Replaced `contract.yml` with NSH Rust tests + 203 conformance vectors; added `release.yml` for Linux/macOS/Windows NSH builds |
