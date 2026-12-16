---
type: TestCase
id: TC-TRS-BENCH-002
name: "The benchmark scorer reports validity and typed-claim precision, recall and F1, independent of package placement"
status: active
testLevel: L2
sourceFile: repo:bench/tests/test_score.py
verifies:
  - REQ-TRS-BENCH-003
  - REQ-TRS-BENCH-006
tags:
  - benchmark
---

```gherkin
Feature: Benchmark scorer

  Scenario: A reference against itself scores 1.0
    Given a small model with part defs, features, values, a connection, a requirement and a test case
    When it is scored against itself
    Then every class with claims has F1 1.0 and validF1 is 1.0

  Scenario: Package placement is not scored
    Given the same model with its elements moved into other packages
    When it is scored against the original
    Then every score equals the score of the original against itself

  Scenario: A rename or a dropped feature lowers only the affected classes
    Given the model with one part def renamed
    When it is scored against the original
    Then element recall is below 1.0 and connection F1 is unchanged
    Given the model with one feature removed
    When it is scored against the original
    Then feature recall is below 1.0 and element F1 is 1.0

  Scenario: The two ways of typing a feature score the same
    Given the model with its part features written as type Part plus typedBy instead of type Pump
    When it is scored against the original
    Then relation F1 is 1.0

  Scenario: Unit and number spellings score the same
    Given the model with a value written 12.0 and its unit SI::L/min instead of 12 and L/min
    When it is scored against the original
    Then value F1 is 1.0

  Scenario: The allocation forms score the same
    Given a reference with allocatedTo: on the source part
    And a model with an Allocation element from that part to the same target instead
    When it is scored against the reference
    Then relation F1 and element F1 are 1.0

  Scenario: Similar names are aligned, stable ids never
    Given the model with Pump renamed FuelPump everywhere
    When it is scored against the original
    Then the aligned F1 is 1.0, the strict F1 is below 1.0 and the alignment lists FuelPump→Pump
    And with --strict the headline F1 equals the strict F1 and no pair is listed
    Given the model with REQ-DEMO-001 renumbered REQ-DEMO-002
    Then element recall is below 1.0 and no element pair is listed

  Scenario: An owned usage file scores like a features entry
    Given the model with System's pump and tank written as child Part files typed by Pump and Tank
    When it is scored against the original
    Then the strict F1 is 1.0

  Scenario: An invalid model keeps its F1 but loses validF1
    Given the model with a dangling satisfies: reference
    When it is scored against the original
    Then valid is false, validF1 is 0 and the micro F1 is above 0

  Scenario: A directory that is not a model scores 0
    Given an empty directory
    When it is scored against the original
    Then every class scores 0 and the scorer exits 0

  Scenario: Output is deterministic
    When the same pair is scored twice with --json
    Then both outputs are byte-identical

  Scenario: SysML v2 structure scores like the same structure in Markdown
    Given the small model with its part defs written as SysML v2 under a sysmlSubmodel package
    And its requirement and test case kept as Markdown
    When it is scored against the Markdown model
    Then the strict F1 is 1.0

  Scenario: A connection end qualified by its owner is compared relative to the owner
    Given a connection end written Structure::System::tank::outlet on System
    Then the connection F1 is 1.0

  Scenario: An owned attribute file's value is the owner's value
    Given the tank's capacity written as an Attribute file with value 200 and unit L
    Then the strict F1 is 1.0

  Scenario: A named connection usage and its connections entry are one connection
    Given a connections entry named feed and a Connection file named feed under the same owner
    Then feature precision is 1.0 and the connection F1 is 1.0
```
