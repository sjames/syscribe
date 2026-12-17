---
type: ActionDef
name: ReportFault
variables:
  - {name: retries, value: "0"}
subActions:
  - name: logFault
    kind: SendAction
    operation: Interfaces::EventLog::record
    parameters:
      - {name: code, value: "7"}
  - {name: confirm, kind: PerformAction, operation: Interfaces::EventLog::lastCode}
  - name: latch
    kind: PerformAction
    operation: System::Software::Supervisor::enterFault
    parameters:
      - {name: reason, value: "7"}
  - {name: openRelays, kind: SendAction, payload: Interfaces::Trip, to: System::Software::ProtectionManager}
  - {name: stopTracking, kind: SendAction, payload: Interfaces::Shutdown, to: System::Software::MpptController}
  - name: awaitRearm
    kind: AcceptAction
    payload: Interfaces::Rearm
    via: System::Software::CommsStack
    after: "2 s"
  - name: decide
    kind: IfAction
    condition: "retries == 0"
    then:
      - {name: restart, kind: SendAction, payload: Interfaces::Enable, to: System::Software::GridController}
    else:
      - {name: report, kind: SendAction, payload: Interfaces::GridLost, to: System::Software::CommsStack}
  - name: flush
    kind: LoopAction
    loopKind: while
    condition: "retries < 3"
    body:
      - {name: drainLog, kind: PerformAction, operation: Interfaces::EventLog::drain}
      - name: giveUp
        kind: IfAction
        condition: "retries > 1"
        then:
          - {name: alarm, kind: SendAction, payload: Interfaces::Shutdown, to: System::Software::CommsStack}
          - {name: stop, kind: TerminateAction}
controlNodes:
  - {name: split, kind: ForkNode}
  - {name: meet, kind: JoinNode}
successionConnections:
  - {after: logFault, before: confirm}
  - {after: confirm, before: latch}
  - {after: latch, before: split}
  - {after: split, before: openRelays}
  - {after: split, before: stopTracking}
  - {after: openRelays, before: meet}
  - {after: stopTracking, before: meet}
  - {after: meet, before: awaitRearm}
  - {after: awaitRearm, before: decide}
  - {after: decide, before: flush}
---

The supervisor's fault report (GH #365 worked example for derived sequence diagrams): log the fault without waiting (an asynchronous call to the event log), read back the last code (a synchronous call with a return), latch the fault through the supervisor's own `enterFault` (a self-call), open the relays and stop tracking in parallel (a fork), wait at most two seconds for a re-arm, restart or report, then drain the log until it is empty, giving up after two retries. `Diagrams::SupervisorFaultSeq` draws it from the supervisor, the part that performs it.
