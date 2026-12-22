---
type: Requirement
id: REQ-TRS-CFGVAL-012
name: "The lens of a stored Configuration reports no finding of another Configuration"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-CFGVAL-000]
breakdownAdr: ADR-SYS-CFGVAL-002
tags:
  - variability
  - feature-model
  - validation
---

`validate --config <C>`, where `<C>` names a stored `Configuration`, and the row of `<C>` in
`validate --all-configs` shall report the findings raised on `<C>` and the findings of the model
projected onto its effective selection, and no finding raised on another stored `Configuration`.
This holds for a Configuration whose selection is the same as that of `<C>` (GH #630): a `draft`
Configuration shall pass in the lens when only an `approved` Configuration with the same selection
has a finding. A requirement shall be judged against `<C>` alone, not against the other
Configurations with the same selection (GH #245). A `--config` argument that lists features
instead of naming a stored Configuration shall keep every stored Configuration with that
selection.

## Rationale

`ADR-SYS-CFGVAL-002` (*Context*, further defects) found that the lens of the draft `CONF-SCR-DRAFT`
showed the two `E216` of `CONF-SCR-NAV`, which selects the same features: the row of one product
was failed by another product's file.
