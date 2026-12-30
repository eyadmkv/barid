# Windows — requirements & implementation plan

Status: Accepted (planning) · Related: ADR-001 · windows-architecture.md

## Verified constraints (learn.microsoft.com, accessed Jan 2026)

| Constraint | Consequence |
| --- | --- |
| Inbound connections need firewall allow rules; SmartScreen/AV may flag unsigned installers | Installer registers Private-profile rule; signing planned M5; docs for portable mode |
| Dnssd (WinRT) usable from desktop apps; .NET SslStream TLS defaults vary by OS build | Dnssd adapter; TLS handled by rustls core — not Schannel (ADR-006) |
| Mobile Hotspot controllable via NetworkOperatorTetheringManager | Future spike only (compatibility matrix) |
| Store/MSIX identity requirements | MSIX for Store+winget; Inno EXE for direct downloads ([installation-and-distribution.md](installation-and-distribution.md)) |

## Implementation plan

- M1: WinUI 3 shell + P/Invoke core host; manual-IP one-file transfer; spike checklist (windows-architecture.md).
- M2: Dnssd discovery, QR display + code entry, approval UX, drag-drop send.
- M3: folders, resume, history; tray 🔶.
- M4: Fluent theming, accessibility (UIA), settings.
- M5: signing (EV or Azure Trusted Signing decision then), MSIX+Inno CI outputs, winget manifest PR.

## Minimum test matrix

Windows 10 21H2 + Windows 11 (firewall prompt paths, Dnssd), Ethernet+Wi-Fi mixed LAN, hotspot-as-client, Defender first-run behavior.
