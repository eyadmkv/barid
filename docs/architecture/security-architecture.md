# Security architecture & threat model

Status: Accepted · Related: ADR-005/006 · [../protocol/security-requirements.md](../protocol/security-requirements.md) · SECURITY.md

## Assets & boundaries

| Asset | Boundary |
| --- | --- |
| User files (in transit + at rest on receiver) | Device perimeter; LAN as transport |
| Device identity key + trust store | App-private storage |
| Transfer approvals / trust decisions | User is the authority |
| Network | Assumed hostile — shared Wi-Fi, ARP-spoofable L2, passive sniffers |

## Threats and controls

| # | Threat | Control | Residual risk (honest) |
| --- | --- | --- | --- |
| T1 | Passive LAN eavesdropping | TLS 1.3 (rustls) on every byte; no plaintext mode exists | Negligible absent TLS impl bug |
| T2 | Active MITM on unpaired first connection | QR fingerprint exchange (out-of-band); TOFU shows fingerprint + explicit confirm; paired pins enforced (abort 2001) | If user pairs over manual IP and approves blindly during an active MITM, attacker could impersonate — mitigated by loud fingerprint UI + verify-word screen; documented limitation |
| T3 | Device impersonation (fake "Alice") | Fingerprint is identity; discovery name spoofing shows as fingerprint mismatch → warning + re-verify ([discovery-architecture.md](discovery-architecture.md)) | User ignoring warnings |
| T4 | Unauthorized incoming transfer | Approval-first protocol: no file data precedes OFFER_ACK; auto-receive off by default; unpaired always manual | Social engineering user into approving |
| T5 | Replay of recorded frames | TLS record layer binds frames to session keys; control frames carry sessionId + nonce; resume queries are bound to pinned peer + manifest hash | Negligible |
| T6 | Malicious file contents | We are a pipe: no execution, no preview of unknown types, integrity hashing only; OS scanners remain user's protection | Out of scope by design — documented |
| T7 | Path traversal / zip-slip via filenames & folder structure | Sanitizer (reject .., absolute, reserved names, control chars); receiver re-roots everything into destination; fuzz target on manifest parser | Parser bug → fuzzed pre-release |
| T8 | Resource exhaustion (flooding offers/chunks) | Rate-limit offers per peer; chunk-window flow control; approval gate blocks data floods; per-peer connection cap | LAN-wide DoS outside app scope |
| T9 | Downgrade/protocol confusion | version/minVersion negotiation; refuse-and-report (5001), never reinterpret (ADR-011) | None known |
| T10 | Local privilege via temp files | .cpart in destination dir with restrictive perms; atomic rename; cleanup on cancel | Negligible |
| T11 | Stolen device exposes history/trust | Local-only data; optional app-lock (platform auth) 🔶 future; history retention caps | Physical access = game over (standard assumption) |

## Guarantees (claimable)

- No file byte reaches the receiver before explicit approval (protocol-enforced, testable: AC-T7).
- All traffic is TLS 1.3-encrypted with pinned peer identity after pairing.
- No internet egress apart from the signed update-manifest fetch on his own site (DECISIONS.md); zero third-party network services.
- Received files are byte-verified (chunk + whole-file SHA-256) or marked failed.

## Non-guarantees (stated plainly)

- We do not protect against malware payload inside an approved file.
- We do not protect a user who approves an impersonated device without verifying fingerprints.
- AP/client-isolated networks block us entirely (availability, not confidentiality).
- Physical access to an unlocked, trusting device defeats all software controls.

Every control above maps to tests in [../quality/security-testing.md](../quality/security-testing.md).
