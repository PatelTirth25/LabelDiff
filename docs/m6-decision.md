# M6 decision · 15 December 2026

**Refine the core product. Pause commercial development and keep the beta release closed.** Use the existing peanut butter category for the next approved catalog slice.

| Decision input | Evidence |
| --- | --- |
| Product quality | The synthetic benchmark covered 12 examples, six exact scored fields with zero observed errors, two expected confirmed matches, and nine distinct reasons for an unknown result. The published real sample has zero eligible records. One physical observation is pending review, and 11 Open Food Facts observations are held. Published-field accuracy and real match precision are unavailable. [T6.01 benchmark](quality-reports/2026-12-15.md) |
| Repeated personal use and feedback | The beta has zero consented participants and zero observation weeks. Repeat use, useful searches, corrections, support demand, and notification usefulness are unmeasured. [Private beta protocol](private-beta.md) |
| Rights and operational readiness | Local tests verified source holds, owner deletion, encrypted recovery, and HTTPS staging. Source sign-off, privacy and retention decisions, and a hosted staging environment remain open. [Rights and privacy gate](release-privacy.md) · [Backup and restore](backup-restore.md) · [Staging runbook](staging.md) |
| Cost and demand | The local probe measured API latency, one receipt refresh, and backup size and time. Reviewer throughput and hosted costs remain unmeasured. Ten organizations were researched, with zero outreach attempts or conversations. [Operating cost and discovery](commercial-discovery.md) |

A single-category slice limits the first review workload and provides a way to measure corrections and review time with approved evidence. It also limits search coverage, so the beta report should distinguish missing products from wrong results. Manual verification takes time, but keeps an independent reference for accuracy and reveals which steps might merit automation. Commercial work would add catalog coverage and freshness obligations before customer value and data rights are established.

## Next milestone

1. Get publication approval for the first peanut butter slice and record which facts and previews are allowed. Resolve the pending review and independently score the approved set for coverage, exact-field errors, conflicts, and confirmed-match precision. Log actual review and correction minutes.
2. Clear the remaining privacy and hosted staging prerequisites, then recruit the planned 20–30 opt-in participants. Record weekly return and usefulness using the diary protocol, and prioritize failures in identity, price, and missing coverage.
3. With an approved sender and channel, conduct and log ten commercial conversations or attempts. Revisit category expansion or a commercial pilot when the approved catalog, observed use, operating effort, and discovery results support a decision.

The M6 exit gate remains open until an authorized catalog and a measured real beta report are available. [Build plan](../BUILD_PLAN.md#m6--beta-quality-security-and-validation)
