---
type: TestCase
id: TC-TRS-EVCODE-007
name: "Link provenance of annotated-source and SysML v2 elements is kept on the anchor and guarded"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/link_provenance_fileless.rs
testFunctions:
  - the_anchor_entry_is_read_and_withholds_credit
  - a_person_accepts_and_the_review_lands_on_the_anchor_and_counts
  - an_agent_cannot_review_or_lift_a_review_through_the_cli
  - an_agent_cannot_review_through_mcp
  - misplaced_malformed_and_stale_entries_are_reported
tags:
  - traceability
verifies:
  - REQ-TRS-EVCODE-002
  - REQ-TRS-EVCODE-004
---

For an annotated-source element and a SysML v2 submodel element, the provenance of their links is read from and written to their anchor's `elementLinkProvenance:`, and an agent cannot review there.

```gherkin
Feature: Link provenance of elements without a file of their own

  Scenario: The anchor's entry is read
    Given an anchor recording an agent's unreviewed link of its element under elementLinkProvenance
    When validate runs with require_reviewed_links
    Then the link gives no coverage credit and link-review list shows it unreviewed

  Scenario: A person's review lands on the anchor and counts
    When link-review accept is run with --by alice --as-human for the element's link
    Then the anchor holds reviewedBy under elementLinkProvenance for the element's qualified name
    And the source file is untouched and the link is credited
    And no link to the anchor becomes suspect

  Scenario: An agent cannot review through the CLI
    When an agent runs link-review accept, or records the link as a person's
    Then the command is refused and the anchor is unchanged

  Scenario: An agent cannot review through MCP
    When an agent's update_element adds reviewedBy under the anchor's elementLinkProvenance, also for a key naming no element
    Then the write is refused by the link review rule

  Scenario: Misplaced, malformed and stale entries
    Then a review in the element's own source is W331, a malformed entry E332, an unlinked target W330, a stale key W097 and the field on an ordinary package W047
```
