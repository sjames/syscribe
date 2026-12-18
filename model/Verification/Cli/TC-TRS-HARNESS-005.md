---
id: TC-TRS-HARNESS-005
type: TestCase
testLevel: L2
status: active
name: "Verify the commit-msg backstop refuses an agent's protected-path commit, by trailer or by author, and lets a person's through."
verifies:
  - REQ-TRS-HARNESS-005
sourceFile: repo:crates/syscribe/tests/commit_msg_guard.rs
testFunctions:
  - an_agent_commit_by_trailer_touching_a_protected_path_is_refused
  - the_same_commit_by_a_person_is_accepted
  - an_author_matching_actors_is_refused_unless_the_message_says_human
  - an_unprotected_path_and_a_policy_without_protected_paths_are_fine
  - the_sidecar_exemption_follows_the_audit
  - the_installed_commit_msg_hook_refuses_an_agent_commit_and_passes_a_person
  - install_hook_never_overwrites_a_foreign_commit_msg_hook
  - plain_check_staged_names_protected_paths_without_refusing
---

```gherkin
Feature: commit-msg backstop (TC-TRS-HARNESS-005)

  Scenario: An agent's commit of a protected path is refused
    Given a git repository whose [agents] policy protects model/Safety/**
    When a commit carrying a Syscribe-Actor trailer stages model/Safety/H.md
    Then check-staged --commit-msg exits 1 and names the path, the glob and how a person commits it

  Scenario: A person's commit is never refused
    Given the same staged change
    When the message has no Syscribe-Actor trailer and the author does not match [agents] actors
    Then check-staged --commit-msg exits 0
