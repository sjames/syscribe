---
type: Diagram
name: SupervisorFaultSeq
diagramKind: Sequence
subject: System::Software::Supervisor
---

Sequence diagram **derived from a part** (`REQ-TRS-SEQ-001`..`-005`, GH #365): the subject is the supervisor, and
the messages are those of `Behavior::ReportFault`, the action it `performs:`. `record` is asynchronous (an open
arrowhead, no return) and goes to the Event Logger, the one part that provides `Interfaces::EventLog`; `lastCode`
and `drain` are synchronous and return `Integer` and `pending: Integer` (dashed returns); `enterFault` is the
supervisor's own operation, so the call is a self-call. The fork is a `par` fragment, the if with an else an `alt`
with an `[else]` operand, the re-arm accept carries `{timeout 2 s}`, and the `giveUp` if, whose branch terminates,
is a `break` nested in the `flush` loop.
