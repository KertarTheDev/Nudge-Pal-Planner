#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="${VERSION:-${GITHUB_REF_NAME:-dev}}"
VERSION="${VERSION#v}"

if [[ ! "$VERSION" =~ ^[A-Za-z0-9][A-Za-z0-9._-]*$ ]]; then
  echo "invalid release version: use only letters, digits, dot, underscore, and hyphen" >&2
  exit 1
fi

PACKAGE_NAME="nudgepal-planner"
DIST="$ROOT/dist"
STAGE="$DIST/$PACKAGE_NAME"
ZIP="$DIST/$PACKAGE_NAME-v$VERSION.zip"

if ! command -v zip >/dev/null 2>&1; then
  echo "zip is required to build the release package" >&2
  exit 1
fi

if ! command -v sha256sum >/dev/null 2>&1; then
  echo "sha256sum is required to build release checksums" >&2
  exit 1
fi

if ! command -v unzip >/dev/null 2>&1; then
  echo "unzip is required to verify the release package" >&2
  exit 1
fi

bash support/verify-source.sh

rm -rf "$DIST"
mkdir -p "$STAGE"

cp -R package/. "$STAGE/"
find "$STAGE" -name '.DS_Store' -delete

if [ -n "$(find "$STAGE" -type l -print -quit)" ]; then
  echo "release package must not contain symlinks" >&2
  find "$STAGE" -type l -print >&2
  exit 1
fi

mkdir -p "$STAGE/.claude/skills" "$STAGE/.kilo/skills"
for skill in "$STAGE"/skills/*; do
  if [ -d "$skill" ]; then
    cp -R "$skill" "$STAGE/.claude/skills/$(basename "$skill")"
    cp -R "$skill" "$STAGE/.kilo/skills/$(basename "$skill")"
  fi
done

if ! diff -qr "$STAGE/skills" "$STAGE/.claude/skills" >/dev/null; then
  echo "Claude-compatible skills do not match package skills" >&2
  exit 1
fi

if ! diff -qr "$STAGE/skills" "$STAGE/.kilo/skills" >/dev/null; then
  echo "Kilo-native skills do not match package skills" >&2
  exit 1
fi

if [ -n "$(find "$STAGE" -type d -name private -print -quit)" ]; then
  echo "release package must not contain private/" >&2
  exit 1
fi

if [ -n "$(find "$STAGE" -type d -name .git -print -quit)" ]; then
  echo "release package must not contain .git/" >&2
  exit 1
fi

if [ -e "$STAGE/AGENTS.md" ] && \
  [ -e "$STAGE/README.md" ] && \
  [ -e "$STAGE/.gitignore" ] && \
  [ -e "$STAGE/.kilo/agent/nudgepal-planner.md" ]; then
  :
else
  echo "release package is missing required root files" >&2
  exit 1
fi

(
  cd "$DIST"
  zip -r "$(basename "$ZIP")" "$PACKAGE_NAME" >/dev/null
  sha256sum "$(basename "$ZIP")" > SHA256SUMS.txt
  sha256sum -c SHA256SUMS.txt >/dev/null
)

unzip -t "$ZIP" >/dev/null
ARCHIVE_LIST="$(unzip -Z1 "$ZIP")"

if grep -Ev '^nudgepal-planner(/|$)' <<<"$ARCHIVE_LIST" >/dev/null; then
  echo "release archive contains a path outside nudgepal-planner/" >&2
  exit 1
fi

if grep -E '(^|/)(private|\.git)(/|$)' <<<"$ARCHIVE_LIST" >/dev/null; then
  echo "release archive contains a forbidden private/ or .git/ path" >&2
  exit 1
fi

for required in \
  nudgepal-planner/.kilo/agent/nudgepal-planner.md \
  nudgepal-planner/.kilo/skills/add-item/SKILL.md \
  nudgepal-planner/.kilo/skills/first-setup/SKILL.md \
  nudgepal-planner/.kilo/skills/generate-timetable/SKILL.md \
  nudgepal-planner/.kilo/skills/handle-feedback/SKILL.md \
  nudgepal-planner/.kilo/skills/mark-done/SKILL.md \
  nudgepal-planner/.kilo/skills/private-git-safety/SKILL.md; do
  if ! grep -Fxq "$required" <<<"$ARCHIVE_LIST"; then
    echo "release archive is missing required Kilo path: $required" >&2
    exit 1
  fi
done

cat > "$DIST/release-notes.md" <<EOF
NudgePal Planner v$VERSION

Download the ZIP and extract it into a private folder.

With the current Kilo Code extension or CLI, open the extracted nudgepal-planner folder, reload Kilo if needed, select the nudgepal-planner agent, and ask:

Set up NudgePal Planner for me.

With another agentic tool, open the folder and ask:

Read AGENTS.md and set up NudgePal Planner for me.

Personal planning data belongs in private/ inside the extracted package. The checksum is available in SHA256SUMS.txt.
EOF

echo "built $ZIP"
echo "wrote $DIST/SHA256SUMS.txt"
