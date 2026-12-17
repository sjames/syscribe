---
type: PortDef
name: EventLog
operations:
  - name: record
    doc: "Queue one event code for the non-volatile log; the caller does not wait."
    isAsync: true
    parameters:
      - {name: code, typedBy: ScalarValues::Integer, direction: in}
  - name: lastCode
    doc: "The code of the most recent event written."
    isQuery: true
    returnType: ScalarValues::Integer
  - name: drain
    doc: "Flush the queue to flash and say how many events were still pending."
    parameters:
      - {name: pending, typedBy: ScalarValues::Integer, direction: out}
---

The event log's call interface (a port definition), provided by the Event Logger's `logIn` port. Its operations are called by the supervisor's fault report (`Behavior::ReportFault`).
