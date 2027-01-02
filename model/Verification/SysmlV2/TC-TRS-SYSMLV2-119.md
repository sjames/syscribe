---
id: TC-TRS-SYSMLV2-119
type: TestCase
testLevel: L2
status: active
name: "Verify init creates a SysML submodel and the agent guide describes one"
verifies:
  - REQ-TRS-SYSMLV2-119
sourceFile: repo:crates/syscribe/tests/sysml_onboarding.rs
testFunctions:
  - init_sysml_creates_a_submodel_that_validates
  - the_package_is_named_previewed_and_checked
  - the_agent_guide_describes_a_sysml_submodel
tags:
  - sysmlv2
  - cli
  - agent
---

Run with `cargo test -p syscribe --test sysml_onboarding`.

```gherkin
Feature: Starting a project with a design in SysML text (TC-TRS-SYSMLV2-119)

  Scenario: init --sysml creates a submodel that validates
    When "syscribe init proj --sysml" is run in an empty directory
    Then proj/model/Design/_index.md has sysmlSubmodel true and proj/model/Design/design.sysml declares a part definition
    And validate exits 0 with the warnings W104 and W007 only
    And the next steps name the file and "syscribe help sysml"

  Scenario: The package is named, previewed and checked
    When init is run with --sysml-package Architecture
    Then the package Architecture is created
    And with --dry-run nothing is written
    And a package name that is not a basic name is refused with exit 1 and nothing is written

  Scenario: The agent guide describes a SysML submodel
    Given a model created with --sysml and the claude-code harness
    Then CLAUDE.md carries one rule naming the package Design, the satisfy form, the annotations and validate
    And the JSON guide carries the same rule
    And the guide of a model without a submodel does not
```
