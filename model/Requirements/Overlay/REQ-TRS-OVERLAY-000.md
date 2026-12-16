---
type: Requirement
id: REQ-TRS-OVERLAY-000
name: "Requirements imported from another tool are read-only in the model, and local information is added to them in a separate overlay file"
status: draft
reqDomain: software
reqClass: stakeholder
tags:
  - overlay
  - import
---

Syscribe shall let a project bring in requirements written in another tool (DOORS Next,
Polarion, Jama, …), keep the imported files exactly as the importer wrote them, and still add
the information that only this model knows — variant conditions (`appliesWhen:`), domain,
derivation, lifecycle status, custom links — in a separate file that a re-import never touches.
The tool shall tell the user when an imported text changed after local decisions were made
about it.

## Rationale

The source tool is the system of record for an imported requirement's text. When local edits
and re-imports share one file, either a re-import loses local decisions or a local edit
silently diverges from the source, and a local decision made against an old wording is never
re-reviewed.
