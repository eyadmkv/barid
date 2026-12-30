# Non-functional requirements

Verification methods per row are defined in [../quality/testing-strategy.md](../quality/testing-strategy.md). Numbers are targets/goals, not measured claims.

| ID | Category | Requirement | Verification |
| --- | --- | --- | --- |
| NFR-1 | Privacy | App performs no internet egress except the signed update-manifest fetch on his own site (DECISIONS.md); no analytics/tracking libraries of any kind | Static dependency audit + egress test (security-testing.md) |
| NFR-2 | Security | TLS 1.3 on every connection; no plaintext fallback; fingerprints pinned | TLS audit + negative tests |
| NFR-3 | Security | No file byte is accepted before explicit approval (unpaired) or policy-approved receive (paired) | Protocol state machine tests |
| NFR-4 | Reliability | Transfer state survives process kill, sleep, and network switch; resumable at chunk granularity | network-condition-testing.md |
| NFR-5 | Performance | Meet throughput budgets (≥ 80% of iperf3 baseline between the two devices on gigabit LAN; no regression vs. single-stream baseline) | performance-testing.md |
| NFR-6 | Performance | Discovery results appear ≤ 3 s after scan start on healthy Wi-Fi (goal) | Integration test |
| NFR-7 | Efficiency | Idle resource use negligible: no polling loops; listeners only while enabled; Android FGS only during active sessions | Profiling |
| NFR-8 | Battery | Android: transfers pause when OS enforces restrictions; no wake-locks beyond active session | Device matrix test |
| NFR-9 | UX | All error states offer a next action (retry / manual IP / help) — error taxonomy | UX review + accessibility-testing.md |
| NFR-10 | Accessibility | WCAG 2.1 AA parity for contrast, focus order, screen-reader labels on both platforms | accessibility.md + testing |
| NFR-11 | Portability | Protocol implementable from spec alone in any language; conformance vectors published | Conformance suite |
| NFR-12 | Consistency | Same information architecture on all platforms; divergence only per platform-ux-considerations.md | Design review |
| NFR-13 | Data hygiene | No unbounded growth: history/partial-file retention policies enforced ([../architecture/data-and-storage.md](../architecture/data-and-storage.md)) | Storage tests |
| NFR-14 | Maintainability | Platform shells stay thin: ≥ 80% of transfer/protocol logic in core (goal, enforced by review) | Architecture review |

Assumption to validate on-device: NFR-5/6 on hotspot networks may be lower; hotspot behavior is explicitly a test condition, not a guarantee.
