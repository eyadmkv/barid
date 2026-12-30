# Platform-specific UX considerations

Related: [navigation-structure.md](navigation-structure.md) · [../architecture/platform-compatibility-matrix.md](../architecture/platform-compatibility-matrix.md)

## Android

- Permissions are flows: NEARBY_WIFI_DEVICES (33+) / location (≤32), notifications, storage — each with a "why" screen and denied-state recovery ([user-flows.md](user-flows.md)).
- FGS notification is user-facing: shows aggregate progress + Pause; tapping opens session detail (ADR-010).
- Share-sheet integration and QR scan via camera; camera permission only at pairing time.
- Back-gesture + predictive back respected; bottom sheets over modals where possible.
- OEM battery settings: a help card (not a blocking dialog) explaining whitelisting for long transfers.

## Windows

- Mica backdrop, left rail nav, context menus, drop zones; window remembers size/position.
- Firewall first-run: a calm one-time card "Allow Caring on private networks" with auto-fix button (runs the registered installer rule check) — never a scary wall of text ([../platforms/windows.md](../platforms/windows.md)).
- Tray icon 🔶 (M5): quick availability toggle; badge when approval pending.
- Multiple monitors/DPI: approval sheets centered on the active window; QR screen sized for scanning from a phone at arm's length.

## Deliberate divergences (allowed by the consistency contract)

| Aspect | Android | Windows |
| --- | --- | --- |
| Nav container | Bottom bar | Left rail |
| QR role | Scan and display | Display (+ enter code) |
| Notifications | System channels | Toasts + tray 🔶 |
| Picking | System pickers/SAF | Native dialogs + drag-drop |
