# Caring — offline, cross-platform file sharing

Status: planning / documentation phase. No code exists yet. Caring (working title;naming decision open — see [docs/project/open-decisions.md](docs/project/open-decisions.md))is a free, offline-first application for transferring files, folders, text, and linksbetween nearby devices over the local network — no accounts, no cloud, no ads, no tracking.

It combines the best of two precedents with its own identity:the privacy, simplicity, offline operation, and cross-platform thinking ofLocalSend, and the convenience, breadth ofshareable content, and easy device pairing of SHAREit — designed as an independentproduct, not a fork or reskin of either.

## Core principles

- Completely offline. Discovery, pairing, and transfer never require internet access.
- No accounts, no cloud infrastructure.
- No ads, tracking, or analytics.
- Privacy and security as architecture, not features — seedocs/architecture/security-architecture.md.
- Fast, reliable transfers with pause/resume/retry and interrupted-transfer recovery.
- Consistent experience across platforms without forcing identical layouts.
- Platform-independent protocol — a third party can implement a compatible clientfrom [docs/protocol/protocol-specification.md](docs/protocol/protocol-specification.md).

## Planned platforms

| Platform | Status | Stack |
| --- | --- | --- |
| Android | First release target | Kotlin + Jetpack Compose, Rust core via UniFFI |
| Windows | First release target | WinUI 3 + .NET 8, Rust core via FFI |
| Linux / macOS / iOS | Future | Native UIs over the same core — see [docs/platforms/future-platforms.md](docs/platforms/future-platforms.md) |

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
- Next: Milestone M1 (single-file proof of transfer) — seedocs/project/milestones.md.
- Open decisions: product name, license, port verification, hotspot scope — tracked indocs/project/open-decisions.md.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Security issues: see [SECURITY.md](SECURITY.md).License: not yet selected — see [LICENSE.md](LICENSE.md).
