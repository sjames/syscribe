---
type: Requirement
id: REQ-TRS-GENVAR-008
name: "The generator request can be printed without running the plugin, and taken at a chosen stage"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-GENVAR-001]
breakdownAdr: ADR-SYS-GEN-002
tags:
  - plugins
  - generators
  - variability
---

A plugin author shall be able to see exactly what a generator receives, and to generate for a stage other than the Configuration's own.

## Behavior

- **`generate <alias> --print-request`** writes to stdout the JSON object the plugin would receive, and nothing else. It does not run the plugin and writes no file. It combines with `--config`, `--stage` and `--out`; with `--check` or `--dry-run` it is a usage error.
- **`generate <alias> --config C --stage S`** computes the contract at stage `S` instead of C's `bindingStage:`. An unknown stage, or `--stage` without a Configuration, is a usage error.
- **No stage.** For a Configuration with no `bindingStage:` and no `--stage`, `stage` is null, `variability` is still sent, nothing is `undecided` and nothing is `open`.
- **Manifest.** The stage is recorded in the manifest, and `--check` uses the recorded one unless `--stage` is given. A manifest without a stage still loads.

## Acceptance

Piping the output of `--print-request` into the reference generator by hand gives the same files `generate` writes.
