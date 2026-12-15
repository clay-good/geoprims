## Why

`simplify-launch-chrome` removed the Settings page, which left five stored preferences with no control: Field mode, number format, coordinate format, the motion override, and the default map view. The site still reads all five, so a value set before the page went stays stuck, and Field mode, which `ux/mobile-and-field` still requires, cannot be turned on at all.

Depends on: `simplify-launch-chrome`.

## What Changes

- **Palette actions**: the command palette's `>` actions gain "Turn Field mode on/off", a number format choice (decimal point or decimal comma), and a coordinate format choice (DD, DDM, DMS, MGRS, UTM), the way it already offers units, display mode, and sounds. No settings page returns.
- **Motion override removed**: the site follows the device's reduced-motion setting only. A stored override is ignored.
- **Default map view removed**: each map opens in its tool's own view. A stored default is ignored.

## Impact

Every remaining preference has a control. Two preferences nobody could set since the Settings page went are deleted, along with their code and tests.
