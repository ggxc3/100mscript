#!/bin/bash
# Build the standalone Mac application with its original icon and stock filter sets.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked --bins
version=$(awk -F '"' '/^\[/ { pkg = $0 == "[package]" } pkg && /^version = "/ { print $2; exit }' Cargo.toml)
test -n "$version"
mkdir -p target/dist
stage=$(mktemp -d "target/release/package.XXXXXX")
app="$stage/100mscript.app"
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources"
cp target/release/100mscript "$contents/MacOS/"
cp assets/icon.icns "$contents/Resources/"
for dir in filters filtre_5G; do
    mkdir -p "$contents/Resources/$dir"
    cp "$dir"/*.txt "$contents/Resources/$dir/"
done
cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>100mscript</string>
  <key>CFBundleDisplayName</key><string>100mscript</string>
  <key>CFBundleIdentifier</key><string>sk.100mscript.desktop</string>
  <key>CFBundleExecutable</key><string>100mscript</string>
  <key>CFBundleIconFile</key><string>icon.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
plutil -lint "$contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
cp target/release/measure "$stage/measure"
mkdir "$stage/examples"
cp examples/AKO_ZACAT.txt examples/meranie_{lte,5g}.csv examples/{pokrytie,zony,frekvencie}.json "$stage/examples/"
zip="target/dist/100mscript_${version}_macos_$(uname -m).zip"
ditto -c -k --norsrc "$stage" "$zip"
unzip -tq "$zip"
# Keep a runnable copy. Only replace the bundle created by this script.
if [ -d target/release/100mscript.app ]; then
    mv target/release/100mscript.app "$stage/previous.app"
fi
mv "$app" target/release/100mscript.app
rm -rf -- "$stage"
printf 'Built target/release/100mscript.app and %s\n' "$zip"
