# Network condition testing

Related: [../architecture/error-handling-and-recovery.md](../architecture/error-handling-and-recovery.md) · ADR-009

## Condition matrix

| ID | Condition | Injection | Pass criteria |
| --- | --- | --- | --- |
| N-1 | 1% packet loss, 20 ms jitter | netem on container LAN | completes; ≤ 3 chunk retransmits/file |
| N-2 | 10% loss bursty | netem | resumes; no stuck sessions |
| N-3 | 30 s blackout mid-transfer | link down | auto-resume ≤ 5 min window works (AC-T5) |
| N-4 | Wi-Fi ↔ hotspot switch | device roam | fingerprint-bound resume succeeds |
| N-5 | Android hotspot as host; PC client | real devices | discovery or fallback works; transfer completes |
| N-6 | PC hotspot as host; Android client | real devices | same |
| N-7 | AP isolation on | managed AP | honest failure UX; QR/IP path documented |
| N-8 | Receiver sleep (suspend) mid-transfer | laptop suspend | resumes after wake |
| N-9 | Sender FGS killed (OEM) | device matrix | receiver waits → resume; no corruption |
| N-10 | 8 GB single file over all above | — | no size failures; memory bounded ([performance-testing.md](performance-testing.md)) |

## Instruments

iperf3 baseline per environment (context only, not a product claim); engine logs (hashes/metadata only); automated scenario runner in the container lab; manual scripts for device rows.
