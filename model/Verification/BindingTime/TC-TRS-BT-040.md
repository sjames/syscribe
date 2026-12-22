---
type: TestCase
id: TC-TRS-BT-040
name: "params check rejects an invalid combination of late-bound values"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/params_validity.rs
verifies:
  - REQ-TRS-BT-040
tags:
  - variability
  - binding-time
---

```gherkin
Feature: params check rejects an invalid combination of late-bound values

  Scenario: excluded pair
    Given a values file that enables two features that exclude each other
    Then params check exits 1 naming both

  Scenario: requires and parameter constraint
    Given a file that breaks a requires or an error-severity parameter constraint
    Then params check exits 1 naming it

  Scenario: warning severity
    Given a broken constraint with severity warning
    Then it is a warning, and --deny makes the exit status 2

  Scenario: missing value
    Given a file that leaves a value a parameter constraint reads unset
    Then params check lists the constraint as undetermined and exits 0

  Scenario: valid file
    Given a file exported from a valid, fully decided Configuration
    Then params check exits 0
```
