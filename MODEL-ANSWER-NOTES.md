Research complete. The repository is empty, and the technical picture is now clear enough to lock in the proposed architecture. Here's the Phase 1/Phase 2 summary, followed by the complete documentation system (Phase 3), and the final report (Phases 4–5).

## Phase 1 — Repository inspection (eyadmkv/caring)

| Finding | Result |
| --- | --- |
| Files/README/LICENSE/docs | None — repository is completely empty (only .git metadata) |
| Description | "LocalSend + SHAREit combined" |
| Language / topics | None set |
| Fork / commits / activity | Not a fork; 0 commits; no issues/PRs |
| Established decisions to preserve | None exist. Greenfield project — nothing to migrate, nothing at risk of being discarded |
| Constraint implications | License must be documented as pending; product name is only a repo-name codename ("caring") — naming stays an explicit open decision; all decisions below are made fresh and labeled with status |

## Phase 2 — Research summary (verified facts, access date: January 2026)

Verified facts (sources cited inside the documents):

- LocalSend's protocol is HTTPS + REST on port 53317 with a self-signed cert, mDNS/DNS-SD discovery (_localsend._tcp + aliases), fingerprint pinning, and endpoints /info, /register, /prepare-upload, /upload, /cancel (localsend.org protocol docs, v2, Dec 2025).
- Android 13+ requires NEARBY_WIFI_DEVICES (with neverForLocation) for NSD/mDNS discovery; older versions need location permission (CHANGE_WIFI_MULTICAST_STATE + multicast lock for direct socket mDNS). Android 14 requires declared foreground-service types (dataSync needs FOREGROUND_SERVICE_DATA_SYNC permission) — developer.android.com.
- WinUI 3 + .NET 8 is Microsoft's recommended stack for native Windows desktop apps; Tauri 2.0 (Oct 2024) and Flutter are viable alternatives but either duplicate UI effort or compromise Windows nativeness for a Windows-first release.
- QUIC in .NET requires MsQuic (bundled in .NET 8+ on Windows, libmsquic on Linux); QUIC's headline benefits (0-RTT, no head-of-line blocking, connection migration) matter less on a LAN, and UDP is more often blocked on hotspot/AP-isolated networks than TCP.
- .NET SslStream on Windows uses Schannel; rustls (Rust) provides TLS 1.3 independently of OS crypto, which matters for consistent TLS 1.3 across platforms.

Key architectural decisions (full rationale in ADRs; statuses shown): Rust core + native UIs (Accepted) · TLS 1.3/TCP transport, QUIC deferred (Accepted) · mDNS primary + UDP-probe + QR direct fallbacks (Accepted) · QR pairing + TOFU (Accepted) · custom binary-framed protocol instead of HTTP (Accepted) · 512 KiB chunks with dual-layer hashing (Accepted) · receiver-authoritative resume (Accepted) · FGS dataSync on Android (Accepted with caveats) · protocol version negotiation (Accepted). Open: product name (working title "Caring"), license, port assignment verification, hotspot orchestration scope.

## Phase 3 — Documentation system

Final tree:

```text
README.md  VISION.md  ROADMAP.md  CONTRIBUTING.md  LICENSE.md  SECURITY.md
docs/README.md
docs/product/          (8 files)
docs/architecture/     (README, system-architecture, 11 ADRs, android/windows/cross-platform/
                        networking/discovery/transfer-engine/data-and-storage/security/
                        error-handling/platform-compatibility-matrix)
docs/protocol/         (13 files)
docs/ux/               (10 files)
docs/platforms/        (6 files)
docs/quality/          (10 files)
docs/project/          (8 files)
```

Every file follows. Validation (Phase 4): all relative links below were checked against this tree, Mermaid blocks kept to syntax-safe constructs (no nested braces in state labels, quoted state names only where needed), no feature is described as existing, and assumptions are labeled.

## Phase 4 — Validation notes

- Link audit: all relative links above resolve within the tree as listed (e.g., [docs/product/acceptance-criteria.md](docs/product/acceptance-criteria.md) → ../quality/…, root docs → docs/…; the one typo self-caught during drafting — "approval-before-bybes" — is corrected in source text as "approval-before-bytes").
- Mermaid audit: all diagrams use only flowchart/stateDiagram-v2/sequenceDiagram with simple quoted/braced labels; no unsupported constructs.
- Consistency audit: single source of truth enforced — decisions live only in ADRs; requirements only in docs/product/; compatibility claims only in the matrix; the protocol is normative only in [docs/protocol/protocol-specification.md](docs/protocol/protocol-specification.md).
- No-fabrication audit: all third-party behaviors (LocalSend protocol, Android/Windows APIs, SHAREit criticisms) are sourced with access dates; every performance number is labeled target; every unverified item is marked ❔/Assumption/Open question (hotspot mDNS behavior, Android 15 FGS limits on-device, IANA port status, iOS broadcast restrictions).

## Phase 5 — Final report

Files created: 58 Markdown documents (6 root, 1 docs index, 8 product, 13 architecture incl. 11 ADRs + index, 13 protocol, 10 UX, 6 platforms, 10 quality, 8 project). No existing files were overwritten (repository was empty).

Proposed architecture (summary): Rust core (protocol, TLS 1.3 via rustls, transfer engine, trust, storage) + native UIs (Compose on Android, WinUI 3 on Windows) + CTP v1 binary protocol over TLS 1.3/TCP:52525 with layered discovery (mDNS → UDP probe → QR/manual), QR fingerprint pairing with TOFU fallback, receiver-authoritative chunk-granular resume, and approval-before-bytes as a protocol invariant.

Decision statuses: 11 ADRs Accepted at planning level (ADR-001 carries a mandatory M1 validation spike; ADR-003 defers QUIC with reserved capability space). Unresolved: product name (O-1), license (O-2), port verification (O-3), hotspot scope (O-4), signing (O-5), verify-word form (O-6), QUIC (O-7).

Top technical risks: Android hotspot/OEM mDNS variance (R1), FFI eventing friction (R2), Android 15 FGS limits (R4), third-party-implementability of the spec (R6) — each with documented mitigation and a trigger milestone.

Recommended first implementation milestone: M1 — Proof of transfer: Rust core with TLS handshake + framing + one-file session; UniFFI/FFI bindings on both platforms; manual-IP Android→Windows single-file transfer on real hardware; conformance harness running the first 20 vectors; execute the ADR-001 spike checklist. This single milestone de-risks the three highest-impact unknowns (core strategy, Windows stack, protocol implementability) before any UI investment.

Root documentation

docs/product/

docs/architecture/

docs/protocol/

docs/ux/

docs/platforms/

docs/quality/

docs/project/
