---
type: PlanningItem
id: PI-EVPACK-001
name: "Evidence pack export (GH #552)"
status: todo
itemType: feature
achieves: [REQ-TRS-EVPACK-001]
tags:
  - research
  - baselines
---

After workflow-run provenance in bioinformatics (Workflow Run RO-Crate). An auditor receives one self-describing package instead of a repository and instructions.

Steps: choose the format (RO-Crate or an in-toto attestation) in an ADR, then assemble the bundle from `baseline`, the results sidecar and `sbom`.
