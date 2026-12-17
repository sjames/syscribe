---
type: Requirement
id: REQ-TRS-FMT-006
name: "loopKind: loop is an unconditional LoopAction"
status: draft
reqDomain: software
reqClass: system
tags:
  - format
  - action-flow
---

A `LoopAction`'s `loopKind:` shall be one of `while`, `until`, `for` or `loop`. `loop` repeats its
`body:` with no condition: it is SysML v2's bare `loop { … }`, which ingestion of a `sysmlSubmodel`
already reads into `loopKind: loop` and `export-sysml` already writes.

1. `loopKind: loop` is accepted wherever `loopKind` is checked: it raises no `E117`.
2. A `loop` that also carries `condition:` is error `E117`; a conditioned loop is `while` or `until`.
3. In an executable `ActionDef` (REQ-TRS-ACTSCHEMA-001) a `loopKind: loop` sub-action is error
   `E887`, because a loop with no condition never ends.
4. Diagrams label it: an action-flow loop container is drawn `<name> [loop]`, a derived sequence
   diagram's loop fragment has no guard.
5. A `LoopAction` with `loopKind: loop` round-trips through `export-sysml` and ingestion unchanged.

## Rationale

Owner decision 1 of GH #580 (from #577): ingestion and export already produced and accepted `loop`,
but the format's vocabulary (`while | until | for`) and `E117` rejected it, so a model read from
SysML v2 failed its own validation.
