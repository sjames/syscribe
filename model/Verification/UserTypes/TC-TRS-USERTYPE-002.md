---
type: TestCase
id: TC-TRS-USERTYPE-002
name: "A type with idPrefix is id-identified, ids checked, allocated and resolved like built-in ids"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/user_types.rs
tags:
  - user-types
verifies:
  - REQ-TRS-USERTYPE-002
---

Verifies identity: a declared type with `idPrefix` is id-identified (`<id>.md`, `E006` on a bad id,
`E101` on a duplicate, `next-id` allocation, `[ids.prefixes]` extras, resolution by id), and a type
without one is name-identified (the file stem is its identity).

```gherkin
Feature: Identity of declared types

  Scenario: An id-identified declared type
    Given a Habit type with idPrefix HAB
    When next-id HAB-RUN is run and HAB-001 is referenced by id
    Then next-id returns HAB-RUN-001 and the reference resolves
    And an element with id HB-1 raises E006
```
