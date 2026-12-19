---
type: TestCase
id: TC-TRS-PICOMMIT-002
name: "Commit evidence in a submodule or a sibling repository, named by repo:"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/commit_evidence_repos.rs
verifies:
  - REQ-TRS-PICOMMIT-002
tags:
  - planning
  - multi-repo
---

```gherkin
Feature: commit evidence in another git repository

  Scenario: submodule
    Given the code in a git submodule of the model's repository
    Then a commit of the submodule with repo: naming it raises neither E728 nor E719
    And the same commit without repo: is E728 naming the model's repository

  Scenario: sibling repository under repo_root
    Given a sibling code repository and repo_root set to the common parent
    Then a commit of it with repo: resolves, and an unknown hash is E728 naming that repository

  Scenario: same hash in two repositories
    Then a hash is resolved separately under each repo: value

  Scenario: unusable repo
    Then a malformed repo:, a file, and a plain directory inside the model's repository are each E728 naming the path
    And repo: on an entry with no commit: is E728

  Scenario: repository not checked out
    Given a repo: naming a directory that does not exist
    Then it is W334 naming the path, not E728, and validate --deny W334 fails
    And the commit counts as evidence: neither E719 nor W321 is raised
    And a waiving rationale: suppresses W334
    And a malformed hash or a repo: with .. on such an entry stays E728

  Scenario: W320 and W321
    Then W320 reads the changed paths in the entry's own repository and W321 counts its commit

  Scenario: set evidence.add repo=
    Then a resolving commit is written with repo:, and a missing repository or repo= without commit= is refused with nothing written

  Scenario: MCP write
    Then update_element accepts an evidence entry with repo:

  Scenario: read views
    Then steps --json and context show the repository beside the sha and subject

  Scenario: without git
    Then with git unavailable a repo: entry raises no finding
```
