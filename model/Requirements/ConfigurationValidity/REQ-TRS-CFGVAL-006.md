---
type: Requirement
id: REQ-TRS-CFGVAL-006
name: "E225 does not repeat a violation that validate reports, and every code is documented and registered"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-CFGVAL-000]
breakdownAdr: ADR-SYS-CFGVAL-001
tags:
  - variability
  - feature-model
  - validation
  - docs
---

1. {#e225} `feature-check --deep` shall raise `E225` for a `Configuration` only for a violation
   that none of the codes of `REQ-TRS-CFGVAL-001` to `REQ-TRS-CFGVAL-003` reports for it, and
   shall not raise it for a staged `Configuration` with a non-empty open set (`E758` judges it);
   for another `Configuration` with a non-empty open set it shall raise it only when no value of
   the open features satisfies the structural constraints.
2. {#docs} Every code these requirements emit shall have a row in `prompts/spec/validation.md`
   and in `docs/validation/rules.md`, an `explain` entry, and a statement in spec §9.11 of which
   command reports it; spec §9.8 and §9.11 shall no longer describe `E216`–`E218` as not
   implemented.
