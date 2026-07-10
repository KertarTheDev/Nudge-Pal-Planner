---
name: private-git-safety
description: Check NudgePal Planner private data isolation before and after editing personal planning files.
---

# Private Git Safety Skill

Use this before and after any private data edit.

Before editing:

1. Confirm the target path is under `private/`.
2. Confirm `.gitignore` contains `/private/`.
3. If the package folder is a Git repository, `git check-ignore private/` should confirm `private/` is ignored.
4. Confirm `git -C private remote -v` has no output.
5. Stop and ask the user if a remote exists.

After editing:

1. Review `git -C private status --short`.
2. Review all related changes for the current user request.
3. Commit exactly once, only inside `private/`, with a clear message. Read-only requests do not commit.

Never add remotes, never push private data, and never commit private files to the outer repository.
