# Architecture Decision Records

Every significant decision is recorded here. Statuses: Accepted (binding for planning; may be superseded), Proposed (needs validation/spike), Pending.

| ADR | Decision | Status |
| --- | --- | --- |
| ADR-001 | Windows stack: Tauri 2 shell over the Rust core (supersedes WinUI 3 + .NET, January 2026) | Accepted (validation spike before M1 exit) |
| ADR-002 | Shared Rust core + native UIs (UniFFI) | Accepted |
| ADR-003 | Transport: TLS 1.3 over TCP; QUIC deferred | Accepted |
| ADR-004 | Discovery: mDNS/DNS-SD primary + UDP probe + QR direct fallbacks | Accepted |
| ADR-005 | Pairing: QR fingerprint exchange + TOFU + explicit approval | Accepted |
| ADR-006 | TLS 1.3, Ed25519 self-signed device identity, SHA-256 fingerprint pinning | Accepted |
| ADR-007 | Custom binary-framed protocol (CTP) instead of HTTP/REST | Accepted |
| ADR-008 | Fixed 512 KiB chunks, per-chunk + whole-file SHA-256 | Accepted |
| ADR-009 | Receiver-authoritative, chunk-granular resume | Accepted |
| ADR-010 | Android: FGS dataSync only during active sessions; no background receive | Accepted |
| ADR-011 | Protocol versioning: version/minVersion negotiation, additive evolution | Accepted |

Not yet ADRs (tracked in [../../project/open-decisions.md](../../project/open-decisions.md)): license, hotspot orchestration scope, multi-device fan-out design. ADR template: Context → Requirements → Options → Trade-offs → Decision → Consequences → Sources.
