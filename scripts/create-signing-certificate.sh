#!/usr/bin/env bash
# Creates the self-signed certificate that gives every release the same identity.
# See docs/signing.md. Runs without questions and never prints the key or the password.
set -euo pipefail

NAME="Better Screenshoot Self-Signed"
DAYS=7300 # 20 years
OUT="$HOME/.better-screenshoot-signing"
# The system LibreSSL writes a .p12 that `security import` can read; OpenSSL 3 does not by default.
OPENSSL=/usr/bin/openssl

usage() {
  cat <<EOF
Usage: ./scripts/create-signing-certificate.sh [--out <dir>]

Creates certificate.p12 and password.txt in <dir> (default: $OUT).
<dir> must be outside any git repository. Existing files are never replaced.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --out) OUT="${2:?--out needs a directory}"; shift 2 ;;
    -h | --help) usage; exit 0 ;;
    *) echo "Unknown argument: $1" >&2; usage >&2; exit 1 ;;
  esac
done

umask 077
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd -P)"
if git -C "$OUT" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  echo "$OUT is inside a git repository. Keep the private key out of it." >&2
  exit 1
fi
for file in certificate.p12 password.txt; do
  if [[ -e "$OUT/$file" ]]; then
    echo "$OUT/$file already exists." >&2
    echo "A new certificate is a new identity: every user would lose the permission again." >&2
    exit 1
  fi
done

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

cat >"$WORK/cert.cnf" <<EOF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $NAME
[ext]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,codeSigning
EOF

"$OPENSSL" req -x509 -newkey rsa:2048 -nodes -sha256 -days "$DAYS" -config "$WORK/cert.cnf" \
  -keyout "$WORK/key.pem" -out "$WORK/cert.pem" 2>/dev/null
P12_PASSWORD="$("$OPENSSL" rand -hex 24)"
export P12_PASSWORD
"$OPENSSL" pkcs12 -export -inkey "$WORK/key.pem" -in "$WORK/cert.pem" -name "$NAME" \
  -out "$WORK/certificate.p12" -passout env:P12_PASSWORD
printf '%s' "$P12_PASSWORD" >"$WORK/password.txt"
SHA1="$("$OPENSSL" x509 -in "$WORK/cert.pem" -noout -fingerprint -sha1 | sed 's/.*=//; s/://g' | tr 'A-F' 'a-f')"
mv "$WORK/certificate.p12" "$WORK/password.txt" "$OUT/"

cat <<EOF
Certificate created (valid for $((DAYS / 365)) years).
  SHA-1:    $SHA1
  Files:    $OUT/certificate.p12
            $OUT/password.txt

1. Back up both files now in a password manager, as attachments of one entry.
   GitHub never shows a secret again, so that copy is the only way back. Without it the
   next release needs a new certificate, and every user loses the permission once more.

2. Store them for the release workflow:
   base64 < "$OUT/certificate.p12" | gh secret set MACOS_CERTIFICATE
   gh secret set MACOS_CERTIFICATE_PASSWORD < "$OUT/password.txt"
   gh variable set MACOS_CERTIFICATE_SHA1 --body $SHA1

3. Once the backup is checked, delete $OUT.
EOF
