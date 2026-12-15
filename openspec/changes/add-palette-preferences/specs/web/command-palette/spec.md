## ADDED Requirements

### Requirement: Preference actions
The palette's actions (a query starting with `>`) SHALL include turning Field mode on and off, choosing the number format (decimal point or decimal comma), and choosing the coordinate format (decimal degrees, degrees and minutes, degrees minutes seconds, MGRS, UTM). Each SHALL apply at once, persist in this browser only, and re-run any open tool. The Field mode action's title SHALL name the state it switches to. The site SHALL have no motion override and no default map view preference: motion follows the device's reduced-motion setting, and each map opens in its tool's own view.

#### Scenario: Turning on Field mode
- **WHEN** a reader types `>field` and chooses "Turn Field mode on"
- **THEN** targets grow to 56 px and step buttons appear, the choice survives a reload, and the same query now offers "Turn Field mode off"

#### Scenario: Decimal comma
- **WHEN** a reader chooses "Numbers: 1.234,5" in the palette
- **THEN** an open tool re-runs with the decimal-comma number format

#### Scenario: A stored motion override is ignored
- **WHEN** this browser holds the old `gp-motion` value `reduce` and the device does not ask for reduced motion
- **THEN** maps and the home search animate as on any other device
