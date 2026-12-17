---
type: PartDef
name: Event Logger
domain: software
satisfies:
  - REQ-GTI-SYS-052
features:
  - {name: event, type: Port, direction: in}
  - {name: logIn, type: Port, typedBy: Interfaces::EventLog}
---

Non-volatile ring log of events with time stamps.
