---
name: capn
description: Build before-and-after PR screenshot review cards with Capn (tools/capn/capn.py). Use whenever preparing visual evidence for a UI change in subspace-flow.
---

# Capn — PR Visual Review Cards

Every visual change in `subspace-flow` requires **before-and-after** Capn review cards embedded inline in the PR description.

## Workflow

1. **Capture `before.png`** from `main` (before your visual change) using `scripts/capture.sh`:
   ```sh
   CAPTURE_THEME="Twilight Two" CAPTURE_SPACE=<space-id> \
     scripts/capture.sh docs/changes/<slug>/evidence "wait:800;shot:before"
   ```
2. **Implement your change**, rebuild `--features capture`, and **capture `after.png`** in the exact same Space, theme, and window size:
   ```sh
   CAPTURE_THEME="Twilight Two" CAPTURE_SPACE=<space-id> \
     scripts/capture.sh docs/changes/<slug>/evidence "wait:800;shot:after"
   ```
3. **Write a Capn spec** (`docs/changes/<slug>/evidence/<name>-review.json`) beside the captures:
   ```json
   {
     "title": "Short description of the visual change",
     "background": "#18181b",
     "panels": [
       { "image": "before.png" },
       { "image": "after.png" }
     ]
   }
   ```
   - Start with a plain before-and-after comparison. Omit `callouts` if the change is obvious at PR size.
   - For subtle or multi-point changes, add up to 4 `number`, `arrow`, or `box` callouts per panel (coordinates are pixels from top-left of the cropped image, before scaling).
   - Use `"layout": "side-by-side"` for narrow crops and default `"stacked"` for full windows.
4. **Render the review card**:
   ```sh
   uv run tools/capn/capn.py docs/changes/<slug>/evidence/<name>-review.json \
     docs/changes/<slug>/evidence/<name>-review.png
   ```
5. **Inspect** the rendered card (and any animated GIFs from `scripts/make-gif.sh`) before pushing.
6. **Embed in the PR description** using commit-pinned GitHub raw URLs:
   ```markdown
   ![caption](https://github.com/aiconsultancy/subspace-flow/blob/<commit-sha>/docs/changes/<slug>/evidence/<name>-review.png?raw=true)
   ```
   Link to the source `before.png` and `after.png` captures as well.
