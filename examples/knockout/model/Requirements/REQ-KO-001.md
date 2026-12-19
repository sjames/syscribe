---
type: Requirement
id: REQ-KO-001
name: "Backup capacity"
status: approved
reqDomain: system
requires:
  - expression: "Architecture::Battery::capacityWh >= Architecture::Battery::minCapacityWh"
---

The backup battery shall provide {{Battery.capacityWh}}.
