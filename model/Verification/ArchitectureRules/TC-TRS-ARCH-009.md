---
type: TestCase
id: TC-TRS-ARCH-009
name: "performs and operation calls are dependency sources"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/arch_rules_3.rs
verifies:
  - REQ-TRS-ARCH-009
tags:
  - architecture-rules
---

The grid-tie acceptance (the control board performing a protection-manager action, and calling an operation the protection manager provides, each caught by a widened `AR-GTI-001`) is in `crates/syscribe/tests/arch_rules_gti.rs`.

```gherkin
Feature: performs and operation calls are dependency sources

  Scenario: performs
    Given a part that performs an action owned by another component, or one typed by or subsetting its action def
    When a rule has via: [performs]
    Then the part depends on that component

  Scenario: operations
    Given a part that performs an action with a SendAction or PerformAction step calling an operation
    When a rule has via: [operations]
    Then the part depends on the operation's owner and on every component with an unconjugated port typed by it

  Scenario: opt-in
    Given a rule without via
    Then neither source adds an edge

  Scenario: own
    Then a dependency on oneself, one's definition or a contained component is not an edge

  Scenario: an unknown via
    Then E662 lists all five sources

  Scenario: conjugation alone decides who provides
    Then an unconjugated port with direction in provides, a port typed by a conjugate PortDef requires
    And a conjugate PortDef conjugated again, by isConjugated or a ~ type, provides the PortDef it conjugates
```
