#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

require_file() {
  if [ ! -f "$1" ]; then
    echo "missing required file: $1" >&2
    exit 1
  fi
}

require_dir() {
  if [ ! -d "$1" ]; then
    echo "missing required directory: $1" >&2
    exit 1
  fi
}

require_literal() {
  if ! grep -Fq -- "$2" "$1"; then
    echo "required text missing from $1: $2" >&2
    exit 1
  fi
}

if ! command -v rg >/dev/null 2>&1; then
  echo "rg is required for source verification" >&2
  exit 1
fi

echo "== file list =="
rg --files --hidden -g '!.git/**'

echo "== private/lowercase agents references =="
rg -n "agents.md|private/" . || true

if [ -n "$(find . -name agents.md -print -quit)" ]; then
  echo "lowercase agents.md is not allowed" >&2
  find . -name agents.md -print >&2
  exit 1
fi

if [ -n "$(find . -type d -name private -print -quit)" ]; then
  echo "private/ directories must not exist in source" >&2
  find . -type d -name private -print >&2
  exit 1
fi

if [ -n "$(find package -type d -name .git -print -quit)" ]; then
  echo ".git/ must not exist under package/" >&2
  find package -type d -name .git -print >&2
  exit 1
fi

if [ -n "$(find package -type l -print -quit)" ]; then
  echo "symlinks are not allowed under package/" >&2
  find package -type l -print >&2
  exit 1
fi

while IFS= read -r entry; do
  case "$entry" in
    AGENTS.md|README.md|.gitignore|.kilo|templates|examples|skills)
      ;;
    *)
      echo "unexpected package root entry: package/$entry" >&2
      exit 1
      ;;
  esac
done < <(find package -mindepth 1 -maxdepth 1 -printf '%f\n' | sort)

if [ -n "$(find package -type f ! -name '*.md' ! -path 'package/.gitignore' -print -quit)" ]; then
  echo "unexpected non-Markdown package file" >&2
  find package -type f ! -name '*.md' ! -path 'package/.gitignore' -print >&2
  exit 1
fi

if rg --hidden --no-ignore -q -- '-----BEGIN (RSA |EC |OPENSSH )?PRIVATE KEY-----' package; then
  echo "private key material is not allowed under package/" >&2
  exit 1
fi

if rg --hidden --no-ignore -q -- '/(home|Users)/[A-Za-z0-9._-]+' package; then
  echo "account-specific absolute path is not allowed under package/" >&2
  exit 1
fi

NONASCII_REPORT="$(mktemp)"
trap 'rm -f "$NONASCII_REPORT"' EXIT
if grep -R -n '[^ -~]' README.md AGENTS.md docs package .github support >"$NONASCII_REPORT"; then
  echo "non-ASCII text found in public files" >&2
  cat "$NONASCII_REPORT" >&2
  exit 1
fi

require_file README.md
require_file AGENTS.md
require_file LICENSE
require_file docs/specification.md
require_file docs/release.md
require_file docs/local-model-evaluation.md
require_file support/verify-kilo-release.sh
require_file package/AGENTS.md
require_file package/README.md
require_file package/.gitignore
require_file package/.kilo/agent/nudgepal-planner.md
require_file package/templates/data/profile.md
require_file package/templates/data/planning-rules.md
require_file package/templates/data/calendar.md
require_file package/templates/data/projects.md
require_file package/templates/data/tasks.md
require_file package/templates/data/recurring.md
require_file package/templates/data/activities.md
require_file package/templates/data/someday.md
require_file package/templates/data/quick-slots.md
require_file package/templates/data/inbox.md
require_file package/templates/data/completed.md
require_file package/templates/memory/preferences.md
require_file package/templates/memory/lessons.md
require_file package/templates/reviews/feedback-log.md
require_file package/templates/timetables/README.md
require_file package/templates/reports.md
require_file package/templates/braindump.md
require_file package/templates/add-item.md
require_file package/templates/mark-done.md
require_file package/templates/timetable-request.md
require_file package/templates/daily-plan.md
require_file package/templates/weekly-plan.md
require_file package/templates/monthly-plan.md
require_file package/templates/free-time.md
require_file package/templates/review.md
require_file package/examples/common-scenarios.md
require_file package/examples/sample-data.md
require_file package/examples/sample-day-plan.md
require_file package/skills/add-item/SKILL.md
require_file package/skills/first-setup/SKILL.md
require_file package/skills/generate-timetable/SKILL.md
require_file package/skills/handle-feedback/SKILL.md
require_file package/skills/mark-done/SKILL.md
require_file package/skills/private-git-safety/SKILL.md
require_file .github/workflows/release.yml
require_dir package/templates
require_dir package/examples
require_dir package/skills
require_dir package/.kilo/agent
require_dir .github/workflows

if [ -e package/.kilo/skills ]; then
  echo "package/.kilo/skills must be generated only in release artifacts" >&2
  exit 1
fi

KILO_AGENT_FILES="$(find package/.kilo -type f -print | sort)"
if [ "$KILO_AGENT_FILES" != 'package/.kilo/agent/nudgepal-planner.md' ]; then
  echo "unexpected file under package/.kilo" >&2
  printf '%s\n' "$KILO_AGENT_FILES" >&2
  exit 1
fi

KILO_AGENT='package/.kilo/agent/nudgepal-planner.md'
require_literal "$KILO_AGENT" 'description: Local-first personal planning'
require_literal "$KILO_AGENT" 'mode: primary'
require_literal "$KILO_AGENT" '  question: allow'
require_literal "$KILO_AGENT" '  task: deny'
require_literal "$KILO_AGENT" '    "*": deny'
require_literal "$KILO_AGENT" 'The workspace `AGENTS.md` is already loaded and is authoritative.'

if grep -Eq '^(model|temperature|top_p|steps):' "$KILO_AGENT"; then
  echo "NudgePal Kilo agent must not pin model or generation settings" >&2
  exit 1
fi

KILO_AGENT_PERMISSION_KEYS="$(sed -n '/^permission:$/,/^---$/p' "$KILO_AGENT" | sed -n 's/^  \([a-z][a-z0-9_-]*\):.*/\1/p' | sort)"
if [ "$KILO_AGENT_PERMISSION_KEYS" != $'question\nskill\ntask' ]; then
  echo "NudgePal Kilo agent must override only question, skill, and task permissions" >&2
  printf '%s\n' "$KILO_AGENT_PERMISSION_KEYS" >&2
  exit 1
fi

KILO_AGENT_BODY_WORDS="$(awk '
  /^---$/ { separators++; next }
  separators >= 2 { words += NF }
  END { print words + 0 }
' "$KILO_AGENT")"
if [ "$KILO_AGENT_BODY_WORDS" -eq 0 ] || [ "$KILO_AGENT_BODY_WORDS" -gt 200 ]; then
  echo "NudgePal Kilo agent prompt must contain 1 to 200 words" >&2
  exit 1
fi

SOURCE_SKILLS="$(find package/skills -mindepth 1 -maxdepth 1 -type d -printf '%f\n' | sort)"
KILO_AGENT_SKILL_POLICY="$(sed -n '/^  skill:$/,/^---$/p' "$KILO_AGENT" | sed -n 's/^    //p')"
if grep -Ev '^("\*": deny|[a-z0-9-]+: allow)$' <<<"$KILO_AGENT_SKILL_POLICY" >/dev/null; then
  echo "NudgePal Kilo agent skill policy may contain only wildcard deny and named allows" >&2
  printf '%s\n' "$KILO_AGENT_SKILL_POLICY" >&2
  exit 1
fi
KILO_AGENT_SKILLS="$(sed -n 's/^\([a-z0-9-]*\): allow$/\1/p' <<<"$KILO_AGENT_SKILL_POLICY" | sort)"
if [ "$SOURCE_SKILLS" != "$KILO_AGENT_SKILLS" ]; then
  echo "NudgePal Kilo agent skill allowlist does not match package skills" >&2
  diff <(printf '%s\n' "$SOURCE_SKILLS") <(printf '%s\n' "$KILO_AGENT_SKILLS") >&2 || true
  exit 1
fi

grep -qx '/private/' package/.gitignore
grep -qx '/private/' .gitignore
grep -qx '/package/private/' .gitignore

require_literal package/AGENTS.md '## Request Routing And Context Limits'
require_literal package/AGENTS.md '## Long-Term Project Workflow'
require_literal package/AGENTS.md '## Recurring Item Workflow'
require_literal package/AGENTS.md '## One-Off Must-Do And Checklist Workflow'
require_literal package/templates/data/tasks.md '- checklist:'
require_literal package/templates/data/recurring.md '- project:'
require_literal package/templates/data/recurring.md '- preferred_windows:'
require_literal package/templates/data/calendar.md '- repeat_until:'
require_literal package/templates/data/completed.md 'Item ID Or Occurrence Key'
require_literal package/templates/reviews/feedback-log.md 'F-YYYYMMDD-001'
require_literal package/examples/common-scenarios.md '## Long-Term Pet Project With Protected Time'
require_literal package/examples/common-scenarios.md '## Regular Responsibility'
require_literal package/examples/common-scenarios.md '## One-Off Travel Must-Do With Checklist'
if grep -Fq -- '- preferred_window:' package/templates/data/recurring.md; then
  echo "deprecated recurring field found: preferred_window" >&2
  exit 1
fi

echo "source verification passed"
