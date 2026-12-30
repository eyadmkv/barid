# Product Requirements Document (PRD)

Status: Approved for planning · Product: Caring (working title) · Version: 1.0 · Related: VISION.md · [scope-and-non-goals.md](scope-and-non-goals.md)

## 1. Problem

Moving files between a user's own devices, or to a device physically nearby, currently forces abad trade: use a cloud service (privacy + connectivity cost), a cable (friction), or ad-supportedLAN tools (trust cost). Existing offline tools leave gaps: discovery/pairing friction, weakrecovery when transfers fail, and platform support skew.

## 2. Product definition

A free, offline-first, cross-platform application that discovers nearby devices, pairs them inseconds, and transfers files, folders, text, and links directly over the local network — withuser-approved receives, verified integrity, and resumable transfers. No accounts, no cloud, no ads.

## 3. Goals & success metrics

| Goal | Metric (target, measured locally — no telemetry) |
| --- | --- |
| Effortless pairing | New device paired & first file received in < 60 s of first launch (usability test) |
| Reliable transfers | ≥ 95% of interrupted transfers fully recoverable via resume in field-test matrix (network-condition-testing.md) |
| Trustworthy | Zero unapproved-byte scenarios: no file data ever accepted before user approval (test-enforced) |
| Performant | Saturate typical Wi-Fi 5 link throughput within 10% on LAN (see performance-testing.md budgets) |
| Protocol independence | External developer implements interoperable client from spec alone (conformance suite passes) |

## 4. Requirements

Normative lists: [functional-requirements.md](functional-requirements.md) (FR-1…FR-24),[non-functional-requirements.md](non-functional-requirements.md) (NFR-1…NFR-14). Prioritization:[feature-prioritization.md](feature-prioritization.md). Acceptance: [acceptance-criteria.md](acceptance-criteria.md).

## 5. Platform commitments

Android + Windows first (rationale: ADR-002);Linux/macOS/iOS designed-for but deferred (future-platforms.md).

## 6. Constraints

Fully offline; no accounts/cloud/ads/telemetry ([../README.md](../README.md) principles);protocol must be implementable without our code; platform permission realities are binding([../platforms/permissions-and-os-restrictions.md](../platforms/permissions-and-os-restrictions.md)).

## 7. Risks summary

Top risks live in [../project/risks-and-mitigations.md](../project/risks-and-mitigations.md);the architecture-level ones are Android background/hotspot variability, Windows firewall first-runfriction, and LAN attacker exposure — each has documented mitigations in the security architecture.

## 8. Out of scope

See [scope-and-non-goals.md](scope-and-non-goals.md) — notably: internet-based relay, messaging,media playback, and any ad/content ecosystem.
