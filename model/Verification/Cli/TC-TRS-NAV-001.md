---
id: TC-TRS-NAV-001
type: TestCase
testLevel: L2
status: active
name: "Verify subsets references, element-level and inline, appear on refs, links, context, impact, follow and the MCP graph."
verifies:
  - REQ-TRS-NAV-001
sourceFile: repo:crates/syscribe/tests/subsets_neighbours.rs
testFunctions:
  - subsets_validates_clean
  - refs_links_and_context_list_inline_and_element_subsets
  - impact_and_follow_walk_subsets
  - mcp_neighbors_and_impact_see_subsets
---

```gherkin
Feature: subsets is a neighbour link (TC-TRS-NAV-001)

  Scenario: Read queries list subsets
    Given a part that subsets a shared feature and a definition whose inline feature subsets it
    When refs, links and context run on the shared feature
    Then both users are listed, as subsets and feature.subsets

  Scenario: Impact and follow walk subsets
    When impact runs downstream from the shared feature
    Then both users are reached via subsettedBy, and --kinds subsets selects only these edges
    And follow subsettedBy and follow subsets walk the link in both directions

  Scenario: The MCP graph holds subsets
    When the MCP neighbors and impact tools run on the shared feature
    Then the users appear through subsets and featureSubsets edges
```
