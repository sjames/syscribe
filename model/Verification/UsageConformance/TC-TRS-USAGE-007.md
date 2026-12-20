---
type: TestCase
id: TC-TRS-USAGE-007
name: "A variation holds only variants, does not specialise a variation, and a redefinition of a variation usage names one of its variants"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/usage_conformance_b.rs
verifies:
  - REQ-TRS-USAGE-007
tags:
  - format
  - variability
---

```gherkin
Feature: Variations and choices

  Scenario: members
    Given a variation definition and a variation usage, each with variants and one owned usage that is not isVariant
    When validate runs
    Then each non-variant member is E687 naming the variation, and the variation's features: entries are no finding

  Scenario: no variation of a variation
    Given a variation definition whose supertype is a variation, and a plain definition whose supertype is one
    Then only the variation is E687, naming both

  Scenario: choice
    Given usages that redefine the variation usage engine (variants v4, v6) by name, with redefines: and as a usage element
    Then a redefinition typed by a variant's type, valued with a variant (bare or qualified) or subsetting a variant is quiet
    And one that makes no choice is quiet
    And one typed by another definition or valued with a name that is no variant is E688 listing v4 and v6

  Scenario: inline variation
    Given a features: entry with isVariation: true whose nested entries are lora and cell
    Then isVariation raises no W047, a redefinition valued lora or typed like cell is quiet, and one valued wifi is E688

  Scenario: implied specialization
    Then a variant typed by a definition unrelated to its variation is no finding
```
