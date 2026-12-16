---
type: Requirement
id: REQ-TRS-OVERLAY-001
name: "A package shall be declarable as imported with importedFrom:, making every element file in its subtree a read-only base file"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-OVERLAY-000]
breakdownAdr: ADR-SYS-OVERLAY-001
tags:
  - overlay
  - import
---

A `Package` `_index.md` **shall** accept the field `importedFrom: <label>`, where `<label>` is a
non-empty string naming the source (`reqif`, `dng`, `polarion`, …). Every element file in that
package's directory subtree — including the `_index.md` itself and the `_index.md` of every
nested package — **shall** be a *base file*. No rule **shall** depend on the label's value; it is
provenance only.

- `importedFrom:` on any element type other than `Package` **shall** raise `W047` (unknown field
  for the type).
- An empty or non-string value **shall** raise `W572`; the field **shall** then be ignored and the
  subtree **shall not** be treated as imported.
- Removing `importedFrom:` from a package **shall** make its subtree ordinary again; overlays that
  target it then raise `E571` (REQ-TRS-OVERLAY-003).

A model with no `importedFrom:` package and no `type: Overlay` file **shall** produce no new
finding, and the output of `validate` and of every command on an existing element **shall** be
unchanged. (Help, template and spec output change by design, REQ-TRS-OVERLAY-013.)

**Acceptance criteria:** in a fixture package with `importedFrom: reqif`, a write to a member
file, a nested member file and the `_index.md` is refused with a message naming the label
(REQ-TRS-OVERLAY-008); `importedFrom:` on a `PartDef` raises `W047`; `importedFrom: ""` raises
`W572` and the subtree accepts writes; the repository's `model/` `validate` output matches a
golden file recorded before the feature.
