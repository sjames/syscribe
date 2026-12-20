---
type: TestCase
id: TC-TRS-USAGE-008
name: "A stereotype applied to a features: entry is checked like an element's"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/usage_conformance_b.rs
verifies:
  - REQ-TRS-USAGE-008
tags:
  - metadata
---

```gherkin
Feature: Metadata on features

  Scenario: checks
    Given entries applying an unknown stereotype, an undeclared tagged value, and a nested entry whose tagged value is out of range
    When validate runs
    Then they are E317, W045 and E323 respectively, each naming the entry by its path, and a well-formed application is quiet
```
