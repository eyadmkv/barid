# License — PENDING DECISION

No license has been selected for this project yet. Per project constraints, a license may bechosen only after an explicit decision; this file documents that the decision is open andtracks its criteria.

## Current status

- The repository currently contains planning documentation only.
- No license grant applies at this time. All-rights-reserved-by-default copyright law appliesto the documents until a license is adopted.

## Decision criteria (to be resolved in [docs/project/open-decisions.md](docs/project/open-decisions.md))

| Criterion | Implication |
| --- | --- |
| Copyleft strength | Permissive (MIT/Apache-2.0/BSD-3) vs. strong copyleft (GPL-3.0) vs. network copyleft (AGPL-3.0) |
| Ecosystem compatibility | Rust core (MIT/Apache-2.0 dual norm) and crate dependencies favor MIT/Apache-2.0; LocalSend uses GPL-3.0 but no code will be shared |
| App Store distribution | iOS/Mac App Store terms historically conflict with strict GPL interpretation; relevant for the future iOS milestone |
| Patent/defense posture | Apache-2.0 includes explicit patent grant |
| Community goals | Whether derivative apps must remain open (esp. regarding anti-fork of ad-supported derivatives) |

## Candidates under consideration

| License | Key traits | Main trade-off |
| --- | --- | --- |
| MIT | Maximal simplicity, maximal permissiveness | No patent grant; derivatives may go closed |
| Apache-2.0 | Patent grant, corporate-friendly | Longer text; closed derivatives allowed |
| GPL-3.0 | Strong copyleft, aligns with LocalSend's ecosystem | App Store friction (future iOS); some corporate contributors deterred |
| Dual MIT/Apache-2.0 | Common for Rust libraries | Recipient chooses; still permissive |

Decision owner: project lead. Target resolution: before Milestone M5 (public beta) —see [ROADMAP.md](ROADMAP.md). Until then, this file must not be edited to contain a license text.
