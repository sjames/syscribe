---
type: Requirement
id: REQ-TRS-LSP-044
name: "documentLink makes every resolvable id, qualified name and item citation in prose a link"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - traceability
---

The server shall answer `textDocument/documentLink` with a link for every stable id or qualified
name written in the Markdown body or in a free-text frontmatter field that resolves to an element,
and for every item citation (`REQ-X#slug`, `REQ-X#5`, `REQ-X item 5`) that resolves.

## Behavior

1. {#tokens} A token is a stable id (`[A-Z][A-Z0-9]*` followed by one or more `-`-separated
   segments) or a qualified name (two or more segments joined by `::`). It is linked when it
   resolves as `check-ref` resolves the element part of a reference: by stable id or by exact
   qualified name, never by display name. A token that resolves to nothing is not linked; a
   single-segment name is never linked.
2. {#citations} An item citation is linked as a whole to the line of the cited item in the
   requirement's file (an anchored item `{#slug}`, or the item with that number), as the `W092`
   scanner reads it. A citation whose item does not exist is not linked; a question citation
   (`PI-X#Q3`) links to the element.
3. {#prose} The body is scanned outside fenced code blocks, except `gherkin`, `feature` and
   `cucumber` fences, which are scanned (as `{{Elem.attr}}` value references are read). Inline code
   spans are scanned, since ids are commonly cited in backticks.
4. {#fields} In the frontmatter only the free-text fields are scanned (`name`, `description`,
   `rationale`, `reason`, `note`, `notes`, `text`, `answer`, `recommended`, `summary`, `comment`,
   `justification`, `doc`, at any depth, including their block-scalar continuation lines). Reference
   fields are left to go-to-definition.
5. {#target} The target is the element's file as a `file://` URI; a target line (a cited item, a
   feature of a `featureTree:` sheet) is given as a `#L<line>` fragment (1-based). The tooltip names
   the element's id, type and label.
6. {#buffer} Ranges are those of the document as the editor holds it (unsaved edits included);
   targets resolve over the saved model. Nothing is written.
