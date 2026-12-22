---
type: Requirement
id: REQ-TRS-CFGVAL-005
name: "Configuration-validity findings are reported per product, in the lens, and never block a guarded write"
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
---

1. {#inherited} A `Configuration` whose effective selection violates a constraint shall be
   reported even when it inherits every violating entry through `derivedFrom:`; the message shall
   name the ancestor that decided those entries.
2. {#lens} `validate --config <C>` shall report the findings of `C`, and `validate --all-configs`
   shall count them in `C`'s row and exit with status 1 when any is present.
3. {#feature-check} `feature-check` shall report the same findings.
4. {#subconfig} `E518` shall name the code found when a `subConfigurations:` target has one of
   these findings.
5. {#guard} The codes shall not be gating errors of the guarded-write engine: a write that
   introduces one shall be committed and the finding listed in its delta.
