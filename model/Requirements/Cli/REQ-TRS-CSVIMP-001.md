---
type: Requirement
id: REQ-TRS-CSVIMP-001
name: "Requirements are imported from a spreadsheet through a column mapping"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - cli
  - import
---

Syscribe shall create and update `Requirement` elements from a CSV file, using a mapping that the
project declares from columns to requirement fields. The identifier used by the source shall be kept
in `extRef:`, and a repeated import shall match existing requirements by it. A dry run shall list
what would be created and changed without writing anything.

## Rationale

Customer requirements arrive as spreadsheets as well as ReqIF. GH #241 asked for both; only
`import-reqif` (`REQ-TRS-REQIFIMP-001`) was delivered. A draft statement of intent, to be refined
before implementation.
