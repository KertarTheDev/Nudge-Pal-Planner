#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
rg --files >/dev/null
rg -n 'agents.md|private/' . >/dev/null
test -f package/AGENTS.md
test ! -e private
test ! -e package/private
test -z "$(find package \( -type l -o -name .git -o -name private -o -name agents.md \) -print -quit)"
test ! -e agents.md
grep -qx '/private/' package/.gitignore
grep -qx '/private/' .gitignore
grep -qx '/package/private/' .gitignore
if grep -RI -n '[^ -~]' README.md AGENTS.md docs package .github; then exit 1; fi
if rg --hidden -n -- '-----BEGIN .*PRIVATE KEY-----|/(home|Users)/[A-Za-z0-9._-]+' package; then exit 1; fi
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --locked
python3 support/model-smoke.py target/debug/nudgepal
