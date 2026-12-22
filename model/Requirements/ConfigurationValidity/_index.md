---
type: Package
name: ConfigurationValidity
---

Requirements for checking every `Configuration` (bill-of-features) against the structural and
cross-tree constraints of its feature model in plain `validate`, by direct, three-valued
evaluation (GH #617).

All requirements derive from `REQ-TRS-CFGVAL-000` and are governed by `ADR-SYS-CFGVAL-001`
(`Decisions::ConfigurationValidityADR`), or, for the effective selection and the retired
`defaultValue` (GH #623), by `ADR-SYS-CFGVAL-002` (`Decisions::ImpliedSelectionADR`).
