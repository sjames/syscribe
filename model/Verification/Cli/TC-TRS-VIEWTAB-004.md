---
id: TC-TRS-VIEWTAB-004
type: TestCase
testLevel: L3
status: active
name: "Verify an expose target names a package before a sibling view"
verifies:
  - REQ-TRS-VIEWTAB-004
sourceFile: repo:crates/syscribe/tests/view_table.rs
testFunctions:
  - a_view_named_after_a_package_exposes_the_package_not_itself
  - a_wildcard_over_a_view_is_w502
---

```gherkin
Feature: Verify an expose target names a package before a sibling view (TC-TRS-VIEWTAB-004)

  Scenario: A view named after a package
    Given a view named Planning in Views exposing Planning::*
    When it is rendered, and views using ::Planning::* and Root::Planning::* are rendered
    Then each lists the planning items, and a wildcard over a view is W502
```
