---
type: Requirement
id: REQ-TRS-FEATLIFE-004
name: "Feature-model analysis treats a retired feature as deselected in every product"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-FEATLIFE-000]
breakdownAdr: ADR-SYS-FEATLIFE-001
tags:
  - variability
  - feature-model
---

Every reader that analyses the space of valid products (`feature-check --deep`, `--count`, `--enumerate`, `configure`, `residual`, the browser configurator and configuration sampling) shall add the constraint that each `retired` feature is deselected, and shall not report a retired feature itself as a dead feature (`ADR-SYS-FEATLIFE-001` decision 4).

**Acceptance criteria:**
- In a model with 4 valid products, 2 of which contain feature F, setting `status: retired` on F makes `feature-check --count` report 2.
- `feature-check --deep` reports no `E224` for the retired feature.
- `configure` lists no retired feature among the free choices.
- `proposed` and `deprecated` leave `feature-check --count` unchanged.
