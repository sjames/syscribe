---
type: Requirement
id: REQ-TRS-EVCODE-006
name: "Link provenance is recorded and shown by the tools"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-EVCODE-001]
breakdownAdr: ADR-SYS-LINKPROV-001
tags:
  - traceability
---

`link-review list` shall report the links needing attention, or all links, as text or JSON. `link-review record` shall write an entry. With `require_reviewed_links` on, `set <element> <link field>.add` by an agent shall record `method: agent`. `show`, `trace` and `export-html` shall show the provenance, and MCP shall list it read-only.
