---
id: TC-TRS-HARNESS-006
type: TestCase
testLevel: L2
status: active
name: "Verify agent-guide --harness writes, merges and checks the Claude Code, AGENTS.md and Cursor configuration."
verifies:
  - REQ-TRS-HARNESS-006
sourceFile: repo:crates/syscribe/tests/harness_config.rs
testFunctions:
  - claude_code_writes_the_guide_and_the_hooks_and_checks_them
  - settings_json_is_merged_keeping_everything_else
  - an_unparseable_or_misshapen_settings_json_is_refused_unchanged
  - agents_md_and_cursor_rule_are_generated_and_checked
  - a_foreign_cursor_rule_is_never_overwritten
  - printing_writes_nothing_and_dry_run_writes_nothing
  - check_per_file_kind_and_usage_errors
  - writes_honour_protected_paths_for_an_agent
  - init_passes_harness_through
---

```gherkin
Feature: harness configuration (TC-TRS-HARNESS-006)

  Scenario: Claude Code settings are merged, not replaced
    Given a .claude/settings.json with the user's own permissions and hooks
    When agent-guide --harness claude-code --write runs
    Then syscribe's PreToolUse and SessionStart hooks are added and every other key and hook is kept

  Scenario: Every generated file is gated
    Given the generated files
    When the model changes what the guide says
    Then agent-guide --check names each stale file and exits 1
