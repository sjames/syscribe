---
type: Requirement
id: REQ-TRS-SMVAR-001
name: "A sub-state or a transition with appliesWhen is part of the products in which its condition holds"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - variability
  - state-machine
---

A `subStates:` entry and a `transitions:` entry of a `StateDef` or `State`, at any nesting depth, may
carry `appliesWhen:` (`ADR-SYS-SMVAR-001`).

1. {#projection} The projection onto a Configuration shall leave out every such entry whose
   condition is false under the Configuration's selection, and keep every other entry.
2. {#nesting} A sub-state that is left out shall take its nested `subStates:` and its own
   `transitions:` with it.
3. {#staged} An entry whose condition names a feature that a staged Configuration leaves open shall
   be kept.
4. {#dangling} A transition shall not be left out on account of another entry: a transition whose
   own condition does not fail and whose source or target sub-state is left out shall stay in the
   product, where it raises `W076`.
5. {#readers} `validate --config`, `validate --all-configs`, `simulate --config` and `compile
   --config` shall read the projected machine.

## Rationale

GH #649. A product that differs from another by one mode or one timed transition needed a second
state machine. Rule 4 is the owner's decision: nothing leaves a product without a condition
written on it, as for a connection to a gated part (`E127`).
