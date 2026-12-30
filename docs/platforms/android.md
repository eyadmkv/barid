# Android — requirements & implementation plan

Status: Accepted (planning) · Related: ADR-010 · android-architecture.md

## Verified constraints (developer.android.com, accessed Jan 2026)

| Constraint | Consequence |
| --- | --- |
| API 33+: NEARBY_WIFI_DEVICES (+neverForLocation) for NSD/mDNS; ≤32 needs location | Two permission paths in onboarding |
| Multicast reception needs CHANGE_WIFI_MULTICAST_STATE + MulticastLock for direct sockets | UDP-probe fallback acquires lock only while Send screen active |
| Android 14: FGS types declared; dataSync requires FOREGROUND_SERVICE_DATA_SYNC permission | Manifest + runtime gates (ADR-010) |
| Android 15 tightens dataSync behavior | Treat FGS stop as interrupt → resume; on-device test row |
| Scoped storage; no broad storage permission | MediaStore for media into public collections; SAF for arbitrary types/destinations |
| APK sharing of other apps needs package visibility (<queries> or QUERY_ALL_PACKAGES, Play-policy sensitive) | v1.x: ship curated <queries> (launchers) + user-driven APK pick via SAF where feasible; Play policy reviewed before release |
| OEM battery managers can kill services | No workarounds; resume covers it; help card in UX |

## Implementation plan (milestone-mapped)

- M1: core .so build (cargo-ndk), UniFFI scaffold, manual-IP send/receive of one file.
- M2: NsdManager discovery, QR pairing, Compose screens (S1–S4), FGS transfer path, MediaStore saves.
- M3: folders (SAF tree), resume, history, trust management UI.
- M4: theming, accessibility, onboarding/permissions flows.
- M5: signed direct APK release (no Play Store — DECISIONS.md); policy review checklist (APK-sharing scope, permissions justifications).

## Test devices matrix (minimum)

Android 12 (location path) · Android 13 (NEARBY_WIFI_DEVICES) · Android 14/15 (FGS types) · one aggressive OEM (e.g., Xiaomi/HyperOS) · hotspot-as-client and hotspot-as-host scenarios.
