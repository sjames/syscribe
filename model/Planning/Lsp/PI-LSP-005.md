---
type: PlanningItem
id: PI-LSP-005
name: "D: quick fixes for the common requirement findings (GH #384)"
status: done
itemType: feature
parent: PI-LSP-001
extRef: "GH:384"
achieves: [REQ-TRS-LSP-030, REQ-TRS-LSP-031, REQ-TRS-LSP-032, REQ-TRS-LSP-033, REQ-TRS-LSP-034, REQ-TRS-LSP-035, REQ-TRS-LSP-036, REQ-TRS-LSP-037, REQ-TRS-LSP-038, REQ-TRS-LSP-039]
tags:
  - lsp
  - codeaction
evidence:
  - ref: TC-TRS-LSP-030
  - ref: TC-TRS-LSP-031
  - ref: TC-TRS-LSP-032
  - ref: TC-TRS-LSP-033
  - ref: TC-TRS-LSP-034
  - ref: TC-TRS-LSP-035
  - ref: TC-TRS-LSP-036
  - ref: TC-TRS-LSP-037
  - ref: TC-TRS-LSP-038
  - ref: TC-TRS-LSP-039
  - path: repo:crates/syscribe/src/lsp/fixes.rs
  - path: repo:crates/syscribe/tests/lsp_quickfix.rs
  - ref: ADR-SYS-LSP-005
  - path: repo:crates/syscribe/src/lsp/mod.rs
  - commit: 1e52f17f
---

Quick fixes for `W001`, `W002`/`W305`, `W300`, `W005`, `E310`, unresolved references, id patterns
and statuses, plus the `refactor.extract` "Create child requirement". Requirements and test cases
first (`REQ-TRS-LSP-030`..`039`), then `crates/syscribe/tests/lsp_quickfix.rs`, then
`lsp/fixes.rs`. Ids come from the read-only `next-id` logic in `lsp/keys.rs`, new files from the
`syscribe template` skeletons as completion renders them, scenario stubs from `scaffold-gherkin`
and the nearest matches from `suggest::nearest`. Every fix is applied in memory and re-validated
before it is offered.

Owner follow-ups (GH #384, 2026-12-18), recorded in `ADR-SYS-LSP-005` (proposed): "Create TestCase"
now creates a draft and stays offered while its `W002`/`W305` remains; "Create child requirement" is
exempt from the strict check and its title names the findings it raises; a client that resolves
`edit` gets the candidates at once and each is checked in `codeAction/resolve` (`lsp/mod.rs`), with
the eager checked list kept for other clients.
