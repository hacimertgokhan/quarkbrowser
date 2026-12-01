#!/bin/sh
# Quark Browser installer — downloads the latest prebuilt `quark` binary.
#
#   curl -fsSL https://raw.githubusercontent.com/hacimertgokhan/quarkbrowser/main/install.sh | sh
#
# Env:
#   QUARK_INSTALL_DIR   where to install (default: $HOME/.local/bin)
#   QUARK_VERSION       a specific tag (default: latest)
set -eu

REPO="hacimertgokhan/quarkbrowser"
INSTALL_DIR="${QUARK_INSTALL_DIR:-$HOME/.local/bin}"

os="$(uname -s)"
arch="$(uname -m)"

case "$os" in
  Linux)  os_part="unknown-linux-gnu" ; ext="tar.gz" ;;
  Darwin) os_part="apple-darwin"      ; ext="tar.gz" ;;
  *) echo "Unsupported OS: $os. On Windows, download the .zip from the releases page." >&2; exit 1 ;;
esac

case "$arch" in
  x86_64|amd64)   arch_part="x86_64" ;;
  arm64|aarch64)  arch_part="aarch64" ;;
  *) echo "Unsupported architecture: $arch" >&2; exit 1 ;;
esac

asset="quark-${arch_part}-${os_part}.${ext}"
if [ "${QUARK_VERSION:-}" = "" ]; then
  url="https://github.com/${REPO}/releases/latest/download/${asset}"
else
  url="https://github.com/${REPO}/releases/download/${QUARK_VERSION}/${asset}"
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

echo "Downloading ${asset} ..."
if ! curl -fsSL "$url" -o "$tmp/quark.${ext}"; then
  echo "Download failed: $url" >&2
  echo "The prebuilt binary for your platform may not be published yet — build from source:" >&2
  echo "  cargo install --git https://github.com/${REPO} quark-cli" >&2
  exit 1
fi

# --- Verify the SHA-256 checksum published with the release (secure install) ---
if curl -fsSL "${url}.sha256" -o "$tmp/quark.sha256" 2>/dev/null; then
  expected="$(awk '{print $1}' "$tmp/quark.sha256")"
  if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "$tmp/quark.${ext}" | awk '{print $1}')"
  elif command -v shasum >/dev/null 2>&1; then
    actual="$(shasum -a 256 "$tmp/quark.${ext}" | awk '{print $1}')"
  else
    actual=""
  fi
  if [ -n "$actual" ]; then
    if [ "$expected" = "$actual" ]; then
      short="$(printf '%s' "$actual" | cut -c1-16)"
      echo "Checksum verified: sha256 ${short}… ok"
    else
      echo "CHECKSUM MISMATCH — refusing to install." >&2
      echo "  expected $expected" >&2
      echo "  actual   $actual" >&2
      exit 1
    fi
  else
    echo "Note: no sha256 tool found; skipping checksum verification." >&2
  fi
else
  echo "Note: no published checksum for this asset; skipping verification." >&2
fi

tar xzf "$tmp/quark.${ext}" -C "$tmp"
mkdir -p "$INSTALL_DIR"
install -m 0755 "$tmp/quark" "$INSTALL_DIR/quark"

echo "Installed quark -> $INSTALL_DIR/quark"
"$INSTALL_DIR/quark" --version || true

case ":$PATH:" in
  *":$INSTALL_DIR:"*) ;;
  *) echo "Add it to your PATH:  export PATH=\"$INSTALL_DIR:\$PATH\"" ;;
esac

# --- Register Quark as a desktop application (so it opens like an app) ---
if [ "$os" = "Linux" ] && [ -z "${QUARK_NO_DESKTOP:-}" ]; then
  "$INSTALL_DIR/quark" install >/dev/null 2>&1 \
    && echo "Registered Quark in your applications menu (run 'quark uninstall' to remove)." \
    || true
fi

echo
echo "Done. Open it with:  quark        (or launch 'Quark Browser' from your apps)"
