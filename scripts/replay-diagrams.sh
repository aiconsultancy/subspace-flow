#!/usr/bin/env bash
# Replay the agents' exact primitives through the server, then reopen both formats.
set -euo pipefail
cd "$(dirname "$0")/.."
export DIAGRAM_EVAL_DIR
DIAGRAM_EVAL_DIR=$(mktemp -d "${TMPDIR:-/tmp}/diagram-eval.XXXXXX")
echo "Replay directory: $DIAGRAM_EVAL_DIR"
for model in sonnet terra hydrogen; do
    export SUBSPACE_DIAGRAMS_DIR="$DIAGRAM_EVAL_DIR/$model"
    for provider in aws azure; do
        source_request="docs/changes/diagram-mcp/$model/$provider.json"
        uv run scripts/diagram-mcp.py architecture_write "@$source_request"
        uv run scripts/diagram-mcp.py architecture_read \
            "{\"action\":\"inspect\",\"name\":\"$provider\"}" > "$SUBSPACE_DIAGRAMS_DIR/$provider-inspected.json"
        uv run scripts/diagram-mcp.py architecture_write \
            "{\"action\":\"export\",\"name\":\"$provider\"}"
        rsvg-convert -w 1152 "$SUBSPACE_DIAGRAMS_DIR/architecture/$provider.svg" \
            -o "$SUBSPACE_DIAGRAMS_DIR/$provider.png"
    done
done
cargo +1.100.0 test --locked --lib score_mcp_reproductions -- --ignored --nocapture
