#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(awk -F '"' '/^version = /{print $2; exit}' Cargo.toml)
for arch in aarch64 x86_64; do
  cargo build --locked --release --target "$arch-apple-darwin"
done
mkdir -p dist target
work=$(mktemp -d "$PWD/target/pkg.XXXXXX")
app="$work/Simlecraft.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create target/{aarch64,x86_64}-apple-darwin/release/simlecraft -output "$app/Contents/MacOS/Simlecraft"
cp LICENSE ui/OFL.txt packaging/Simlecraft.icns "$app/Contents/Resources/"
python3 packaging/notices.py aarch64-apple-darwin x86_64-apple-darwin > "$app/Contents/Resources/ThirdParty.txt"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Simlecraft</string>
<key>CFBundleExecutable</key><string>Simlecraft</string>
<key>CFBundleIconFile</key><string>Simlecraft.icns</string>
<key>CFBundleIdentifier</key><string>org.simlecraft.desktop</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>12.0</string>
<key>LSUIElement</key><true/>
<key>NSLocalNetworkUsageDescription</key><string>Поиск LAN-мира Minecraft и прямое соединение между игроками.</string>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
productbuild --component "$app" /Applications "dist/Simlecraft-$version-macOS-universal.pkg"
