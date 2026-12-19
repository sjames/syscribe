---
type: Requirement
id: REQ-TRS-GENVAR-009
name: "A reference generator writes aconfig declaration and value files"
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

`examples/generators/aconfig/` shall hold a worked generator that writes Android aconfig files from the `variability` and `options` objects alone, showing that the request is sufficient.

## Behavior

- **Output.** One `.aconfig` declarations file and one flag values textproto, for the `package`, `container` and `namespace` given in `options`. A missing `package` or `namespace` fails the generator.
- **Flags.** One flag per feature that is a real choice and whose window goes beyond `compile`, and one per Boolean parameter with such a window. Names are the stable id in lower case with `_` for `-`, then the parameter name in snake case; two items that give the same name fail the generator.
- **Fields.** `state` is `ENABLED` for a selected feature or a true parameter, otherwise `DISABLED`. `permission` is `READ_WRITE` for an open item and `READ_ONLY` for a closed one. `description` is the feature's name and `bug` its first `extRef`, or `<none>`.
- **Nothing dropped silently.** A parameter that is not Boolean, and each `requires`, `excludes` or parameter constraint that involves an emitted flag, is named in `diagnostics`, since aconfig cannot express it.
- **Sources.** Each file lists the Configuration, its `derivedFrom:` ancestors and the features it was generated from.

## Acceptance

The example's generated files are committed and `generate aconfig --check` exits 0 in CI. The files follow the field names and name grammar of AOSP's `aconfig.proto`.
