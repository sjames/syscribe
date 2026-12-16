---
type: Requirement
id: REQ-TRS-EVCODE-005
name: "Links are exported for external validation and verdicts ingested"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-EVCODE-001]
breakdownAdr: ADR-SYS-LINKPROV-001
tags:
  - traceability
---

`link-review export` shall write candidate links as JSON with the text and content hash of both ends. `link-review ingest` shall record each verdict (`confirmed`, `rejected`, `uncertain`) as the `check` of its link. A malformed verdict, one on a link the model does not have, or one whose hashes do not match the current content shall reject the file with nothing written. A rejected link not since reviewed shall be `W332`.
