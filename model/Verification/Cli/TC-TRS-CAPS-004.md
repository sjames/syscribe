---
type: TestCase
id: TC-TRS-CAPS-004
name: "No registry since exceeds the binary's version, and the checklist and release-notes template name the capability entry"
status: active
testLevel: L1
sourceFile: repo:crates/syscribe-model/src/capabilities.rs
verifies:
  - REQ-TRS-CAPS-004
testFunctions:
  - no_capability_is_newer_than_this_binary
  - the_checklist_and_release_template_name_the_capability_entry
tags:
  - contract
  - release
---

```gherkin
Feature: Registry definition of done (TC-TRS-CAPS-004)

  Scenario: since never exceeds the binary
    Then every capability's since is at most the core version of the crate

  Scenario: The definition of done names the entry
    Then docs/releases/process.md lists the modelFormat capability entry in the discoverability checklist
    And its release-notes template has a Capabilities line
```
