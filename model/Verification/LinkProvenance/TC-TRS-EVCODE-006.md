---
type: TestCase
id: TC-TRS-EVCODE-006
name: "Link provenance is recorded by set and shown by the tools"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/link_provenance.rs
testFunctions:
  - set_records_an_agents_link_and_drops_the_entry_with_the_link
  - list_show_trace_and_html_show_the_state
  - the_agent_guide_states_the_rule_when_it_is_on
  - mcp_refuses_a_review_and_still_moves_a_reviewed_element
tags:
  - traceability
verifies:
  - REQ-TRS-EVCODE-006
---

```gherkin
Feature: Link provenance is recorded by set and shown by the tools

  Scenario: set records an agent's link
    Given require_reviewed_links on
    When an agent adds and then removes a satisfies link with set, and a person adds one
    Then the agent's link is recorded as method agent, its entry goes with the link, and the person's link is not stamped

  Scenario: list, show, trace and export-html show the state
    Given one unreviewed and one rejected link
    When link-review list, show, trace and export-html are run
    Then each shows the state of the links

  Scenario: The agent guide states the rule when it is on
    Given a model with and one without require_reviewed_links
    When agent-guide is printed
    Then only the first names the rule

  Scenario: MCP lists the links
    Given one unreviewed and one reviewed link
    When an MCP client calls link_review_list
    Then only the unreviewed link is listed
```
