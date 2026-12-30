# ADR-011: Protocol versioning & compatibility policy

Status: Accepted · Date: January 2026

## Context

Two first-party platforms now; third-party and future clients later. Breakage between versions must be explicit, not accidental.

## Decision

- BTP frames carry version (sender's current) and minVersion (lowest it accepts) in HELLO.
- Negotiation: connection proceeds at min(maxPeerVersion, minVersion) intersection; if empty → ERR 5001 with supported range payload, UI shows "update Barid" guidance.
- Evolution rules:
  Additive (new optional fields, new frame types flagged in capabilities) → minor bump; older peers ignore unknown capability flags and optional fields (unknown JSON keys MUST be ignored).
- Breaking (framing change, semantic change) → major bump; old peers refuse via 5001 rather than misparse.
- Both first-party apps ship N and N−1 protocol support during any transition.
- The spec itself is versioned: docs/protocol tagged BTP/1.x; conformance vectors are pinned per minor version (protocol-compatibility-testing.md).

## Consequences

- ✅ Independent implementations get an explicit contract; downgrade attacks surface as 5001, never silent.
- ⚠️ Discipline required: every PR touching docs/protocol/ declares additive/breaking in the ADR or PR template (../../CONTRIBUTING.md).
