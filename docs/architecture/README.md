# Architecture documentation

Related: [system-architecture.md](system-architecture.md) · ADR index · [../protocol/protocol-overview.md](../protocol/protocol-overview.md)

## Contents

| Document | Question it answers |
| --- | --- |
| [system-architecture.md](system-architecture.md) | What are the parts and how do they relate? (context + container diagrams) |
| [adr/README.md](adr/README.md) | Which decisions were made, why, and their status |
| [android-architecture.md](android-architecture.md) | How is the Android app structured around the core? |
| [windows-architecture.md](windows-architecture.md) | How is the Windows app structured around the core? |
| [cross-platform-architecture.md](cross-platform-architecture.md) | How is logic shared without sharing UI? |
| [networking-architecture.md](networking-architecture.md) | How do connections, interfaces, and hostile networks work? |
| [discovery-architecture.md](discovery-architecture.md) | How do devices find each other, and what when mDNS fails? |
| [transfer-engine.md](transfer-engine.md) | How are sessions, queues, and resumes managed? |
| [data-and-storage.md](data-and-storage.md) | What is persisted where, and for how long? |
| [security-architecture.md](security-architecture.md) | What do we defend against, and how? |
| [error-handling-and-recovery.md](error-handling-and-recovery.md) | What happens when things fail? |
| [platform-compatibility-matrix.md](platform-compatibility-matrix.md) | What works where, now and planned? |

## Architectural invariants (every doc must respect these)

- Core owns protocol truth. Platform shells never implement wire logic (ADR-002).
- Approve before bytes. The protocol cannot deliver file data before an OFFER_ACK (protocol spec).
- TLS 1.3 only. No plaintext mode exists (ADR-006).
- Receiver-authoritative resume. The receiver's persisted state defines progress (ADR-009).
- Zero egress apart from the update check. No component may open a non-LAN connection other than the signed update-manifest fetch on his own site (NFR-1, DECISIONS.md).
