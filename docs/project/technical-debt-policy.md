# Technical debt policy

## Definitions

- Deliberate debt: documented shortcut with a TODO-issue and repayment trigger (allowed sparingly in UI shells, never in protocol/security code).
- Accidental debt: undocumented drift (bug; fix immediately + regression test).

## Rules

- Protocol, crypto, sanitizer, and trust-store code carries zero deliberate debt — no TODOs.
- Every debt item lives in the issue tracker with: reason, repayment condition, and the milestone/trigger that forces repayment (e.g., "before M5 security passes").
- Debt review at each milestone exit ([development-phases.md](development-phases.md)); total deliberate debt cap: 10 open items.
- Superseded ADRs must leave no dead code behind (adr/README.md).
- Documentation debt counts: stale docs are debt (README/index must be updated in the same PR).
