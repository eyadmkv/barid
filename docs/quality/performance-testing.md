# Performance testing

Related: NFR-5..8 · budgets are targets, measured from M3 onward

## Budgets (targets, not claims)

| Metric | Target (gigabit LAN) | Hotspot LAN (realistic expectation, validated not assumed) |
| --- | --- | --- |
| Throughput, single session | ≥ 80% of iperf3 TCP baseline between same pair | ≥ 60% of local baseline |
| Throughput, 2 sessions | ≥ 70% aggregate | ≥ 50% aggregate |
| Time-to-first-byte after OFFER_ACK | ≤ 1.5 s | ≤ 3 s |
| Discovery latency (healthy LAN) | ≤ 3 s | ≤ 5 s |
| Sender CPU (Rust hashing) | ≤ 25% of one core at ~200 MB/s | — |
| Receiver memory per active session | ≤ 64 MiB steady-state | — |
| Idle (no session) | no polling; 0% CPU steady-state | battery: < 1%/h Android background drain (goal) |

## Method

iperf3 baseline per environment → engine runs → deltas; chunk pipeline depth (1/2/4/8) swept; SHA acceleration verified per platform before claiming hash-cost neutrality (ADR-008). Regression gate: M3+ releases must not regress throughput > 10% vs previous release.
