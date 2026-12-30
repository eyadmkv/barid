# Windows architecture

Status: Accepted (planning) · Related: ADR-001 · [../platforms/windows.md](../platforms/windows.md)

## Structure

```text
Caring.App (WinUI 3, .NET 8, packaged MSIX + unpackaged dev runs)
├─ Views (XAML) / ViewModels (MVVM, CommunityToolkit.Mvvm)
├─ Services: CoreHost (P/Invoke host), ToastService, PickerService, FirewallGuide
└─ caring_core (Rust cdylib, loaded via C ABI; exports ~15 functions + event callback interface)
```

## Key design points

| Concern | Decision |
| --- | --- |
| Eventing | Core emits a serialized event struct via single callback; CoreHost marshals onto the UI dispatcher; ViewModels subscribe to an IObservable queue |
| Networking | Core owns sockets (tokio) — Winsock used transparently; app does not use .NET networking for transfers |
| Discovery | Adapter wraps Windows.Networking.ServiceDiscovery.Dnssd; fallback shim Zeroconf (NuGet) if API gaps found in spike |
| Firewall | Installer registers inbound allow rule for the app, Private profile only; first-run page verifies rule and guides Public-profile choice ([../platforms/permissions-and-os-restrictions.md](../platforms/permissions-and-os-restrictions.md)) |
| Storage | %APPDATA%\Caring for state DB; receives default to Downloads\Caring, per-transfer picker available |
| Background | Desktop apps may run freely; still a visible UI/notification while a session runs; tray icon with quick receive toggle (Should-have, M5) |
| Packaging | MSIX (Store + winget) and Inno Setup EXE (direct download) outputs from one CI matrix |

## Spike checklist (before ADR-001 exits "validation")

- P/Invoke → Rust cdylib with async callback events (no deadlock on UI thread).
- Dnssd register/browse from an unpackaged desktop app.
- MSIX + loopback-free LAN sockets confirmed.
- Fluent theming: light/dark/Mica tokens map to design tokens.
