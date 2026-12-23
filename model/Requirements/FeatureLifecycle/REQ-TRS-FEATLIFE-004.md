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

1. {#once} **Reported once.** The check of a stored Configuration against the feature tree (`E225`, `E758` and the derived abstract values) shall omit the retirement constraints, so that a Configuration selecting a retired feature is reported by `E246` and by no second code.
2. {#configure} **Assisted configuration.** `configure` of a Configuration that selects a retired feature shall report it unsatisfiable with the conflict `feature '<F>' is retired`, and `configure --json` shall list the retired features under `retired`.

**Acceptance criteria:**
- In a model with 4 valid products, 2 of which contain feature F, setting `status: retired` on F makes `feature-check --count` report 2.
- `feature-check --deep` reports no `E224` for the retired feature.
- `configure` lists no retired feature among the free choices, and lists it under `retired`.
- `feature-check --deep` of a model whose only Configuration selects a retired feature reports no `E225`.
- `proposed` and `deprecated` leave `feature-check --count` unchanged.
