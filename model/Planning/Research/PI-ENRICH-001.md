---
type: PlanningItem
id: PI-ENRICH-001
name: "Failure enrichment across configurations (GH #552)"
status: todo
itemType: feature
achieves: [REQ-TRS-ENRICH-001]
tags:
  - research
  - variability
---

After enrichment and association analysis: when a test fails in some products only, the feature selections that separate failing from passing products localise a feature-interaction fault.

Steps: pick the statistic (hypergeometric test, with a minimum sample guard), read per-Configuration results from the sidecar, and add a `results` subcommand with `--json`.
