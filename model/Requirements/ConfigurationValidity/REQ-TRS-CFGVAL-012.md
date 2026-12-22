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

The `E516`, `E517`, `E518`, `E519`, `E523` and `W513` findings of `<C>` (what it consolidates
through `subConfigurations:`) shall be those that `validate` of the whole model raises on `<C>`
(GH #633): a Configuration that `<C>` consolidates shall resolve although the lens leaves it out,
also when its selection is the same as that of `<C>`, and an error raised on it shall be reported
as one `E518` of `<C>`, not as a finding of its own.

## Rationale

`ADR-SYS-CFGVAL-002` (*Context*, further defects) found that the lens of the draft `CONF-SCR-DRAFT`
showed the two `E216` of `CONF-SCR-NAV`, which selects the same features: the row of one product
was failed by another product's file.

Keeping `<C>` alone in the lens also left out the Configurations it consolidates, so a local
`subConfigurations:` entry was reported as dangling (`E516`) and the `E518` of an invalid one was
lost (GH #633).
