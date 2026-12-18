---
type: Requirement
id: REQ-TRS-LSP-051
name: "The hover of a requirement shows its text, trace and verification state in the coverage tree vocabulary"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - traceability
---

The server shall answer `textDocument/hover` on a native `Requirement` (its id or qualified name, or
anywhere the hover resolves to it) with, after the summary it already gives, the requirement's
context.

## Behavior

1. {#text} The first lines of the normative text (the body before the first `##` heading, at most
   three lines), quoted.
2. {#fields} `status`, `reqDomain` and `reqClass` when set.
3. {#trace} Its parents (`derivedFrom:`), the number of derived children, and its satisfiers, as the
   type and call hierarchies count them (GH #385, user-defined link types that extend a base
   included).
4. {#state} Its verification state in the vocabulary of `coverage tree`: for a leaf `verified`,
   `planned`, `uncovered` or `na`; for a parent the roll-up verdict (`complete`, `partial`, `none`,
   `na`) with the leaves verified, planned and uncovered below it, the direct tests and the parent rule.
   The state is the one `coverage tree <req>` prints, computed by the same code over the same model.
5. {#verdicts} Each verifying TestCase with its status, level and last recorded verdict from the
   results sidecar (`pass`, `fail`, `waived`, or `no result`), judged as `trace` judges it (a
   TestCase's own `runsOn:` environments included).
6. {#config} With a configuration selected, the state, trace and verdicts are those of its projection
   (`coverage tree --config`); with none selected, of the whole model. Computed over the saved model,
   once per reload and configuration.
