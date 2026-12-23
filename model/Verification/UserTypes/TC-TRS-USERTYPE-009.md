---
type: TestCase
id: TC-TRS-USERTYPE-009
name: "Former type, field and status names are W772, and types migrate rewrites them"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/user_types.rs
tags:
  - user-types
verifies:
  - REQ-TRS-USERTYPE-009
---

Verifies that a type named by `renamedFrom`, and a field or status named in `renamed`, is accepted
with `W772`, and that `types migrate [--dry-run] [--drop <field>]` rewrites them through the
guarded-write engine.

```gherkin
Feature: Renames

  Scenario: Migrate a renamed field
    Given Habit declares renamed fields freq = cadence
    When HAB-001 has freq daily and types migrate is run
    Then HAB-001 has cadence daily and validation raises no W772
```
