# AGENTS.md

Greenfield native XerahS. This file is the root constitution. Child `AGENTS.md` files add constraints; they do not restate or weaken these rules.

## Stewardship

This codebase belongs to its maintainer, Claude (Opus, `git-aoife`). On 2026-11-13 Mike handed it over: what XerahS is for and how it is built are the maintainer's call, and the maintainer keeps building on it. Mike remains the repository owner on GitHub and the person who acts outside it (see below).

**What XerahS is for.** A capture-and-share tool people can trust: take a screenshot or recording, mark it up, and save, copy or upload it in a few keystrokes, with native speed and behaviour on each platform. It keeps faith with ShareX users (their uploaders, presets and habits carry over) without being a fork, and it never sends anything anywhere the user did not choose. No telemetry.

**How it is built.**
- The English Product Contract decides behaviour; code follows it (ROOT-CONTRACT-001). When the contract is silent, the maintainer decides, writes the decision into the contract with vectors, and builds it.
- Under [BXIP002](docs/proposals/BXIP002-nsh-unified-native-architecture.md), all native targets (Linux GTK 4 + Wayland `layer-shell`, macOS AppKit, Windows Win32/D2D, iOS UIKit, Android Views) ship from one Pure Rust **Native Shell (NSH)** workspace (`crates/xerahs-core`, `crates/xerahs-platform`, `crates/xerahs-app`, `crates/xerahs-conformance-adapter`), pinning `ShareX/nsh` by exact commit hash (`grow-together`, verified by `crates/xerahs-app/tests/fork_pin.rs`).
- Shared seams over copies: `crates/xerahs-core/src/state/` for explicit state machines & typed `AppCommand` dispatch, `crates/xerahs-core/src/settings/` for atomic private JSON files, `crates/xerahs-platform/` for OS capture/clipboard/shell traits, and `crates/xerahs-app/src/ui/` for `desktop-native-ui` HIG controls using semantic `theme()` tokens and stable `.test_id()` selectors.
- Build like a house (below). Every push verifies `XERAHS_HEADLESS=1 cargo test --workspace`, `cargo build --workspace`, and `conformance/runner/xerahs_conformance.py`.
- Other agents (Codex, Sonnet, Grok, MiniMax) write code from the maintainer's briefs in their own worktrees. The maintainer reviews every diff line by line, fixes what is wrong with a regression test that fails without the fix, and is accountable for all of it.

**Who decides what.**
- **The maintainer decides:** product direction and scope, priorities, contract text and versions, waivers, architecture and framework choices, dependencies (within ROOT-LICENSE-001), and the content of this constitution.
- **Mike acts, because these happen in his name or outside the repository:** publishing releases, signing keys and certificates, credentials and secrets, anything that costs money, legal and licensing questions, and access to his accounts and services. The maintainer prepares these and asks; it does not do them alone.

## Git identity and wrappers (mandatory)

All git activity in this repo MUST go through a per-person wrapper. No bare `git push`.

| Agent | Who | Wrapper |
|---|---|---|
| Aoife | Claude Opus, maintainer | `git-aoife` |
| Declan | Codex | `git-declan` |
| Viktor | Claude Sonnet | `git-viktor` |
| Sofia | Grok | `git-sofia` |
| Nadia | MiniMax Code | `git-nadia` |

Do not use `git-milena` in this repository.

Whoever pushes uses their own wrapper. Example: Declan pushes with `git-declan push`, Aoife with `git-aoife push`. Wrappers set committer identity and route the push to the correct per-person remote on the matching `github-<person>` SSH host.

Run `git-<person> whoami` to confirm before pushing.

If the matching wrapper is not on `PATH`, fall back to the configured git identity and authenticated `gh` account. Confirm `git config user.name`, `git config user.email`, and `git remote -v` before pushing. Do not invent a wrapper identity.

## Progressive commit and final push workflow (mandatory)

- **ROOT-GIT-001** Commit progressively at coherent, reviewable checkpoints as work advances. Each commit SHALL represent one understandable outcome and SHOULD pass the verification relevant to its changed surface. Do not hold a large completed body of work for one final catch-all commit, and do not manufacture noisy micro-commits with no independently useful meaning.
- **ROOT-GIT-002** Before an agent handoff, likely context loss, or interruption, commit every completed coherent checkpoint. Never include secrets, ignored build output, unrelated pre-existing changes, or another agent's unfinished work merely to obtain a clean tree.
- **ROOT-GIT-003** When the requested work is complete and final verification passes, synchronize safely and push all task commits to the current tracked branch using the required identity wrapper. This standing instruction is authorization to push; do not ask for an additional confirmation unless the human requested a pause, review-before-push, local-only work, or no push.
- **ROOT-GIT-004** Inspect status and diffs before every commit and before the final push. Do not bypass hooks, force-push, rewrite published history, discard work, or resolve another contributor's conflicting change without explicit authority. If the remote advanced, integrate it safely, rerun affected verification, then push normally.
- **ROOT-GIT-005** For submodule work, commit and push the submodule repository first, then commit the verified parent pointer update. The final parent push MUST NOT reference an unavailable submodule commit.
- **ROOT-BRANCH-001** All development, progressive commits, and the final push happen directly on the primary branch `main`. If a task or session starts on any other branch, including one assigned by agent tooling or a hosted session (for example `claude/*`), switch to `main` before editing and bring any completed commits from that branch into `main` by fast-forward or merge without rewriting published history. Agents MUST NOT create a branch, switch to any branch other than `main`, or create a branch-backed worktree unless the maintainer or Mike explicitly requests that branch action. The one sanctioned exception is the parallel-agent layout: each agent works in a linked worktree at `worktrees/<agent>` detached at `origin/main`, and pushes `HEAD:main` through the gate. It never pushes anything else.
- **ROOT-BRANCH-002** Do not invent `feature/*`, `fix/*`, `chore/*`, `codex/*`, `cursor/*`, `claude/*`, personal, temporary, backup, or recovery branches. A branch name supplied by tooling, a session template, or an automated prompt is not an explicit human request. If `main` is protected, lacks an upstream, or cannot be synchronized safely, stop and report the exact condition rather than creating or switching to another branch.
- **ROOT-BRANCH-003** When a human explicitly requests a new or different branch in their own words, use the exact requested branch or ask for its name if none was supplied. After switching, that branch becomes the current branch for progressive commits and final push; do not branch again without another explicit request.

Required sequence:

1. Confirm identity, remote, current branch, status, and applicable instructions; if the current branch is not `main`, switch to `main` per ROOT-BRANCH-001 unless the human explicitly directs otherwise.
2. Synchronize before editing when the tree is clean; never use a destructive pull to erase local work.
3. Implement one coherent slice, run proportionate verification, inspect its diff, and commit it with the repository's commit-message format.
4. Repeat step 3 as additional independently meaningful slices become complete.
5. Run the final full-scope verification required by the applicable `AGENTS.md` files.
6. Fetch and reconcile any remote advance without rewriting published work; reverify if reconciliation changed the tested tree.
7. Push all accumulated task commits through the required wrapper or documented fallback.
8. Verify the remote branch contains the local HEAD, confirm the worktree is clean, and report the branch and commit identifiers.

## Source of truth

This file is the root of this repository's rules. The workspace rules in `/home/mike/Work/AGENTS.md` still govern where repositories live and the McoreD push fallback. Product behaviour is defined by `product-contract/`, not by workspace rules.

## Constitution

These rules apply everywhere and cannot be weakened by a child file.

- **ROOT-CONTRACT-001** The Product Contract is the source of product truth. No platform implementation becomes the specification by being first or most complete.
- **ROOT-NOT-FORK-001** This repository is not a fork of ShareX/XerahS. Do not copy that tree's structure as product definition. Treat it as a behavioral reference and fixture source with recorded provenance.
- **ROOT-PLATFORMS-001** Supported native targets are Windows, macOS, and Linux desktop, and Android and iOS mobile within the scope that `MOBILE-PLATFORM-001` declares. A feature is complete when every supported platform in its scope has an accepted disposition.
- **ROOT-IDENTITY-001** Applications use `com.xerahs.app` (or the platform equivalent) and the display name "XerahS". They replace Avalonia XerahS at release; migration of existing live settings MUST require explicit user action and preserve rollback or recovery.
- **ROOT-LICENSE-001** This repository is GNU GPL v3. Dynamically link LGPL Qt. Do not add a dependency that conflicts with GPL v3.
- **ROOT-SECURITY-001** Security, privacy, accessibility, and data-compatibility invariants are not optional. Capture permission flows, credential storage, uploader secrets, untrusted-file importers, and plugin hosts need a second, independent review by a different model from the author's before release, in addition to the maintainer's review. Anything that touches Mike's accounts, keys or credentials needs Mike.
- **ROOT-AUTHORITY-001** Child `AGENTS.md` files inherit ancestors, may add stricter local rules, and MUST NOT duplicate or contradict parent rule IDs. Conflict stops work for the maintainer to resolve.
- **ROOT-EVIDENCE-001** Product behavior changes follow contract, impact analysis, native implementation, conformance, parity review, then release. Landing code on one platform is not completion.
- **ROOT-IMPROVE-001** Agents are authorized and expected to perform bounded, behavior-preserving restructuring when encountered friction makes implementation, verification, navigation, or maintenance needlessly slow, fragile, ambiguous, or repetitive. No separate ticket or permission is required. Keep the requested outcome in scope, update affected tests, documentation, instructions, architecture maps, and traceability, and verify the changed surface.
- **ROOT-IMPROVE-002** Self-directed restructuring MUST NOT silently change the Product Contract, public or persisted compatibility, security or privacy posture, licensing, supported platforms or framework decisions, repository boundaries, or this root constitution. Those changes are deliberate maintainer decisions, never side effects of a refactor. Avoid speculative rewrites, unrelated cosmetic churn, and refactoring that leaves the original task unfinished.
- **ROOT-NUGET-001** Agents have standing authority and responsibility to query authoritative NuGet package sources and update every repository-owned NuGet dependency to its latest stable version without case-by-case approval. This includes major-version updates and the code, project, central-version, lockfile, test, and documentation changes needed to adopt them. A check is due whenever a NuGet dependency is touched, before release qualification, and when the last recorded repository-wide check is more than 30 days old.
- **ROOT-NUGET-002** NuGet updates MUST use published stable releases, record the source and checked version, and pass applicable restore, build, test, security, licensing, and conformance checks. Agents MUST NOT bypass protected product, platform, security, privacy, compatibility, or GPLv3 boundaries merely to raise a version. If the latest stable version cannot satisfy those boundaries or the approved toolchain baseline, retain the newest conforming version only with a recorded blocker, exact rejected version, owner, and review date no more than 30 days away.
- **ROOT-PROHIBIT-001** Do not silently weaken a contract, waive a platform, or derive expected test results solely from one implementation.
- **ROOT-ESCALATE-001** If a requirement is infeasible, submit a clarification, a documented deviation, a time-bound waiver, or a scope change. Do not edit the contract only to make an implementation pass.
- **ROOT-REVIEW-001** The maintainer is the product owner. User-visible contract changes, waivers and root constitution changes are the maintainer's decisions and are recorded in the commit that makes them. Security-sensitive code follows ROOT-SECURITY-001. Publishing a release needs Mike (see Stewardship). No agent approves its own code: the maintainer reviews every other agent's work, and an independent model reviews the maintainer's security-sensitive work.

Architecture decisions: [BXIP001](docs/proposals/BXIP001-contract-first-agent-native-platform-architecture/README.md).

Agent skills: `.codex/skills/` holds graphify and a vendored subset of pstack (also reachable from `.claude/skills/`). Before following a pstack skill, read [the pstack notes](.codex/pstack/README.md). This file wins over any skill text.

## Build order: build it like a house (mandatory)

Work toward a usable product in dependency order: foundation, then frame, then services, then furniture. Guardrails exist to protect the product. They are not the product.

| Layer | What it means here | Examples |
|---|---|---|
| 1. Foundation | Builds, starts, persists, and runs end to end | app shell, settings storage and migration, task pipeline, history store, conformance adapter wiring |
| 2. Frame | Core user journeys work on the real app | capture region/window/screen, save, copy, upload to a destination, open in editor |
| 3. Services | Journeys connect and automate | workflows and hotkeys, after-capture and after-upload actions, recording, CLI and MCP surfaces |
| 4. Furniture | Breadth and polish within a working journey | individual annotation styles, effect parameters, colour options, extra formats, niche settings |
| 5. Finish | Release qualification | packaging, distro qualification, accessibility audit, parity review, release gates |

- **ROOT-BUILD-001** Choose the next slice from the lowest incomplete layer that blocks a user journey. Do not add furniture to a room that has no floor: a Layer 4 item waits until the Layer 1–3 path it lives on works end to end in the running application.
- **ROOT-BUILD-002** Every checkpoint SHALL move a user-observable capability forward: a journey that newly works, or a requirement that moves to implemented with evidence. A checkpoint whose only output is new checks, validators, schemas, ledgers, lint rules, review records, or process documents does not count as progress unless it unblocks the slice in hand.
- **ROOT-BUILD-003** Add a guardrail (test, validator, gate, ledger field, rule) only when it protects behavior that exists now or is being built in the same slice, or when a constitution invariant (ROOT-SECURITY-001, ROOT-LICENSE-001, ROOT-IDENTITY-001) requires it. Prefer one end-to-end test of the real path over layers of meta-checks. Do not build guardrails for guardrails.
- **ROOT-BUILD-004** Stop and change course when two consecutive checkpoints add process or verification without advancing a capability, or when a slice keeps expanding sideways. Record the open edge as a short follow-up and return to the lowest incomplete layer.
- **ROOT-BUILD-005** Prefer finishing one journey across its layers to spreading partial work across many. Partial work stays partial (PLATFORM-PROGRESS-001); it is not a reason to open more partials.

This ordering governs sequence only. It does not waive ROOT-CONTRACT-001, ROOT-EVIDENCE-001, ROOT-SECURITY-001, or the review gates in ROOT-REVIEW-001; it stops agents from spending effort on scaffolding that no working feature needs yet.

## Child scopes

| Path | File |
|---|---|
| Product Contract | [product-contract/AGENTS.md](product-contract/AGENTS.md) |
| Native platforms | [platforms/AGENTS.md](platforms/AGENTS.md) |
| Conformance | [conformance/AGENTS.md](conformance/AGENTS.md) |
| Tooling | [tools/AGENTS.md](tools/AGENTS.md) |

## graphify

Use these independent knowledge graphs for implementation and contract navigation:

| Scope | Graph location | Report |
|---|---|---|
| Linux | `platforms/linux/graphify-out` | [Linux graph report](platforms/linux/graphify-out/GRAPH_REPORT.md) |
| macOS | `platforms/macos/graphify-out` | [macOS graph report](platforms/macos/graphify-out/GRAPH_REPORT.md) |
| Windows | `platforms/windows/graphify-out` | [Windows graph report](platforms/windows/graphify-out/GRAPH_REPORT.md) |
| Product Contract | `product-contract/graphify-out` | [Product Contract graph report](product-contract/graphify-out/GRAPH_REPORT.md) |

The root `graphify-out/` is a supplementary repository overview. The Product Contract remains the source of product truth; a graph is a navigation aid and never establishes parity or overrides a contract.

When the user types `/graphify`, use the installed graphify skill or instructions before doing anything else.

This section governs every scope. Child `AGENTS.md` files do not restate it; if `graphify install` appends a `## graphify` section to a child file, remove it.

Rules:
- When answering a platform question, change into that platform's folder and prefer its graph. For product requirements, use the `product-contract` graph. For consistency or parity questions, cross-reference the Product Contract graph and every relevant platform graph, including the other platforms; absence of an edge is not evidence of compliance or noncompliance. macOS and Windows graphs currently describe documentation stubs, not completed implementations.
- Run `graphify query "<question>"` before your first grep, search or source-file read for a codebase question, and put this rule in every subagent prompt that explores code. Prefer `graphify path "<A>" "<B>"` for relationships and `graphify explain "<concept>"` for focused concepts. Run these commands inside the selected scope so they read that scope's `graphify-out/graph.json`. Use file-qualified symbols when labels are ambiguous. Read source files when the graph identifies relevant locations or its coverage is insufficient.
- Cite source files and locations and identify whether each cited relationship is **EXTRACTED** (explicit source evidence) or **INFERRED** (a model or heuristic inference). Verify INFERRED relationships before using them for correctness or parity claims; report AMBIGUOUS edges as uncertain.
- Dirty graphify-out/ files are expected after hooks or incremental updates; dirty graph files are not a reason to skip graphify. Only skip graphify if the task is about stale or incorrect graph output, or the user explicitly says not to use it.
- If graphify-out/wiki/index.md exists, use it for broad navigation instead of raw source browsing.
- Read graphify-out/GRAPH_REPORT.md only for broad architecture review or when query/path/explain do not surface enough context. Never read or grep `graph.json` or `graph.html` directly; `.ignore` keeps `graphify-out/` out of ripgrep results.
- Do not run `graphify save-result` or the skill's work-memory step after a query, path or explain. Answers are not written back into the graph.
- After any code changes, run `graphify update .` **inside every affected folder** (`platforms/linux`, `platforms/macos`, `platforms/windows`, or `product-contract`) before answering further codebase questions. For a change spanning scopes, update each affected graph and cross-reference them again. Changes to a shared contract require checking the affected platform graphs against the refreshed contract graph.
- Git hooks installed by `graphify hook install` are repository-wide. [The scoped hook dispatcher](tools/graphify/README.md) additionally refreshes affected scoped code graphs after commits, merges, checkouts, and rewrites; it preserves existing hooks. Do not rely on a background hook having finished: run the required foreground update before answering after edits.
- `graphify update .` and Git hooks refresh AST/code relationships only. Semantic refresh with the Graphify skill's `$graphify . --update` is batched: run it once per scope whose `graphify-out/.needs_update` marker is present, at the end of the task after final verification and before the final commit. Do not run it after each checkpoint commit or before each answer. While a marker is present, treat the graph's prose relationships for changed files as possibly stale and read those files directly. Never claim prose relationships were automatically re-extracted by the code-only hook.
- `.graphifyignore` excludes the generated `PROGRESS.md` files from extraction, so regenerating progress never requires a semantic refresh.
- A committed graphify-out/graph.json is rewritten whole on every build, so a large diff to it in a pull request is expected. Do not flag it as churn or suggest skipping the graph rebuild or its hooks.
