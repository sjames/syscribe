---
type: TestCase
id: TC-TRS-USERTYPE-010
name: "The life example validates, and a stereotype has a template and a help page"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/user_types.rs
tags:
  - user-types
verifies:
  - REQ-TRS-USERTYPE-000
---

Verifies the worked example `examples/life/model` (five declared types, two link types, goals as
native requirements and planning items) validates with no error, and that
`template <Type> --stereotype <MetadataDef>` and `help <MetadataDef>` describe a stereotype.

```gherkin
Feature: The life example and stereotype templates

  Scenario: The life example validates
    Given examples/life/model
    When it is validated
    Then it has 0 errors and 5 declared types

  Scenario: A stereotype template
    Given a MetadataDef SafetyGoalTag annotating Requirement with a required asil
    When template Requirement --stereotype SafetyGoalTag is run
    Then the skeleton applies Profiles::SafetyGoalTag with asil uncommented
```
