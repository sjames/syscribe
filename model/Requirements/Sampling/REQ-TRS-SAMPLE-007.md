---
type: Requirement
id: REQ-TRS-SAMPLE-007
name: "validate reports the t-wise interaction coverage of the stored Configurations when a project opts in"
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

When `.syscribe.toml` sets `[variability] interaction_coverage = <t>` with `t` from 1 to 3, `syscribe validate` shall raise one `W255` warning when fewer than all valid t-tuples are contained in a complete Configuration that is neither `draft` nor `retired`, stating the covered and valid counts and the first 5 uncovered tuples (`ADR-SYS-SAMPLE-001` decision 10).

1. {#off} **Opt-in.** Without the key, `validate` raises no `W255` and its output is unchanged.
2. {#draft} **Drafts.** A `draft` Configuration, such as an unreviewed proposal of `sample --write`, does not count as covering.
3. {#malformed} **Malformed key.** A value other than an integer from 1 to 3 is reported as `W757` and the gate is off.
4. {#deny} **Gate.** `validate --deny W255` exits non-zero while the warning is raised.

**Acceptance criteria:**
- On a model whose single approved Configuration covers 6 of 23 valid pairs, `interaction_coverage = 2` raises one `W255` naming 6 of 23 and 17 uncovered.
- After `sample --write` the warning remains; once the written Configurations are `approved` it is gone.
- `interaction_coverage = 4` raises `W757`.
