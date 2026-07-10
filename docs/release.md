# Release Process

NudgePal Planner releases publish the ready-to-use package, not the full source tree.

## Manual Release Checklist

1. Confirm `docs/specification.md` reflects the intended package behavior.
2. Confirm `package/AGENTS.md` is the canonical end-user instruction file.
3. Confirm no lowercase `agents.md` exists.
4. Confirm no public file contains real user planning data.
5. Confirm `package/.gitignore` ignores `/private/`.
6. Confirm every first-run starter template exists and `package/examples/common-scenarios.md` covers a long-term project rhythm, a recurring responsibility, and a one-off P0 checklist.
7. Confirm `package/` contains no symlinks, secrets, account-specific paths, or real personal data.
8. Run `bash support/verify-source.sh`.
9. Run `VERSION=0.1.0 bash support/build-release.sh`.
10. Inspect and test `dist/nudgepal-planner-v0.1.0.zip`.
11. Create a version tag such as `v0.1.0`.
12. Push the tag to GitHub.
13. Check that the release workflow uploads the ZIP and `SHA256SUMS.txt`.

## Release Artifact Contract

The ZIP root should contain the package files directly under a `nudgepal-planner/` folder.

Required release contents:

- `nudgepal-planner/AGENTS.md`
- `nudgepal-planner/README.md`
- `nudgepal-planner/.gitignore`
- `nudgepal-planner/templates/`
- `nudgepal-planner/examples/`
- `nudgepal-planner/skills/`
- `nudgepal-planner/.claude/skills/`

Excluded contents:

- Root development `AGENTS.md`
- Root `docs/`
- `.git/`
- `private/`
- `dist/`
- Secrets or local machine paths

Release asset names should include the version, for example:

- `nudgepal-planner-v0.1.0.zip`
- `SHA256SUMS.txt`

## Local Verification Commands

Run these before tagging:

```sh
bash support/verify-source.sh
VERSION=0.1.0 bash support/build-release.sh
unzip -l dist/nudgepal-planner-v0.1.0.zip
unzip -t dist/nudgepal-planner-v0.1.0.zip
(cd dist && sha256sum -c SHA256SUMS.txt)
```

The verification script runs the expected source checks, including ASCII scanning, lowercase `agents.md` detection, `private/` directory detection, symlink rejection, all first-run starter files, critical scenario/schema contracts, and ignore rules. The build also checks its skill copies, archive paths, ZIP integrity, and checksum.

## GitHub Publishing

Assumptions:

- The GitHub repository already exists.
- The repository is named `nudgepal-planner`.
- The maintainer provides `GITHUB_KEY` in the shell environment.

Use `GH_TOKEN` for GitHub CLI commands. Do not put the token in Git remotes, docs, commits, or logs.

```sh
export GH_TOKEN="$GITHUB_KEY"
export GITHUB_REPO="OWNER/nudgepal-planner"
```

First publish from a valid Git repository:

```sh
bash support/verify-source.sh
VERSION=0.1.0 bash support/build-release.sh
git remote add origin "https://github.com/$GITHUB_REPO.git"
git push -u origin main
git tag v0.1.0
git push origin v0.1.0
gh release view v0.1.0 --repo "$GITHUB_REPO"
```

If `origin` already exists, update or verify it instead of adding another remote.

## Release Notes

The workflow writes short release notes that tell users:

- download the ZIP
- extract it into a private folder
- open the extracted `nudgepal-planner/` folder in an agentic tool
- ask `Read AGENTS.md and set up NudgePal Planner for me.`
- keep personal data in `private/`
