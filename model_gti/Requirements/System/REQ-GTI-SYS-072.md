---
type: Requirement
id: REQ-GTI-SYS-072
name: "Computing resource margin"
status: approved
reqDomain: software
verificationMethod: analysis
budgetChecks:
  - {element: System::Hardware::Stm32G474, resource: ram, maxUtilisation: 80}
  - {element: System::Hardware::Stm32G474, resource: flash, maxUtilisation: 80}
  - {element: System::Hardware::Stm32G474, resource: cpu, maxUtilisation: 70}
derivedFrom:
  - REQ-GTI-STK-007
breakdownAdr: ADR-GTI-REQ-001
---

The firmware **shall** use no more than 70 % of the CPU time in the fastest control task and no more than 80 % of RAM and flash on the selected part.
