# Task breakdown (M1–M3 detail; later milestones decomposed at their phase entry)

## M1 — Proof of transfer

| # | Task | Area |
| --- | --- | --- |
| 1.1 | Rust workspace: core, ffi, conformance crates | core |
| 1.2 | TLS 1.3 listener/dialer + fingerprint pin logic | core |
| 1.3 | Framing codec + HELLO/OFFER/DATA minimal set | core |
| 1.4 | Single-file session state machine + SHA-256 verify | core |
| 1.5 | UniFFI Kotlin bindings + JNI load | android |
| 1.6 | Tauri shell: core linked as a crate, events pumped into the web UI | windows |
| 1.7 | Android: debug screen "send one file by IP" | android |
| 1.8 | Windows: debug page "receive by manual start/listen" | windows |
| 1.9 | Conformance harness + first 20 vectors | quality |
| 1.10 | ADR-001 spike checklist execution | windows |

## M2 — Discovery & pairing

2.1 NsdManager adapter · 2.2 Dnssd adapter · 2.3 UDP probe + MulticastLock · 2.4 QR payload gen/scan · 2.5 pairing handshake + trust store · 2.6 device list UI (S2/S5) · 2.7 approval sheet (S4a) · 2.8 multi-file offer · 2.9 vectors set 2.

## M3 — Robust transfers

3.1 FGS dataSync integration · 3.2 folder manifests + sanitize-at-scale · 3.3 pause/cancel UX · 3.4 receiver resume state + RESUME_* · 3.5 history schema v1 · 3.6 network-condition lab (N-1..N-3) · 3.7 perf baseline harness.
