---
id: TC-TRS-NEXT-003
type: TestCase
testLevel: L2
status: active
name: "Verify next offers a composite with every step done as work to close, and gives each candidate and skip a stable kind."
verifies:
  - REQ-TRS-NEXT-002
sourceFile: repo:crates/syscribe/tests/next_done.rs
testFunctions:
  - next_offers_a_composite_whose_steps_are_all_done_as_work_to_close
  - next_gives_every_skip_a_stable_kind
---

```gherkin
Feature: next closes a finished composite (TC-TRS-NEXT-003)

  Scenario: A composite whose steps are all done is offered to close
    Given a composite PlanningItem whose two steps are done
    When next runs with --json
    Then the composite is a candidate with kind "close", stepsDone 2 and a note to close it or add steps
    And done on the composite passes its steps check and is ready with its own proof

  Scenario: A composite with an open step is still skipped
    Given a composite PlanningItem with one step not done
    When next runs with --json
    Then it is skipped with the reason "composite: work its 1 open step(s)" and kind "openSteps"

  Scenario: Every skip has a stable kind
    Given items that are claimed, blocked, waiting on a person or in another status
    When next runs with --json
    Then each skip carries the kind claimed, blocked, waitingOnPerson or status
```
