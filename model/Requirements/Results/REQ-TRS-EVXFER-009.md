---
type: Requirement
id: REQ-TRS-EVXFER-009
name: "A withheld global verdict is shown with its reason by every reader, explained by results transfer and reported as a warning"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-EVXFER-001]
breakdownAdr: ADR-SYS-EVXFER-002
tags:
  - results
  - variability
---

A global verdict withheld under `REQ-TRS-EVXFER-008` shall be shown, never counted, by every reader, with the first slice member that differs.

## Behavior

- **Readers.** `trace` and `testplan` show `[unknown; global pass withheld: slice varies (<member>)]`. `matrix --json` adds `globalWithheld: true`. `results failures`, `show` and LSP hover say the same. A counted global verdict is shown unmarked, as today.
- **`results transfer --config <CONF>`.** It lists each global candidate with the source `global` and `counted` or `withheld: <reason>`. `--json` and MCP `results_transfer` return the same rows.
- **Warning.** One warning per non-draft TestCase whose global pass or waiver is withheld from at least one Configuration. It names those Configurations and the differing member. It is raised only with transfer on and is `--deny`-gateable. Its code is assigned with the implementation and added to both validation catalogues.
- **Divergence.** `W618` also reports a counted global record whose verdict class differs from a direct record of the same key on an invariant slice.

## Documentation

The evidence-transfer guide, `syscribe help results`, `syscribe explain <code>`, the spec and the agent guide.
