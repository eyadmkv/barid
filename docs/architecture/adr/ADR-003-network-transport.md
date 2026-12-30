# ADR-003: Network transport — TLS 1.3 over TCP; QUIC deferred

Status: Accepted · Date: January 2026

## Context

Transfers run device-to-device on Wi-Fi/LAN, including phone-hotspot networks. Candidate transports: TCP, QUIC (UDP), HTTP/1.1+TLS (LocalSend-style), WebSocket+TLS.

## Requirements

- Universal reachability on LAN/hotspot networks (hospitable to restrictive APs).
- TLS 1.3 with certificate pinning; efficient large-file streaming; resumability.
- Cross-platform: Rust on Android/Windows now; iOS/Linux later.

## Options compared

| Criterion | TCP+TLS (rustls) | QUIC (quinn/MsQuic) | HTTP/1.1+TLS | WS+TLS |
| --- | --- | --- | --- | --- |
| Reachability on hostile/hotspot APs | Best (TCP universally allowed) | UDP sometimes blocked/deprioritized | Best | Best |
| Multiplexing streams | App-level (planned per-session concurrency via ordered chunk interleave) | Native streams | Request-scoped | Messages |
| Handoff on IP change (Wi-Fi↔hotspot) | No (session resume compensates — ADR-009) | Connection migration (nice-to-have) | No | No |
| Implementation cost (Rust, mobile) | Low (rustls mature) | Higher (UDP sockets + platform variance; NDK) | Medium (HTTP server stacks) | Medium |
| Throughput on LAN | Excellent single-stream; N connections scale | Excellent | Excellent | Good |
| 0-RTT resumption benefit on LAN | Marginal | Marginal | — | — |

QUIC's headline wins (0-RTT, no HoL blocking, connection migration) target lossy internet paths, not LANs; while UDP reachability is genuinely worse on hotspot/AP-isolated networks — the exact environments we must serve (verified concern in hotspot literature and LocalSend's TCP choice as prior art). QUIC also drags in NDK/MsQuic platform variance.

## Decision

TLS 1.3 over TCP (rustls in core; blocking-free tokio streams), framed per message-formats.md. Throughput scaling uses parallel chunk pipelines on one connection + optional second connection (capability-negotiated), not a protocol change. QUIC is deferred: the BTP version byte and capability flags reserve room (transport: quic) so a future ADR can add QUIC without breaking v1 peers.

## Consequences

- ✅ Maximum reachability; simplest correct security story; one code path on all platforms.
- ✅ Resume mechanism (not transport) owns recovery from IP changes — and must be excellent (test: network-condition-testing.md).
- ⚠️ If real-world testing shows throughput ceilings on Wi-Fi 6 hotspots, revisit via new ADR with QUIC as primary candidate.

## Sources

LocalSend protocol docs (localsend.org, accessed Jan 2026); RFC 9000 (QUIC, accessed Jan 2026); .NET System.Net.Quic/MsQuic docs (learn.microsoft.com, accessed Jan 2026)
