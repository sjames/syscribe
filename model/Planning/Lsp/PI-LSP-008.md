---
type: PlanningItem
id: PI-LSP-008
name: "F: self-explaining diagnostics and a richer requirement hover (GH #386)"
status: done
itemType: feature
parent: PI-LSP-001
extRef: "GH:386"
achieves: [REQ-TRS-LSP-048, REQ-TRS-LSP-049, REQ-TRS-LSP-050, REQ-TRS-LSP-051, REQ-TRS-LSP-052]
tags:
  - lsp
  - diagnostics
evidence:
  - ref: TC-TRS-LSP-048
  - ref: TC-TRS-LSP-049
  - ref: TC-TRS-LSP-050
  - ref: TC-TRS-LSP-051
  - ref: TC-TRS-LSP-052
  - path: repo:crates/syscribe/src/lsp/explain.rs
  - path: repo:crates/syscribe/src/lsp/reqhover.rs
  - path: repo:crates/syscribe/tests/lsp_explain.rs
---

`syscribe lsp` explains its own diagnostics with standard LSP fields only (`ADR-SYS-LSP-001`).
Requirements and test cases first (`REQ-TRS-LSP-048`..`052`, `TC-TRS-LSP-048`..`052`), then the tests
(`crates/syscribe/tests/lsp_explain.rs`, unit tests in `lsp/explain.rs` and `lsp/reqhover.rs`), then
the code.

`lsp/explain.rs` gives every diagnostic `codeDescription.href`: the section of the rule reference
(`docs/validation/rules.md`, embedded) that lists the code, with the anchor the mkdocs `toc` extension
gives its heading, on the published site (`site_url`) or the `docsBaseUrl` initialization option. It
derives `relatedInformation` (`E101`, `E108`, `E310`, `W303`, `E312`, `E226`/`W019`) through the
resolver over the model the pass validated, without changing the validator's `Finding`. It maps the
severity by code class and tags a deprecated-key finding (`W075`, read from the catalogue) `Deprecated`
on the key. The hover on a diagnostic's range is `syscribe explain`'s text (`explain::describe`) with
the quick fixes `codeAction` returns for the code (`data.code`, now also set by the `E310`/`W090`
actions). `lsp/reqhover.rs` adds the requirement context, its state from `covtree::summary` (the code
of `coverage tree`) and the verdicts from `query::tc_verdict`, cached per reload and configuration.
