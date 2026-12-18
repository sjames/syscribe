---
type: Requirement
id: REQ-TRS-SYSMLV2-114
name: "Executable transition fields and send state actions export and read back"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-SYSMLV2-000]
breakdownAdr: Decisions::SysmlV2SubmodelADR
tags:
  - sysmlv2
  - behavior
  - export
---

`export-sysml` shall write the following fields of a `StateDef`/`State` (on a nested or a top-level
transition, at any depth) so that the 0.62 parser and ingestion read them back to the same fields, and
shall not count them as degraded (`REQ-TRS-SYSMLV2-072`) (GitHub #579):

1. **Named payload.** `accept: {payload: T, via: p, as: s}` shall be written `accept s : T via p`, and
   ingestion shall read a payload with both a name and a type as `{payload: T, via: p, as: s}`.
2. **Time and change triggers.** `accept: {after: d}` and `accept: {when: c}` shall be written as the
   native `accept after <d>` / `accept when <c>` with the authored text in the transition's
   `@SyscribeStep { 'after' = '…'; }` (`'when'`), which ingestion reads back as `after:`/`when:`.
3. **Send effect.** `effect: {send: T, via: p, payload: {k: e}}` shall be written `do send new T(k = e)
   via p`, and ingestion shall read a constructed send with named arguments as that map. A
   `{send, via, payload}` `entryAction`/`doAction`/`exitAction` shall be written `entry send new T(…)
   via p;` (`do`, `exit`) and read back the same way.
4. **Assignments.** `assign:` shall be written as `do assign x := e` when it is the transition's only
   action, else as `do action { send …; then assign …; then assign …; }` in the order the machine runs
   them (the effect, then the assignments), with the authored text in the annotation's `'assign'`;
   ingestion shall take `assign:` from the annotation. Without the annotation, a `do assign` keeps its
   earlier reading.
5. **Internal transitions.** SysML v2 has no internal transition: `internal: true` shall be written as a
   transition back to its own source with `internal = 'true'` in the annotation, and read back with
   `internal: true` and no `target:`.
6. **Units.** A quantity in an expression (`230 SI::V`) shall be written bracketed (`230 [SI::V]`); a
   guard that changes spelling this way keeps its authored text in the annotation's `guard`, and a send
   argument is read back with the unit unbracketed.

7. **Feature parameters.** A feature-parameter placeholder (`{{Features::P.x}}`) in a guard or an
   `after:` shall be written as the feature reference `Features::P.x` (the `FeatureDef`'s qualified name,
   then the parameter by feature chaining), a unit after it bracketed (`Features::P.x [ms]`), with the
   authored text in the annotation's `guard`/`'after'`, so that ingestion reads the placeholder back.

An entry these forms would not read back identically stays a comment. The repository ratchet
(`REQ-TRS-SYSMLV2-071`) shall export the whole of `model_gti`, its state machines included, with the
budget unchanged at 0 and no entry counted apart.
