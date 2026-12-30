# ADR-010: Android background transfer strategy

Status: Accepted · Date: January 2026

## Context

Android (verified, developer.android.com, Jan 2026): background network/process execution is restricted (Doze, app standby, OEM killers); Android 14 requires foreground-service types (dataSync needs the FOREGROUND_SERVICE_DATA_SYNC permission); Android 15 tightens dataSync runtime behavior. Users expect transfers to finish when they background the app.

## Options

| Option | Assessment |
| --- | --- |
| Foreground service (dataSync) + persistent notification during active sessions | ✅ OS-sanctioned; visible; works while screen off |
| WorkManager long-running work | Same FGS requirement underneath; extra indirection |
| Alarm-based keepalive / hacky wakelocks | Policy-violating, OEM-unreliable — rejected |
| Receive-only-while-foreground | Acceptable default for incoming, but kills resume UX |

## Decision

- Active session ⇒ Foreground Service (type dataSync) with a transfer notification (progress + pause/cancel actions). Service stops when no session is active.
- Incoming offers are handled while the app is foregrounded or via the FGS if a session is already running; a new incoming session from an unpaired device never starts background execution — it queues a notification and binds on user tap (approval-first posture, security-architecture.md).
- Paired-device auto-receive: FGS may start for the receive, still with visible notification.
- Battery-optimization exemption (request.ignoretranslations? no — REQUEST_IGNORE_BATTERY_OPTIMIZATIONS) is not requested; instead UX documents OEM settings guidance (../platforms/android.md).

## Consequences

- ✅ Compliant with verified Android 13–15 requirements; predictable OEM behavior; honest notifications.
- ⚠️ Transfers may still be interrupted by extreme OEM policies → resume (ADR-009) is the safety net, not wakelock tricks.
- ⚠️ Android 15 dataSync runtime limits must be re-verified on-device before M3 exit (test row N-A15 in the matrix).
