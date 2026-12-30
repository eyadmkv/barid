# Development phases

Related: ../ROADMAP.md · [milestones.md](milestones.md)

| Phase | Scope | Exit criteria |
| --- | --- | --- |
| 0 Planning | Docs, research, ADRs | This documentation set; peer review pass |
| 1 Spike | Rust core skeleton, FFI on both shells, manual-IP one-file transfer | M1 exit: interop demo + conformance scaffold (testing-strategy.md) |
| 2 MVP build | Discovery, pairing, multi-file, approval, progress | M2–M4 exits |
| 3 Hardening | Resume everywhere, folders, history, security passes | M5–M6 exits incl. network matrix |
| 4 Polish | Theming, a11y, onboarding, i18n-ready strings | M7 exit incl. a11y gates |
| 5 Release | Signing, stores, docs site | M8 exit: public v1.0 |
| 6 Expansion | Linux/macOS/iOS; hotspot spike; QUIC ADR | per future-platforms plan |

Rules: no phase starts with open M-exit blockers from the previous one; ADRs may be superseded only via new ADRs (adr/README.md).
