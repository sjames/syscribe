---
type: Requirement
id: REQ-TRS-SMMUT-002
name: "Mutation analysis does not report provably equivalent mutants as survivors"
status: draft
reqDomain: software
reqClass: system
tags:
  - execution
  - state-machine
---

`syscribe mutate` shall keep two classes of equivalent mutants out of the survivors and out of the score (GH #315, part of #272). This refines the mutant list and the score of REQ-TRS-SMMUT-001. Both rules claim equivalence only when it is certain; anything they do not recognise keeps the behaviour of REQ-TRS-SMMUT-001.

- **Disjoint guards (`swap-order`).** No `swap-order` mutant is generated for two transitions whose guards cannot both hold. That is the case when a conjunct of one guard and a conjunct of the other either bound the same expression to intervals that do not meet (`x <= 850` / `x > 850`, `x == 1` / `x == 2`), or compare the same two operands with complementary operators (`<`/`>=`, `<=`/`>`, `==`/`!=`), also in mirrored form (`850 < x` / `x <= 850`, `p > s.p` / `s.p >= p`). A disjunction is not analysed. Each skipped swap is listed in the report as `skipped: guards disjoint` (JSON `skipped`).
- **Literal shifts on a stepped variable.** A `literal-shift` of the bound of a comparison `v OP c` (or `c OP v`) in a guard or `when`, where `v` is a machine variable, is reported as **equivalent-suspect** (JSON fate `equivalentSuspect`, count `equivalentSuspect`) when no value `v` can take lies where the two comparisons differ. `<=` and `>` differ on `(lo, hi]`, `<` and `>=` on `[lo, hi)`, and `==` and `!=` at the two bounds, where `lo` and `hi` are the original and shifted bounds in order.
- **The values of a variable** are computed over its initial value and every `assign` in the machine (transitions, entry, exit, initial effect), as a grid `offset + k·step` with integer `k`. Integer literals, the machine's variables, `+`, `-`, `*`, unary minus, `if … then … else`, `min`, `max` and `abs` keep a value on a grid. Anything else makes the variable's values unknown, and no shift on it is equivalent: a division or another function, a non-integer or temperature literal, an event field, a model attribute, a value written back by an executable behaviour, or a value a scenario sets from outside (`Given <var> is …`, an environment input).
- **Only identical runs.** An equivalent-suspect must also have survived with a trace identical to the original's on every scenario. A mutant that is killed, or whose trace differs, keeps its fate. A mutant no scenario reaches stays *not exercised*.
- **Scope.** Both rules apply to `mutate` on a single state machine. The parts of a composite get the disjoint-guard rule but no equivalent-suspect classification, because bindings and plants also write their variables. An `ActionDef` gets neither.
- The score stays killed ÷ (killed + survived).
