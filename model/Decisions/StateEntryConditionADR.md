---
type: ADR
id: ADR-SYS-SMVAR-001
name: "A sub-state and a transition of a state machine may carry appliesWhen; a transition left dangling in a product is reported, never removed"
status: accepted
tags:
  - variability
  - state-machine
---

## Context

GH #649, the follow-up to GH #642. `appliesWhen:` gates a whole element (a whole `StateDef` included)
and, since GH #448 and `ADR-SYS-VARVAL-001`, an inline `features:` or `connections:` entry. The
entries of a state machine, `subStates:` and `transitions:`, could not be gated: written there, the
key was ignored (no finding before 0.68.0, `W047` since) and the transition stayed in every product.
A product line whose variants differ by one mode of operation or one timed transition had to keep two
whole machines, each gated, exhibited by a part of its own.

Checked on main at 09f3d3aa: the projection already has the entry mechanism
(`projection::drop_inactive_entries`, three-valued for a staged Configuration), and everything that
runs a machine under `--config` (`simulate`, `compile`, scenario execution, coverage, the derived
state diagram, `validate --config`) reads the projected element. Only the lists were missing.

### Product-line practice

The comparison is from the standards and tool documentation as the author knows them; they were not
read again for this ADR.

| Source | What it does | Here |
|---|---|---|
| ISO/IEC 26580 (feature-based PLE) | A shared asset is a superset with variation points at any granularity; the configurator derives each product's asset instance from the feature selection. | Followed: the machine is one superset asset, an entry is a variation point. |
| ISO/IEC 26550, 26558 | Variability is bound in the artefact at a variation point, with the dependency to the feature model explicit. | Followed: the condition is written on the entry and checked against the feature model (`E209`). |
| pure::variants, BigLever Gears (UML/SysML tool integrations) | A restriction or variation-point logic on any model element, a state or a transition included; the variant model is the superset with the excluded elements deleted. Deleting a state in the modelling tool takes the transitions attached to it. | Followed for the granularity. **Diverges** on the attached transitions: see decision 3. |
| FeatureIDE, CIDE (annotative approach) | Only optional syntax nodes may be annotated, a removed node takes its children, and a reference left dangling in some product is a type error of the product line, not a silent removal. | Followed: nested entries go with their sub-state; a dangling transition is a finding. |
| SysML v2 `variation` / `variant` | A variation point is a definition or usage with enumerated variants. A transition is not a usage that can be a variation. | Not used: Syscribe binds variability by feature condition on every other entry and element; a second mechanism for machines would not compose with `Configuration`. |

## Decision

1. **A sub-state and a transition may carry `appliesWhen:`**, at any nesting depth, in the language
   of an element's condition. It is conjoined with the owning element's effective condition and with
   the condition of every sub-state the entry is nested in. `E228` (placement) does not apply.
2. **The projection drops an entry whose condition is false.** A sub-state that is left out takes
   its nested sub-states and its own transitions with it. A feature a staged Configuration leaves
   open keeps the entry, as for an element. An entry whose condition holds is a plain entry of the
   product: the projected machine carries no condition on it.
3. **A transition is never removed on account of another entry.** A transition with no condition (or
   a condition that holds) whose source or target sub-state is left out stays in the product and is
   the existing `W076` there (`validate --config`, `--all-configs`, gateable with `--deny W076`). The
   author writes the condition on the transition as well. This is the rule for a connection to a
   gated part (`E127`), and nothing leaves a product without a condition written on it.
4. **Completeness is judged per product.** In the base model, which holds the entries of every
   product at once, initial sub-states that each carry a condition count as one for `W074`, and a
   transition with a condition takes no part in `W072`. Under `--config` the rules `W070`–`W078`
   read the projected machine with no exemption: a product with no initial state is `W073`, a state
   reachable only through a transition that is left out is `W070`.
5. **The checks and listings of an entry condition apply.** `E209` for a malformed condition or an
   operand that is not a `FeatureDef`; `feature <F>` lists the entries under Gates; `list --feature
   <F>` lists their machine; `diff --config A --config B` lists the sub-states and transitions that
   are in one product only. Alternative groups (`E252`, `W252`, `W253`) stay a `features:` matter:
   two sub-states of one name are not alternatives.
6. **Without a Configuration the machine is the superset.** `show`, `export`, the state diagram and
   `validate` read it as written. `simulate` and scenario execution run it and say on stderr that
   it is the behaviour of no single product.
7. **SysML text.** In a `sysmlSubmodel:` package, `@SyscribeFeature { featureId = '<expr>'; }` in
   the body of a sub-state or of a transition is that entry's `appliesWhen:`, and `export-sysml`
   writes it back.
8. **`W047` no longer names `appliesWhen`** in a sub-state or transition (REQ-TRS-SCHEMA-004
   #applieswhen is withdrawn). A model that uses the key declares the capability
   `stateEntryConditions` (0.70.0), so an older tool refuses it instead of keeping the entries in
   every product.

## Consequences

- One machine per behaviour, with the variant part visible where it differs.
- A dangling transition is found only when a product is validated. A project that gates
  sub-states should run `validate --all-configs --deny W076` in CI. A check of every valid product by
  the SAT engine (the analogue of `W253`) is not part of this decision.
- The base-model exemptions of decision 4 mean `W072` and `W074` can be missed until a product is
  validated.
- A condition written as a list (`appliesWhen: [A, B]`) on an entry has no SysML text form and is
  reported by `export-sysml` as not exported.

## Alternatives considered

- **Remove a transition whose endpoint is left out.** The habit of UML tools. Rejected by the owner:
  a transition would leave a product with no condition on it, and the rule would differ from
  connections.
- **Transitions only.** No question of a missing initial state, but an optional mode still needs a
  machine of its own. Rejected by the owner.
- **Keep the workaround** (a `StateDef` per variant). It duplicates the common states and lets them
  drift apart.

## Owner decisions (2027-01-02)

Asked in the session that implemented GH #649, answered by sjames:

1. A transition that names a left-out sub-state and carries no condition: **report it** (`W076` in
   that product), do not remove it.
2. Which entries may be gated: **sub-states and transitions**, at any depth.
