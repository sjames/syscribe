---
type: Requirement
id: REQ-TRS-GENVAR-001
name: "A generator plugin can write any platform configuration file from a Configuration"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - plugins
  - generators
  - variability
---

A generator plugin shall receive the complete, resolved variability of a Configuration (features, parameters, constraints, binding windows and what is still open), so that a configuration file in any platform's format can be generated without a format built into Syscribe and without the plugin re-implementing Syscribe's resolution rules (GH #592).

Decided in `ADR-SYS-GEN-002` and broken down into `REQ-TRS-GENVAR-002` (the `variability` object), `-003` (state and openness), `-004` (one contract with `params export`), `-005` (binding a parameter before its feature), `-006` (options), `-007` (published schemas), `-008` (`--print-request` and `--stage`) and `-009` (the aconfig reference generator).

## Rationale

A system with late-bound features and parameters reads them in the form its platform defines (Android aconfig, OpenFeature flagd, a vendor format). Those formats are owned by other projects and change on their own schedule.
