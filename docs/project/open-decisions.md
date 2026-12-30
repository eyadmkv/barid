# Open decisions

| # | Decision | Options | Blocked by | Target |
| --- | --- | --- | --- | --- |
| O-1 | Product name (repo codename "Caring" in use) | Keep Caring · new name (criteria: trademark search, domain/handle availability, no collision with existing apps) | trademark/availability research | M5 |
| O-2 | License | MIT · Apache-2.0 · GPL-3.0 · dual | contributor/community input; iOS Store plans | M5 ([../../LICENSE.md](../../LICENSE.md)) |
| O-3 | Port verification | Confirm 52525/TCP + 52526/UDP unassigned in IANA; else renumber before v1.0 | IANA registry check | before M1 exit |
| O-4 | Hotspot orchestration scope | v1.x Android LocalOnlyHotspot spike · defer entirely | on-device spike results | M5+ |
| O-5 | Windows signing | EV cert · Azure Trusted Signing | cost/availability | M7 |
| O-6 | Verify-word visualization | emoji codes · word codes · hex-only | UX research | M4 |
| O-7 | QUIC transport | add as CTP capability in future ADR | real-world throughput data | post-v1.0 |

Each decision, once made, gets an ADR (if architectural) or an entry in the relevant doc with date + rationale.
