---
type: Requirement
id: REQ-TRS-USAGE-008
name: "A stereotype applied to a feature is checked and counted"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-USAGE-001]
breakdownAdr: ADR-SYS-USAGE-001
tags:
  - metadata
---

A `metadata:` application on a `features:` entry shall be checked and reported as an element's
is (`ADR-SYS-USAGE-001` rule 7).

1. {#check} **Checks.** An application that does not resolve to a `MetadataDef` is `E317`. A tagged
   value the stereotype does not declare is `W045`. Typed tagged values are checked as on an
   element.
2. {#meta} **meta.** `meta` counts entry applications. `meta --def` lists them as
   `<Owner>.<feature>`, and `--json` adds a `feature` field to such entries.
