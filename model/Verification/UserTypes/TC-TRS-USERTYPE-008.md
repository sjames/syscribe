---
type: TestCase
id: TC-TRS-USERTYPE-008
name: "export-sysml writes a SemanticMetadata metadata def per used type and each element under its keyword"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/user_types.rs
tags:
  - user-types
verifies:
  - REQ-TRS-USERTYPE-008
---

Verifies that `export-sysml` emits `metadata def <Name> :> SemanticMetadata` with `baseType` bound
to the base usage of `sysmlKind`, and each element as `#<Name> <kind> '<id>' { attribute … }`, and
that the output parses (`crates/syscribe-model/tests/user_types_sysml.rs`). Also that a baseline
manifest records a digest of `[types]` and `[linkTypes]` and `baseline verify` warns when it
changed.

```gherkin
Feature: SysML v2 export of declared types

  Scenario: A Habit is a semantic-metadata keyword
    Given the life model with a Habit of sysmlKind occurrence
    When export-sysml is run
    Then the output contains metadata def Habit :> SemanticMetadata
    And HAB-001 is written as #Habit occurrence 'HAB-001'
```
