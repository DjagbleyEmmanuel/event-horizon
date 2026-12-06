#!/usr/bin/env bash
# Verify the built .deb without installing it or writing outside ROOT.
set -euo pipefail
PKG_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$PKG_DIR/.." && pwd)"
DEB="$PKG_DIR/event-horizon_1.0.6_amd64.deb"
STAGE="$PKG_DIR/staging"
DEST="$STAGE/opt/event-horizon"

echo "== desktop entry in archive"
dpkg-deb --contents "$DEB" | grep -E 'applications/event-horizon.desktop|icons/hicolor/128x128/apps/event-horizon.png|DEBIAN/postinst'

echo "== archive metadata"
dpkg-deb --info "$DEB" | sed -n '1,14p'
echo "== archive integrity (streaming tar)"
dpkg-deb --fsys-tarfile "$DEB" | tar -tf - > /dev/null
echo "tar stream OK; $(dpkg-deb --contents "$DEB" | wc -l) entries"

echo "== staged launchers"
for f in "$STAGE/usr/local/bin/"event-horizon*; do
  printf '%s: ' "$(basename "$f")"
  cat "$f" | tail -1
done

echo "== staged implementations: --print-physics"
"$DEST/rust/run.sh" --print-physics | tail -1
"$DEST/cpp/run.sh" --print-physics | tail -1
"$DEST/python/run.sh" --print-physics | tail -1
"$DEST/csharp/run.sh" --print-physics | tail -1

echo "== staged headless screenshot (Rust, CPU path)"
"$DEST/rust/run.sh" --screenshot "$PKG_DIR/package-smoke.png" \
  --a 0 --pitch 1.5 --dist 14 --no-disk --no-stars --test-sky \
  --width 1280 --height 720 --steps 420 --quality 3 --cpu --integrator legacy | tail -1
python3 "$ROOT/shared/verify_images.py" shadow "$PKG_DIR/package-smoke.png"
echo "VERIFY OK"
