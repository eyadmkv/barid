# Android architecture

Status: Accepted (planning) · Related: ADR-002, ADR-010 · [../platforms/android.md](../platforms/android.md)

## Module structure (Gradle)

```text
:app                 — Compose UI, DI, navigation
:core-ffi            — UniFFI-generated Kotlin bindings (from /core Rust crate)
:core-adapter        — Kotlin adapters implementing core PlatformHooks (mDNS via NsdManager,                       storage paths, notification/FGS controller, interface enumeration)
:feature-send
:feature-receive
:feature-devices
:feature-history
:feature-settings
```

## Layers

| Layer | Tech | Notes |
| --- | --- | --- |
| UI | Kotlin, Jetpack Compose, Material 3, Navigation-Compose, ViewModel | Single-Activity; states from core via Flow |
| App services | Android Service (dataSync FGS) | Owns FGS lifecycle; forwards commands/notifications to core |
| Bindings | UniFFI (Kotlin) | Async: core exposes callback interface; adapter marshals to main dispatcher |
| Core | Rust .so per ABI (arm64-v8a, armeabi-v7a, x86_64) | All protocol/transfer/trust logic |

## Key flows

- Foreground transfer: ViewModel → core startSession() → engine emits progress events → FGS notification updated by adapter → UI renders from same event stream.
- Discovery: adapter wraps NsdManager (NEARBY_WIFI_DEVICES on API 33+, location perms on ≤32) + multicast-lock acquisition for the UDP-probe fallback → feeds core DiscoverySink.
- Receive: listener runs inside FGS when a session is active; otherwise, offer notification → tap → activity binds → approval sheet → core acceptOffer().
- Save: SAF for user-chosen destination on first receive; MediaStore for images/video into public collections; app-scoped dir as default fallback ([../platforms/android.md](../platforms/android.md)).

## Android-specific constraints honored by design

| Constraint | Architectural answer |
| --- | --- |
| FGS type declaration + permission (API 34+) | dataSync + FOREGROUND_SERVICE_DATA_SYNC declared; service started only with active sessions (ADR-010) |
| NEARBY_WIFI_DEVICES runtime gate (API 33+) | Requested contextually at first discovery, neverForLocation flag; ≤ API 32 → fine-location rationale screen |
| Scoped storage | No MANAGE_EXTERNAL_STORAGE; SAF/MediaStore only |
| Process death | Resume by manifest hash (ADR-009); no in-memory-only state |
| OEM battery managers | No wakelock tricks; documentation + test matrix ([../quality/network-condition-testing.md](../quality/network-condition-testing.md)) |
