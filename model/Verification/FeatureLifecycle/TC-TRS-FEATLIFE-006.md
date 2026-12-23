---
type: TestCase
id: TC-TRS-FEATLIFE-006
name: "Readers, the browser feature editor and the generator contract show the lifecycle of a feature"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/feature_lifecycle.rs
verifies:
  - REQ-TRS-FEATLIFE-006
tags:
  - variability
  - feature-model
---

The browser scenario is `status_and_replaced_by_are_edited_through_the_guarded_write` in `crates/syscribe/tests/mcp_feature_edit.rs`.

```gherkin
Feature: Readers of the lifecycle

  Scenario: Commands
    Given Camera is deprecated with replacedBy: [FEAT-LOGGER]
    Then feature Camera --json carries its status, replacement and selecting Configurations by status
    And show and features mark it

  Scenario: Generator contract
    Then the generator request carries lifecycle on Camera
    And a model with no lifecycle field keeps its contractHash

  Scenario: Orphan checks
    Then a retired feature selected by no Configuration raises no W011 and no W024

  Scenario: Mutation
    Then set FEAT-CAMERA status=obsolete writes nothing and exits 1
    And set FEAT-CAMERA replacedBy.add FEAT-LOGGER on an active feature is refused with E258

  Scenario: Browser
    Then edit_feature setStatus and setReplacedBy write through the guarded write
    And refuse what E007 and E258 reject
```
