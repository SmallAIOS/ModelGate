# Design: guidance-refresh-v1

## Context

OpenSpec 2.x installs its skills under `~/.agents/skills`, linked from `~/.claude/skills`, instead of copying them into each repo. `openspec update --dry-run` reports nothing left to migrate on the current machine. In a clean home folder, `openspec init --scope global --tools claude --force --no-animation` installed the skills and removed the old copies from the project.

"Global" covers the tooling only. Each repo keeps its own `openspec/` folder of specs and changes, which `smctl spec` depends on to aggregate across repos.

## Goals / Non-Goals

**Goals:**

- A new contributor or agent can set up OpenSpec from the repo's own docs.
- No reference in the guidance files points at a missing path.

**Non-Goals:**

- Moving specs into a shared OpenSpec store. That would undo the per-repo model from `openspec-aggregate-v1`.
- Changing other SmallAIOS repos. SmallAIOS PR #271 handles that one.
- Rewriting archived changes.

## Decisions

**Point at capability specs where one exists, and at the archive otherwise.** `openspec/specs/<capability>/spec.md` stays put. The founding MSGID catalog exists only in the archived `2026-04-24-smctl-logging-v1`, so references to it use that path.

**Keep the full documents where the spec is only a summary.** Found in review: `smallaios-design` omits the box-drawing exception for terminal output, and `modelgate-web` omits some error body fields. References to those two rule sets use the archived documents. Bringing the specs up to date changes requirements, so it needs its own change.

**Split overlong requirements by moving detail into scenarios.** The affected ones are in `smctl-spec` (1) and `smctl-verify` (3). Every SHALL and MUST must survive, reviewed side by side. Alternative considered: dropping `--strict`. Rejected, because the changelog already says strict validation gates the tree, though CI never ran it.

**Pin the OpenSpec version in CI.** A new release can add checks, as 2.4.2 did. Pinning makes that a deliberate upgrade.

## Risks / Trade-offs

- [Rewording changes a requirement's meaning] → Edit the specs in their own commit and compare normative statements before and after.
- [`CLAUDE.md` and `AGENTS.md` drift again] → The path check in tasks catches dead references in both; the regeneration note stays in `AGENTS.md`.
