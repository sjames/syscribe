---
type: PlanningItem
id: PI-CSVIMP-001
name: "CSV/Excel import of customer requirements (left over from GH #241)"
status: todo
itemType: feature
achieves: [REQ-TRS-CSVIMP-001]
tags:
  - cli
  - import
---

The part of GH #241 that `PI-REQIFIMP-241` left out: importing requirements from a spreadsheet
through a column mapping.

Steps: settle the mapping format and whether `.xlsx` is read directly or exported to CSV first; then
requirement and tests; then the command, with the behaviour of `import-reqif` (`--into`,
`--id-prefix`, `--update`, `--prune`, `--dry-run`, read-only imported packages with overlays).
