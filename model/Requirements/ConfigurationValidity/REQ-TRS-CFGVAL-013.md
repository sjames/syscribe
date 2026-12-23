---
type: Requirement
id: REQ-TRS-CFGVAL-013
name: "An override of an inherited decision that the Configuration does not declare is reported"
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

An own entry of a `Configuration` is an *override* when the nearest ancestor on its
`derivedFrom:` chain that authors the same key gave that key a different value: a `features:`
entry whose `true`/`false` value differs from that ancestor's entry for the same feature (a
`FEAT-*` id and the qualified name being the same key), or a `parameterBindings:` entry whose value
differs from that ancestor's binding of the same `<feature>.<param>`, numbers compared by value.

`validate` shall raise warning `W234` on each override whose key the Configuration's own
`overrides:` list does not name, for every `status:`. The message shall name the key, the
ancestor, the ancestor's value and the `overrides:` entry that declares it. `W234` shall not block
a guarded write.

An entry with the same value as the ancestor's, and an entry for a key that no ancestor authors
(including a feature the ancestor only implied through the feature tree or left undecided), shall
raise no `W234`.

## Rationale

`ADR-SYS-CFGVAL-003` decisions 2 and 3. No feature-model tool or standard surveyed accepts a
silent change of an inherited decision; `scripts/kconfig/merge_config.sh` reports every
redefinition and can make it fatal (`-s`), the role `--deny W234` takes here.

**Acceptance criteria:**
- A child that sets a feature its base selected to `false`, with no `overrides:`, has one `W234`
  naming the feature, the base and `true`; adding the feature to `overrides:` removes it.
- A child that binds a parameter its base bound to a different value has one `W234`; binding
  `1000.0` where the base bound `1000` has none.
- A child that sets a feature its base only implied, or did not name, has no `W234`.
- A grandchild that changes a value its parent overrode reports its parent, not the root base.
