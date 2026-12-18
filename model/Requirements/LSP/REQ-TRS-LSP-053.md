---
type: Requirement
id: REQ-TRS-LSP-053
name: "Whole-model findings after a one-file edit within 300 ms on 10,000 elements, identical to a full validation"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - diagnostics
  - performance
---

The server shall revalidate the whole model after an unsaved edit incrementally, reusing what the
edit does not change, and shall give the findings a full validation of the saved edit gives.

## Behavior

1. {#incremental} The model is parsed once per load. After an edit only the edited documents are
   parsed again; the walker passes that read other elements (stereotype profiles and the
   `StdMetadata` library, `derive:`, Configuration inheritance) run again over the result. A new file
   takes the place the walker gives it, and a sheet's synthesized rows the place of its old rows.
2. {#identical} The findings, and the findings of a selected Configuration's projection
   (`REQ-TRS-LSP-026`), equal those of a full walk and validation of the model with the edit saved,
   for any edit: a reference added, removed or retargeted, an id, status, name or type changed, an
   element added or removed, a sheet row added or removed, malformed YAML. An edit that a walker pass
   resolves across files (an `Overlay` or imported base, a §3.10 locale variant or `about:` comment
   whose target's identity changes, a package handed to an ingestion pass, a sheet gaining rows)
   re-walks the model instead of splicing it.
3. {#memo} The findings of one overlay state are computed once: the publish for each open document,
   quick-fix verification and an edit undone back to a state already validated reuse them.
4. {#latency} On a model of 10,000 elements, in a release build, the whole-model findings after a
   one-file edit are available within 300 ms of the end of the debounce, with and without a
   selected Configuration.
5. {#reference} Full validation stays the reference: the incremental path calls it over the spliced
   model and has no rule of its own.
