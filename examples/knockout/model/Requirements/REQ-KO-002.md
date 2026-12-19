---
type: Requirement
id: REQ-KO-002
name: "Heatsink temperature"
status: approved
reqDomain: system
requires:
  - expression: "Architecture::Heatsink::maxTempC <= Architecture::Heatsink::junctionLimitC"
---

The heatsink shall keep the semiconductors below {{Heatsink.maxTempC}} °C.
