---
type: TestCase
id: TC-TRS-PLUGIN-001
name: "the reference AIDL plugin imports the worked example and it validates"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/aidl_plugin.rs
verifies:
  - REQ-TRS-PLUGIN-001
tags:
  - plugins
  - interop
---

The parser itself is also covered by the standard-library unit tests in
`examples/stdio-plugins/aidl/test_aidl_plugin.py`.

```gherkin
Feature: the reference AIDL plugin imports interface descriptions

  Scenario: the worked example validates through the real plugin
    Given examples/stdio-plugins/aidl/model with foreignFormat: aidl and [plugins.aidl]
    When validate is run
    Then it reports no errors and no plugin diagnostics

  Scenario: methods map to operations
    Given IMediaService.aidl and the oneway interface IMediaCallback.aidl
    Then a oneway method is an operation with isAsync: true
    And an out parameter keeps direction: out
    And a List<T> parameter has multiplicity 0..* and is typed by the element of T

  Scenario: parcelables, enums and constants
    Given MediaItem.aidl and PlaybackState.aidl
    Then MediaItem is an ItemDef with features and PlaybackState an EnumerationDef with values
    And a const declaration is a feature with isConstant and value

  Scenario: every element names its source
    Then every emitted element has implementedBy: <path>.aidl#<Name>

  Scenario: the output is deterministic
    When the plugin runs twice on the same files
    Then the two envelopes are identical

  Scenario: no python3
    Given python3 is not on PATH
    Then the test is skipped
```
