#!/usr/bin/env bash
# Build a Linux tarball into dist/: the `snip` binary, a .desktop launcher,
# the icon and an install script.
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
ARCH=$(uname -m)
NAME="snipr-${VERSION}-linux-${ARCH}"
OUT="dist/$NAME"

cargo build --release
rm -rf "$OUT"
mkdir -p "$OUT"
cp target/release/snip "$OUT/"
cp assets/icon.png "$OUT/snipr.png"
cp README.md LICENSE "$OUT/"

cat > "$OUT/snipr.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Snipr
Comment=Copy text from anywhere on your screen
Exec=snip daemon
Icon=snipr
Terminal=false
Categories=Utility;
X-GNOME-Autostart-enabled=true
DESKTOP

cat > "$OUT/install.sh" <<'INSTALL'
#!/usr/bin/env bash
# Installs into ~/.local (no root needed). Pass --autostart to start at login.
set -euo pipefail
cd "$(dirname "$0")"
install -Dm755 snip "$HOME/.local/bin/snip"
install -Dm644 snipr.png "$HOME/.local/share/icons/hicolor/1024x1024/apps/snipr.png"
install -Dm644 snipr.desktop "$HOME/.local/share/applications/snipr.desktop"
if [[ "${1:-}" == "--autostart" ]]; then
  install -Dm644 snipr.desktop "$HOME/.config/autostart/snipr.desktop"
fi
echo "Installed to ~/.local/bin/snip (make sure ~/.local/bin is on your PATH)."
INSTALL
chmod +x "$OUT/install.sh"

tar -C dist -czf "dist/$NAME.tar.gz" "$NAME"
echo "Done: dist/$NAME.tar.gz"
