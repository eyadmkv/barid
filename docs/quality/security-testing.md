# Security testing

Related: [../architecture/security-architecture.md](../architecture/security-architecture.md) · [../protocol/security-requirements.md](../protocol/security-requirements.md) · [../../SECURITY.md](../../SECURITY.md)

## Planned test classes

| Class | Method | Gate |
| --- | --- | --- |
| Parser fuzzing | cargo-fuzz on framing, manifest JSON, filename sanitizer, QR payload parser; seeds = attack corpus | No crash/hang on 24 h CI fuzz run per release |
| TLS audit | rustls config review; external scan of listener (test build) | TLS 1.3-only; no weak ciphers; cert/fingerprint behavior per spec |
| MITM sims | proxy tools between devices: unpaired TOFU, paired pin, pairing token reuse, fingerprint swap | AC-S1/S2 pass; fail-closed verified |
| Authorization | protocol traces proving no byte precedes OFFER_ACK (AC-T7); auto-receive policies honored | trace assertions in conformance harness |
| Traversal/zip-slip | corpus attacks on manifests + folder mode | AC-S3; sanitizer property tests |
| Replay | capture/replay sessions; token reuse; nonce reuse attempts | all rejected (2xxx/3xxx codes) |
| Egress audit | release builds on both platforms, all flows exercised, packet capture | zero non-LAN destinations other than the update-manifest fetch (AC-S4, NFR-1) |
| Dependency review | cargo audit + platform dependency review in CI | no known-vulnerable deps at release |

## Reporting

Findings → private advisory → fix → regression vector + fuzz seed added. Public disclosure per ../../SECURITY.md timeline.
