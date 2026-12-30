# Design tokens & theming

Status: proposed values (finalized during M4 polish) · Related: [accessibility.md](accessibility.md)

## Token sets (source of truth; mapped per platform)

| Token | Light | Dark | Notes |
| --- | --- | --- | --- |
| color.brand.primary | TBD in M4 (working: teal-green family — "caring/calm"; decision logged, not final) | same family, adjusted | A11y AA on both surfaces |
| color.success / warning / danger | standard accessible ramps | same | transfer states |
| color.surface / surfaceVariant | neutral ramp | neutral ramp | no pure-black dark |
| type.scale | display/headline/title/body/label | same | platform font: Roboto (Android) / Segoe UI Variable (Windows) |
| space.scale | 4-pt base (4/8/12/16/24/32) | same | shared rhythm |
| radius.scale | 8/12/16/28 | same | cards/sheets/QR frame |
| motion.standard | 150–250 ms, emphasized easing | same | honor OS reduce-motion |
| state.colors | queued grey · active brand · paused amber · verified green · failed red | same | single semantic mapping used by all screens |

## Theming rules

- Platform-native component baselines (Material 3 / Fluent) themed by these tokens — we do not ship a custom design system on top.
- Light/dark/system setting; dynamic color 🔶 Android (Material You) if brand contrast allows.
- No token may violate WCAG AA ([accessibility.md](accessibility.md)) — automated contrast tests in CI.
