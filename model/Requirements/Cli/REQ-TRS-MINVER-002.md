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
2. {#w329} When the model declares `minVersion` or `requires`, `validate` shall warn `W329` for each
   element (or `.syscribe.toml` key) that uses a capability whose `since` is above the declared
   `minVersion` (every capability when none is declared) and that `requires` does not list; the
   message shall name the capability and its `since` and advise adding the name to `requires`.
3. {#minversion} `minVersion` shall keep refusing an older binary exactly as `REQ-TRS-MINVER-001`
   states, since it is the only key a binary older than `requires` reads.
4. {#report} `capabilities -m <root>` shall report the list as `modelRequires`, and `policy` beside
   `minVersion`.
