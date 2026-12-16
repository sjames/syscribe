---
type: PlanningItem
id: PI-EVCODE-001
name: "Evidence codes on trace links (GH #552)"
status: todo
itemType: feature
achieves: [REQ-TRS-EVCODE-001]
tags:
  - research
  - traceability
---

After Gene Ontology evidence codes (ECO): an annotation says whether it was curated by a person or inferred electronically. Today an agent-guessed `satisfies:` counts for coverage exactly like a reviewed one.

Steps: an ADR on where the provenance is stored (beside `traceBaselines:` or per link), the opt-in coverage discount, `show`/`trace` display, and a candidate-export / verdict-ingest pair modelled on result records (TVR-style trace validation stays outside the binary).
