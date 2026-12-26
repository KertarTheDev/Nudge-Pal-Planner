#!/bin/bash
# Only local commands in a disposable sibling of the specified directory.
set -euo pipefail
umask 077
bin=${1:-./nudgepal}
root=$(mktemp -d "${2:-.}/.nudgepal-bench.XXXXXXXX")
trap 'rm -rf "$root"' EXIT
repo="$root/private"
export XDG_STATE_HOME="$(cd "$root" && pwd)/state"
"$bin" init "$repo" /help >/dev/null
printf 'Host architecture %s. Measuring ten local commits.\n' "$(uname -m)"
time for i in {1..10}; do
  "$bin" open "$repo" /add T "Fictional item $i | estimate_min=20" >/dev/null
done
test "$(git -C "$repo" rev-list --count HEAD)" = 11
echo 'Measuring a week of scheduling, a decision and schedule history.'
time "$bin" open "$repo" /plan week >/dev/null
test "$(git -C "$repo" rev-list --count HEAD)" = 12
test -z "$(git -C "$repo" status --porcelain)"
git -C "$repo" cat-file -e refs/heads/nudgepal-plans:week.md
git -C "$repo" cat-file -e refs/heads/nudgepal-plans:month.md
echo 'Private Git baseline verified.'
