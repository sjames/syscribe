---
type: TestCase
id: TC-TRS-VARVAL-001
name: "An appliesWhen gate on a features entry is checked, conjoined with its ancestors and discoverable"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/variant_entry_gates.rs
verifies:
  - REQ-TRS-VARVAL-002
tags:
  - variability
---

```gherkin
Feature: Gated features entries

  Scenario: E209 names the entry
    Given entries gated by an unknown feature, a malformed expression in a nested entry, a non-FeatureDef operand and a gated connection
    When validate runs
    Then E209 names each entry by its path (`a`, `b.c`, `d`, the connection) and E228 is not raised

  Scenario: nested entries are gated by their ancestors
    Given an entry gated by US holding an entry gated by Extra and an ungated one
    When export --config runs for EU, US and US with Extra
    Then the outer entry is absent in EU, holds only the ungated entry in US, and both in US with Extra

  Scenario: discovery
    When feature runs on the gating feature, on its parent and by FEAT- id
    Then Gates lists Arch::Inverter.maxV
    And list --feature lists the owner for that feature only

  Scenario: documentation
    Then explain E209 and help applies-when describe entry gates, spec §12.13 no longer says --config does not project inline features, and the authoring prompt covers gated and bound entries
```
