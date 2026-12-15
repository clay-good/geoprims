# Tasks

- [x] 1 Palette actions for Field mode, number format, and coordinate format → verify: `apps/web/test/browser/palette-prefs.test.mjs` chooses each action under `>`, checks the stored value, and checks Field mode shows step buttons and survives a reload
- [x] 2 Remove the motion override and default map view → verify: no source mentions `gp-motion`, `gp-canvas`, `setMotion`, or `canvasDefault`, and `prefs.test.mjs` checks reduced motion follows the device only
- [x] 3 Mark the `simplify-launch-chrome` impact note as resolved → verify: its proposal points here
