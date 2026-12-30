Related: [README.md](README.md) · [docs/product/competitive-analysis.md](docs/product/competitive-analysis.md) · [docs/ux/design-principles.md](docs/ux/design-principles.md)

## Vision statement

Moving a file to the device next to you should take seconds, cost nothing, and reveal nothing to anyone. Barid makes direct device-to-device transfer the easy default — as effortless as a cloud sync, as private as a cable.

## Positioning

| Dimension | Position |
| --- | --- |
| Category | Offline local-network file transfer (peer-to-peer over Wi-Fi/LAN) |
| For | Anyone who moves files between their own devices, or with people physically nearby |
| Unlike LocalSend | Independent product with its own identity, pairing-first onboarding, stronger recovery/resume model, and a core+native-UI architecture built for future platforms |
| Unlike SHAREit | Zero ads, zero trackers, no "content" ecosystem, no accounts — while keeping its convenience (fast pairing, wide content types) |
| Unlike Quick Share / cloud drives | Works with zero internet, zero accounts, across OS boundaries, with user-approved transfers |

## Target audiences

- Multi-device individuals (phone ↔ laptop) who refuse to upload personal files to a cloud to move them three meters.
- Connectivity-constrained users — regions, travel, campuses, or workplaces where internet is slow, metered, filtered, or absent; large files (videos, datasets) must move anyway.
- Privacy-conscious users and small teams (clinics, NGOs, journalists, classrooms) who need transfers that leave no third-party trace and are explicitly approved.
- Non-technical gifters of files — people who want "send this to that phone" with no terminology, ports, or configuration.

## Differentiators

- Trust-first pairing: scan one QR code and both devices mutually verify each other's cryptographic identity before any byte moves (see [docs/architecture/adr/ADR-005-pairing-model.md](docs/architecture/adr/ADR-005-pairing-model.md)).
- Recovery as a feature: transfers survive app kills, Wi-Fi drops, and laptop sleep — resume from the exact byte, verified chunk-by-chunk ([docs/protocol/chunking-and-resumption.md](docs/protocol/chunking-and-resumption.md)).
- Honest security: documented guarantees and limits ([docs/architecture/security-architecture.md](docs/architecture/security-architecture.md)).
- Implementable protocol: a spec precise enough for independent clients in any language.

## What Barid deliberately is not

Not a messenger; not a cloud bridge; not an ecosystem play; not a media player; not a fork or rebrand of LocalSend or SHAREit (no proprietary code, branding, or assets from either).
