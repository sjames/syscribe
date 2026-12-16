---
type: Requirement
id: REQ-TRS-OVERLAY-005
name: "The lifecycle status of an imported requirement shall be local, and the merge shall inject draft when no overlay sets it"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-OVERLAY-000]
breakdownAdr: ADR-SYS-OVERLAY-001
tags:
  - overlay
  - import
---

The `status` of an imported requirement **shall** be a local field, set only in its overlay.
When neither file sets `status`, the merge **shall** inject `status: draft` into the merged
element, recorded as a default (REQ-TRS-OVERLAY-004), so that the required-field check `E004`
passes and every draft check treats the requirement as draft.

`sourceStatus` from the base **shall** never be read as, or mapped to, `status` by any rule or
command.

**Acceptance criteria:** an imported requirement with no overlay raises no `E004` and is
reported as `draft` by `show` and MCP `get_element` (with the status marked as a default); adding
an overlay with `status: approved` and no satisfying element raises `W300` on it; base
`sourceStatus: Approved` changes no finding.
