---
type: Requirement
id: REQ-TRS-SAMPLE-006
name: "sample bounds its work and reports, per proposal, the tests whose verification slice it changes"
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

`syscribe sample` shall accept `t` only from 1 to 3, shall refuse a run whose number of candidate t-tuples exceeds 10 000 000 or whose feature model exceeds 5000 features, shall stop after `--max-configs` proposals (default 1000), and shall report for each proposal in `--json` the count `newSlices` of TestCases whose verification slice differs from their slice in every authored complete Configuration (`ADR-SYS-SAMPLE-001` decisions 8 and 9).

1. {#refuse} **Refusal.** A refused run names the number of features in the universe and the candidate count, and exits 1.
2. {#cap} **Cap.** A run stopped by `--max-configs` lists the uncovered tuples and exits 0.
3. {#slices} **Slices.** `--no-slices` omits `newSlices`; computing it writes nothing and ingests nothing.

**Acceptance criteria:**
- `--t 4` is a usage error with exit status 1.
- A synthetic catalogue of 500 independent optional features with `--t 3` is refused, naming 500 and the candidate count.
- With `--max-configs 1` on `model_gti/`, one proposal is made and the remaining uncovered pairs are listed.
- On `examples/evidence-transfer`, a proposal whose products differ from an authored one only in features that gate no element has `newSlices` 0.
