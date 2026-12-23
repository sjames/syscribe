---
type: Requirement
id: REQ-TRS-CFGVAL-015
name: "A decision of a staged ancestor is closed for every descendant, staged or not"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-CFGVAL-000]
breakdownAdr: ADR-SYS-CFGVAL-003
tags:
  - variability
  - configuration
  - binding-time
---

`validate` shall raise error `E754` on a `Configuration`, with or without `bindingStage:`, that
gives a feature or a `<feature>.<param>` a different value than the nearest ancestor on its
`derivedFrom:` chain that authors the key, when that ancestor declares a `bindingStage:`. An
`overrides:` entry for the key shall not suppress `E754`.

## Rationale

`ADR-SYS-CFGVAL-003` decision 4. Today `E754` is raised only when the descendant is itself
staged, so removing `bindingStage:` from a Configuration reopens every decision its staged chain
closed (measured on `qual/fixtures/TC-TRS-BT-014/featclosed` with the child's stage removed: no
finding). This makes `REQ-TRS-BT-014` hold as worded for staged ancestors.

**Acceptance criteria:**
- The `TC-TRS-BT-014` `featclosed` and `rebind` fixtures with the child's `bindingStage:` removed
  each raise one `E754`; with the key also listed in `overrides:`, still one `E754` and no `W234`.
- A staged child that changes a value of an unstaged ancestor raises `W234`, not `E754`.
