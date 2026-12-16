---
type: Requirement
id: REQ-TRS-OVERLAY-009
name: "Commands that show an element shall mark imported elements and the origin of each field"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-OVERLAY-000]
breakdownAdr: ADR-SYS-OVERLAY-001
tags:
  - overlay
  - import
---

`show`, `export-html` and the web detail panel **shall**, for an imported element:

- mark it as imported, with its `importedFrom:` label and, when present, `origin:`;
- mark each frontmatter field as coming from the base, the overlay or a default;
- give the overlay's path when it has one;
- render the overlay's body as a separate "Local notes" section after the source text;
- show the overlay as `stale` when `W570` applies.

MCP `get_element` **shall** gain `imported` (`{label, origin?}`) and `overlay`
(`{path, baseHash, state}`) objects and a per-field origin map. The change **shall** be additive
only: a native element's MCP and `show` output **shall** be unchanged. `show` **shall not** gain
a new option.

**Acceptance criteria:** `show` on an overlaid requirement prints the label, the origin document,
per-field origin and the Local notes section; a stale overlay is marked stale; MCP `get_element`
returns the two objects; `show` and MCP `get_element` of a native element match golden output
recorded before the feature; `export-html` and `/ui/detail/<qname>` show the label, overlay path
and Local notes.
