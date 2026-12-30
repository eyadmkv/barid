# Milestones

Related: [development-phases.md](development-phases.md) · [task-breakdown.md](task-breakdown.md)

| ID | Milestone | Scope slice | Exit criteria | Depends on |
| --- | --- | --- | --- | --- |
| M0 | Docs complete | This set | Review pass; ADR statuses agreed | — |
| M1 | Proof of transfer | Rust core (TLS+framing+one-file session), Android & Windows shells call it, manual IP | Android→Windows one-file transfer on real devices; conformance harness runs first 20 vectors; ADR-001 spike checklist green | M0 |
| M2 | Discovery & pairing MVP | mDNS both platforms, QR pairing, multi-file, approval UX | AC-P1, AC-P2, AC-T7 pass | M1 |
| M3 | Robust transfers | FGS path, folders, pause/cancel, chunk resume | AC-T2, AC-T4, N-1..N-3 pass | M2 |
| M4 | Trust & history | Trust management, history, retention | AC-P4, AC-T8 | M3 |
| M5 | Hardening | Recovery matrix full, security passes, text/link share | N-4..N-9, security gates, AC-T5/6 | M4 |
| M6 | UX completion | Themes, a11y, onboarding, error UX polish | a11y passes; AC-U1 | M5 |
| M7 | Release candidates | Signing, packages, docs | RC checklist green | M6 |
| M8 | v1.0 public | Direct distribution from his own site | channels live; license + name decided | M7 |
