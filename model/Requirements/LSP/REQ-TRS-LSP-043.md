---
type: Requirement
id: REQ-TRS-LSP-043
name: "The call hierarchy walks satisfies and verifies: satisfiers and verifying tests in, covered requirements out"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - traceability
---

The server shall answer the standard call hierarchy requests (`textDocument/prepareCallHierarchy`,
`callHierarchy/incomingCalls`, `callHierarchy/outgoingCalls`) with the `satisfies:` and `verifies:`
links, so an editor's built-in Call Hierarchy view shows what satisfies and verifies a requirement
and what a test or a design element covers.

## Behavior

1. {#prepare} `prepareCallHierarchy` returns one item, chosen as for the type hierarchy
   (`REQ-TRS-LSP-042`): the element under the cursor, else the document's element.
2. {#incoming} `incomingCalls` of an element are the elements whose `satisfies:` or `verifies:`
   names it (its satisfiers and its verifiers), each once, satisfiers first, each group sorted by id,
   else qualified name. `fromRanges` are the lines of the caller's frontmatter that name the element.
3. {#outgoing} `outgoingCalls` of an element are the elements its own `satisfies:` and `verifies:`
   name, in the order written, with `fromRanges` the lines of its own frontmatter naming each.
4. {#extends} A `links:` entry of a user-defined link type that `extends: satisfies` or
   `extends: verifies` with `coverage` on counts as that base link, as in the `satisfiedBy` and
   `verifiedBy` reverse indices; the item's `detail` names the relation and the link type
   (`satisfies (via partSat)`).
5. {#variant} With a configuration selected, an element not active in it is left out of both
   directions. With none selected the answers do not depend on the setting.
6. {#saved} The answers are computed over the saved model. Nothing is written.
