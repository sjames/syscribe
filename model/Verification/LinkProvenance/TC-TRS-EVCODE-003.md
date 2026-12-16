---
type: TestCase
id: TC-TRS-EVCODE-003
name: "Coverage ignores unreviewed links only when the project asks for it"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/link_provenance.rs
testFunctions:
  - unreviewed_links_count_unless_the_project_asks_for_review
  - reviewed_manual_and_unattributed_links_count
  - a_confirmation_is_no_review_and_a_rejection_withholds_credit
  - a_second_trusted_link_is_enough
  - a_done_item_and_a_parent_requirement_follow_the_same_rule
  - a_high_integrity_requirement_names_its_unreviewed_satisfier
  - malformed_settings_are_w632
tags:
  - traceability
verifies:
  - REQ-TRS-EVCODE-003
---

```gherkin
Feature: Coverage ignores unreviewed links only when the project asks for it

  Scenario: Unreviewed links count by default and not under require_reviewed_links
    Given a requirement satisfied and verified only through agent links
    When require_reviewed_links is switched on
    Then W002 and W300 are raised and name the links, where nothing was raised before

  Scenario: Reviewed, manual and unattributed links count
    Given links that are reviewed, manual, imported or have no entry
    When the model is validated with require_reviewed_links on
    Then they count, and a link with no entry stops counting under unattributed_links "uncounted"

  Scenario: A check is not a review
    Given a confirmed agent link and a rejected manual link
    When the model is validated with require_reviewed_links on
    Then neither counts

  Scenario: One credited link is enough
    Given an unreviewed link and a second, trusted link to one requirement
    When the model is validated with require_reviewed_links on
    Then no W300 is raised

  Scenario: W305 and W310 follow the same rule
    Given a parent requirement and a done planning item covered only through unreviewed links
    When the model is validated with require_reviewed_links on
    Then W305 and W310 name the TestCase not counted

  Scenario: W306 follows the same rule
    Given a SIL 4 requirement satisfied only through an agent link
    When the model is validated with require_reviewed_links on
    Then W306 names the satisfier not counted

  Scenario: Malformed settings are W632
    Given a malformed require_reviewed_links or unattributed_links
    When the model is validated
    Then W632 is raised and the default is kept
```
