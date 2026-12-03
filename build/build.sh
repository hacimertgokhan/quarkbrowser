#!/usr/bin/env bash
# Quark Tier 0 — build a patched Chromium locally.
#
# This produces the engine-level build: the fingerprint values come from inside
# the browser (fed by a Quark profile via $QUARK_PROFILE), leaving no runtime JS
# trace. One build serves every profile.
#
# REQUIREMENTS (this is a full Chromium build — it is big):
#   • ~100 GB free disk, 16 GB+ RAM (32 GB recommended), a fast multi-core CPU
#   • Linux or macOS; hours on first build (minutes on incremental)
#   • git, python3, curl
# It will NOT build on a laptop with little disk, and it will NOT build on free
# CI runners (~14 GB disk). Run it on a real machine.
#
# Usage:
#   build/build.sh fetch     # one-time: get depot_tools + Chromium source
#   build/build.sh sync      # check out the pinned milestone
#   build/build.sh patch     # drop in the quark/ module + apply patches/*.patch
#   build/build.sh compile   # gn gen + autoninja (the long one)
#   build/build.sh package   # tar up the result
#   build/build.sh all       # fetch → sync → patch → compile → package
#
# Config (override via env):
#   QUARK_CHROMIUM_MILESTONE   the Chromium tag to build (MUST match the engine
#                              your patches target). Pick the tag matching the
#                              Chrome-for-Testing version Quark otherwise uses.
#   QUARK_SRC_ROOT             where to put the checkout (default: ./.chromium)
set -euo pipefail

# depot_tools' CIPD bootstrap parses its digest files with bash regex ranges.
# A non-C locale (e.g. tr_TR.UTF-8) changes how character ranges like [0-9a-z]
# match, which makes it fail with "Platform linux-amd64 is not supported".
# Force the C locale for the whole build.
export LC_ALL=C
export LANG=C

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SRC_ROOT="${QUARK_SRC_ROOT:-$ROOT/.chromium}"
MILESTONE="${QUARK_CHROMIUM_MILESTONE:-}"
DEPOT="$SRC_ROOT/depot_tools"
SRC="$SRC_ROOT/src"
OUT="out/Quark"
export PATH="$DEPOT:$PATH"

log() { printf '\033[1;37m[quark/tier0]\033[0m %s\n' "$*"; }
die() { printf '\033[1;31m[quark/tier0] %s\033[0m\n' "$*" >&2; exit 1; }

cmd_fetch() {
  mkdir -p "$SRC_ROOT"
  if [ ! -d "$DEPOT/.git" ]; then
    log "Fetching depot_tools…"
    git clone --depth 1 https://chromium.googlesource.com/chromium/tools/depot_tools.git "$DEPOT"
  fi
  if [ ! -d "$SRC/.git" ]; then
    log "Fetching Chromium source (this downloads tens of GB)…"
    ( cd "$SRC_ROOT" && fetch --nohooks --no-history chromium )
  fi
  log "Done. Next: build/build.sh sync"
}

cmd_sync() {
  [ -n "$MILESTONE" ] || die "Set QUARK_CHROMIUM_MILESTONE to the Chromium tag to build (e.g. 131.0.6778.86)."
  [ -d "$SRC/.git" ] || die "No checkout — run: build/build.sh fetch"
  log "Checking out Chromium $MILESTONE…"
  # Fetch only the requested tag. `--tags` makes git negotiate every tag and
  # can stall for a long time on a shallow `--no-history` checkout.
  ( cd "$SRC" && git fetch --no-tags --depth 1 origin \
      "refs/tags/$MILESTONE:refs/tags/$MILESTONE" && git checkout "tags/$MILESTONE" )
  log "Running gclient sync for $MILESTONE…"
  ( cd "$SRC" && gclient sync -D --force --reset --with_branch_heads )
  ( cd "$SRC" && gclient runhooks )
  log "Done. Next: build/build.sh patch"
}

cmd_patch() {
  [ -d "$SRC" ] || die "No checkout — run fetch + sync first."
  log "Installing the quark/ engine module…"
  mkdir -p "$SRC/quark"
  cp "$ROOT/patches/quark/"*.h "$ROOT/patches/quark/"*.cc "$SRC/quark/" 2>/dev/null || true
  cp "$ROOT/patches/quark/BUILD.gn" "$SRC/quark/BUILD.gn"
  log "Applying patches/*.patch…"
  local failed=0
  for p in "$ROOT"/patches/*.patch; do
    [ -e "$p" ] || continue
    if ( cd "$SRC" && git apply --check "$p" ) 2>/dev/null; then
      ( cd "$SRC" && git apply "$p" )
      log "  applied $(basename "$p")"
    else
      printf '\033[1;31m  FAILED %s — the context does not match %s. Rebase this patch.\033[0m\n' \
        "$(basename "$p")" "${MILESTONE:-this tree}" >&2
      failed=1
    fi
  done
  [ "$failed" -eq 0 ] || die "One or more patches did not apply cleanly (expected until they're rebased to your milestone)."
  log "Done. Next: build/build.sh compile"
}

cmd_compile() {
  [ -d "$SRC" ] || die "No checkout."
  log "gn gen ($OUT)…"
  ( cd "$SRC" && gn gen "$OUT" --args='is_debug=false is_component_build=false symbol_level=0 blink_symbol_level=0 dcheck_always_on=false' )
  log "Building (this is the long part)…"
  ( cd "$SRC" && autoninja -C "$OUT" chrome )
  log "Built: $SRC/$OUT/chrome"
}

cmd_package() {
  local dest="$ROOT/dist"
  mkdir -p "$dest"
  ( cd "$SRC/$OUT" && tar czf "$dest/quark-engine-${MILESTONE:-local}.tar.gz" chrome chrome_crashpad_handler *.pak *.bin icudtl.dat locales 2>/dev/null ) || \
    log "Partial package — adjust the file list for your platform."
  log "Packaged into $dest/"
}

case "${1:-all}" in
  fetch) cmd_fetch ;;
  sync) cmd_sync ;;
  patch) cmd_patch ;;
  compile) cmd_compile ;;
  package) cmd_package ;;
  all) cmd_fetch; cmd_sync; cmd_patch; cmd_compile; cmd_package ;;
  *) die "unknown step: $1 (fetch|sync|patch|compile|package|all)" ;;
esac
