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
   `validation/rules/` under the documentation site) with the code's own stable anchor: the code
   lower-cased (`#e101`), carried by the code cell of the code's first row (`<a id="e101"></a>`), so
   the link targets the code, not its section, and survives a heading being renamed (GH #386 owner
   decision). Every catalogued code has exactly one such anchor (a test fails the build otherwise).
   The page is read from the copy embedded in the binary, so the link matches the documentation of
   the version that runs; a code with no anchor links to the page.
2. {#base} The site defaults to the published documentation (`site_url` in `mkdocs.yml`,
   `https://sjames.github.io/syscribe/`). The initialization option `docsBaseUrl` (top level or under
   `syscribe`) replaces it, for offline or self-hosted documentation; under a `file:` base the page is
   `validation/rules/index.html`, as `mkdocs build` writes it. An empty value gives no
   `codeDescription`. The option is read once, at initialize.
3. {#all} Every published diagnostic with a code carries it, whether or not a configuration is
   selected: the inactive hint, which has no code, carries none.
