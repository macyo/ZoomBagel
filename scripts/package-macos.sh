#!/usr/bin/env bash
# Build ZoomBagel .app + .dmg with cargo-packager.
# Output is not Developer ID signed or notarized; macOS may display a security warning.
# Requires: rustup, cargo-packager 0.11.8
set -euo pipefail
cd "$(dirname "$0")/.."

if ! command -v cargo-packager >/dev/null 2>&1 && ! cargo packager --help >/dev/null 2>&1; then
  echo "Install cargo-packager first: cargo install cargo-packager --version 0.11.8 --locked" >&2
  exit 1
fi

mkdir -p dist
cargo packager --release --formats app,dmg
echo "Artifacts under ./dist — not Developer ID signed or notarized. See docs/SIGNING.md."
