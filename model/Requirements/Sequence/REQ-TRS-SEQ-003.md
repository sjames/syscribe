---
type: Requirement
id: REQ-TRS-SEQ-003
name: "Operation calls draw async arrows, returns for out parameters, providers and self-calls"
status: draft
reqDomain: software
reqClass: system
tags:
  - diagram
  - sequence
---

A derived Sequence diagram shall tell a synchronous call from an asynchronous one, return what an operation hands back, and draw a call to the component that provides the operation (GH #365, item 2).

## Behavior

- A call of an operation with `isAsync: true` is an `asyncMessage` edge: a solid line with an open arrowhead (PlantUML `->>`, Mermaid `-)`). It has no return. A synchronous call stays a `message` edge with a filled arrowhead.
- A `SendAction` with a `payload:` and no `operation:` sends a signal, so it is an `asyncMessage` edge too (UML signal semantics; PI-SEQ-365#Q3). A `SendAction` with neither stays a `message` edge. A hand-listed Sequence diagram draws its edges as listed, unchanged.
- A synchronous operation has a dashed return when it declares a `returnType` or at least one `out` or `inout` parameter. The return is labelled with the return type's last segment followed by `name: Type` for each `out`/`inout` parameter, comma-separated, then `! Error1, Error2` when `errors:` are declared. An operation with neither has no return, as before.
- When the call names no `to:`/`via:`, the participant is the component that provides the operation, by the rule `REQ-TRS-ARCH-009` uses (the operation's owner, or a `PartDef`/`Part` with an unconjugated port typed by it). Conjugation alone decides whether a port provides (PI-SEQ-365#Q5): a port written `~T`, with `isConjugated: true`, or typed by a conjugate `PortDef` (`conjugates: T`) requires `T`; conjugating a conjugate `PortDef` again provides `T`; `direction:` never decides it. The arch rules (`REQ-TRS-ARCH-009`) and the Component diagram (`REQ-TRS-VIS-033`) use the same rule:
  - when the subject is a part that provides it (itself, or for a `Part` usage its definition), the call is a self-call on the subject's lifeline, with no return;
  - else, when the owner is not itself a part and exactly one part in the model provides it, that part;
  - else the operation's owner, as before.
- A diagram whose calls name no asynchronous operation, no operation with `out`/`inout` parameters and no operation provided by a part, and that sends no signal, is unchanged.
