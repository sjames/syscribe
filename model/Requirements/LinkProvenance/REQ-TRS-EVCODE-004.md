---
type: Requirement
id: REQ-TRS-EVCODE-004
name: "Only a person reviews a trace link"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-EVCODE-001]
breakdownAdr: ADR-SYS-LINKPROV-001
tags:
  - traceability
---

`link-review accept <source> <target>` shall record the reviewer and date and capture the suspect baseline of the target. An agent shall be refused when it writes or changes a review, or drops or relabels an entry that still needs review, through any CLI or MCP writer. A recorded review by an `[agents] actors` author, or by the agent that asserted the link, shall be `W331` and shall not count.
