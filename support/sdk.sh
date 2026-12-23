#!/bin/bash
set -euo pipefail
mkdir -p .sdk
cd .sdk
curl -fsSL https://github.com/KertarTheDev/RustE/releases/download/v0.1.1/ruste-v0.1.1-sdk.tar.gz -o sdk.tar.gz
echo 'c659ff198d5ad9043371092798d8f11aaa11c7449c96b392305359fd8269c867  sdk.tar.gz' | sha256sum -c -
tar xzf sdk.tar.gz --strip-components=1
git apply ../support/ruste-usage.patch
git apply ../support/ruste-connect.patch
