---
type: Requirement
id: REQ-TRS-SAMPLE-001
name: "sample reports the t-wise interaction coverage of the authored Configurations"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-SAMPLE-000]
breakdownAdr: ADR-SYS-SAMPLE-001
tags:
  - variability
  - feature-model
  - verification
---

`syscribe sample --t <t>` shall report the number of valid t-tuples over the interaction universe and the number of them contained in the effective selection of at least one authored Configuration that is complete and not `retired` (`ADR-SYS-SAMPLE-001` decisions 2 and 3).

1. {#universe} **Universe.** The universe is the concrete features that are neither core, dead nor `retired`.
2. {#valid} **Validity.** A t-tuple counts only when some valid product of the feature model contains it.
3. {#readonly} **Read-only.** Without `--write` the command writes no file.

**Acceptance criteria:**
- On `model_gti/` with `--t 2`, the command reports 299 valid pairs over 13 features and 238 of them covered by the 4 authored Configurations.
- On `model/` with `--t 2`, it reports 132 valid pairs and 96 covered.
- A core feature, a dead feature and an abstract feature are absent from the universe.
- `--json` carries `t`, `universe`, `validTuples`, `coveredTuples` and the list of uncovered tuples.
