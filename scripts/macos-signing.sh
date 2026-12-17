#!/usr/bin/env bash
# Signs releases with the project's own certificate. See docs/signing.md.
#
#   macos-signing.sh import <keychain>       Puts the certificate in a new keychain and prints its SHA-1.
#   macos-signing.sh remove <keychain>       Deletes that keychain.
#   macos-signing.sh verify <sha1> <file>... Fails unless each .app, .dmg or .tar.gz holds an
#                                            app that keeps its identity between versions.
#
# import reads MACOS_CERTIFICATE (base64 .p12), MACOS_CERTIFICATE_PASSWORD and, when set,
# MACOS_CERTIFICATE_SHA1, which must match.
#
# Tauri's own APPLE_CERTIFICATE import is not used: it only accepts certificates with Apple's
# names ("Developer ID Application:" and so on). With APPLE_SIGNING_IDENTITY alone it calls
# `codesign -s <identity>`, which looks in the keychains of the search list.
set -euo pipefail

APP_IDENTIFIER="${APP_IDENTIFIER:-com.betterscreenshoot.app}"

fail() {
  echo "error: $*" >&2
  exit 1
}

lowercase() { tr 'A-F' 'a-f'; }

# One path per line, without the quotes and indentation `security` adds.
search_list() { security list-keychains -d user | sed -e 's/^ *"//' -e 's/"$//'; }

import_certificate() {
  local keychain="$1" keychain_password work identity
  [[ -n "${MACOS_CERTIFICATE:-}" ]] || fail "MACOS_CERTIFICATE is empty"
  [[ -n "${MACOS_CERTIFICATE_PASSWORD:-}" ]] || fail "MACOS_CERTIFICATE_PASSWORD is empty"
  [[ "$keychain" == /* ]] || fail "the keychain needs an absolute path"
  [[ ! -e "$keychain" ]] || fail "$keychain already exists"

  umask 077
  work="$(mktemp -d)"
  # shellcheck disable=SC2064 # the paths are fixed now
  trap "rm -rf '$work'; security delete-keychain '$keychain' >/dev/null 2>&1 || true" EXIT
  printf '%s' "$MACOS_CERTIFICATE" | base64 --decode >"$work/certificate.p12" ||
    fail "MACOS_CERTIFICATE is not valid base64"

  keychain_password="$(/usr/bin/openssl rand -hex 24)"
  security create-keychain -p "$keychain_password" "$keychain"
  security set-keychain-settings "$keychain" # no automatic lock during a long build
  security unlock-keychain -p "$keychain_password" "$keychain"
  security import "$work/certificate.p12" -k "$keychain" -P "$MACOS_CERTIFICATE_PASSWORD" \
    -T /usr/bin/codesign >/dev/null || fail "the certificate or its password is wrong"
  security set-key-partition-list -S apple-tool:,apple:,codesign: -s \
    -k "$keychain_password" "$keychain" >/dev/null

  # Without -v: macOS does not trust a self-signed certificate, and signing does not need it to.
  identity="$(security find-identity -p codesigning "$keychain" |
    awk '$2 ~ /^[0-9A-F]+$/ && length($2) == 40 { print $2; exit }' | lowercase)"
  [[ -n "$identity" ]] || fail "the certificate cannot sign code"
  if [[ -n "${MACOS_CERTIFICATE_SHA1:-}" &&
    "$(printf '%s' "$MACOS_CERTIFICATE_SHA1" | lowercase)" != "$identity" ]]; then
    fail "the certificate is $identity, not the expected $MACOS_CERTIFICATE_SHA1. A different certificate makes every user lose the Screen Recording permission"
  fi

  local keychains=()
  while IFS= read -r path; do
    [[ -n "$path" ]] && keychains+=("$path")
  done < <(search_list)
  security list-keychains -d user -s ${keychains[@]+"${keychains[@]}"} "$keychain"

  trap - EXIT
  rm -rf "$work"
  echo "$identity"
}

verify_app() {
  local app="$1" sha1="$2" label="$3" requirement
  [[ -d "$app" ]] || fail "$label: no app found"
  requirement="$(codesign -d -r- "$app" 2>/dev/null)" || fail "$label: not signed"
  echo "$label: $requirement"
  [[ "$requirement" != *cdhash* ]] ||
    fail "$label: ad-hoc signature, so macOS would see every version as a new app"
  codesign --verify --deep --strict \
    -R="identifier \"$APP_IDENTIFIER\" and certificate leaf = H\"$sha1\"" "$app" ||
    fail "$label: not signed with certificate $sha1"
}

verify_file() {
  local file="$1" sha1="$2" label work result=0
  label="$(basename "$file")"
  [[ -e "$file" ]] || fail "$file does not exist"
  case "$file" in
    *.app) verify_app "$file" "$sha1" "$label" ;;
    *.dmg)
      work="$(mktemp -d)"
      hdiutil attach -quiet -readonly -nobrowse -noautoopen -mountpoint "$work" "$file" ||
        fail "$label: could not be opened"
      (verify_app "$(find "$work" -maxdepth 1 -name '*.app' -print -quit)" "$sha1" "$label") || result=$?
      hdiutil detach -quiet "$work" || hdiutil detach -quiet -force "$work"
      rmdir "$work"
      return "$result"
      ;;
    *.tar.gz)
      work="$(mktemp -d)"
      tar -xzf "$file" -C "$work" || fail "$label: could not be opened"
      (verify_app "$(find "$work" -maxdepth 1 -name '*.app' -print -quit)" "$sha1" "$label") || result=$?
      rm -rf "$work"
      return "$result"
      ;;
    *) fail "$label: expected a .app, .dmg or .tar.gz" ;;
  esac
}

command="${1:-}"
[[ $# -gt 0 ]] && shift
case "$command" in
  import) import_certificate "${1:?keychain path}" ;;
  # Also takes it off the search list.
  remove) security delete-keychain "${1:?keychain path}" ;;
  verify)
    sha1="$(printf '%s' "${1:?certificate SHA-1}" | lowercase)"
    shift
    [[ "$sha1" =~ ^[0-9a-f]{40}$ ]] || fail "not a SHA-1: $sha1"
    [[ $# -gt 0 ]] || fail "nothing to verify"
    for file in "$@"; do verify_file "$file" "$sha1"; done
    echo "All $# signed with the stable certificate."
    ;;
  *) sed -n '2,11p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 1 ;;
esac
