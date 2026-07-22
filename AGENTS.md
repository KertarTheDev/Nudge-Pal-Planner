# Agent Instructions For NudgePal Planner Source Development

This repository is the public source project for NudgePal Planner. The end-user product lives under `package/` and is published through GitHub Releases.

## First Steps

1. Read `docs/specification.md` before changing product behavior.
2. Read `docs/release.md` before changing packaging or release automation.
3. Treat root `AGENTS.md` as source-development guidance only.
4. Treat `package/AGENTS.md` as the canonical end-user planning instructions.

## Source Boundaries

- Root files are for project development, docs, license, release automation, and contribution context.
- `package/` contains the files that should appear in the release ZIP.
- `package/skills/` contains source-of-truth optional Agent Skills.
- `package/.kilo/agent/` contains the source-of-truth native Kilo agent definition.
- Release automation copies `package/skills/` into `.kilo/skills/` for Kilo and `.claude/skills/` for Claude Code inside the ZIP.
- Do not add lowercase `agents.md`; the standard entrypoint is `AGENTS.md`.

## Privacy Rules

- Never commit real user planning data.
- Keep all public examples fictional.
- Keep `private/` ignored at the root and inside `package/`.
- If a task involves personal data, it belongs in an end user's local release package, not in this source repository.
- Do not add remote configuration, tokens, secrets, API keys, or account-specific paths.

## Editing Rules

- Keep files readable in plain Markdown.
- Prefer simple templates and examples over scripts unless automation is clearly needed.
- Keep end-user instructions practical for non-technical users.
- Preserve the source/release split: project-development instructions at root, user-planning instructions in `package/`.
- If changing package structure, update `docs/specification.md`, `docs/release.md`, and release workflow checks together.

## Verification

Before finishing source changes, run relevant static checks:

- `rg --files`
- `rg -n "agents.md|private/" .`
- `grep -R -n '[^ -~]' README.md AGENTS.md docs package .github`

Expected results:

- No lowercase `agents.md` file exists.
- `private/` is ignored and never populated with real data.
- Release package source has `package/AGENTS.md`.
- Public files contain no real personal planning data.
