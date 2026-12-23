#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
version="${VERSION:-$(sed -n 's/^version="\(.*\)"/\1/p' Cargo.toml)}"
version="${version#v}"
[[ "$version" =~ ^[a-zA-Z0-9][a-zA-Z0-9.-]*$ ]]
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build --remap-path-prefix=$PWD=/source"
cargo build --release --locked
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
arch=$(uname -m)
case "$arch" in x86_64|aarch64) ;; *) echo "Use 64-bit ARM or x86 Linux"; exit 1 ;; esac
name=nudgepal-planner-v$version-linux-$arch
dest="$stage/$name"
mkdir -p "$dest/examples" dist
cp target/release/nudgepal package/README.md LICENSE RUSTE-LICENSE support/nudgepal.service support/benchmark.sh "$dest/"
if LC_ALL=C grep -aFq "$HOME/" "$dest/nudgepal"; then echo "Host path leaked into executable"; exit 1; fi
cp package/examples/*.md "$dest/examples/"
cp .sdk/dependency-sources.json "$dest/ruste-dependencies.json"
python3 support/notices.py > "$dest/NOTICES.txt"
"$dest/nudgepal" init "$stage/private" /add T Example
"$dest/nudgepal" open "$stage/private" /list | grep Example
test -z "$(find "$dest" \( -name private -o -name .git -o -type l \) -print -quit)"
tar -C "$stage" -czf "dist/$name.tar.gz" "$name"
(cd dist && sha256sum "$name.tar.gz" >SHA256SUMS.txt && sha256sum -c SHA256SUMS.txt)
