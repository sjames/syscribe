---
type: Requirement
id: REQ-TRS-CFGVAL-014
name: "A Configuration declares the inherited decisions it overrides in an overrides list"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-CFGVAL-000]
breakdownAdr: ADR-SYS-CFGVAL-003
tags:
  - variability
  - configuration
  - validation
---

A `Configuration` shall accept an optional `overrides:` field: a list of strings, each a feature
reference or a `<feature>.<param>` key in a form that `features:` or `parameterBindings:` accepts.
`overrides:` shall not be inherited through `derivedFrom:`.

`validate` shall raise:

- error `E245` when `overrides:` is not a list of strings, or when an entry resolves to no
  `FeatureDef` or declared parameter of the model (a key reached only through
  `subConfigurations:` is `E245`);
- warning `W235` when an entry overrides nothing: the Configuration has no own entry for the key,
  its own entry has the same value as the nearest ancestor that authors the key, no ancestor
  authors the key, or the Configuration has no `derivedFrom:`. A Configuration whose
  `derivedFrom:` raises `E234`, `E235`, `E236` or `E237` shall raise no `W235`.

`set <Configuration> overrides.add <key>` and `overrides.remove <key>` shall edit the list.
`bind <Configuration> <key> <value> --override` shall write the value and add the key to
`overrides:` in the same write when the value overrides an inherited one, and shall write nothing
and exit 1 when it overrides nothing or when the ancestor it overrides declares a `bindingStage:`
(`E754`, `REQ-TRS-CFGVAL-015`). `bind` without `--override` shall list the `W234` the write
introduces among its new warnings and name the `--override` flag that declares it. The field shall
be registered as the model-format capability `configurationOverrides`.

## Rationale

`ADR-SYS-CFGVAL-003` decision 3. The declaration is on the child, where the change is made, and is
a list so that adding it changes no type of a `features:` value.

**Acceptance criteria:**
- A child listing a feature it overrides is clean; the same list in a Configuration with no
  `derivedFrom:` is `W235`.
- An entry naming a feature the child does not set is `W235`; an entry naming no feature or
  parameter is `E245`; `overrides: Features::X` (a string, not a list) is `E245`.
- A grandchild of a child with `overrides:` that sets nothing raises no finding for the parent's
  list.
- `set <child> overrides.add <key>` on a child with one undeclared override exits 0 and leaves
  the child with no finding.
- `bind <child> <key> <value> --override` for a value that differs from the base's exits 0 and
  leaves the child with the value, the key in `overrides:` and no finding; the same command without
  `--override` exits 0 and lists one new `W234`; `--override` for a value equal to the base's
  exits 1 and leaves the file unchanged; `--override` for a value that changes a staged base's
  binding exits 1 with `E754` and leaves the file unchanged.
