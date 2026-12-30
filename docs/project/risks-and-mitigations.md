# Risks & mitigations

| # | Risk | Likelihood | Impact | Mitigation | Trigger to revisit |
| --- | --- | --- | --- | --- | --- |
| R1 | Android hotspot mDNS unreliable per OEM | High | Medium | Layered discovery (ADR-004) + QR/IP always available; N-5 test row | M2 exit |
| R2 | FFI async/event friction (UniFFI ↔ Compose; core ↔ Tauri web UI) | Medium | High | Thin event surface; M1 spike gate; fallback: native shell (ADR-001) | M1 exit |
| R3 | Throughput below budgets on hotspot links | Medium | Medium | Pipeline tuning; multiConn capability; QUIC ADR if structural | M3 perf runs |
| R4 | Android 15 dataSync limits break long transfers | Medium | Medium | Resume-first design; chunk-size negotiation; on-device validation | M3/M5 |
| R5 | Windows firewall first-run friction kills adoption | Medium | Medium | Installer rule + first-run card + docs | M2 |
| R6 | Protocol spec ambiguity blocks third-party clients | Medium | High | Conformance vectors + external review from an independent implementer before M2 | M1 |
| R7 | Fuzzed parser reveals memory/logic flaw late | Low | High | Rust memory safety + fuzz gates from M1 | continuous |
| R8 | Play policy friction (APK sharing, permissions) | Medium | Medium | Defer APK share; curated queries; pre-review checklist | M5 |
| R9 | License/name undecided blocks public release | Low | Medium | Decision gates scheduled M5 (see open-decisions) | M5 |
| R10 | Scope creep toward SHAREit-like extras | Medium | Medium | Non-goals doc is normative; MoSCoW enforcement | every PR |

Risk process: review at each milestone exit; new risks added with owner + trigger.
