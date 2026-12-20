---
type: TestCase
id: TC-TRS-USAGE-005
name: "A range or pattern on a features entry constrains its value and must narrow its type"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/usage_conformance.rs
verifies:
  - REQ-TRS-USAGE-006
tags:
  - data-types
---

```gherkin
Feature: Entry range and pattern

  Scenario: value
    Given entries with range 0..10 bound to 20 and pattern [a-z]+ bound to ABC
    When validate runs
    Then each is E682, and so is a redefinition of an entry range with a value outside it
    And pattern is not W047

  Scenario: narrowing
    Then an entry range wider than its type's, a different pattern, and a range wider than the redefined entry's are E683

  Scenario: syntax and exempt owners
    Then a malformed range or pattern is E680
    And a MetadataDef entry's range keeps its meaning
```
