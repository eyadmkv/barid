# Future platforms

Status: design-fit only — out of scope for now (DECISIONS.md, 30 Dec 2026), no commitment of dates · Related: ADR-002

## Linux

- UI: GTK4 (Rust-native, most consistent with core team skills) — decision ADR required later.
- Adapter work: Avahi (D-Bus) or embedded mDNS; firewall guidance (ufw/firewalld) in first-run; packaging: Flatpak + tarball; AppArmor irrelevant (no daemon).
- Core: reuse unchanged; no redesign (ADR-002).

## macOS

- UI: SwiftUI. Adapter: NWBrowser/NWListener; sandbox entitlements (user-selected files, network server); notarization + Developer ID; keychain for identity key 🔶.
- Local-network privacy prompt (macOS 15+) must be coached in onboarding.

## iOS

- Structural constraint: no long-lived listener/background server; mDNS browse requires local-network permission; transfers happen with app foregrounded.
- Receive model must change: "accept while open" + share-sheet inbound; resume works because receiver state persists (core benefit).
- App Store distribution constraints intersect license choice ([../../LICENSE.md](../../LICENSE.md)) — flagged as dependency.

## Shared future architecture needs

- Discovery backend abstraction already spec'd (discovery-architecture.md) — new backends are adapters, not protocol changes.
- Protocol remains transport/CPU-platform agnostic (ADR-003).
- Conformance vectors are the acceptance bar for every new port ([../quality/protocol-compatibility-testing.md](../quality/protocol-compatibility-testing.md)).
