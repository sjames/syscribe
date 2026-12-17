---
type: TestCase
id: TC-TRS-INIT-001
name: "init creates a clean model, refuses an existing one and prints the next steps"
status: active
testLevel: L2
verifies:
  - REQ-TRS-INIT-001
sourceFile: repo:crates/syscribe/tests/init.rs
testFunctions:
  - an_empty_directory_gets_a_clean_model
  - mcp_starts_on_the_result
  - name_is_taken_from_the_option
  - a_hyphenated_directory_name_becomes_a_basic_name
  - an_existing_model_is_refused_and_nothing_is_written
  - dry_run_writes_nothing
  - agent_policy_is_read_with_no_ignored_entries_and_validate_stays_clean
  - agent_guide_writes_the_region_of_the_named_file
  - an_explicit_directory_is_created_and_used
  - usage_errors_exit_one
tags:
  - cli
  - agents
---

```gherkin
Feature: syscribe init (TC-TRS-INIT-001)

  Scenario: an empty directory gets a clean model
    Given an empty directory and no SYSCRIBE_MODEL
    When syscribe init runs in it
    Then exactly model/_index.md and model/.syscribe.toml exist, with no [agents] table
    And validate reports 0 errors, 0 warnings from the directory, from inside model/ and with -m model
    And the output carries a claude mcp add line with the absolute executable and model paths
    And syscribe -m model mcp answers initialize and tools/list

  Scenario: the root package name
    When init runs with --name RateLimiter, the root package is named RateLimiter
    When init runs in my-project, 2024 plan and already_Basic1 without --name
    Then the names are MyProject, _2024Plan and already_Basic1, and each model validates clean

  Scenario: never overwrite
    Given a directory where init already ran
    When init runs again, with other options
    Then it exits 1 and no file changed
    And init inside the model tree, or with a non-empty model/ directory, exits 1 and writes nothing

  Scenario: dry run
    When init --agent-policy --agent-guide AGENTS.md --dry-run runs
    Then the files it would write are listed and nothing is written, not even a new target directory

  Scenario: agent policy
    When init --agent-policy runs
    Then policy --json reports require_by, the human-only statuses and answers, and no problems
    And validate still reports 0 errors, 0 warnings

  Scenario: agent guide
    Given AGENTS.md with hand-written text
    When init --agent-guide AGENTS.md runs
    Then the text is kept, the region is appended, and agent-guide --check AGENTS.md passes
    And a file with damaged markers is refused before the model is written

  Scenario: an explicit directory
    When init new-proj --agent-guide AGENTS.md runs
    Then new-proj/ is created with model/ and AGENTS.md in it, the root is NewProj, and the mcp line names new-proj/model
    And -m <path> init creates the model at <path>, while -m with a <dir> is a usage error
```
