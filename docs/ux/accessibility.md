# Accessibility requirements

Related: accessibility-testing.md · [design-tokens-and-theming.md](design-tokens-and-theming.md)

## Requirements (both platforms)

- WCAG 2.1 AA: contrast ≥ 4.5:1 text, ≥ 3:1 UI components; visible focus; 44×44 dp / ≥ 16 px targets.
- Screen readers: every interactive element labeled; transfer progress announced via live regions at ≤ 4 Hz (no spam); approval sheets announce peer name + fingerprint + actions in order.
- Fingerprint word-code is spoken as words ("hamrock …"), not hex; copyable hex available for Braille display users.
- Full keyboard operation (Windows): tab order logical, Esc closes sheets, Enter = primary action, Space = toggle.
- Reduced motion honored; no progress conveyed by color alone (icon + text + color).
- Text scales to OS settings; layouts reflow without clipping (no fixed-height progress rows).
- Notifications readable without app context (peer name + state + size).

## Platform specifics

- Android: TalkBack pass, touch target enforcement, content descriptions, heading semantics.
- Windows: UIA names/roles/states, High Contrast themes, per-monitor DPI, focus visuals.
