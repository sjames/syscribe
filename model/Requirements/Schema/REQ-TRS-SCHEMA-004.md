---
type: Requirement
id: REQ-TRS-SCHEMA-004
name: "Unrecognized keys inside a subStates: or transitions: entry raise a warning"
status: draft
reqDomain: software
reqClass: system
tags:
  - schema
  - validation
  - state-machine
---

1. {#keys} The unrecognised-field warning `W047` of REQ-TRS-SCHEMA-001 shall also cover the keys
   of every entry of the `subStates:` and `transitions:` lists of a `StateDef` or `State`, nested
   `subStates:` and the `transitions:` of a sub-state included. A key that is not a sub-state
   field (§8.8.2) or a transition field (§8.8.3, the deprecated aliases `from`, `to` and `trigger`
   included) shall raise one `W047` on the element's file.
2. {#naming} The message shall name the key and its entry: a sub-state by its dotted path
   (`outer.inner`), a transition by its source, its target and its position in its list.
3. {#applieswhen} For the key `appliesWhen` the message shall state that a transition or
   sub-state cannot be conditioned on a feature, that the entry stays in every product, and that
   the optional behaviour belongs in a `StateDef` of its own that carries the condition.
4. {#misplaced} For a trigger key written on the transition instead of inside `accept:` (`after`,
   `when`, `done`, `payload`, `via`, `as`), and for `send` written outside `effect:`, the message
   shall name the map the key belongs in.
5. {#scope} An element of any other type, and an entry that uses only recognised keys, shall
   raise no such finding. The warning stays advisory and gateable with `--deny W047`, as in
   REQ-TRS-SCHEMA-001.

## Rationale

GH #642. A `features:` or `connections:` entry may carry its own `appliesWhen:` (§9.10), so an
author or an agent writes it on a transition by analogy. Nothing read it and nothing reported it:
`validate --config` was clean and `simulate --config` fired the transition in a product that does
not select the feature, so the design of that product was wrong with no finding. REQ-TRS-SCHEMA-003
closed the same gap for `features:` entries. Conditioning a transition in the projection is a
separate decision (an ADR with the product-line standards comparison); until it is taken, the key
is reported and the workaround named.
