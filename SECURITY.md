# Security policy

Related: [docs/architecture/security-architecture.md](docs/architecture/security-architecture.md) · [docs/protocol/security-requirements.md](docs/protocol/security-requirements.md) · [docs/quality/security-testing.md](docs/quality/security-testing.md)

## Reporting a vulnerability

- Do not open a public issue.
- Use GitHub Private vulnerability reporting on this repository (Security tab → Report a vulnerability).
- Include: affected component (protocol / Android / Windows / docs), reproduction steps or proof-of-concept, impact assessment, and suggested fix if available.
- Expect an initial response within 7 days. We will coordinate a fix and disclose publicly after a fixed version ships (target: 90-day disclosure window, flexibly shortened if actively exploited).

## Scope

| In scope | Out of scope |
| --- | --- |
| CTP protocol flaws (auth bypass, MITM, replay, downgrade) | Vulnerabilities in third-party OS/network stacks outside our dependency chain |
| Pairing/trust-store weaknesses | Attacks requiring physical access to an unlocked device |
| Path traversal, zip-slip, malicious-filename handling | Social engineering of the user into approving a malicious transfer (mitigated by UX, reported anyway) |
| Dependency vulnerabilities in the Rust core / platform shells | DoS by saturating the local network from outside the LAN |
| Documentation that overstates guarantees | The absence of features (e.g., no encryption to bypass) |

## Security-related project practices

- No network egress by design: the app performs no internet connections; releases must pass an egress audit (release-validation-checklist.md).
- Threat model maintained in [docs/architecture/security-architecture.md](docs/architecture/security-architecture.md) — every architectural PR that affects trust, pairing, or transfer must update it.
- Fuzzing required for all protocol frame parsers before beta (security-testing.md).
- Least privilege: platform permission requests are individually justified in docs/platforms/permissions-and-os-restrictions.md.
- No silent auto-accept: incoming transfers from unpaired devices always require explicit user approval.
- Coordinated versions: protocol security fixes bump the protocol version and are documented in versioning-and-compatibility.md.
