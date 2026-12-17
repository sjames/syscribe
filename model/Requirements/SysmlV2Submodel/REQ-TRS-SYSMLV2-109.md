---
type: Requirement
id: REQ-TRS-SYSMLV2-109
name: "Operation calls, an accept's after, call timeouts and loops with no loopKind export and read back"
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

`export-sysml` shall write the following `subActions:` entries (at any depth, including `then`/`else`/
`body`) so that the 0.62 parser and ingestion read them back to the same fields, and shall not count
them as degraded (`REQ-TRS-SYSMLV2-072`) (GitHub #572):

1. **Operation call.** A `PerformAction` with `operation: <owner>::<op>` shall be written
   `action <name> : <op> { in <arg> = <value>; … @SyscribeStep { operation = '<op>'; … } }`, and a
   `SendAction` with `operation:` `send <name> : <payload or op> [via p] [to t] { in <arg> = <value>; …
   @SyscribeStep { operation = '<op>'; } }`. Each `parameters:` argument (`name`, `value`) is an `in`
   binding; a quantity value `2 s` is written `2 [s]`. A perform's `to:`/`via:` travel in the annotation.
   Ingestion shall set `operation:` from the annotation, drop the typing (perform) or payload type
   (send) that restates it, read the bindings back as `{name, value}` (no `direction`, `2 [s]` as `2 s`).
2. **`after:` on an `AcceptAction`.** With a payload it shall travel in the step's
   `@SyscribeStep { after = '<d>'; }`; with no payload the step shall be the native time trigger
   `action <name> accept after <d> { @SyscribeStep { after = '<d>'; } }` (`2 s` written `2 [s]`), and
   ingestion shall read `after:` as authored and not also a `trigger:`.
3. **`timeout:` on a call.** SysML v2 has no call time limit; `timeout:` shall travel in the step's
   `@SyscribeStep { timeout = '<d>'; }` and be read back as authored.
4. **Loops.** A `LoopAction` with no `loopKind:` is a `while` loop (the format's default) and shall be
   written `while <condition> { … }`, or `loop { … }` when it has no condition either; ingestion reads it
   back with `loopKind: while` (`loop`) spelled out. `isParallel: true` shall travel in
   `@SyscribeStep { isParallel = 'true'; }` on the named-step wrapper; the condition is written natively.

An entry these forms would not read back identically stays a `// … not exported (…)` comment. The
repository ratchet (`REQ-TRS-SYSMLV2-071`) shall also export the actions of `model_gti`, which hold the
GitHub #365 worked example (`Behavior::ReportFault`), with its budget unchanged at 0.
