---
type: PartDef
name: Drone
status: draft
features:
  - {name: currentLimit, value: "{{Features::Propulsion.maxCurrentA}}", unit: A}
  - {name: plain, value: 3, unit: kg}
  - {name: kv, value: "{{Features::Propulsion.motorKV}}", unit: rpm/V}
  - {name: telemRate, value: "{{Features::Telemetry.rateHz}}", unit: Hz, appliesWhen: Features::Telemetry}
  - {name: radio, type: Port, direction: out, flowKind: data, appliesWhen: Features::Telemetry}
  - {name: txPower, value: 100, unit: mW, appliesWhen: Features::Telemetry}
  - {name: txPower, value: 0, unit: mW, appliesWhen: not Features::Telemetry}
---

The UAV airframe: its current limit and motor constant come from the propulsion
parameters, and its downlink exists only with telemetry.
