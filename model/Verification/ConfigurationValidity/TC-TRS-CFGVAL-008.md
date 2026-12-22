---
type: TestCase
id: TC-TRS-CFGVAL-008
name: "A Configuration's effective selection is closed under the feature tree"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/effective_selection.rs
testFunctions:
  - an_unnamed_ancestor_and_unnamed_mandatory_members_follow_the_tree
  - an_explicit_entry_is_never_changed_by_the_closure
  - a_draft_configuration_selects_the_mandatory_members_of_a_selected_parent
  - a_configuration_with_no_selection_is_not_closed
  - the_authored_file_is_not_modified
  - show_lists_implied_and_mandatory_selections_with_their_source
verifies:
  - REQ-TRS-CFGVAL-007
tags:
  - variability
  - feature-model
  - validation
---

Run with `cargo test -p syscribe --test effective_selection`. Fixtures:
`crates/syscribe/tests/fixtures/effective_selection/model`, `.../staged` and `.../default_value`.

```gherkin
Feature: Effective selection (TC-TRS-CFGVAL-008)

  Scenario: unnamed ancestors and mandatory members follow the tree
    Given a Configuration that names Nav::Gps and Nav::Map but not Nav
    And a Configuration that names only Nav, whose mandatory member is Gps, with Brakes a mandatory top-level feature
    When configure --json and show read them
    Then Nav is selected with source implied, and Brakes and Nav::Gps with source mandatory
    And the projection keeps the parts gated on them

  Scenario: an explicit entry is never changed
    Given a Configuration that writes the mandatory Nav::Gps as false
    Then the part gated on Nav::Gps is not projected

  Scenario: no selection, no closure
    Given a Configuration with no features: map
    Then only W016 is raised and build-config exports the deselected value of Brakes
```
