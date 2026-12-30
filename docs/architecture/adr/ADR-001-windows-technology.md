# ADR-001: Windows desktop technology

Status: Accepted (planning) — validation spike required before M1 exit · Date: January 2026

## Context

Windows is a first-release platform. The choice determines UI nativeness, packaging, and howeasily the Rust core integrates. The brief requires evaluating technologies objectively ratherthan defaulting to a cross-platform UI framework.

## Requirements

- Native Windows 11 look/feel, light+dark, accessibility (UIA).
- Consumes the Rust core via C FFI; no managed-server dependency.
- Signed installer; background networking without app-store restrictions.
- Long-term viability (Microsoft-backed or thriving OSS).

## Options

| Option | Nativeness | Core interop | Packaging | Risk |
| --- | --- | --- | --- | --- |
| WinUI 3 / .NET 8 | ★★★ (Mica, native controls, Fluent) | C-FFI via P/Invoke — simple | MSIX/Store, Inno, winget | WinUI 3 packaging quirks (documented by MS); Windows-only (acceptable: other platforms get native UIs) |
| WPF + .NET 8 | ★★ (mature, dated default look) | Same as above | Mature | Off-fluent look on Win11 |
| Avalonia | ★★ | Same | Good | Third-party stack; own Fluent theme approximations |
| Flutter Desktop | ★★ (own rendering) | FFI | Good | Draws entire UI (not native controls); LocalSend's choice — we deliberately differ to stay native-first |
| Tauri 2 | ★★ (web UI) | Rust-native (synergy!) | NSIS/MSI | Web-UI accessibility/perf overhead; two UI paradigms |
| Electron | ★ | node FFI | Heavy | Memory/binary size; rejected on principle of leanness |
| Qt/C++ | ★★★ | Native | Good | Dual-language C++/Rust engineering cost; licensing care |

## Decision

WinUI 3 on .NET 8 for the Windows shell, consuming the Rust core through a C ABI. Windows isthe only XAML platform in scope, so WinUI 3's platform exclusivity costs nothing today; futureplatforms were already decided to be native (ADR-002).

## Consequences

- ✅ Most native result for the primary desktop audience; UIA accessibility; MSIX + winget distribution.
- ✅ .NET desktop app can call Rust via P/Invoke without a runtime bridge.
- ⚠️ Spike M1 must validate: WinUI 3 unpackaged vs MSIX trade-offs, FFI marshaling of async events into the UI thread, and WebView2-free UI (no web content anywhere).
- ⚠️ If the spike fails (e.g., FFI eventing friction), fallback is Avalonia — decision would be superseded by a new ADR.

## Sources

- Microsoft, "Windows App SDK / WinUI 3" docs — developer.microsoft.com/windows/apps (accessed Jan 2026)
- Microsoft, ".NET desktop with WinUI" guidance (accessed Jan 2026)
