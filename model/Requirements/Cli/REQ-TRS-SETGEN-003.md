---
type: Requirement
id: REQ-TRS-SETGEN-003
name: "set refuses a call that carries more than one field operation, writing nothing"
status: draft
reqDomain: software
reqClass: system
tags:
  - cli
---

`set` shall change exactly one field per call, and shall refuse a call that names more (GH #542).

1. {#refuse} An argument left over after the operation and its own arguments (`status=<v>`, `name=<v>` and `<scalar>=<v>` take none; `achieves.add`, `<list>.add` and `<list>.remove` take one value; `evidence.add`, `amendment.add` and `question.*` take their own `key=value` arguments) makes `set` exit 1 with nothing written. The message names the argument that would not be applied and says to run one `set` per change.
2. {#flags} `--dry-run`, `--by`, `--reason`, `--commit` and `--expect-hash` are not operations and stay accepted alongside one.
3. {#single} A call with a single operation behaves as before.
