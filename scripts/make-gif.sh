#!/usr/bin/env bash
# Assemble sequential PNG frames into a high-quality, compact animated GIF.
# Usage: scripts/make-gif.sh <frame-glob-pattern> <out.gif> [fps] [width]
# Example: scripts/make-gif.sh "/tmp/frames/f%02d.png" docs/changes/animated-edges/evidence/demo.gif 12 1100
set -euo pipefail

pattern="${1:?usage: scripts/make-gif.sh <ffmpeg-input-pattern> <out.gif> [fps] [width]}"
output="${2:?usage: scripts/make-gif.sh <ffmpeg-input-pattern> <out.gif> [fps] [width]}"
fps="${3:-12}"
width="${4:-1100}"

mkdir -p "$(dirname "$output")"
palette="$(mktemp "${TMPDIR:-/tmp}/subspace-flow-palette.XXXXXX.png")"
trap 'rm -f "$palette"' EXIT

ffmpeg -y -loglevel error -framerate "$fps" -i "$pattern" \
    -vf "scale=${width}:-1:flags=lanczos,palettegen=stats_mode=diff" "$palette"
ffmpeg -y -loglevel error -framerate "$fps" -i "$pattern" -i "$palette" \
    -lavfi "scale=${width}:-1:flags=lanczos[x];[x][1:v]paletteuse=dither=bayer:bayer_scale=3" \
    -loop 0 "$output"
