---
type: PlanningItem
id: PI-LSP-003
name: "B: validate unsaved buffers through an overlay, debounced, with a document-local fast path (GH #382)"
status: done
itemType: feature
parent: PI-LSP-001
extRef: "GH:382"
achieves: [REQ-TRS-LSP-022, REQ-TRS-LSP-023, REQ-TRS-LSP-024]
tags:
  - lsp
  - diagnostics
evidence:
  - ref: TC-TRS-LSP-022
  - ref: TC-TRS-LSP-023
  - ref: TC-TRS-LSP-024
  - path: repo:crates/syscribe/src/lsp/overlay.rs
  - path: repo:crates/syscribe/tests/lsp_validate_on_type.rs
---

Diagnostics before saving in `syscribe lsp`. Requirements and test cases first
(`REQ-TRS-LSP-022`..`024`, `TC-TRS-LSP-022`..`024`), then the tests
(`crates/syscribe/tests/lsp_validate_on_type.rs`, the unit tests in `lsp/overlay.rs`), then the code:
`walker::parse_document` and `walker::walk_model_with_overlay` in `syscribe-model`, and `lsp/overlay.rs`
with the debounced passes in `lsp/mod.rs`. The VS Code extension passes `syscribe.validateOnType` and
`syscribe.validateDebounceMs` as initialization options.

Latency on a synthetic 10,000-element model, debug build, debounce 0, median of seven: document-local
publish 3.3 ms after the edit, whole-model publish 2.35 s (the test is `#[ignore]`d).
