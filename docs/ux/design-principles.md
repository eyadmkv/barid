# Design principles

Related: VISION.md · patterns in LocalSend/SHAREit studied as research only — no copying of branding/UI/assets.

## Principles

- One obvious action per screen. The main screen answers "what do I want to do?" in one glance.
- Trust is visible. Fingerprints, approval sheets, and identity changes are shown in plain language, never hidden in menus.
- Progress is never opaque. Every transfer shows bytes, speed, and an honest state (paused ≠ stuck).
- Recovery is a flow, not an error. Interrupted transfers surface "Resume" as the primary action, not a red failure.
- Zero jargon. No "endpoint", "port", "TLS" in user copy; advanced fields live behind "Advanced".
- Native, not identical. Same IA everywhere; platform idioms respected ([platform-ux-considerations.md](platform-ux-considerations.md)).
- Speed of pairing over features. Pair-to-first-file is the hero metric (< 60 s target).
- Calm notifications. One summary notification per session; no per-file spam.
- Accessible by default. Contrast, focus, screen-reader labels are requirements, not polish ([accessibility.md](accessibility.md)).
- Honest empty/error states. Every state explains what happened + one next action.

## Researched lessons (public behavior of precedents — analysis, not claims of internals)

| Source pattern | Take |
| --- | --- |
| LocalSend: flat "Send / Receive / Settings" tabs | Great simplicity; we keep flat IA but add pairing-first onboarding |
| LocalSend: everything-approvals | Strong trust UX; we adopt approval-first and add per-device auto-receive options |
| SHAREit: big friendly send/receive affordances | Low intimidation; we adopt large primary actions without its ad surfaces |
| SHAREit: hotspot quick-connect | Convenience worth pursuing later as a validated spike (ADR-004 fallbacks) |
| Common failure in the space: dead-end errors on dropped transfers | Our recovery flows make resume primary ([user-flows.md](user-flows.md)) |
