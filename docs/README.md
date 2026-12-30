# Documentation index

Up one level: [../README.md](../README.md). This file lists every document in the tree.

Reading order for new contributors: [../VISION.md](../VISION.md) → [product/product-requirements-document.md](product/product-requirements-document.md) → [architecture/system-architecture.md](architecture/system-architecture.md) → [protocol/protocol-overview.md](protocol/protocol-overview.md) → your area below.

## Product — docs/product/

| File | Purpose |
| --- | --- |
| product-requirements-document.md | Master PRD: goals, requirements links, success metrics |
| functional-requirements.md | Numbered functional requirements (FR-x) |
| non-functional-requirements.md | Quality attributes (NFR-x) |
| scope-and-non-goals.md | Explicit in/out of scope |
| feature-prioritization.md | MoSCoW + release mapping |
| personas-and-use-cases.md | Personas, use cases |
| competitive-analysis.md | LocalSend, SHAREit, others |
| acceptance-criteria.md | Given/When/Then per feature |

## Architecture — docs/architecture/

| File | Purpose |
| --- | --- |
| [README.md](README.md) | Architecture index |
| system-architecture.md | Context + container diagrams, layering |
| ADR index | All architecture decision records |
| android-architecture.md | Android shell design |
| windows-architecture.md | Windows shell design |
| cross-platform-architecture.md | Core strategy, FFI boundaries |
| networking-architecture.md | Transport, interfaces, hotspot reality |
| discovery-architecture.md | mDNS + fallbacks design |
| transfer-engine.md | Queues, sessions, workers, resume |
| data-and-storage.md | Schemas, partial files, retention |
| security-architecture.md | Threat model + controls |
| error-handling-and-recovery.md | Failure taxonomy + recovery matrix |
| platform-compatibility-matrix.md | Feature × platform status |

## Protocol — docs/protocol/

| File | Purpose |
| --- | --- |
| [README.md](README.md) | Protocol docs index |
| protocol-overview.md | Big picture, layered view |
| protocol-specification.md | Normative BTP v1 spec |
| discovery-specification.md | mDNS/DNS-SD + UDP probe + QR payloads |
| pairing-and-authentication.md | Pairing handshake, TOFU rules |
| connection-lifecycle.md | Connection state machine |
| message-formats.md | Frame format + JSON schemas |
| file-transfer-specification.md | Offer/transfer/verify semantics |
| chunking-and-resumption.md | Chunking, offsets, resume algorithm |
| error-codes.md | Error code registry |
| versioning-and-compatibility.md | Version negotiation policy |
| security-requirements.md | Normative security requirements |
| example-sequences.md | Worked byte-level examples |

## UX — docs/ux/

| File | Purpose |
| --- | --- |
| [README.md](README.md) | UX index |
| design-principles.md | UX principles + lessons from LocalSend/SHAREit |
| information-architecture.md | IA + content model |
| navigation-structure.md | Per-platform navigation |
| user-flows.md | Send/receive/pair/recover flows (Mermaid) |
| screen-specifications.md | Screen-by-screen specs incl. states |
| interaction-patterns.md | Patterns, gestures, notifications |
| design-tokens-and-theming.md | Tokens, light/dark mapping |
| accessibility.md | A11y requirements |
| platform-ux-considerations.md | Android/Windows divergence rules |

## Platforms — docs/platforms/

| File | Purpose |
| --- | --- |
| [README.md](README.md) | Platform index |
| android.md | Android requirements & plan |
| windows.md | Windows requirements & plan |
| future-platforms.md | Linux/macOS/iOS considerations |
| permissions-and-os-restrictions.md | Permission inventory & OS limits |
| installation-and-distribution.md | Packaging & distribution |

## Quality — docs/quality/

| File | Purpose |
| --- | --- |
| [README.md](README.md) | Quality index |
| testing-strategy.md | Pyramid, environments, gates |
| unit-testing.md | Unit scope |
| integration-testing.md | Integration scope |
| protocol-compatibility-testing.md | Conformance suite |
| network-condition-testing.md | Loss/latency/hotspot/AP-isolation |
| security-testing.md | Fuzzing, TLS audit, egress audit |
| performance-testing.md | Budgets & methodology |
| accessibility-testing.md | A11y test plan |
| release-validation-checklist.md | Ship gate |

## Project — docs/project/

| File | Purpose |
| --- | --- |
| [README.md](README.md) | Project-management index |
| development-phases.md | Phase definitions |
| milestones.md | M0–M8 |
| task-breakdown.md | Work breakdown per milestone |
| risks-and-mitigations.md | Risk register |
| technical-debt-policy.md | Debt policy |
| open-decisions.md | Open decision log |
| glossary.md | Terminology |
