---
type: PlanningItem
id: PI-LSP-006
name: "E: configuration follow-ups — skeleton references, projected lens, VS Code status bar and progress (GH #383)"
status: done
itemType: feature
parent: PI-LSP-001
achieves: [REQ-TRS-LSP-018, REQ-TRS-LSP-028, REQ-TRS-LSP-040, REQ-TRS-LSP-041]
tags:
  - lsp
  - variability
evidence:
  - ref: TC-TRS-LSP-018
  - ref: TC-TRS-LSP-028
  - ref: TC-TRS-LSP-040
  - ref: TC-TRS-LSP-041
  - path: repo:crates/syscribe/src/lsp/actions.rs
  - path: repo:editors/vscode/src/configuration.ts
---

Owner follow-ups to GH #383: the reference fields `testCases`, `reviews`, `hazardousEvents`,
`topEvent`, `damageScenarios`, `hazardRef`, `assets` and `threatScenarios` become empty tab stops in
skeletons (`REQ-TRS-LSP-018`); with a configuration selected the trace lens counts the projection
only (`REQ-TRS-LSP-028`); the VS Code extension shows the configuration in the status bar with a
picker and a "Validate all configurations" command (`REQ-TRS-LSP-040`); the server reports standard
work-done progress during a switch (`REQ-TRS-LSP-041`).
