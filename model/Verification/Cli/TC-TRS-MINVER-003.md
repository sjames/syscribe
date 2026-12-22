---
id: TC-TRS-MINVER-003
type: TestCase
testLevel: L3
status: active
name: "Verify a model's requires list is enforced before loading, reported, and drives W329's advice."
verifies:
  - REQ-TRS-MINVER-002
sourceFile: repo:crates/syscribe/tests/min_version.rs
testFunctions:
  - an_unknown_required_capability_is_refused_by_every_entry_point
  - a_model_whose_required_capabilities_are_known_loads
  - a_malformed_requires_is_an_error_naming_the_file
  - policy_and_capabilities_report_the_required_capabilities
  - w329_names_the_capability_advises_requires_and_is_silent_when_listed
---

```gherkin
Feature: Required capabilities (TC-TRS-MINVER-003)

  Scenario: An unknown capability is refused
    Given a model whose .syscribe.toml requires a capability this syscribe does not know
    When validate, list, mcp or lsp runs on it
    Then it exits 1 naming the capability, the running version and a did-you-mean

  Scenario: Known capabilities load
    Given a model that requires capabilities this syscribe knows
    Then validate exits 0

  Scenario: A malformed list is an error
    Given requires is a string or a list of numbers
    Then validate exits 1 naming .syscribe.toml

  Scenario: Reported
    Then policy --json reports requires and capabilities -m reports modelRequires

  Scenario: W329 advises requires
    Given a model using a capability newer than its minVersion
    Then W329 names the capability and advises adding it to requires
    And W329 is silent once the capability is listed in requires
    And a [units] table newer than the minimum raises W329 on .syscribe.toml
```
