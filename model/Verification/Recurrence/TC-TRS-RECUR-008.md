---
type: TestCase
id: TC-TRS-RECUR-008
name: "Recurrence is discoverable through help, search, tasks, explain, template and the agent instructions, the web shows an Agenda page, and examples/life has an agenda"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/recurrence.rs
tags:
  - recurrence
verifies:
  - REQ-TRS-RECUR-008
---

Verifies `help due`, `help --search recur|overdue|expiry`, `help tasks`, `explain` of each new code, the `recurs` comment in each template, `completions` in `help PlanningItem`, the agent instructions, the extended `examples/life/` model (validate exit 0, its agenda as of 2026-12-23) and the web Agenda page and detail line (`crates/syscribe-server/tests/due_page.rs`).

```gherkin
Feature: Discoverability

  Scenario: The life example
    Given examples/life/model
    When due is run as of 2026-12-23
    Then the smoke-alarm test is soon, the passport expiring and the bike service ok
```
