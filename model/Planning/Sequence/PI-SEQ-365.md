---
type: PlanningItem
id: PI-SEQ-365
name: "Sequence diagrams from parts and operations (GH #365)"
status: done
itemType: feature
achieves:
  - REQ-TRS-SEQ-001
  - REQ-TRS-SEQ-002
  - REQ-TRS-SEQ-003
  - REQ-TRS-SEQ-004
  - REQ-TRS-SEQ-005
tags:
  - diagram
  - sequence
questions:
  - id: Q1
    text: 'Create/destroy messages: add `creates:` on a SendAction/PerformAction and a DestroyAction (or `destroys:`) so sequences can show them? The IR''s Create/Destroy kinds exist.'
    answerBy: human
    status: answered
    answer: 'Not now (owner, 2026-12-17): no creates:/DestroyAction fields; revisit when a model needs dynamic instantiation.'
    answeredAt: 2026-12-17T11:07:58Z
    answeredBy: sjames
  - id: Q2
    text: 'Add `timeout: <duration>` to an operation call (SendAction/PerformAction), drawn like an accept''s {timeout}?'
    answerBy: human
    status: answered
    answer: 'Yes (owner, 2026-12-17): add `timeout: <duration>` on an operation call (SendAction/PerformAction), drawn as {timeout <d>} like an accept''s after:.'
    answeredAt: 2026-12-17T11:07:59Z
    answeredBy: sjames
  - id: Q3
    text: Draw payload SendActions (signals) as asynchronous (open arrow, UML signal semantics)? This changes existing derived sequence diagrams.
    answerBy: human
    status: answered
    answer: 'Yes (owner, 2026-12-17): draw a payload SendAction (signal) as an asynchronous message; existing derived diagrams change their arrowheads.'
    answeredAt: 2026-12-17T11:07:59Z
    answeredBy: sjames
  - id: Q4
    text: 'Draw a LoopAction with isParallel: true as par around the loop, or keep it a plain loop?'
    answerBy: human
    status: answered
    answer: 'loop [parallel] (owner, 2026-12-17): keep the loop fragment and label it parallel; no par wrapper.'
    answeredAt: 2026-12-17T11:08:00Z
    answeredBy: sjames
  - id: Q5
    text: 'Align the provider rule: arch rules (#566) and sequences treat any unconjugated port as providing; the Component diagram (#367) treats an unconjugated direction: in port as required. Which rule should all three use?'
    answerBy: human
    status: answered
    answer: 'Conjugation only (owner, 2026-12-17): an unconjugated interface port provides, a conjugated one (~, isConjugated, conjugates:) requires, in arch rules, sequences and the Component diagram alike; direction does not decide it.'
    answeredAt: 2026-12-17T11:08:00Z
    answeredBy: sjames
evidence:
  - commit: 05bfd398e48b
---

Done: a `PartDef`/`Part` subject derives its sequence from the actions it `performs:` (item 1). Done: a call that names an operation (`operation:`, #398) is a message labelled with its signature, with a return for a synchronous operation that has a return type (item 2, REQ-TRS-SEQ-002). Done (REQ-TRS-SEQ-003): asynchronous calls are open arrows, `out`/`inout` parameters are returned, the call goes to the providing part (the `REQ-TRS-ARCH-009` rule) and is a self-call when the subject provides it. Done (REQ-TRS-SEQ-004): `opt`, `alt` with `else` operands, `break` (an if whose branch terminates), `par` (a fork) and `alt` (a decision), drawn by the SVG, the editor, PlantUML and Mermaid. Done (REQ-TRS-SEQ-005): an accept's `after:` as `{timeout …}`, a timer as a self-message. Done after the owner's answers (2026-12-17): Q5, one provider rule — conjugation alone decides whether a port provides (`operations::port_interface`), shared by the arch rules, sequences and the Component diagram, so an unconjugated `direction: in` port is a lollipop (REQ-TRS-VIS-033, REQ-TRS-SEQ-003, REQ-TRS-ARCH-009). Q3: a payload `SendAction` (a signal) is an `asyncMessage` (REQ-TRS-SEQ-003). Q2: `timeout: <duration>` on an operation call, drawn `{timeout <d>}`, malformed `E887`, without `operation:` `W938`; the executor does not honour it yet (REQ-TRS-SEQ-005). Q4: a parallel `LoopAction` is `loop [parallel] <guard>` (REQ-TRS-SEQ-004). Q1: no change — create/destroy messages are declined for now.
