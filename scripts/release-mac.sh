#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REPO="${GITHUB_REPO:-sriverogalan/better-screenshoot}"
# The updater key the app trusts (see docs/signing.md). Never the old copy in .tauri/.
KEY_PATH="${TAURI_SIGNING_PRIVATE_KEY_PATH:-$HOME/.tauri/better-screenshoot.key}"
KEY_PASSWORD_FILE="$HOME/.better-screenshoot-signing/updater/password.txt"
STAGING="$ROOT/.release-staging"
ALL_ARCH=false
DRAFT=true
TAG=""

usage() {
  cat <<'EOF'
Build and publish a macOS release locally (signed updater artifacts + .dmg).

Usage:
  ./scripts/release-mac.sh <tag> [options]

Arguments:
  tag                 Git tag, e.g. v0.2.1 (must match tauri.conf.json version)

Options:
  --all-arch          Build Apple Silicon and Intel (default: native arch only)
  --publish           Publish the GitHub release immediately (default: draft)
  -h, --help          Show this help

Examples:
  ./scripts/release-mac.sh v0.2.1
  ./scripts/release-mac.sh v0.2.1 --all-arch --publish

Requires: git checkout on main, pnpm, gh, rustup targets, and the updater key at
~/.tauri/better-screenshoot.key (or TAURI_SIGNING_PRIVATE_KEY_PATH). The script stops if
that key is not the one in tauri.conf.json. The key password comes from
TAURI_SIGNING_PRIVATE_KEY_PASSWORD, or else ~/.better-screenshoot-signing/updater/password.txt.
What changed goes in docs/release-notes/<version>.md.

Signs with the project's certificate when MACOS_CERTIFICATE and MACOS_CERTIFICATE_PASSWORD
are set, and ad-hoc otherwise (see docs/signing.md).
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --all-arch)
      ALL_ARCH=true
      shift
      ;;
    --publish)
      DRAFT=false
      shift
      ;;
    -h | --help)
      usage
      exit 0
      ;;
    -*)
      echo "Unknown option: $1" >&2
      usage >&2
      exit 1
      ;;
    *)
      if [[ -n "$TAG" ]]; then
        echo "Unexpected argument: $1" >&2
        exit 1
      fi
      TAG="$1"
      shift
      ;;
  esac
done

if [[ -z "$TAG" ]]; then
  echo "Missing release tag." >&2
  usage >&2
  exit 1
fi

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "macOS releases must be built on a Mac." >&2
  exit 1
fi

if ! command -v gh >/dev/null 2>&1; then
  echo "Install GitHub CLI: https://cli.github.com/" >&2
  exit 1
fi

if ! gh auth status >/dev/null 2>&1; then
  echo "Run: gh auth login" >&2
  exit 1
fi

EXPECTED_KEY_ID="$(node "$ROOT/scripts/updater-key.mjs" expected "$ROOT/apps/desktop/src-tauri/tauri.conf.json")"

if [[ ! -f "$KEY_PATH" ]]; then
  echo "Updater key not found: $KEY_PATH" >&2
  echo "Use the key with ID $EXPECTED_KEY_ID, the one in tauri.conf.json (see docs/signing.md)." >&2
  echo "Do not generate a new key: installed apps would refuse every update signed with it." >&2
  exit 1
fi
KEY_PATH="$(cd "$(dirname "$KEY_PATH")" && pwd)/$(basename "$KEY_PATH")"

if ! git -C "$ROOT" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  echo "Not a git repository." >&2
  exit 1
fi

BRANCH="$(git -C "$ROOT" rev-parse --abbrev-ref HEAD)"
if [[ "$BRANCH" != "main" ]]; then
  echo "Releases must be cut from main (current branch: $BRANCH)." >&2
  echo "Run: git checkout main && git pull origin main" >&2
  exit 1
fi

VERSION="${TAG#v}"
CONF_VERSION="$(node -pe "JSON.parse(require('fs').readFileSync('$ROOT/apps/desktop/src-tauri/tauri.conf.json','utf8')).version")"

if [[ "$CONF_VERSION" != "$VERSION" ]]; then
  echo "Version mismatch: tag $TAG but tauri.conf.json is $CONF_VERSION" >&2
  echo "Sync version in Cargo.toml, package.json files, and tauri.conf.json first." >&2
  exit 1
fi

if [[ "$ALL_ARCH" == true ]]; then
  TARGETS=(aarch64-apple-darwin x86_64-apple-darwin)
  rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null 2>&1 || true
else
  case "$(uname -m)" in
    arm64) TARGETS=(aarch64-apple-darwin) ;;
    x86_64) TARGETS=(x86_64-apple-darwin) ;;
    *)
      echo "Unsupported architecture: $(uname -m)" >&2
      exit 1
      ;;
  esac
fi

if [[ -z "${TAURI_SIGNING_PRIVATE_KEY_PASSWORD+set}" && -f "$KEY_PASSWORD_FILE" ]]; then
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(cat "$KEY_PASSWORD_FILE")"
  export TAURI_SIGNING_PRIVATE_KEY_PASSWORD
fi

# Stops with the reason when docs/release-notes/$VERSION.md is missing or still a draft.
if ! node "$ROOT/scripts/release-notes.mjs" changes "$VERSION" >/dev/null; then
  exit 1
fi

cd "$ROOT"
pnpm install

# Sign a small file and compare the key ID in the signature with tauri.conf.json, so a
# wrong key stops here and not in every installed app. The key itself is never printed.
KEY_CHECK_DIR="$(mktemp -d)"
echo "Better Screenshoot updater key check" > "$KEY_CHECK_DIR/check"
if ! (env -u TAURI_SIGNING_PRIVATE_KEY pnpm --silent --filter @better-screenshoot/desktop \
  tauri signer sign -f "$KEY_PATH" "$KEY_CHECK_DIR/check" >/dev/null); then
  rm -rf "$KEY_CHECK_DIR"
  echo "Could not sign with $KEY_PATH (the reason is above). If it says the password is wrong, check TAURI_SIGNING_PRIVATE_KEY_PASSWORD." >&2
  exit 1
fi
if ! node "$ROOT/scripts/updater-key.mjs" check "$ROOT/apps/desktop/src-tauri/tauri.conf.json" \
  "$KEY_CHECK_DIR/check.sig" "$KEY_PATH"; then
  rm -rf "$KEY_CHECK_DIR"
  exit 1
fi
rm -rf "$KEY_CHECK_DIR"

export CARGO_TARGET_DIR="$ROOT/apps/desktop/src-tauri/target"
export TAURI_SIGNING_PRIVATE_KEY="$(cat "$KEY_PATH")"
export CI=true

SIGNING="$ROOT/scripts/macos-signing.sh"
SIGNING_SHA1=""
if [[ -n "${MACOS_CERTIFICATE:-}${MACOS_CERTIFICATE_PASSWORD:-}${MACOS_CERTIFICATE_SHA1:-}" ]]; then
  SIGNING_DIR="$(mktemp -d)"
  SIGNING_KEYCHAIN="$SIGNING_DIR/signing.keychain-db"
  trap '"$SIGNING" remove "$SIGNING_KEYCHAIN" >/dev/null 2>&1 || true; rm -rf "$SIGNING_DIR"' EXIT
  SIGNING_SHA1="$("$SIGNING" import "$SIGNING_KEYCHAIN")"
  export APPLE_SIGNING_IDENTITY="$SIGNING_SHA1"
  # The build does not need them any more.
  unset MACOS_CERTIFICATE MACOS_CERTIFICATE_PASSWORD
  echo "Signing with certificate $SIGNING_SHA1"
else
  cat >&2 <<'WARNING'

  ############################################################################
  #  WARNING: no signing certificate. This release will be signed ad-hoc and  #
  #  every user will lose the Screen Recording permission when they update.   #
  #  Set MACOS_CERTIFICATE and MACOS_CERTIFICATE_PASSWORD: docs/signing.md    #
  ############################################################################

WARNING
fi

rm -rf "$STAGING"
mkdir -p "$STAGING"

echo "Building Better Screenshoot $TAG for: ${TARGETS[*]}"

LATEST_ARGS=()
SHA256_ARM64=""
SHA256_X64=""

for target in "${TARGETS[@]}"; do
  echo "→ tauri build --target $target"
  pnpm --filter @better-screenshoot/desktop tauri build --target "$target"

  bundle_root="$ROOT/apps/desktop/src-tauri/target/$target/release/bundle"
  tarball="$(find "$bundle_root/macos" -maxdepth 1 -name '*.tar.gz' ! -name '*.sig' | head -n 1)"
  sig_file="${tarball}.sig"
  dmg_file="$(find "$bundle_root/dmg" -maxdepth 1 -name '*.dmg' | head -n 1)"

  if [[ -z "$tarball" || ! -f "$sig_file" || -z "$dmg_file" ]]; then
    echo "Missing updater or dmg artifacts for $target" >&2
    exit 1
  fi

  if [[ -n "$SIGNING_SHA1" ]]; then
    "$SIGNING" verify "$SIGNING_SHA1" "$tarball" "$dmg_file"
  fi

  case "$target" in
    aarch64-apple-darwin)
      platform="darwin-aarch64"
      suffix="aarch64"
      ;;
    x86_64-apple-darwin)
      platform="darwin-x86_64"
      suffix="x64"
      ;;
    *)
      echo "Unknown target: $target" >&2
      exit 1
      ;;
  esac

  staged_tarball="$STAGING/Better-Screenshoot_${VERSION}_${suffix}.app.tar.gz"
  staged_sig="$STAGING/Better-Screenshoot_${VERSION}_${suffix}.app.tar.gz.sig"
  staged_dmg="$STAGING/Better-Screenshoot_${VERSION}_${suffix}.dmg"

  cp "$tarball" "$staged_tarball"
  cp "$sig_file" "$staged_sig"
  cp "$dmg_file" "$staged_dmg"

  _sha256="$(shasum -a 256 "$staged_dmg" | awk '{print $1}')"
  case "$target" in
    aarch64-apple-darwin) SHA256_ARM64="$_sha256" ;;
    x86_64-apple-darwin)  SHA256_X64="$_sha256" ;;
  esac

  tarball_name="$(basename "$staged_tarball")"
  LATEST_ARGS+=("$platform" "$staged_sig" "https://github.com/$REPO/releases/download/$TAG/$tarball_name")
done

echo ""
echo "━━━ Cask bump — homebrew-better-screenshoot/Casks/better-screenshoot.rb ━━━"
echo "  version \"$VERSION\""
[[ -n "$SHA256_ARM64" ]] && echo "  on_arm   → sha256 \"$SHA256_ARM64\"" || echo "  WARNING: SHA256 not computed for arm64 (arch not built)"
[[ -n "$SHA256_X64"   ]] && echo "  on_intel → sha256 \"$SHA256_X64\""   || echo "  WARNING: SHA256 not computed for x86_64 (arch not built)"
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"

PUB_DATE="$(date -u +"%Y-%m-%dT%H:%M:%SZ")"
LATEST_JSON="$STAGING/latest.json"
node "$ROOT/scripts/generate-latest-json.mjs" "$LATEST_JSON" "$VERSION" "$PUB_DATE" "${LATEST_ARGS[@]}"
node "$ROOT/scripts/release-notes.mjs" set-latest "$LATEST_JSON" "$VERSION"

RELEASE_ARGS=(release create "$TAG" --repo "$REPO" --title "Better Screenshoot $TAG")
if [[ "$DRAFT" == true ]]; then
  RELEASE_ARGS+=(--draft)
fi

RELEASE_NOTES_FILE="$(mktemp)"
node "$ROOT/scripts/release-notes.mjs" body "$VERSION" > "$RELEASE_NOTES_FILE"
RELEASE_ARGS+=(--notes-file "$RELEASE_NOTES_FILE")

if gh release view "$TAG" --repo "$REPO" >/dev/null 2>&1; then
  echo "Release $TAG already exists — uploading assets"
  gh release upload "$TAG" --repo "$REPO" --clobber "$STAGING"/*
else
  gh "${RELEASE_ARGS[@]}" "$STAGING"/*
fi

echo ""
echo "Done. Release: https://github.com/$REPO/releases/tag/$TAG"
if [[ "$DRAFT" == true ]]; then
  echo "Review the draft on GitHub and publish when ready."
fi

rm -rf "$STAGING"
rm -f "$RELEASE_NOTES_FILE"
