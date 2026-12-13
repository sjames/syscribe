---
type: TestCase
id: TC-TRS-OVERLAY-012
name: "import-reqif --adopt moves local fields of an existing import into overlays without changing the merged model"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/reqif_import.rs
tags:
  - overlay
  - import
verifies:
  - REQ-TRS-OVERLAY-011
---

```gherkin
Feature: Adopting an existing import

  Background:
    Given package Legacy imported with today's import-reqif
    And REQ-IMP-001 there was edited locally to add appliesWhen, derivedFrom and status: approved
    And the body of REQ-IMP-002 was extended locally with a heading

  Scenario: dry-run lists the plan
    When I run "import-reqif --adopt Legacy --dry-run"
    Then it prints, per file, the fields that would move and that the body of REQ-IMP-002 is copied
    And nothing is written

  Scenario: adopt splits each file
    Given the validate findings and the MCP get_element fields before adoption are recorded
    When I run "import-reqif --adopt Legacy --label dng"
    Then Legacy/_index.md has importedFrom: dng
    And each base keeps exactly its source-owned content
    And each overlay holds the moved local fields and a current baseHash
    And MCP get_element lists the same fields as before
    And the validate findings equal those before, apart from file paths
    And no E574 is raised

  Scenario: An enriched body survives the next update
    Given Legacy was adopted
    Then the overlay of REQ-IMP-002 holds the whole extended body as local notes
    When I run "import-reqif oem.reqif --into Legacy --update"
    Then the base body equals the source text and the local notes still hold the extended body

  Scenario: adopt is refused on an imported package
    Given Legacy was adopted
    When I run "import-reqif --adopt Legacy" again
    Then it exits 1 and writes nothing

  Scenario: adopt is refused when an overlay would be overwritten
    Given an overlay of REQ-IMP-001 already exists
    When I run "import-reqif --adopt Legacy"
    Then it exits 1 and writes nothing
```
