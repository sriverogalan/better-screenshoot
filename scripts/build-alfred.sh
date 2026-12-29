#!/usr/bin/env bash
# Packs the Alfred workflow. Its icons are the ones of the Raycast extension.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ASSETS="$ROOT/packages/better-screenshoot/assets"
OUTPUT="$ROOT/packages/alfred/dist/better-screenshoot.alfredworkflow"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

cp -R "$ROOT/packages/alfred/workflow/." "$WORK"
cp "$ROOT/packages/alfred/LICENSE" "$WORK"
cp "$ASSETS/extension-icon.png" "$WORK/icon.png"
mkdir "$WORK/icons"
cp "$ASSETS"/capture-*.png "$ASSETS"/open-*.png "$WORK/icons"

mkdir -p "$(dirname "$OUTPUT")"
rm -f "$OUTPUT"
(cd "$WORK" && zip -qrX "$OUTPUT" . -x '*.DS_Store')
echo "$OUTPUT"
