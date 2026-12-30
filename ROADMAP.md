Related: [docs/project/development-phases.md](docs/project/development-phases.md) · [docs/project/milestones.md](docs/project/milestones.md) · [docs/product/feature-prioritization.md](docs/product/feature-prioritization.md)

## Release strategy

Two first-release platforms (Android, Windows) shipped together, because each validates theother: two independent implementations of the same protocol are the strongest guarantee theprotocol spec is real. Later platforms join by consuming the same Rust core with a native UI.

## Phases

| Phase | Name | Goal | Key exit criteria | Depends on |
| --- | --- | --- | --- | --- |
| 0 | Planning (current) | Complete documentation system | All docs below exist, consistent, ADRs recorded | — |
| 1 | Protocol spike (M1) | One file, Android → Windows, manual IP, no pairing | CTP v1 handshake + transfer verified between two real devices; conformance-test scaffold passes | ADR-003, ADR-007, ADR-008 |
| 2 | MVP (M2–M4) | Daily-usable transfers | mDNS discovery; QR pairing; multi-file + folder send; receive approval; progress/pause/cancel; both directions; history | Phase 1; ADR-004, ADR-005, ADR-009, ADR-010 |
| 3 | Hardening (M5–M6) | Trustworthy under bad conditions | Interrupted-transfer recovery tested under packet loss/sleep; security checklist green; text/link sharing; transfer queue | Phase 2 |
| 4 | Polish (M7) | First public release | Accessibility pass, light/dark themes, onboarding, error UX, i18n-ready strings, release checklist | Phase 3 |
| 5 | Distribution (M8) | Installable releases | Signed Windows installer + Play-internal-track Android build; firewall/onboarding handled by installers | Phase 4 |
| 6 | Expansion | Linux, macOS, iOS; hotspot orchestration; QUIC evaluation | Per [docs/platforms/future-platforms.md](docs/platforms/future-platforms.md) | Phase 5 |

## Milestone → docs traceability

| Milestone | Requirements | Design | Verification |
| --- | --- | --- | --- |
| M1 | functional-requirements.md FR-1, FR-10 | protocol-specification.md | protocol-compatibility-testing.md |
| M2–M4 | FR-2…FR-9, FR-11…FR-14 | user-flows.md, screen-specifications.md | release-validation-checklist.md |
| M5–M6 | NFR-5…NFR-9 (non-functional-requirements.md) | error-handling-and-recovery.md | network-condition-testing.md, security-testing.md |

## Near-term decision gates

- Before M1: confirm TCP port is unassigned (IANA) — ADR-007; validate rustls+UniFFI on both toolchains.
- Before M2: on-device verification of mDNS behavior on Android hotspot networks ([docs/platforms/android.md](docs/platforms/android.md)).
- Before M5: choose license (unblocks public beta) — [LICENSE.md](LICENSE.md); finalize product name — open-decisions.md.
