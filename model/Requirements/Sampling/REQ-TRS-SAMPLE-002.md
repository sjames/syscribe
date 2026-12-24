---
type: Requirement
id: REQ-TRS-SAMPLE-002
name: "sample proposes valid Configurations that cover every valid t-tuple the authored ones leave uncovered, deterministically"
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

`syscribe sample --t <t> [--seed N]` shall propose feature selections, each a valid product of the feature model, such that every valid t-tuple is contained in an authored Configuration or a proposal, and shall give byte-identical output for the same model, `t` and seed (`ADR-SYS-SAMPLE-001` decision 4).

1. {#valid} **Validity.** Each proposal satisfies every rule `validate` checks for a Configuration (`E216`–`E220`, `E244`).
2. {#complete} **Coverage.** After the proposals, the number of uncovered valid t-tuples is 0, unless `--max-configs` stopped the generation, in which case the remaining tuples are listed.
3. {#seed} **Seed.** The default seed is 0; a different seed may change the proposals and leaves the coverage complete.
4. {#rerun} **Fixed point.** Run on a model to which its own proposals were added, the command proposes nothing.

**Acceptance criteria:**
- On `model_gti/` with `--t 2`, every proposal validates with `validate --config` once written, and the union with the authored Configurations covers all 299 valid pairs.
- Two runs with seed 0 on the same model give byte-identical `--json` output; the generator uses no hash-ordered collection, no clock and no platform-dependent random source.
- On random feature models of 4 to 8 features with `t` from 1 to 3, the reported valid and covered counts equal a brute-force count over `feature-check --enumerate`, and every proposal is one of the enumerated products.
- On `examples/ple-fixture` with `--t 2`, no more than 10 proposals are made.
