#!/usr/bin/env bash
# Sign the SHA-256 sum and the exact asset name, including platform and version.
set -euo pipefail
: "${COLLECTOR_SIGNING_KEY:?Set COLLECTOR_SIGNING_KEY in Actions secrets}"
umask 077
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
printf '%s\n' "$COLLECTOR_SIGNING_KEY" > "$tmp/key"
unset COLLECTOR_SIGNING_KEY
for asset in "$@"; do
    test -s "$asset"
    (cd "$(dirname "$asset")" && shasum -a 256 "$(basename "$asset")") > "$tmp/digest"
    openssl pkeyutl -sign -inkey "$tmp/key" -rawin -in "$tmp/digest" -out "$asset.sig"
    test "$(wc -c < "$asset.sig")" -eq 64
done
