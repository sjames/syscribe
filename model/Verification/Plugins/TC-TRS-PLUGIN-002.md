---
type: TestCase
id: TC-TRS-PLUGIN-002
name: "generate writes the generator's files and a manifest, and refuses what it must not write"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/generators.rs
verifies:
  - REQ-TRS-PLUGIN-002
tags:
  - plugins
  - generators
---

Drives the real `syscribe` binary with small shell generators (and the reference
AIDL stub generator when `python3` is on PATH). The protocol, path and manifest
logic also has unit tests in `crates/syscribe-model/src/plugins/generate.rs`.

```gherkin
Feature: generator plugins

  Scenario: generate writes the files and the manifest
    Given a [plugins.<alias>] entry with kind = "generator"
    When generate <alias> is run
    Then every file of the response is written under the output directory
    And .syscribe-generated.json records each file's content hash and its sources' projection hashes

  Scenario: a path outside the output directory is refused
    Given a generator that returns a path with ".." or an absolute path
    When generate is run
    Then it exits 1 with E554 and nothing is written

  Scenario: a crash or a timeout is a clean error
    Given a generator that exits non-zero, or runs past timeout_ms
    When generate is run
    Then it exits 1 with E554 naming the alias and nothing is written

  Scenario: --config sends the projected model
    Given a model with a Configuration that deselects a feature
    When generate --config is run
    Then the request carries config and only the active elements

  Scenario: --dry-run writes nothing
    When generate --dry-run is run
    Then no file and no manifest exist afterwards

  Scenario: a plugin of another kind
    Given a foreign-format plugin
    When generate names it
    Then it exits 1 with E552
```
