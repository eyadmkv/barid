# Barid — offline, cross-platform file sharing

Status: planning / documentation phase. No code exists yet. Barid (naming decided 30 December 2026 — see [DECISIONS.md](DECISIONS.md)) is a free, offline-first application for transferring files, folders, text, and links between nearby devices over the local network — no accounts, no cloud, no ads, no tracking.

It combines the best of two precedents with its own identity: the privacy, simplicity, offline operation, and cross-platform thinking of LocalSend, and the convenience, breadth of shareable content, and easy device pairing of SHAREit — designed as an independent product, not a fork or reskin of either.

## Core principles

- Completely offline. Discovery, pairing, and transfer never require internet access.
- No accounts, no cloud infrastructure.
- No ads, tracking, or analytics.
- Privacy and security as architecture, not features — see docs/architecture/security-architecture.md.
- Fast, reliable transfers with pause/resume/retry and interrupted-transfer recovery.
- Consistent experience across platforms without forcing identical layouts.
- Platform-independent protocol — a third party can implement a compatible client from [docs/protocol/protocol-specification.md](docs/protocol/protocol-specification.md).

## Planned platforms

| Platform | Status | Stack |
| --- | --- | --- |
| Android | First release target | Kotlin + Jetpack Compose, Rust core via UniFFI |
| Windows | First release target | Tauri 2 (Rust shell + web UI) over the same Rust core |
| Linux / macOS / iOS | Out of scope (design notes only) | Native UIs over the same core — see [docs/platforms/future-platforms.md](docs/platforms/future-platforms.md) |

Rationale in [docs/architecture/adr/ADR-002-cross-platform-core-strategy.md](docs/architecture/adr/ADR-002-cross-platform-core-strategy.md).

## Documentation map

| Start here if you want… | Read |
| --- | --- |
| Why this product exists | [VISION.md](VISION.md) |
| What we build, in what order | [ROADMAP.md](ROADMAP.md) |
| Full product requirements | docs/product/ |
| Architecture & decision records | [docs/architecture/README.md](docs/architecture/README.md) |
| Wire protocol (implementable from scratch) | [docs/protocol/README.md](docs/protocol/README.md) |
| UX & interface specifications | [docs/ux/README.md](docs/ux/README.md) |
| Per-platform plans & OS constraints | [docs/platforms/README.md](docs/platforms/README.md) |
| Testing & release validation | [docs/quality/README.md](docs/quality/README.md) |
| Process, phases, risks, glossary | [docs/project/README.md](docs/project/README.md) |
| Security reporting | [SECURITY.md](SECURITY.md) |

Full index: [docs/README.md](docs/README.md).

## Project status

- Done: repository inspection; technology research; complete planning documentation set.
- Next: Milestone M1 (single-file proof of transfer) — see docs/project/milestones.md.
- Open decisions: license, hotspot scope — tracked in docs/project/open-decisions.md.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Security issues: see [SECURITY.md](SECURITY.md). License: not yet selected — see [LICENSE.md](LICENSE.md).
