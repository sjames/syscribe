---
type: Requirement
id: REQ-TRS-CFGVAL-017
name: "Provenance, the generator contract, the configurator and the HTML export mark an overriding entry with the ancestor and the value it replaces"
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
equal to `"own"`. The resolved contract of `generator-request` (`variability.features[]` and
`variability.parameters[]`) shall report an override with `source` equal to `"override"`,
`decidedBy` the Configuration itself and an `overrides` object `{from, was}` naming the ancestor
and its value; `overrides` shall be absent on every other entry. The browser configurator
(`/features`) shall show, for a loaded Configuration, each inherited entry with the ancestor it
comes from and each override with `overrides <ancestor>: <value>`, and `export-html` shall list a
Configuration's entries with the same marks.

## Rationale

`ADR-SYS-CFGVAL-003` decision 7. Today an overriding entry is reported as `own`, so a reader
cannot tell a refinement of the base from a reversal of it. The new kind is additive: no existing
key changes meaning.

**Acceptance criteria:**
- `CONF-VR-CHILD-001` (`TC-TRS-VAR-008`) reports `Features::Opt.gain` with kind `override`,
  from `CONF-VR-BASE-001`, was `3`.
- An own entry for a feature the base does not name is reported with kind `own`.
- The resolved contract of a child that rebinds `Features::Wdt.timeoutMs` from its base's `100`
  reports the parameter with source `override`, `decidedBy` the child and `overrides`
  `{from: <base>, was: 100}`, and a feature it switches off with source `override`; a feature it
  inherits keeps source `inherited`.
- `GET /api/feature-model/configurations` lists, for a child with an override, the entry with kind
  `override`, `from` and `was`; the configurator panel renders it as `overrides <ancestor>: <value>`.
- The `export-html` page of a child with an override shows `overrides <ancestor>: <value>` for the
  entry.
