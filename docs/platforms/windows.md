# Windows — requirements & implementation plan

Status: Accepted (planning) · Related: ADR-001 · windows-architecture.md

## Verified constraints (learn.microsoft.com, accessed Jan 2026)

| Constraint | Consequence |
| --- | --- |
| Inbound connections need firewall allow rules; SmartScreen/AV may flag unsigned installers | Installer registers Private-profile rule; signing planned M5; docs for portable mode |
| Dnssd (WinRT) usable from a desktop app; the OS TLS stack cannot be relied on (Schannel defaults vary by build) | Dnssd adapter called from the Rust backend; TLS handled by rustls in the core, not Schannel (ADR-006) |
| Mobile Hotspot controllable via NetworkOperatorTetheringManager | Future spike only (compatibility matrix) |
| Store/MSIX identity requirements | Not applicable: a plain .exe with an NSIS installer, installed per-user, downloaded from his own site ([installation-and-distribution.md](installation-and-distribution.md)) |

## Implementation plan

- M1: Tauri shell with the core linked in; manual-IP one-file transfer; spike checklist (windows-architecture.md).
- M2: Dnssd discovery, QR display + code entry, approval UX, drag-drop send.
- M3: folders, resume, history; tray 🔶.
- M4: theming, accessibility (keyboard, Narrator, Accessibility Insights), settings.
- M5: signing (EV or Azure Trusted Signing decision then), NSIS installer output, winget manifest PR.

## Minimum test matrix

Windows 10 21H2 + Windows 11 (firewall prompt paths, Dnssd), Ethernet+Wi-Fi mixed LAN, hotspot-as-client, Defender first-run behavior.
