# Graph quality remediation: visual evidence

The before captures were taken from the existing main-branch capture build, and the after captures from a capture build with the remediation applied. Both use the same window size and Twilight Two theme, except for the separately named Flexoki Light comparison.

Each Space has a `review.json` spec and paired source captures. To regenerate a card, run from the repository root:

```sh
uv run tools/capn/capn.py docs/changes/graph-quality-remediation/evidence/builder/review.json /tmp/builder-review.png
```

- **Builder:** [comparison](builder/review.png) · [palette drop and undo](builder/palette-drop-undo.gif)
- **Whiteboard:** [Twilight Two](whiteboard/review.png) · [Flexoki Light](whiteboard-light/review.png) · [Mermaid preview](whiteboard/mermaid.png) · [Excalidraw preview](whiteboard/excalidraw.png)
- **GitHub Workflows:** [comparison](workflows/review.png) · [51-job live run](workflows/live.png), with dependency data explicitly marked unavailable
- **Graph demos:** [Edge Types](edge-types/review.png) · [Auto Layout](layout/review.png) · [Computing](computing/review.png) · [Max Patcher](max-patcher/review.png)

Unit tests separately verify the native document round-trip, topology edits, export content, and workflow run identity.
