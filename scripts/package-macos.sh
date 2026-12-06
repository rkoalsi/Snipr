#!/usr/bin/env bash
# Build Snipr.app and a drag-to-Applications .dmg into dist/.
#
#   scripts/package-macos.sh              # native architecture
#   scripts/package-macos.sh --universal  # Apple Silicon + Intel in one binary
#
# The app is ad-hoc signed (no Apple Developer ID). See README → "Packaging".
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
BUNDLE_ID="dev.snipr.Snipr"
DIST=dist
APP="$DIST/Snipr.app"

if [[ "${1:-}" == "--universal" ]]; then
  rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null
  cargo build --release --target aarch64-apple-darwin
  cargo build --release --target x86_64-apple-darwin
  mkdir -p target/universal
  lipo -create -output target/universal/snip \
    target/aarch64-apple-darwin/release/snip target/x86_64-apple-darwin/release/snip
  BIN=target/universal/snip
  ARCH=universal
else
  cargo build --release
  BIN=target/release/snip
  ARCH=$(uname -m)
fi

echo "==> Assembling $APP ($VERSION, $ARCH)"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/snip"

# App icon: assets/icon.png -> Snipr.icns
ICONSET=$(mktemp -d)/Snipr.iconset
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
  sips -z $size $size assets/icon.png --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
  sips -z $((size * 2)) $((size * 2)) assets/icon.png --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/Snipr.icns"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Snipr</string>
  <key>CFBundleDisplayName</key><string>Snipr</string>
  <key>CFBundleIdentifier</key><string>${BUNDLE_ID}</string>
  <key>CFBundleExecutable</key><string>snip</string>
  <key>CFBundleIconFile</key><string>Snipr</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSUIElement</key><true/>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>MIT License</string>
</dict>
</plist>
PLIST

# Code signature. macOS ties Screen Recording permission to it, so use a
# stable identity when there is one; otherwise every rebuild loses the
# permission. Order: $SNIPR_SIGN_IDENTITY, a Developer ID / Apple Development
# certificate, the local cert from scripts/macos-setup-signing.sh, ad-hoc.
IDENTITY="${SNIPR_SIGN_IDENTITY:-}"
if [[ -z "$IDENTITY" ]]; then
  IDENTITY=$(security find-identity -v -p codesigning 2>/dev/null \
    | sed -nE 's/.*"((Developer ID Application|Apple Development):[^"]*)".*/\1/p' | head -1)
fi
if [[ -z "$IDENTITY" ]] && security find-certificate -c "Snipr Local Code Signing" >/dev/null 2>&1; then
  IDENTITY="Snipr Local Code Signing"
fi
if [[ "$IDENTITY" == "Developer ID Application:"* ]]; then
  # Distribution signing: hardened runtime + secure timestamp (needed for notarization).
  echo "==> Signing with \"$IDENTITY\" (hardened runtime)"
  codesign --force --sign "$IDENTITY" --identifier "$BUNDLE_ID" --options runtime --timestamp "$APP"
elif [[ -n "$IDENTITY" ]]; then
  echo "==> Signing with \"$IDENTITY\""
  codesign --force --sign "$IDENTITY" --identifier "$BUNDLE_ID" "$APP"
else
  echo "==> Ad-hoc signing. Each rebuild needs Screen Recording permission granted again;"
  echo "    run scripts/macos-setup-signing.sh once to avoid that."
  codesign --force --sign - --identifier "$BUNDLE_ID" "$APP"
fi

echo "==> Creating disk image"
STAGE=$(mktemp -d)
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
DMG="$DIST/Snipr-${VERSION}-macos-${ARCH}.dmg"
rm -f "$DMG"
hdiutil create -quiet -volname "Snipr ${VERSION}" -srcfolder "$STAGE" -ov -format UDZO "$DMG"
rm -rf "$STAGE"

if [[ "$IDENTITY" == "Developer ID Application:"* ]]; then
  codesign --force --sign "$IDENTITY" --timestamp "$DMG"
  # Notarize when Apple ID credentials are provided (an app-specific password).
  if [[ -n "${NOTARY_APPLE_ID:-}" && -n "${NOTARY_TEAM_ID:-}" && -n "${NOTARY_PASSWORD:-}" ]]; then
    echo "==> Notarizing (this can take a few minutes)"
    xcrun notarytool submit "$DMG" --apple-id "$NOTARY_APPLE_ID" --team-id "$NOTARY_TEAM_ID" \
      --password "$NOTARY_PASSWORD" --wait
    xcrun stapler staple "$DMG"
  fi
fi

echo "Done:"
echo "  $APP"
echo "  $DMG"
