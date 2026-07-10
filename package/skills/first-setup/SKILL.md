---
name: first-setup
description: Set up the local private NudgePal Planner workspace, including ignored private data folders and nested local Git.
---

# First Setup Skill

Use this when `private/` is missing or the user asks to set up NudgePal Planner.

Follow `AGENTS.md` exactly:

1. Verify `.gitignore` ignores `/private/`.
2. Create the required private directories.
3. Copy starter files exactly as listed in `AGENTS.md`.
4. Initialize Git inside `private/`.
5. Set local-only identity if needed.
6. Confirm `git -C private remote -v` is empty.
7. Make the initial local commit.
8. Ask the three compact setup questions from `AGENTS.md`.
9. When the user answers, save profile facts, commitments, tasks, projects, and protected activities in their matching files, remove answered setup questions, verify, and make one follow-up commit.

If the package folder is not a Git repository, inspect `.gitignore` directly. Do not add a remote. Do not write personal data outside `private/`.
