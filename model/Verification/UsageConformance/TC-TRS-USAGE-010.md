---
type: TestCase
id: TC-TRS-USAGE-010
name: "The variation checks run on every origin, meta counts stereotypes on features, and part B is documented"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/usage_conformance_b_cli.rs
verifies:
  - REQ-TRS-USAGE-007
  - REQ-TRS-USAGE-008
  - REQ-TRS-USAGE-009
tags:
  - format
  - metadata
---

```gherkin
Feature: Usage conformance part B across origins, meta and documentation

  Scenario: annotated source
    Given an annotated C file declaring a stray variant, an enumeration with no literals, a variation of a variation and a usage choosing no variant
    When validate runs
    Then E121, E122, E687 and E688 are raised against the C file

  Scenario: meta
    Given a part that applies Safety to itself and to its feature flow
    Then meta counts two applications, meta --def lists Arch::Pump.flow, and --json adds featureApplications entries with a feature field

  Scenario: documentation
    Then explain E687, E688 and W685 describe the codes, explain E317 covers features: entries, help Part names the codes and isComplete, and the spec and fields.md define isComplete
```
