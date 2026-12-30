# Scope and non-goals

Related: PRD · [feature-prioritization.md](feature-prioritization.md)

## In scope (v1.0)

Local-network discovery, QR/manual pairing, file/folder/text/link transfer between Android and Windows with approval, progress, pause/resume/cancel, integrity verification, history, and trust management. Full list: [functional-requirements.md](functional-requirements.md).

## Deferred to v1.x

APK sharing, selective accept, multi-device sends, clipboard shortcuts, "open on receiver", connection-code pairing beyond raw IP entry, Android↔Android routerless modes.

## Future (out of scope for now — tracked, not promised)

Linux/macOS/iOS, hotspot orchestration, QUIC transport, Wi-Fi Aware/Direct routerless transfers, plugin-style extensibility. Tracked in [../project/open-decisions.md](../project/open-decisions.md) and [../architecture/adr/ADR-003-network-transport.md](../architecture/adr/ADR-003-network-transport.md).

## Non-goals (we will not build these)

| Non-goal | Rationale |
| --- | --- |
| Internet relay / "send anywhere over cloud" | Violates core offline principle; cloud infra = accounts, cost, abuse surface |
| Accounts, profiles, cloud backup of history | No-account principle; history stays local |
| Ads, "recommended content", payments, referral rewards | Trust is the product |
| Built-in media player/file manager | Bloat; hand off to OS apps instead |
| Chat/messaging | Different product; text sharing covers the real need |
| Endpoint-to-endpoint transfers over the internet (NAT hole-punching) | Complexity + privacy risk; local network is the domain |
| Telemetry/crash reporting services | NFR-1; use user-initiated bug reports instead |
| Stealth/receive-without-notification | Contradicts approval-first security posture |
