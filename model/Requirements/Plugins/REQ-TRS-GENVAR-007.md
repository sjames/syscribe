---
type: Requirement
id: REQ-TRS-GENVAR-007
name: "The generator interface is published as JSON Schemas generated from its types"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-GENVAR-001]
breakdownAdr: ADR-SYS-GEN-002
tags:
  - plugins
  - generators
  - variability
---

Syscribe shall publish the generator request and response as JSON Schemas derived from the types that serialise and parse them, so that plugin authors can generate typed bindings for their own language.

## Behavior

- `syscribe schema generator-request` and `syscribe schema generator-response` print JSON Schema (draft 2020-12) with every `variability` field described. Both are listed by `syscribe schema` with a version and need no model.
- The schemas are derived from the Rust types, not written by hand.
- The published compatibility rule applies: a new optional property is compatible; removing or retyping one bumps the version and is recorded in `docs/releases/json-contract.md`.
- The generators guide shows how to produce bindings from the schemas with a standard tool.

## Acceptance

A test validates a real request, and the response of each reference generator, against the schemas.
