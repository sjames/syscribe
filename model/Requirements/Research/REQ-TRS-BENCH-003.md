---
type: Requirement
id: REQ-TRS-BENCH-003
name: "The benchmark scorer shall rate a generated model by validity and by typed-claim precision, recall and F1 against the reference"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-BENCH-001]
breakdownAdr: ADR-SYS-BENCH-001
tags:
  - research
  - benchmark
---

`bench/score.py <generated> <reference>` **shall** read both models only through
`syscribe export` and `syscribe validate --json`, and **shall** report:

- **validity:** error count, warning count, the codes raised, and `valid` (no error);
- **agreement:** precision, recall and F1 for each claim class of `ADR-SYS-BENCH-001`
  (`element`, `feature`, `relation`, `connection`, `value`) and micro-averaged over all of them.
  Claims **shall** be compared on normalised keys (lower case, letters and digits only; a
  reference by its last `::` segment; an element by its `id` when it has one, otherwise by its
  name). Package placement **shall not** affect a score.
- **`validF1`:** the micro F1 when `valid`, otherwise 0.

A model that `syscribe export` cannot load **shall** score 0 on every class and still produce a
report. Output **shall** be JSON with `--json` and a Markdown table otherwise, and the same inputs
**shall** give byte-identical output. The scorer **shall** use only the Python 3 standard
library.

**Acceptance criteria:** a reference scored against itself gives F1 = 1.0 in every class that
has claims. Moving elements into other packages leaves every score unchanged. Renaming one
element, or dropping one feature, lowers recall in the affected classes and only in those. A
model with a validation error gets `validF1` 0 while its claim F1 is still reported. A directory
that is not a model scores 0 and the scorer exits 0.
