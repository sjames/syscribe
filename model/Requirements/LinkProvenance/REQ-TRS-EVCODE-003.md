---
type: Requirement
id: REQ-TRS-EVCODE-003
name: "Coverage can exclude links that no person reviewed"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-EVCODE-001]
breakdownAdr: ADR-SYS-LINKPROV-001
tags:
  - traceability
---

With `[traceability] require_reviewed_links = true`, a link whose method is `agent` or `inferred`, or whose check rejected it, and which no person reviewed, shall give no coverage credit in `W002`, `W003`, `W300`, `W305`, `W306`, the parent roll-up and `W310`; the finding shall name the links not counted. With `unattributed_links = "uncounted"` a link of unknown provenance shall be treated the same. Without the key, findings shall be unchanged.
