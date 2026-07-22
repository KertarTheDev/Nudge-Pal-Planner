#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 1 ]; then
  echo "usage: $0 path/to/nudgepal-planner-vVERSION.zip" >&2
  exit 1
fi

ZIP="$1"
if [ ! -f "$ZIP" ]; then
  echo "release archive not found: $ZIP" >&2
  exit 1
fi

for command_name in kilo unzip; do
  if ! command -v "$command_name" >/dev/null 2>&1; then
    echo "$command_name is required for Kilo release verification" >&2
    exit 1
  fi
done

VERIFY_DIR="$(mktemp -d)"
trap 'rm -rf "$VERIFY_DIR"' EXIT
unzip -q "$ZIP" -d "$VERIFY_DIR"

PACKAGE="$VERIFY_DIR/nudgepal-planner"
if [ ! -d "$PACKAGE" ]; then
  echo "release archive is missing the nudgepal-planner root directory" >&2
  exit 1
fi

AGENT_LIST="$VERIFY_DIR/kilo-agent-list.txt"
(cd "$PACKAGE" && kilo agent list) >"$AGENT_LIST"
if ! grep -Fq 'nudgepal-planner (primary)' "$AGENT_LIST"; then
  echo "Kilo did not discover nudgepal-planner as a primary agent" >&2
  cat "$AGENT_LIST" >&2
  exit 1
fi

NUDGEPAL_AGENT="$VERIFY_DIR/nudgepal-agent.txt"
awk '
  /^nudgepal-planner \(primary\)$/ { capture = 1; print; next }
  capture && /^[^[:space:]].* \((primary|subagent|all)\)$/ { exit }
  capture { print }
' "$AGENT_LIST" >"$NUDGEPAL_AGENT"

if ! grep -Fq '"permission": "question"' "$NUDGEPAL_AGENT" || \
  ! grep -Fq '"permission": "task"' "$NUDGEPAL_AGENT" || \
  ! grep -Fq '"permission": "skill"' "$NUDGEPAL_AGENT"; then
  echo "Kilo did not parse the NudgePal context-isolation permissions" >&2
  exit 1
fi

for skill_name in \
  add-item \
  first-setup \
  generate-timetable \
  handle-feedback \
  mark-done \
  private-git-safety; do
  if ! grep -Fq "\"pattern\": \"$skill_name\"" "$NUDGEPAL_AGENT"; then
    echo "Kilo did not parse the agent's skill allow for: $skill_name" >&2
    exit 1
  fi
  if ! grep -Fq "/.kilo/skills/$skill_name/*" "$AGENT_LIST"; then
    echo "Kilo did not discover $skill_name from the release's .kilo/skills mirror" >&2
    exit 1
  fi
done

echo "Kilo release verification passed"
