---
type: Requirement
id: REQ-TRS-MINVER-002
name: "A model requires capabilities by name, and a syscribe without one refuses it"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-MINVER-001]
breakdownAdr: ADR-SYS-CAPS-001
tags:
  - cli
  - config
---

`[syscribe] requires = [<capability>, …]` in a model's `.syscribe.toml` shall make every command
that reads the model, `syscribe-server`, `syscribe mcp` and `syscribe lsp` refuse it, with exit `1`
before the model is read, when the running binary's registry lacks any listed name; the message
shall name each missing capability, the running version with its build, and a did-you-mean for a near
miss (GH #629).

1. {#malformed} A `requires` that is not a list of strings shall be an error naming the file.
2. {#w329} `W329` shall name the capability and suggest raising `minVersion` or adding the name to
   `requires`, and shall not be raised for a capability listed in `requires`.
3. {#w336} `validate` shall warn `W336` when `requires` is set and `minVersion` is absent or below
   the release that introduced `requires`.
4. {#report} `capabilities -m <root>` shall report the list as `modelRequires`, and `policy` beside
   `minVersion`.
