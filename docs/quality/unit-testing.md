# Unit testing (scope)

Related: [testing-strategy.md](testing-strategy.md)

## Must-have unit coverage (Rust core)

| Module | Key properties |
| --- | --- |
| Framing codec | round-trip; truncation safety; oversize rejection; unknown-type skip |
| Manifest hash | canonicalization determinism across key order/whitespace |
| Filename sanitizer | traversal, unicode, reserved names, length clamps (property-based) |
| Chunk math | boundaries, last chunk, resume offset arithmetic (property-based) |
| Resume bitmap | holes, contiguity, merge after retransmit |
| Trust store | pin match/mismatch, revoke semantics, fingerprint compare (constant-time path) |
| Version negotiation | intersection logic, 5001 payload |
| History model | retention, outcome mapping |

## Platform-side units (thin, by design)

Android: ViewModel state reductions, permission flow state machines. Windows: core-event forwarding into the web UI, settings mapping.

## Standards

- Coverage target: ≥ 85% lines / ≥ 80% branches in core crates (goal, tracked, not yet measured).
- Every bug fix adds a regression unit; security fixes add a conformance vector too.
