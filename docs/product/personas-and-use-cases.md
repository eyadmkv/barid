# Personas and use cases

Related: VISION.md · user-flows.md

## Personas

| Persona | Context | Needs | Frustrations today |
| --- | --- | --- | --- |
| Maya, 22, student | Phone + budget laptop, dorm Wi-Fi, metered data | Move lecture videos & APKs laptop↔phone offline | Cloud upload caps; ad-heavy LAN apps |
| Daniel, 41, engineer | Work PC + personal phone; company forbids cloud uploads | Approved, auditable local transfers; large datasets | Tools either cloud-based or IT-blocked |
| Amina, 34, photographer | Large RAW/video files, flaky café Wi-Fi | Big-file speed + resume when Wi-Fi blinks | Failed 8 GB transfers restarting from zero |
| Priya, 57, non-technical | Shares photos with family in the same room | "Send to that phone" with zero jargon | IP addresses, ports, permissions confusion |

## Use cases (top 10)

| UC | Actor → Goal | Flow reference |
| --- | --- | --- |
| UC-1 | Maya → Send 3 photos laptop→phone on dorm Wi-Fi | Send flow |
| UC-2 | Priya → Receive photos with one approval tap | Receive approval |
| UC-3 | Amina → Resume a 12 GB video after Wi-Fi drop | Recovery |
| UC-4 | Maya → Pair new phone via QR in < 60 s | Pairing |
| UC-5 | Daniel → Send folder dataset/ intact to work PC | FR-3, folder spec |
| UC-6 | Maya → Share a link/text snippet, no file | FR-21 |
| UC-7 | Daniel → Verify a device's fingerprint before first send | trust |
| UC-8 | Priya → Check history to re-send last week's album | FR-11 |
| UC-9 | Maya → Cancel a wrong 10 GB queue mid-flight | FR-9 |
| UC-10 | Amina → Get file when receiver storage runs out, then retry | error/recovery |

Anti-use-cases (explicitly unsupported): anonymous internet file drop; background stealth receive; broadcast-to-strangers; anything requiring an account.
