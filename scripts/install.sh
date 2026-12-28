#!/bin/sh
# Installs the `kas` binary from a GitHub release into ~/.local/bin.
#
#   curl -fsSL <url-of-this-script> -o install.sh && sh install.sh
#
# Environment:
#   KAS_VERSION           release to install, e.g. 1.2.3 (default: latest)
#   KAS_INSTALL_DIR       target folder (default: $HOME/.local/bin)
#   KAS_INSTALL_BASE_URL  folder (https:// or file://) that holds SHA256SUMS and the archive;
#                         replaces the GitHub release URL (used by tests)
#   KAS_INSTALL_OS / KAS_INSTALL_ARCH   override `uname -s` / `uname -m` (used by tests)
#   KAS_INSTALL_LIBC      override `getconf GNU_LIBC_VERSION` (used by tests)
set -eu

REPO_URL="https://github.com/Kolot-lu/agent-space/releases"

say() { printf '%s\n' "$*"; }
fail() { printf 'error: %s\n' "$*" >&2; exit 1; }

os="${KAS_INSTALL_OS:-$(uname -s)}"
arch="${KAS_INSTALL_ARCH:-$(uname -m)}"
case "$os/$arch" in
  Linux/x86_64) target="x86_64-unknown-linux-gnu" ;;
  Linux/aarch64 | Linux/arm64) target="aarch64-unknown-linux-gnu" ;;
  Darwin/arm64) target="aarch64-apple-darwin" ;;
  Darwin/x86_64) target="x86_64-apple-darwin" ;;
  *) fail "unsupported system $os/$arch (supported: Linux x86_64/arm64, macOS x86_64/arm64)" ;;
esac

# The Linux binary needs glibc 2.34 or newer; stop before an older system replaces anything.
if [ "$os" = Linux ]; then
  libc="${KAS_INSTALL_LIBC:-$(getconf GNU_LIBC_VERSION 2>/dev/null || true)}"
  if [ -z "$libc" ] && ldd --version 2>&1 | grep -qi musl; then libc=musl; fi
  case "$libc" in
    musl | "glibc 2."[0-9] | "glibc 2."[12][0-9] | "glibc 2."3[0-3])
      fail "kas needs Linux with glibc 2.34 or newer (Ubuntu 22.04, Debian 12, RHEL 9 or later), this system has $libc; nothing was installed" ;;
  esac
fi

if [ -n "${KAS_INSTALL_BASE_URL:-}" ]; then
  base="$KAS_INSTALL_BASE_URL"
elif [ -n "${KAS_VERSION:-}" ]; then
  base="$REPO_URL/download/v${KAS_VERSION#v}"
else
  base="$REPO_URL/latest/download"
fi

if command -v curl >/dev/null 2>&1; then
  download() { curl -fsSL "$1" -o "$2"; }
elif command -v wget >/dev/null 2>&1; then
  download() { wget -qO "$2" "$1"; }
else
  fail "curl or wget is required"
fi

if command -v sha256sum >/dev/null 2>&1; then
  sha256() { sha256sum "$1" | cut -d ' ' -f 1; }
elif command -v shasum >/dev/null 2>&1; then
  sha256() { shasum -a 256 "$1" | cut -d ' ' -f 1; }
else
  fail "sha256sum or shasum is required to verify the download"
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT INT TERM

say "Downloading checksums ($target)..."
download "$base/SHA256SUMS" "$work/SHA256SUMS" || fail "could not download $base/SHA256SUMS"

# Lines look like "<sha256>  kas-<version>-<target>.tar.gz"; the version starts with a digit (so
# "kas-app-..." never matches) and may be pinned.
if [ -n "${KAS_VERSION:-}" ]; then pattern="kas-${KAS_VERSION#v}-"; else pattern="kas-"; fi
line="$(awk -v target="$target" -v prefix="$pattern" '
  { name = $2; sub(/^\*/, "", name) }
  index(name, prefix) == 1 && name ~ /^kas-[0-9]/ && name ~ ("-" target "\\.tar\\.gz$") { print $1 " " name; exit }
' "$work/SHA256SUMS")"
[ -n "$line" ] || fail "no release archive for $target in SHA256SUMS"
expected="${line%% *}"
archive="${line#* }"

say "Downloading $archive..."
download "$base/$archive" "$work/$archive" || fail "could not download $base/$archive"
actual="$(sha256 "$work/$archive")"
if [ "$actual" != "$expected" ]; then
  fail "checksum mismatch for $archive (expected $expected, got $actual); nothing was installed"
fi

mkdir "$work/unpack"
tar -xzf "$work/$archive" -C "$work/unpack" || fail "could not unpack $archive"
[ -f "$work/unpack/kas" ] || fail "$archive does not contain a kas binary"

dest="${KAS_INSTALL_DIR:-$HOME/.local/bin}"
mkdir -p "$dest"
cp "$work/unpack/kas" "$dest/kas.new"
chmod 755 "$dest/kas.new"
mv -f "$dest/kas.new" "$dest/kas"
say "Installed $dest/kas"

case ":$PATH:" in
  *":$dest:"*) ;;
  *) say "Add it to your PATH:  export PATH=\"$dest:\$PATH\"" ;;
esac

say ""
say "Next: run \`kas service install --iroh\`, then \`kas pair\` to connect your laptop."
