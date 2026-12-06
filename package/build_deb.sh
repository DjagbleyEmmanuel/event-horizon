#!/usr/bin/env bash
# Build a Debian package containing all four Event Horizon implementations.
# All staging/output stays under ROOT; no system directories are touched.
set -euo pipefail

PKG_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$PKG_DIR/.." && pwd)"
STAGE="$PKG_DIR/staging"
OUT="$PKG_DIR/event-horizon_1.0.6_amd64.deb"
DEST="$STAGE/opt/event-horizon"

echo "== staging package in $STAGE"
rm -rf "$STAGE"
rm -f "$PKG_DIR"/event-horizon_*.deb
mkdir -p "$STAGE/DEBIAN" "$DEST" "$STAGE/usr/local/bin"

cp -a "$ROOT/README.md" "$ROOT/REPORT.md" "$DEST/"
rsync -a --exclude '.git' "$ROOT/shared/" "$DEST/shared/"
rsync -a "$ROOT/screenshots/" "$DEST/screenshots/"

echo "== rust"
mkdir -p "$DEST/rust/target/release"
rsync -a --exclude 'target' "$ROOT/rust/" "$DEST/rust/"
cp -a "$ROOT/rust/target/release/event-horizon" "$DEST/rust/target/release/event-horizon"

echo "== cpp"
mkdir -p "$DEST/cpp/build"
rsync -a --exclude 'build' "$ROOT/cpp/" "$DEST/cpp/"
cp -a "$ROOT/cpp/build/event-horizon" "$DEST/cpp/build/event-horizon"
cp -a "$ROOT/cpp/build/event-horizon-tests" "$DEST/cpp/build/event-horizon-tests"

echo "== python"
rsync -a "$ROOT/python/" "$DEST/python/"
# Make venv console-script shebangs valid at the installed path.
grep -rl --fixed-strings "$ROOT/python/venv" "$DEST/python/venv/bin" 2>/dev/null \
  | xargs -r sed -i "s|$ROOT/python/venv|/opt/event-horizon/python/venv|g"
sed -i "s|^command = .*|command = /usr/bin/python3 -m venv /opt/event-horizon/python/venv|" \
  "$DEST/python/venv/pyvenv.cfg"

echo "== csharp"
rsync -a "$ROOT/csharp/" "$DEST/csharp/"

echo "== desktop entry and icon"
python3 "$PKG_DIR/make_icon.py"
desktop-file-validate "$PKG_DIR/event-horizon.desktop"
install -D -m 644 "$PKG_DIR/event-horizon.desktop" \
  "$STAGE/usr/share/applications/event-horizon.desktop"
install -D -m 644 "$PKG_DIR/icons/128x128/apps/event-horizon.png" \
  "$STAGE/usr/share/icons/hicolor/128x128/apps/event-horizon.png"

echo "== maintainer scripts"
cat > "$STAGE/DEBIAN/postinst" <<'EOF_POST'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -f -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
fi
EOF_POST
chmod 755 "$STAGE/DEBIAN/postinst"
cp "$STAGE/DEBIAN/postinst" "$STAGE/DEBIAN/postrm"
chmod 755 "$STAGE/DEBIAN/postrm"

echo "== launchers"
for lang in rust cpp python csharp; do
  cat > "$STAGE/usr/local/bin/event-horizon-$lang" <<EOF
#!/bin/sh
exec /opt/event-horizon/$lang/run.sh "\$@"
EOF
  chmod 755 "$STAGE/usr/local/bin/event-horizon-$lang"
done
cat > "$STAGE/usr/local/bin/event-horizon" <<'EOF'
#!/bin/sh
exec /opt/event-horizon/rust/run.sh "$@"
EOF
chmod 755 "$STAGE/usr/local/bin/event-horizon"

cat > "$STAGE/DEBIAN/control" <<'EOF'
Package: event-horizon
Version: 1.0.6
Section: science
Priority: optional
Architecture: amd64
Maintainer: Event Horizon Agent <agent@localhost>
Depends: libc6, libgcc-s1, libstdc++6, libgl1, libglfw3, libglew2.2, libgomp1,
 libx11-6, libxcb1, libxrandr2, libxi6, libxcursor1, libxinerama1, libbsd0,
 libvulkan1, libexpat1, zlib1g, python3.12, libicu74, libssl3, libasound2
Description: Native black-hole ray tracer in four languages
 Event Horizon is an offline native black-hole simulator with a GPU
 fragment-shader ray tracer and a multithreaded CPU fallback. This package
 installs the Rust, C++20, Python and C# implementations under
 /opt/event-horizon, with launchers in /usr/local/bin.
EOF

echo "== building $OUT (xz)"
dpkg-deb --build --root-owner-group -Zxz "$STAGE" "$OUT"

echo "== result"
ls -lh "$OUT"
dpkg-deb --info "$OUT" | head -20
echo "files: $(dpkg-deb --contents "$OUT" | wc -l)"
