---
type: TestCase
id: TC-TRS-OVERLAY-007
name: "Findings about an imported element are reported at the base or the overlay according to what can fix them"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/overlay.rs
tags:
  - overlay
  - import
verifies:
  - REQ-TRS-OVERLAY-007
---

```gherkin
Feature: Where findings on imported elements are reported

  Scenario: A local-field finding goes to the overlay
    Given an overlay of REQ-IMP-001 with status: approved and nothing satisfying it
    When the model is validated
    Then W300 is reported with the overlay's file path

  Scenario: A source-content finding stays on the base with a hint
    Given base REQ-IMP-003 with an empty body in a package with importedFrom: dng
    When the model is validated
    Then E012 is reported at the base file path
    And the message contains "fix in dng and re-import"

  Scenario: W324 ignores source text changes and W570 reports them
    Given .syscribe.toml sets [traceability] require_amendments = true
    And the fixture is a git repository where the overlay set REQ-IMP-001 to status: approved in a commit
    When the base body of REQ-IMP-001 is changed and committed
    And the model is validated
    Then W570 is raised and W324 is not

  Scenario: W324 applies to overlay changes
    Given the same repository
    When appliesWhen is added to the overlay of the approved REQ-IMP-001 and committed without an amendment
    Then W324 is raised on the overlay
    When "set REQ-IMP-001 amendment.add kind=clarification reason=r --by alice" is run
    Then W324 is no longer raised
```
