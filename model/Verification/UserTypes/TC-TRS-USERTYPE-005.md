---
type: TestCase
id: TC-TRS-USERTYPE-005
name: "A declared type holds only the links and trace fields its declaration admits"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/user_types.rs
tags:
  - user-types
verifies:
  - REQ-TRS-USERTYPE-005
---

Verifies that `links:` keys outside the type's `links` list, and relationship fields outside its
`traceLinks`, raise `E771`; that `[linkTypes]` `sourceTypes`/`targetTypes` and a `MetadataDef`
`annotates:` accept declared type names; and that a reference-typed tagged value may name one.

```gherkin
Feature: Admissible links

  Scenario: A relationship field the type does not admit
    Given a Habit type whose traceLinks is satisfies
    When a Habit sets refines
    Then E771 names the admitted fields
```
