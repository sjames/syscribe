---
type: Requirement
id: REQ-TRS-LSP-048
name: "A diagnostic links its code to the rule reference: codeDescription.href, with an overridable docs base URL"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - diagnostics
---

The server shall give every diagnostic that carries a validation code a `codeDescription.href`
pointing at the code's entry in the published rule reference, so an editor shows the code as a
link.

## Behavior

1. {#target} The link is the rule reference page (`docs/validation/rules.md`, served at
   `validation/rules/` under the documentation site) with the anchor of the section whose table lists
   the code. The anchor is the one the documentation build gives that heading (Python-Markdown `toc`
   slugs: ASCII only, punctuation dropped, spaces and hyphens collapsed to `-`, a repeated heading
   suffixed `_1`, `_2`, …). The page and its headings are read from the copy embedded in the binary,
   so the anchor matches the documentation of the version that runs.
2. {#base} The site defaults to the published documentation (`site_url` in `mkdocs.yml`,
   `https://sjames.github.io/syscribe/`). The initialization option `docsBaseUrl` (top level or under
   `syscribe`) replaces it, for offline or self-hosted documentation; under a `file:` base the page is
   `validation/rules/index.html`, as `mkdocs build` writes it. An empty value gives no
   `codeDescription`. The option is read once, at initialize.
3. {#all} Every published diagnostic with a code carries it, whether or not a configuration is
   selected: the inactive hint, which has no code, carries none.
