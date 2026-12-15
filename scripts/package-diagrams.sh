#!/usr/bin/env bash
# Run from an Apple Silicon Mac with a Developer ID identity and notarytool profile.
set -euo pipefail
cd "$(dirname "$0")/.."
identity="${1:?Supply a Developer ID Application identity}"
profile="${2:?Supply a notarytool keychain profile}"
[[ $(uname -m) == arm64 && $(uname -s) == Darwin ]]
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
build=$(git rev-list --count HEAD)
[[ -z $(git status --porcelain) ]] || { echo 'Commit changes before packaging' >&2; exit 1; }
DIAGRAMS_RELEASE_COMMIT="$(git rev-parse --short HEAD)" \
DIAGRAMS_RELEASE_BRANCH="$(git rev-parse --abbrev-ref HEAD)" \
DIAGRAMS_RELEASE_TIME="$(date -u +%FT%TZ)" \
DIAGRAMS_RELEASE_EPOCH="$(date +%s)" \
cargo +1.100.0 build --locked --release --bin subspace-diagrams
out="$PWD/target/distribution"
mkdir -p "$out"
stage=$(mktemp -d "$out/stage.XXXXXX")
trap 'rm -rf "$stage"' EXIT
app="$stage/Subspace Diagrams.app"
archive="$out/subspace-diagrams_${version}_darwin_arm64.zip"
icons="$stage/Diagrams.iconset"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$icons"
cp target/release/subspace-diagrams "$app/Contents/MacOS/"
for size in 16 32 128 256 512; do
    rsvg-convert -w "$size" scripts/diagrams-icon.svg -o "$icons/icon_${size}x${size}.png"
    rsvg-convert -w "$((2*size))" scripts/diagrams-icon.svg -o "$icons/icon_${size}x${size}@2x.png"
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/Diagrams.icns"
cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>subspace-diagrams</string>
<key>CFBundleIdentifier</key><string>ai.consultancy.subspace-diagrams</string>
<key>CFBundleName</key><string>Subspace Diagrams</string>
<key>CFBundleIconFile</key><string>Diagrams.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>${version%%-*}</string>
<key>CFBundleVersion</key><string>$build</string>
<key>LSMinimumSystemVersion</key><string>15.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
EOF
plutil -lint "$app/Contents/Info.plist"
codesign --force --options runtime --timestamp --sign "$identity" "$app"
codesign --verify --deep --strict "$app"
ditto -c -k --keepParent "$app" "$stage/submit.zip"
xcrun notarytool submit "$stage/submit.zip" --keychain-profile "$profile" --wait
xcrun stapler staple "$app"
xcrun stapler validate "$app"
codesign --verify --deep --strict "$app"
spctl --assess --type execute --verbose=2 "$app"
ditto -c -k --keepParent "$app" "$stage/final.zip"
mv "$stage/final.zip" "$archive"
cd "$out"
shasum -a 256 "${archive##*/}" > "${archive##*/}.sha256"
echo "$archive"
