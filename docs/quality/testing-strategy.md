# Testing strategy

Related: [../architecture/system-architecture.md](../architecture/system-architecture.md) (layers tested top-down inverted: core first)

## Pyramid

| Level | Target | Tooling (planned) |
| --- | --- | --- |
| Unit | Rust core: framing, manifest hash, sanitizer, resume math, trust logic | cargo test; property tests (proptest) for sanitizer/chunk math |
| Contract | BTP conformance vectors | golden-vector harness ([protocol-compatibility-testing.md](protocol-compatibility-testing.md)) |
| Integration | Core+adapters on-device: discovery, FGS, storage | instrumented Android tests; Windows integration runner |
| E2E | Two real devices, scripted scenarios | device farm + scripted peer app |
| Security | fuzz + audit + egress | cargo-fuzz, TLS config scan ([security-testing.md](security-testing.md)) |
| Performance | budgets | [performance-testing.md](performance-testing.md) |
| A11y | AA passes | [accessibility-testing.md](accessibility-testing.md) |

## Environments

- Loopback lab: two core instances on one machine (fast CI feedback).
- Container LAN: Linux containers with netem (loss/latency/dup) between them.
- Real device pair: Android + Windows on Wi-Fi, hotspot, and isolated network.
- OEM stress: aggressive battery manager device (Android matrix).

## Gates

- M-exit gates live in [../project/milestones.md](../project/milestones.md); release gate = [release-validation-checklist.md](release-validation-checklist.md).
- No merge may lower conformance-vector coverage; security-critical parsers require fuzz seeds in-repo.
