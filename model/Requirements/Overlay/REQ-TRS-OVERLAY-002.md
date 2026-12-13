---
type: Requirement
id: REQ-TRS-OVERLAY-002
name: "A base file shall hold only source-owned fields, and a local field in a base file shall be an error"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-OVERLAY-000]
breakdownAdr: ADR-SYS-OVERLAY-001
tags:
  - overlay
  - import
---

The **source-owned** fields of a base file **shall** be exactly: `type`, `id`, `name`, the body,
`extRef`, `sourceStatus` and `origin`; a package `_index.md` base file **shall** also hold
`importedFrom`.

- `sourceStatus` (string) **shall** be informational: no rule reads it.
- `origin` **shall** be an optional map with the optional string keys `document` and
  `importedAt`. Syscribe **shall** check only this shape, never the values. A malformed block
  (not a map, an unknown key, a non-string value) **shall** raise `W572` and be ignored.
- `origin` and `sourceStatus` **shall** be excluded from the suspect projection, so that
  re-stamping `importedAt` or a changed source status never raises `W090`.

Every other frontmatter field is **local**. A base file whose frontmatter, as written in the
file, carries a local field (for example `status`, `reqDomain`, `appliesWhen`, `derivedFrom`,
`links:`, `traceBaselines`) **shall** raise `E574` naming the file and the field, and the message
**shall** say to move the field into the element's overlay (`import-reqif --adopt` for a whole
package, REQ-TRS-OVERLAY-011). A value injected by the merge (REQ-TRS-OVERLAY-005) **shall not**
count.

**Acceptance criteria:** a base file with only source-owned fields raises nothing; adding
`status: approved` or `appliesWhen:` to it raises `E574`; `origin: "a string"` and
`origin: {document: d, hash: abc}` raise `W572`; `origin: {importedAt: yesterday}` raises
nothing; a TestCase with an accepted `traceBaselines` entry for an imported requirement raises no
`W090` after only `origin.importedAt` and `sourceStatus` of the base change.
