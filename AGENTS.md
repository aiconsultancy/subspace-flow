# Subspace Flow — Agent Guidance

## UI Change Evidence (Capn + Capture Rules)

Every change that alters what Subspace Flow shows needs **Capn before-and-after review cards** inline in the pull request description. This includes layout, styling, controls, icons, themes, edges, nodes, and interface text.

- **Always capture before and after** in the bundled **Twilight Two** theme using `scripts/capture.sh` (which runs an isolated debug `capture` build in the background without stealing focus).
  - Capture `before.png` from `main` (or before applying the visual change).
  - Capture `after.png` from your branch in the same Space, theme, and viewport.
  - Capture light theme (`CAPTURE_THEME="Flexoki Light"`) as well when a change affects theming, colours, or contrast.
- **Generate Capn review cards** with `uv run tools/capn/capn.py <spec.json> <card.png>` (see `.agents/skills/capn/SKILL.md` and `tools/capn/README.md`).
  - Keep the JSON spec beside the evidence under `docs/changes/<slug>/evidence/` so every card is reproducible.
  - Use a plain before-and-after comparison when the change is clear at PR size; add numbered markers (`number`), `arrow`, or `box` callouts when reviewers would otherwise have to hunt for the change.
  - Use a single-panel Capn card only when there is no before equivalent (e.g. a brand-new Space).
- **Animations & interactions**: When a PR adds or changes animations or interactive flows (marching-ant edges, dragging, reconnecting), also capture sequential frames and assemble an animated GIF with `scripts/make-gif.sh`.
- **Inspect before pushing**: Visually inspect every rendered Capn card, source capture, and GIF before pushing.
- **Embed commit-pinned URLs** in the PR description:
  `![caption](https://github.com/aiconsultancy/subspace-flow/blob/<commit-sha>/docs/changes/<slug>/evidence/<file>.png?raw=true)`
  and link to the source `before.png` / `after.png` captures.
