---
type: PlanningItem
id: PI-LSP-002
name: "A: complete and document frontmatter field names, with element skeletons (GH #381)"
status: done
itemType: feature
parent: PI-LSP-001
extRef: "GH:381"
achieves: [REQ-TRS-LSP-017, REQ-TRS-LSP-018, REQ-TRS-LSP-019, REQ-TRS-LSP-020, REQ-TRS-LSP-021]
tags:
  - lsp
  - completion
evidence:
  - ref: TC-TRS-LSP-017
  - ref: TC-TRS-LSP-018
  - ref: TC-TRS-LSP-019
  - ref: TC-TRS-LSP-020
  - ref: TC-TRS-LSP-021
  - path: repo:crates/syscribe/src/lsp/fields.rs
  - path: repo:crates/syscribe/src/lsp/keys.rs
---

Key completion, element skeletons, key hover and value hints in `syscribe lsp`, all from one field
catalogue derived from `syscribe spec fields`, `help <Type>` and `syscribe template`.

Requirements and test cases first (`REQ-TRS-LSP-017`..`021`, `TC-TRS-LSP-017`..`021`), then the tests
(`crates/syscribe/tests/lsp_field_completion.rs`, the catalogue tests in `lsp/fields.rs`), then the code:
`lsp/fields.rs` parses the catalogue from `prompts/spec/fields.md` (which gained an "Enumerated values"
table and a `{…}` entry shape for `transitions:`), `lsp/keys.rs` answers key completion, skeletons, key
hover and value hints, and the server now keeps the open documents' text (completion and key hover read
it; the model still reloads only on save). Latency on a synthetic 10,000-element model, debug build,
median of seven: key completion 7.4 ms, key hover 0.7 ms, value completion 0.7 ms, skeleton list 27 ms
(the test is `#[ignore]`d, as a timing assertion under the parallel suite would be flaky).
