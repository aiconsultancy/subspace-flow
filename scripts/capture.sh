#!/usr/bin/env bash
# Isolated screenshot capture for Subspace Flow using subspace-framework's
# debug capture build. Launches in the background without stealing focus.
#
# Usage: scripts/capture.sh <out-dir> [steps]
#
# Optional env vars:
#   CAPTURE_THEME=<name>     Theme display name (default: "Twilight Two")
#   CAPTURE_SPACE=<space-id> Initial Space id (e.g. overview, custom-nodes, edge-types)
#   CAPTURE_SKIP_BUILD=1     Reuse existing debug binary with capture feature
#   CAPTURE_BIN=subspace-diagrams  Capture the focused editor
#   CAPTURE_CLOUD_PACK=<file>  Seed the isolated home with the pinned cloud archive
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
out="${1:?usage: scripts/capture.sh <out-dir> [steps]}"
steps="${2:-wait:1500;shot:main}"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
cd "$root"
bin="${CAPTURE_BIN:-subspace-flow}"
case "$bin" in
    subspace-flow) default_space=overview ;;
    subspace-diagrams) default_space=architecture ;;
    *) exit 2 ;;
esac

if [[ "${CAPTURE_SKIP_BUILD:-0}" != "1" ]]; then
    cargo +1.100.0 build --bin "$bin" --features capture --offline
fi

fixture="$(mktemp -d "${TMPDIR:-/tmp}/subspace-flow-capture.XXXXXX")"
trap 'rm -rf "$fixture"' EXIT

home="$fixture/home"
if [[ "$(uname -s)" = Darwin ]]; then
    state_dir="$home/Library/Application Support/$bin"
    config_dir="$state_dir"
else
    state_dir="$home/.local/state/$bin"
    config_dir="$home/.config/$bin"
fi
mkdir -p "$config_dir" "$state_dir" "$home/.local/share" "$home/.cache"
if [[ -n "${CAPTURE_CLOUD_PACK:-}" ]]; then
    packs="$home/Library/Application Support/subspace-flow/stencils"
    mkdir -p "$packs"
    cp "$CAPTURE_CLOUD_PACK" "$packs/diagrams-0.25.1.zip"
fi

theme="${CAPTURE_THEME:-Twilight Two}"
space="${CAPTURE_SPACE:-$default_space}"

cat >"$state_dir/state.json" <<EOF
{
  "app.dashboard": "$space",
  "appearance.theme": "$theme"
}
EOF

app="$fixture/Subspace Flow Capture.app"
mkdir -p "$app/Contents/MacOS"
cp "$root/target/debug/$bin" "$app/Contents/MacOS/$bin"
cat >"$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key>
  <string>$bin</string>
  <key>CFBundleIdentifier</key>
  <string>ai.consultancy.$bin.capture</string>
  <key>CFBundleName</key>
  <string>Subspace Flow Capture</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>LSBackgroundOnly</key>
  <false/>
</dict>
</plist>
EOF

app_env=(
    "HOME=$home"
    "XDG_CONFIG_HOME=$home/.config"
    "XDG_DATA_HOME=$home/.local/share"
    "XDG_STATE_HOME=$home/.local/state"
    "XDG_CACHE_HOME=$home/.cache"
    "PATH=/usr/bin:/bin:/usr/sbin:/sbin"
    "SUBSPACE_GUI_LOGIN_PATH=0"
    "SUBSPACE_CAPTURE_DIR=$out"
    "SUBSPACE_CAPTURE_STEPS=$steps"
)

open_args=(-g -n -W)
for value in "${app_env[@]}"; do
    open_args+=(--env "$value")
done

status=0
env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin /usr/bin/open "${open_args[@]}" \
    --stderr "$fixture/stderr.log" "$app" || status=$?

grep -E 'captured|capture failed' "$fixture/stderr.log" || tail -10 "$fixture/stderr.log"
if [[ "$status" -ne 0 ]] || grep -q 'capture failed:' "$fixture/stderr.log" || ! grep -q '^captured ' "$fixture/stderr.log"; then
    echo "capture failed (exit $status)" >&2
    cat "$fixture/stderr.log" >&2
    exit 1
fi
