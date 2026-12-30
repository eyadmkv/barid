# Integration testing (scope)

Related: [testing-strategy.md](testing-strategy.md)

## Scenarios (core + platform adapters, on-device/emulator)

| ID | Scenario |
| --- | --- |
| I-1 | NsdManager register/browse ↔ Dnssd browse on same LAN (and vice versa) |
| I-2 | UDP probe announce/reply with MulticastLock lifecycle |
| I-3 | FGS start/stop around sessions; notification actions (pause/cancel) reach engine |
| I-4 | MediaStore/SAF save of received file; .cpart → rename atomicity |
| I-5 | Windows firewall rule present vs absent paths |
| I-6 | Process death (Android) / app restart (Windows) mid-transfer → resume via history |
| I-7 | QR scan → pairing → trust row persisted → auto-pin honored next session |
| I-8 | Settings changes (chunkSize bounds, retention) propagate to engine |

## Environment discipline

Emulators for logic paths; real radios required for I-1/I-2 (emulator mDNS is not representative). Results logged per device-matrix row (android.md, windows.md).
