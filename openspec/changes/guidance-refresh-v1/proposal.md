# Proposal: guidance-refresh-v1

## Why

The files that tell people and AI agents how this repo works have fallen behind it. `CLAUDE.md` describes features as missing that have shipped, 11 lines across the guidance files point at moved OpenSpec changes, and nothing explains that OpenSpec's skills are now installed once per machine. Agents act on these files, so mistakes in them turn into wrong work.

## What Changes

- Document the global OpenSpec setup: skills live in the user's home folder, `openspec init --scope global` installs them, and this repo keeps only its own `openspec/` content and the `smallaios-design` skill.
- Correct `CLAUDE.md`: SPIN and Lean are full runners rather than "exit-code shell-out wrappers", and the SmallAIOS-Design path is a Linux path that does not exist on the current machine. Drop the test count, which goes stale on every merge.
- Repoint references to archived changes in the guidance files and source comments.
- Regenerate `AGENTS.md` from `CLAUDE.md`. It has drifted in the logging section.
- Write the missing purpose for `smctl-spec`, and shorten four overlong requirements, so `openspec validate --all --strict` passes again. OpenSpec 2.4.2 checks more than 1.5.0 did, and 2 of 10 specs now fail.
- Add that strict validation to CI, so specs cannot drift unnoticed again.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. No behavior changes, so this change sets `skip_specs: true`. Edits under `openspec/specs/` reword existing requirements without changing what they require.

## Impact

- `CLAUDE.md`, `AGENTS.md`, `README.md`, `ui/README.md`, both copies of the `smallaios-design` skill, and doc comments in several crates and `ui/modelgate-web/src/api.ts`.
- `openspec/specs/smctl-spec/spec.md` and `openspec/specs/smctl-verify/spec.md`.
- `.github/workflows/ci.yml`: one new job.
- The old generated OpenSpec files are removed by a separate pull request, not by this change.
