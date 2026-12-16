---
type: TestCase
id: TC-TRS-OVERLAY-014
name: "The overlay feature is discoverable from help, template, explain, the catalogue and a worked example"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/overlay.rs
tags:
  - overlay
  - import
verifies:
  - REQ-TRS-OVERLAY-013
---

```gherkin
Feature: Discoverability

  Scenario: Template and help
    When I run "syscribe template Overlay" and "syscribe help Overlay"
    Then both print non-empty output naming overlays: and baseHash:
    And help Overlay lists the source-owned fields and the codes E570-E574 and W570-W572

  Scenario: Search and tasks
    When I run "help --search overlay", "help --search imported" and "help tasks"
    Then each search has a hit for the overlay topic
    And tasks contains "annotate an imported requirement"

  Scenario Outline: Every new code is explained and catalogued
    When I run "syscribe explain <code>"
    Then it prints a non-empty explanation
    And <code> has a row in prompts/spec/validation.md and docs/validation/rules.md

    Examples:
      | code |
      | E570 |
      | E571 |
      | E572 |
      | E573 |
      | E574 |
      | W570 |
      | W571 |
      | W572 |

  Scenario: Agent guidance
    When I run "syscribe --agent-instructions"
    Then it says never to edit a file under an importedFrom package and to use set, which writes the overlay

  Scenario: The worked example is valid
    When I run "syscribe -m examples/reqif-overlay/model validate"
    Then it exits 0
```
