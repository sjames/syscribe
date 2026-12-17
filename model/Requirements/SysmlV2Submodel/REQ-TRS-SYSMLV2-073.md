---
type: Requirement
id: REQ-TRS-SYSMLV2-073
name: "SysMLv2 ingestion and export are behaviour-identical on the current sysml-v2-parser"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-SYSMLV2-000]
breakdownAdr: Decisions::SysmlV2SubmodelADR
tags:
  - sysmlv2
---

Syscribe shall build against the pinned `sysml-v2-parser` 0.62.0 and shall produce, for every `.sysml` input and every exported model, every element, qualified name, field and `W54x` finding it produced on the previously pinned 0.57.0, except where a requirement or the `ADR-SYS-SYSMLV2-001` migration addenda document a parser-driven difference. No element produced on 0.57.0 shall be lost. The version reported by `syscribe sysml` and MCP `sysml_submodels` shall equal the `Cargo.toml` pin.

A construct the new parser accepts that 0.57.0 rejected shall either be mapped as its older equivalent form is, or be counted in `W543`; it shall never be dropped silently. Export shall write only forms the pinned parser reads back identically.

The permitted differences are those recorded in the `ADR-SYS-SYSMLV2-001` addenda "parser migration to 0.57.0" and "parser migration to 0.62.0": among them, files 0.57.0 rejected with `W541` that now parse, an allocation's ends resolving to the subsetted elements, a namespace-level `calc x : T` read as a usage, a final sub-state exported as `transition first s then done;`, a behaviour reference exported as `entry M::Open;`, non-public imports exported as `private import`, and reserved words quoted when exported as names.
