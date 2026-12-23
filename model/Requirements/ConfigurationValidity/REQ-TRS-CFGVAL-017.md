---
type: Requirement
id: REQ-TRS-CFGVAL-017
name: "Provenance marks an overriding entry with the ancestor and the value it replaces"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-CFGVAL-000]
breakdownAdr: ADR-SYS-CFGVAL-003
tags:
  - variability
  - configuration
---

For an override (`REQ-TRS-CFGVAL-013`), declared or not, `show <Configuration>` shall print the
entry with `(overrides <ancestor>: <value>)`, and `configure --json` and `show --json` shall
report it with `source.kind` equal to `"override"`, `source.from` the ancestor's id and
`source.was` the ancestor's value. An own entry that overrides nothing shall keep `source.kind`
equal to `"own"`. The resolved contract of `generator-request` shall report an override as
`own`.

## Rationale

`ADR-SYS-CFGVAL-003` decision 7. Today an overriding entry is reported as `own`, so a reader
cannot tell a refinement of the base from a reversal of it. The new kind is additive: no existing
key changes meaning.

**Acceptance criteria:**
- `CONF-VR-CHILD-001` (`TC-TRS-VAR-008`) reports `Features::Opt.gain` with kind `override`,
  from `CONF-VR-BASE-001`, was `3`.
- An own entry for a feature the base does not name is reported with kind `own`.
