---
type: Requirement
id: REQ-TRS-LSP-052
name: "Diagnostic severity follows the code class, and a deprecated-key finding is tagged Deprecated"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - diagnostics
---

The server shall map a finding's class to the diagnostic severity and mark the findings about
deprecated keys so an editor can render them as such.

## Behavior

1. {#severity} `E` codes are `Error`, `W` codes `Warning` (whether or not a gate would fail on them)
   and `I` codes `Information`.
2. {#deprecated} A finding whose catalogue row calls the keys it reports deprecated (the row reads
   "the deprecated `key:`…", today `W075`) is tagged `DiagnosticTag.Deprecated`. Its range is the first
   of those keys in the frontmatter, so the editor strikes out the key and not the whole frontmatter;
   when no such key is found the diagnostic keeps the frontmatter range and no tag. The set of codes is
   read from the catalogue, not listed in the server.
