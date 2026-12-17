---
type: TestCase
id: TC-TRS-FMT-004
name: "A same-named features: entry redefines the inherited feature implicitly"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/src/redefinition.rs
tags:
  - format
verifies:
  - REQ-TRS-FMT-004
---

```gherkin
Feature: Implicit redefinition by name

  Scenario: A same-named entry in a specialization redefines and inherits the type
    Given a part definition Cell with a feature "capacity" typed by ScalarValues::Real
    And a part definition LfpCell specializing Cell with an entry "capacity" with value 100 and unit Ah
    Then the entry redefines "Cell::capacity"
    And its type is ScalarValues::Real, inherited

  Scenario: The redefined feature is found transitively
    Given HighCapLfp specializing LfpCell with an entry "capacity" and no type
    Then it redefines LfpCell's capacity and its type is ScalarValues::Real

  Scenario: A feature owned as a usage element is inherited too
    Given Pack with an owned part usage "cell" typed by Cell, and BigPack specializing Pack
    And BigPack has an entry "cell" with multiplicity 4
    Then the entry redefines "Pack::cell" and its type is Cell

  Scenario: A conflicting restated type is W069
    Given LfpCell restating capacity with typedBy ISQ::MassValue
    When the model is validated
    Then W069 names Cell::capacity and its type ScalarValues::Real

  Scenario: A specialization of the inherited type is accepted
    Given the inherited type ScalarValues::Real and an entry typed by ScalarValues::Integer
    Or a model attribute definition and an entry typed by a definition specializing it
    Then there is no W069

  Scenario: An explicit redefines: of the same name is unchanged
    Given an entry "capacity" with "redefines: capacity"
    Then it redefines Cell::capacity explicitly, inherits its type, and is exported as "attribute capacity :>> capacity"

  Scenario: A new name is not a redefinition
    Given an entry "chemistry" that no base declares
    Then it redefines nothing and keeps the type inferred from its value

  Scenario: An implicit redefinition that widens the multiplicity is W068
    Given Pack's cell with multiplicity "2..4" and BigPack's entry "cell" with multiplicity "6"
    When the model is validated
    Then W068 is reported

  Scenario: show and export-sysml display the redefinition
    When LfpCell is shown
    Then the capacity row's type reads "ScalarValues::Real (inherited from Cell::capacity)"
    When the model is exported to SysML v2
    Then the entry is written "attribute :>> capacity = 100 [Ah];"
```
