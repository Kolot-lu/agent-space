#!/bin/sh
# Checks that latest.json.sig is the signature the installed app accepts for latest.json.
#
# nsh signs not the file but "nsh-updater-manifest\0" followed by the file (Ed25519, base64 in
# the .sig), and `updater.publicKey` of nsh.json is the raw 32-byte key in base64. So a plain
# `openssl pkeyutl -verify` over latest.json fails for a good signature.
#
# Usage: verify-app-manifest.sh <latest.json> <latest.json.sig> <public key | nsh.json>
set -eu

if [ "$#" -ne 3 ]; then
  echo "usage: $0 <latest.json> <latest.json.sig> <public key | nsh.json>" >&2
  exit 2
fi
manifest=$1
signature=$2
key=$3
if [ -f "$key" ]; then
  key=$(jq -er '.updater.publicKey' "$key")
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The raw key in front of the fixed header of an Ed25519 SubjectPublicKeyInfo.
printf '%s' "$key" | base64 -d > "$work/raw.pub" 2> /dev/null || true
if [ "$(wc -c < "$work/raw.pub")" -ne 32 ]; then
  echo "::error::the app's publicKey is not 32 bytes of base64" >&2
  exit 1
fi
{ printf '\060\052\060\005\006\003\053\145\160\003\041\000'; cat "$work/raw.pub"; } > "$work/key.der"

tr -d '\n\r ' < "$signature" | base64 -d > "$work/sig" 2> /dev/null || true
if [ "$(wc -c < "$work/sig")" -ne 64 ]; then
  echo "::error::$signature is not a base64 Ed25519 signature" >&2
  exit 1
fi
{ printf 'nsh-updater-manifest\000'; cat "$manifest"; } > "$work/message"

if openssl pkeyutl -verify -rawin -pubin -keyform DER -inkey "$work/key.der" \
  -in "$work/message" -sigfile "$work/sig" > /dev/null; then
  echo "latest.json.sig matches the app's publicKey"
else
  echo "::error::latest.json.sig does not verify with updater.publicKey of nsh.json: KAS_APP_UPDATE_KEY is not the key the app trusts, or the manifest changed after signing" >&2
  exit 1
fi
