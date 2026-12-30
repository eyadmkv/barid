# Discovery architecture

Status: Accepted · Related: ADR-004 · [../protocol/discovery-specification.md](../protocol/discovery-specification.md)

## Pipeline

```mermaid
flowchart LR
A[Platform mDNS backend\nNsdManager / Dnssd] --> B[DiscoverySink adapter]
C[UDP probe 47823\nbroadcast] --> B
B --> D[Core discovery service\nfuse + dedupe + TTL]
E[QR scan / manual IP] --> D
D --> F[Device list state\nname · type · fingerprint · addresses · seen]
F --> G[UI device cards]
```

## States and semantics

| State | Rule |
| --- | --- |
| Seen (fresh) | Record age < TTL (30 s mDNS, 10 s probe) |
| Stale | TTL exceeded → grey out, exclude from send targets |
| Removed | Stale > 60 s → drop from list |
| Identity merge | Same fingerprint via mDNS + probe + QR = one device, addresses unioned |
| Name conflict | Same display name, different fingerprint → suffix auto-generated (Alice (2)) |
| Fingerprint conflict | Same name+IP, different fingerprint → security event: surface "device changed identity" warning, require re-verify ([security-architecture.md](security-architecture.md)) |

## Battery & policy

- Continuous browsing only while a discovery-capable screen is active; otherwise stop (Android).
- Probe fallback pings at 1 s interval only while the send screen is open.
- All tunables in one config block, overridable per platform adapter.

## Failure honesty

If mDNS and probe both return nothing on a network with other Barid devices (verified by receiver-side "I am available" state), UI states: "This network blocks device discovery. Use Scan QR / Enter IP." — never silently pretend the network is empty ([error-handling-and-recovery.md](error-handling-and-recovery.md)).
