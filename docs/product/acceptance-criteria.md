# Acceptance criteria

Format: Given/When/Then. Each maps to FR IDs in [functional-requirements.md](functional-requirements.md) and is testable per [../quality/testing-strategy.md](../quality/testing-strategy.md).

## Pairing & discovery

- AC-P1 (FR-14): Given two devices on the same LAN with the app open, When the sender opens the send screen, Then receiver appears ≤ 3 s (goal) with correct name/type; And disappears ≤ 60 s after receiver leaves the network.
- AC-P2 (FR-15): Given an unpaired receiver, When sender scans its QR code, Then connection uses embedded fingerprint; a proxy MITM between them causes visible failure (AC-S2).
- AC-P3 (FR-16): Given discovery blocked by AP isolation (simulated), When user enters receiver IP:port manually, Then transfer succeeds identically to discovered flow.
- AC-P4 (FR-19): Given a paired device, When user taps Forget, Then subsequent connections require re-approval and no cached trust is honored.

## Transfer

- AC-T1 (FR-1,2): Given 200 mixed files (1 KB–2 GB), When sent in one session, Then all arrive with correct bytes (SHA-256 verified) and per-file states end verified.
- AC-T2 (FR-3): Given a 3-level folder with an empty dir and unicode names, When transferred, Then receiver reconstructs structure byte-identically, empty dirs included.
- AC-T3 (FR-6): Given an 8 GB file, When transferred, Then no size-related failure occurs and memory use stays within budget (performance-testing.md).
- AC-T4 (FR-9): Given an active session, When sender pauses 30 s then resumes, Then receiver continues at correct offset; hashes still verify.
- AC-T5 (FR-10): Given airplane-mode toggle mid-transfer, When connectivity returns ≤ 5 min, Then session auto-resumes (policy: 3 attempts, backoff) without user re-approval; Else surfaces retry action.
- AC-T6 (FR-12): Given a corrupted chunk (bit-flip injected), Then transfer fails verification for that file with a precise error; no partial silent corruption completes.
- AC-T7 (FR-18): Given unpaired sender, When it offers files, Then receiver shows approval sheet before any file byte is transmitted (verified by protocol trace).
- AC-T8 (FR-11): Given completed + failed + canceled sessions, Then history lists each with correct outcome, peer, and re-send works from history.

## Security

- AC-S1: Given any connection attempt, When TLS fingerprint doesn't match paired identity, Then session aborts with code 2001 (trace-verified).
- AC-S2: Given a MITM proxy, When unpaired client connects, Then pinned/QR-verified flows fail closed; TOFU flow shows fingerprint and requires explicit confirm.
- AC-S3: Given offer with path: "../../etc/x", Then receiver rejects with 3005 and sanitizes; fuzzed manifests never escape destination root.
- AC-S4 (NFR-1): Given a release build on both platforms, When exercised across all flows with egress monitoring, Then zero non-LAN packets originate from the app other than the update-manifest fetch.

## UX baseline

- AC-U1 (NFR-9): Every failure state renders a specific message + one primary action (retry/manual/help) — checklist in screen-specifications.md.
- docs/architecture/
