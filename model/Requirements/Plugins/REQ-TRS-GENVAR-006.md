---
type: Requirement
id: REQ-TRS-GENVAR-006
name: "A generator receives the options its project configures"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-GENVAR-001]
breakdownAdr: ADR-SYS-GEN-002
tags:
  - plugins
  - generators
  - variability
---

A project shall be able to declare settings for a generator in a `[plugins.<alias>.options]` table of `.syscribe.toml`, and the request shall carry them unchanged as `options`.

## Behavior

- Any TOML value is accepted and converted to JSON; a TOML date or time becomes a string. Syscribe does not interpret or check the content.
- The key is absent from the request when the table is absent.
- `options` applies to `kind = "generator"` only.
- `generate --check` reports files as `differs` when a changed option changes the output.
- The guide warns that the options are stored in the repository and are not a place for secrets.
