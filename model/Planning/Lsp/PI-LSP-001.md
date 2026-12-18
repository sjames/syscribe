---
type: PlanningItem
id: PI-LSP-001
name: "A requirements-centred authoring experience in syscribe lsp for new users (GH #380)"
status: in_progress
itemType: feature
extRef: "GH:380"
achieves: [REQ-TRS-LSP-000]
tags:
  - lsp
  - editor
evidence:
  - ref: PI-LSP-002
  - ref: PI-LSP-003
  - ref: PI-LSP-004
  - ref: PI-LSP-005
  - ref: PI-LSP-006
  - ref: PI-LSP-007
  - ref: PI-LSP-008
---

Umbrella for the `syscribe lsp` gaps a new user meets when writing requirements in an editor, all
through standard LSP methods (`ADR-SYS-LSP-001`): field-name completion and documentation (A,
GH #381), diagnostics before saving (B, GH #382), awareness of the variant being worked on (C,
GH #383), quick fixes for the common requirement findings (D, GH #384), trace navigation and ids
in prose as links (E, GH #385), and self-explaining hovers and diagnostics (F, GH #386). Each
child is its own PlanningItem under this one; VS Code-only UI is out of scope here. Every child is
done (F, `PI-LSP-008`, last).
