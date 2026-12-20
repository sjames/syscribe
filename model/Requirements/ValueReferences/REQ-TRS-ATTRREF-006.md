---
type: Requirement
id: REQ-TRS-ATTRREF-006
name: "Executable state machines and scenario steps read {{Elem.attr}} design values"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - references
  - attributes
  - state-machine
  - execution
---

A value reference `{{Elem.attr}}` (`REQ-TRS-ATTRREF-001`) in an executable state machine or in an executable scenario step shall be replaced by the attribute's current value before the machine is lowered or the step is parsed, so that running a scenario checks the design value (GH #590, split from GH #585, `ADR-SYS-KNOCKOUT-001` owner decision 5).

1. {#machine} **Machine.** References are read in every string of a `StateDef`/`State`'s `variables:`, `subStates:`, `transitions:`, `initialEffect:` and `entryAction:`: guards, `after:` durations, `when:` conditions, `assign:` and `effect:` expressions, `send:` payloads and initial values. The substituted value is part of the lowered machine, so its hash changes when the value changes.
2. {#steps} **Scenario steps.** In a TestCase's `gherkin`/`feature` blocks, references are read in step lines (`Given`, `When`, `Then`, `And`, `But`, `*`) and in `Examples:` table rows. Feature, Rule, Background, Scenario and Examples titles are not substituted, so a scenario keeps its title and its recorded results when the value changes. Inline code spans stay literal.
3. {#units} **Units.** A numeric value whose `unit:` the expression language knows is substituted as a quantity in parentheses, `(600 ms)`: the units module converts it, so `after: "{{Grid.clearingMs}}"` with `unit: ms` arms a 0.6 s timer and a guard compares it with dimensioned operands. A numeric value with no unit, or with a unit the expression language does not know (`pu`, `count`), is substituted as the plain number. `true`/`false` and every other value are substituted as written; a string or enumeration literal is quoted by the author, as for a feature parameter. A value with a known unit followed by a unit word (`{{Grid.clearingMs}} ms`) is an error that names the doubled unit.
4. {#precedence} **Feature parameters.** A `{{X.y}}` whose element is a `FeatureDef`, or a `::` path or `FEAT-` id that resolves to nothing, stays a feature-parameter placeholder (`value_refs::is_value_target`, the rule of `REQ-TRS-ATTRREF-001`) and is substituted only by a projection.
5. {#projection} **Product lines.** Under `--config` the reference is resolved in the projected model, so it takes the value of the attribute active in that product (an `appliesWhen:`-gated `features:` entry or element). A value bound to a feature parameter reads as the placeholder it holds, and an attribute held by an alternative group is read as `REQ-TRS-VARVAL-006` specifies (GH #601).
6. {#errors} **Errors.** A reference in a machine or a step that does not resolve, or cannot be read as an expression, is `E331` in `validate` (the machine and the steps are then checked with `0`, or `0 s` in an `after:`, in its place, so no parse error points at the braces). Lowering the machine reports the same `E331` as a diagnostic and runs nothing; a step with such a reference errors with a message that quotes it. Neither is a crash.
7. {#refs} **Uses.** `refs <Elem>.<attr>` lists a machine that reads the value among its uses, marked as a state machine (`"in": "machine"` in `--json`).
8. {#scope} **Scope.** Executable `ActionDef`s and the fault `injection:` of an FMEA row or fault-tree event do not read value references yet.

## Documentation

`syscribe help StateDef`, `syscribe help simulate`, `syscribe help knockout`, `syscribe explain E331`, the value-reference and state-machine guides, spec §5.8.
