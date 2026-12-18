---
type: PlanningItem
id: PI-LSP-004
name: "C: configuration (variant) awareness for diagnostics, inactive elements, hover and the all-configurations gate (GH #383)"
status: done
itemType: feature
parent: PI-LSP-001
extRef: "GH:383"
achieves: [REQ-TRS-LSP-025, REQ-TRS-LSP-026, REQ-TRS-LSP-027, REQ-TRS-LSP-028, REQ-TRS-LSP-029]
tags:
  - lsp
  - variability
evidence:
  - ref: TC-TRS-LSP-025
  - ref: TC-TRS-LSP-026
  - ref: TC-TRS-LSP-027
  - ref: TC-TRS-LSP-028
  - ref: TC-TRS-LSP-029
  - ref: TC-TRS-LSP-018
  - path: repo:crates/syscribe/src/lsp/variant.rs
  - path: repo:crates/syscribe/tests/lsp_configuration.rs
---

The setting `syscribe.configuration` selects a product in `syscribe lsp`, at initialize and live
through `workspace/didChangeConfiguration`. Requirements and test cases first
(`REQ-TRS-LSP-025`..`029`, `TC-TRS-LSP-025`..`029`), then the tests
(`crates/syscribe/tests/lsp_configuration.rs`, the unit tests in `lsp/variant.rs`), then the code:
`lsp/variant.rs` (resolution with `resolve_config_flag`, the active set with `project_raw`, the
findings with `validate_projected`, the explanation with `why_active`), the projected branch of the
whole-model pass in `lsp/mod.rs` over the overlay of GH #382, and `query::validate_all_configs_rows`,
shared by `validate --all-configs` and `syscribe.validateAllConfigurations`. The VS Code extension
forwards `syscribe.configuration`.

Two follow-ups decided by the owner ride along: in a skeleton, a `-PREFIX-` placeholder id in a
reference field is an empty tab stop except a TestCase's `verifies:` (`REQ-TRS-LSP-018`); the help
and the extension README say `validateOnType`/`validateDebounceMs` need a server restart.
