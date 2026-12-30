# Versioning & compatibility

Status: normative · Related: ADR-011

## Version model

- BTP/<major>.<minor>. Frame carries version (full) + minVersion (floor) in HELLO.
- v1.0 is the current draft; both first-party apps ship N and N−1 minor support during transitions.

## Compatibility classes

| Change | Class | Example |
| --- | --- | --- |
| New optional JSON key | additive | OFFER.comment |
| New capability flag | additive | "zipPassthrough" |
| New frame type | additive (ignored by old peers — §3.5) | THUMB |
| New required field | breaking → major | OFFER.iv |
| Semantic change to existing frame | breaking → major | chunk ordering |
| Error code additions | additive | 3011 |
| Security-relevant change | breaking → major + coordinated disclosure ([../../SECURITY.md](../../SECURITY.md)) | cipher policy |

## Negotiation rules

- effective = min(a.version, b.version); proceed iff effective ≥ max(a.minVersion, b.minVersion) else ERR 5001.
- Peers MUST ignore unknown JSON keys and skip unknown frames — this is mandatory, not polite.
- A peer MUST NOT claim capabilities it does not implement (conformance suite checks this).

## Spec governance

- docs/protocol/ is the single normative source; every change = PR + ADR (if decision-level) + updated conformance vectors, tagged BTP/1.x ([../quality/protocol-compatibility-testing.md](../quality/protocol-compatibility-testing.md)).
- Golden vectors are version-pinned; a vector set defines exactly one minor version.
