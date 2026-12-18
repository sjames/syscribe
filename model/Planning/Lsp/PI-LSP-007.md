---
type: PlanningItem
id: PI-LSP-007
name: "E: trace navigation through the hierarchy requests, document links, the outline and workspace symbols (GH #385)"
status: done
itemType: feature
parent: PI-LSP-001
extRef: "GH:385"
achieves: [REQ-TRS-LSP-042, REQ-TRS-LSP-043, REQ-TRS-LSP-044, REQ-TRS-LSP-045, REQ-TRS-LSP-046, REQ-TRS-LSP-047]
tags:
  - lsp
  - traceability
evidence:
  - ref: TC-TRS-LSP-042
  - ref: TC-TRS-LSP-043
  - ref: TC-TRS-LSP-044
  - ref: TC-TRS-LSP-045
  - ref: TC-TRS-LSP-046
  - ref: TC-TRS-LSP-047
  - path: repo:crates/syscribe/src/lsp/trace.rs
  - path: repo:crates/syscribe/src/lsp/links.rs
  - path: repo:crates/syscribe/src/lsp/outline.rs
  - path: repo:crates/syscribe/tests/lsp_trace_navigation.rs
---

`syscribe lsp` lets the trace be walked with standard requests only (`ADR-SYS-LSP-001`), so an
editor's built-in views need no custom UI. Requirements and test cases first
(`REQ-TRS-LSP-042`..`047`, `TC-TRS-LSP-042`..`047`), then the tests
(`crates/syscribe/tests/lsp_trace_navigation.rs`, unit tests in `lsp/outline.rs` and `lsp/links.rs`),
then the code: `lsp/trace.rs` (the type hierarchy over `derivedFrom:`, the call hierarchy over
`satisfies:`/`verifies:`, from `link_types::coverage_view_with_provenance` so a link type that
`extends` a base counts as in the reverse indices, built once per reload), `lsp/links.rs` (document
links: `req_items::resolve_elem` and `scan_citations`, `value_refs::fenced_ranges`), `lsp/outline.rs`
(outline, folding and the symbol kind per type) and the workspace symbols in `lsp/mod.rs`.

The hierarchies read the saved store, as definition and references do; links, the outline and folding
read the editor's text. A selected configuration hides inactive elements from both hierarchies.
lsp-types 0.94 has no `typeHierarchyProvider` field, so the initialize result is patched on its way
out (`AdvertiseTypeHierarchy`).
