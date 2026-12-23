---
type: Requirement
id: REQ-TRS-SAMPLE-000
name: "The valid feature interactions that no Configuration covers are reported, and Configurations that cover them are proposed"
status: draft
reqDomain: software
reqClass: stakeholder
tags:
  - variability
  - feature-model
  - verification
---

Syscribe shall report, for an interaction strength `t` from 1 to 3, the valid combinations of `t` feature decisions that no authored Configuration contains, and shall propose valid Configurations that together with the authored ones contain every such combination.

## Rationale

`validate --all-configs` and the evidence machinery cover only the products someone wrote. In this repository the authored Configurations leave 20–43 % of the valid feature pairs in no product (`ADR-SYS-SAMPLE-001` survey). FeatureIDE (ICPL, Chvátal, IncLing, YASA, CASA) and SPLCAT generate t-wise covering samples for that reason (GH #620 item 1).
