---
type: TestCase
id: TC-TRS-REQLINT-004
name: "Waivers cover by code, match and item; stale and malformed ones are W119; lintWaiver.add; human_waivers; no suspect link"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/req_lint.rs
verifies:
  - REQ-TRS-REQLINT-005
tags:
  - verification
  - requirement-lint
---

```gherkin
Feature: Waivers cover by code, match and item; stale and malformed ones are W119; lintWaiver.add; human_waivers; no suspect link

  Scenario: cover and stale
    Given waivers by match and by item and one that waives nothing
    Then the covered findings are waived with their reason under --show-waived, the rest stay, and the stale waiver is W119 in req-lint and validate

  Scenario: malformed
    Given a waiver with an unknown code, one with no reason and one with an unknown key
    Then each is W119

  Scenario: set lintWaiver.add
    Then an unknown code, an empty reason and a non-Requirement are refused, and a waiver is written with by from --by
    And with human_waivers = true an agent's waiver is refused and a person's is written

  Scenario: editorial
    Given a baselined verifies link
    When a waiver is added
    Then no W090 is raised, while a change to the text raises it
```
