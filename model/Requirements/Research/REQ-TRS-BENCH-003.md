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
  name). A unit **shall** be compared by its last `::` segment and a number by its numeric value.
Equivalent forms **shall** score the same: a feature typed `type: X` or `type: Port` +
`typedBy: X`, and an allocation written as `allocatedTo:` on the source, `allocatedFrom:` on the
target, or an `Allocation` element with one source and one target. A usage owned by a
non-package element **shall** score as the equivalent `features:` entry of its owner. Package
placement **shall not** affect a score.

The headline scores **shall** be computed after **name alignment**. It pairs each generated
element name with at most one reference element name, and each feature name with at most one
reference feature name, one-to-one and deterministically. Exact normalised matches pair first.
The remaining names pair greedily on word-set similarity of at least 0.5. A name of an element
with a stable id **shall never** be aligned. The report **shall** list the pairs made, and
**shall** also give the strict scores (no alignment). `--strict` **shall** make the strict
scores the headline.
- **`validF1`:** the micro F1 when `valid`, otherwise 0.

A model that `syscribe export` cannot load **shall** score 0 on every class and still produce a
report. Output **shall** be JSON with `--json` and a Markdown table otherwise, and the same inputs
**shall** give byte-identical output. The scorer **shall** use only the Python 3 standard
library.

**Acceptance criteria:** a reference scored against itself gives F1 = 1.0 in every class that
has claims. Moving elements into other packages leaves every score unchanged. Renaming one
element, or dropping one feature, lowers recall in the affected classes and only in those. A
model that renames `Pump` to `FuelPump` scores 1.0 aligned and below 1.0 strict. A changed
stable id is not aligned. Part usages written as child files of their owner score the same as
`features:` entries. A
model with a validation error gets `validF1` 0 while its claim F1 is still reported. A directory
that is not a model scores 0 and the scorer exits 0.
