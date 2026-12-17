---
type: TestCase
id: TC-TRS-SETGEN-004
name: "Writers refuse plugin, annotated-source and SysML elements and edit featureTree entries in place"
status: active
testLevel: L2
verifies:
  - REQ-TRS-SETGEN-004
sourceFile: repo:crates/syscribe/tests/fileless_writes.rs
testFunctions:
  - set_refuses_plugin_annotated_and_sysml_elements_naming_where_they_are_authored
  - move_refuses_every_file_less_kind
  - set_edits_a_feature_tree_entry_in_place
  - set_refuses_what_a_feature_tree_entry_cannot_take
  - mcp_write_tools_refuse_or_edit_in_place
tags:
  - cli
  - mcp
---

```gherkin
Feature: Writers on elements without a file of their own (TC-TRS-SETGEN-004)

  Scenario: set refuses an element authored elsewhere
    Given a plugin element, an annotated-source element and a SysML v2 element
    When set changes a field of one of them, with or without --dry-run
    Then it exits 1 naming the plugin alias and package, the marker's file:line or the .sysml file
    And no file changes

  Scenario: move refuses every kind
    When move is run on any of them or on a featureTree entry
    Then it exits 1 naming where the element is authored

  Scenario: set edits a featureTree entry in place
    When set FEAT-BASE tags.add safety runs
    Then only the entry's own lines of the sheet change
    And a dry run prints the sheet's diff and writes nothing
    And name= and an edit of a flow-style entry are refused, naming the sheet and the entry

  Scenario: the MCP write tools
    When update_element, delete_element, move_element or apply_changes targets an element authored elsewhere
    Then the tool refuses with the same message and nothing is written
    When update_element sets a field of a featureTree entry, the entry is edited in place
    And delete_element of the entry is refused naming the sheet and the entry
```
