#!/usr/bin/env bash
# Build the HyTail Flatpak bundle from the canonical manifest.
#
# flatpak-builder compiles the app from source inside org.freedesktop.Sdk
# 26.08 (+ rust-stable and golang extensions), offline for cargo against the
# vendored sources recorded in the manifest. The Go helper downloads its
# modules during the build.
#
# The canonical manifest (packaging/flatpak/*.json) references the app with a
# `dir` source at the repo root. For a build this stages a clean copy of the
# tree and points a manifest copy at it; AetherPak rewrites that same entry to
# the pinned release tarball for published builds.
#
# Set HYTAIL_FLATPAK_SMOKE_TEST=1 to install the bundle into the user
# installation and run its CLI as a startup check.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="${HYTAIL_DIST_DIR:-${ROOT}/dist}"
ID=org.neural_smith.HyTail
VER="$(awk -F'"' '/^\[package\]/ { p = 1; next } p && /^version/ { print $2; exit }' "$ROOT/Cargo.toml")"
ARCH="$(uname -m)"
STAGE="$OUT/.flatpak-work"
REPO="$OUT/flatpak-repo"

for c in flatpak flatpak-builder python3 rsync; do
  command -v "$c" >/dev/null || { echo "Missing $c" >&2; exit 1; }
done
[[ -n "$VER" ]] || { echo 'Could not read the version from Cargo.toml' >&2; exit 1; }

# The Go module cache is read-only; a previous run's stage must be made
# writable before it can be removed.
chmod -R u+w "$STAGE" 2>/dev/null || true
rm -rf "$STAGE"
mkdir -p "$STAGE/source" "$OUT/packages"
rsync -a \
  --exclude target --exclude dist --exclude .git \
  --exclude .flatpak-builder --exclude .flatpak-builder-cache \
  --exclude 'ai-memory.db*' \
  "$ROOT/" "$STAGE/source/"

# The Flatpak build sandbox may have no working DNS on this host, while the
# Go helper needs its modules. Populate the cache the manifest points at
# (GOPATH=$PWD/.gopath) from the host first; a networked builder can still
# download the modules itself.
if command -v go >/dev/null 2>&1; then
  echo 'Caching Go modules for the Flatpak build...'
  (
    cd "$STAGE/source/go-helper"
    # GOMODCACHE must be set too: the host may export one, and it would win
    # over the GOPATH-derived location the manifest builds with.
    GOTOOLCHAIN=local \
      GOPATH="$STAGE/source/.gopath" \
      GOMODCACHE="$STAGE/source/.gopath/pkg/mod" \
      GOCACHE="$STAGE/source/.gocache" \
      go mod download
  )
  # The module cache is read-only by design; flatpak-builder copies the
  # source tree and cannot overwrite read-only files.
  for dir in "$STAGE/source/.gopath" "$STAGE/source/.gocache"; do
    [[ ! -d "$dir" ]] || chmod -R u+w "$dir"
  done
fi

# Staged manifest copy: point the app's dir source at the clean tree.
python3 - "$ROOT" "$STAGE" <<'PY'
import json, pathlib, sys
root, stage = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
manifest = json.loads((root / "packaging/flatpak/org.neural_smith.HyTail.json").read_text())
sources = manifest["modules"][0]["sources"]
first = sources[0]
assert first.get("type") == "dir" and first.get("path") == "../..", first
sources[0] = {"type": "dir", "path": "source"}
(stage / "manifest.json").write_text(json.dumps(manifest, indent=1) + "\n")
PY

flatpak-builder --user --install-deps-from=flathub --force-clean \
  --repo="$REPO" "$STAGE/build" "$STAGE/manifest.json"
flatpak build-update-repo "$REPO"

BUNDLE="$OUT/packages/HyTail-${VER}-${ARCH}.flatpak"
rm -f -- "$BUNDLE"
flatpak build-bundle "$REPO" "$BUNDLE" "$ID" stable
[[ -s "$BUNDLE" ]] || { echo 'Flatpak bundle was not created.' >&2; exit 1; }
echo "Created: $BUNDLE"

# Optional startup smoke test in the user installation (not isolated, so it
# can reuse the installed runtime instead of downloading another copy).
if [[ "${HYTAIL_FLATPAK_SMOKE_TEST:-0}" == 1 ]]; then
  flatpak install --user --noninteractive -y "$BUNDLE"
  flatpak run --user "$ID" --version
  echo 'Flatpak smoke test passed.'
fi
