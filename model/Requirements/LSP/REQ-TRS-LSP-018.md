---
type: Requirement
id: REQ-TRS-LSP-018
name: "Completion in an empty or type-only file offers a whole-element skeleton with the next free id"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPCompletionRenameADR
tags:
  - lsp
  - completion
---

In a document that is empty, or whose only frontmatter key is `type:`, the server shall offer a
completion item "<Type> (skeleton)" that replaces the document with the type's skeleton from
`syscribe template <Type>`.

## Behavior

- An empty document is offered one skeleton per type that has a template; a type-only document
  is offered the skeleton of its type only.
- For an id-identified type, the skeleton's placeholder id is replaced by an unused id: the file
  name when it is a valid, unused id of the type; otherwise the next free id (`next-id` logic,
  live reservations skipped) for the id prefix most used by elements of that type in the same
  directory, or the type's built-in prefix when there is none. Computing it never writes the
  reservation store.
- For a name-identified type, the skeleton's `name:` is the file stem.
- The item is a snippet: every other placeholder reference left uncommented in the template's
  frontmatter (a `-PREFIX-` id, such as a `TestCase`'s `verifies:` target) is a tab stop for the
  author to fill. The inserted `Requirement`, `ADR` and `PartDef` skeletons validate with no error
  as inserted; a `TestCase` skeleton does once its `verifies:` tab stop names a requirement (a test
  case must verify something, `E013`).
- An example reference the template gives as the value of a cross-reference field (the fields
  completion knows as references, a `Configuration`'s `features:` keys, a `Zone`'s `members:`
  items, `allocatedFrom:`/`allocatedTo:`, `featureModel:`, `assetOwner:`, …) is an empty tab stop,
  not the example name: a list or map of examples is one empty entry. A `-PREFIX-` placeholder id
  in such a field (`fromZone: ZN-PREFIX-001`, `relatedSafetyGoal: SG-PREFIX-001`,
  `faultSet: [FTE-PREFIX-001, …]`, `mitigatedBy:`, `testCases:`, `reviews:`, `hazardousEvents:`,
  `topEvent:`, `damageScenarios:`, `hazardRef:`, `assets:`, `threatScenarios:`) is an empty tab stop
  too (GH #383), with one
  exception: a `TestCase`'s `verifies:` target keeps its text as the tab stop's placeholder (it names
  no guessed target, and a test case must verify something). A `-PREFIX-` placeholder outside a
  reference field keeps its text, and commented example lines are kept as they are. So the `Part`,
  `Allocation`, `Configuration`, `Zone`, `Conduit`, `Asset` and `ResidualRisk` skeletons, inserted
  with every tab stop left empty or accepted with its placeholder text, name no element that does
  not exist and leave no `-PREFIX-` reference (required-field findings such as `E013` may remain).
  `syscribe template <Type>` itself is unchanged.
- The edit is a `textEdit` on the cursor line plus `additionalTextEdits` deleting the rest of the
  document (LSP requires the main edit to be single-line).
