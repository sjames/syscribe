---
type: Requirement
id: REQ-TRS-SYSMLV2-119
name: "init can create a SysML submodel, and the agent guide of a model that has one says how to work in it"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-SYSMLV2-000]
breakdownAdr: Decisions::SysmlV2SubmodelADR
tags:
  - sysmlv2
  - cli
  - agent
---

1. {#init} `syscribe init --sysml` shall create, with the new model, a package with `sysmlSubmodel: true` (named
   `Design`, or as `--sysml-package <Name>` gives it) and one `.sysml` file in it that declares one documented
   part definition. The new model shall validate with no error. A package name that is not a basic name shall be
   refused before anything is written, and `--dry-run` shall write nothing.
2. {#steps} The next steps `init` prints shall name the `.sysml` file when one was created, and shall say that
   the option exists when it was not used.
3. {#guide} When the model has at least one `sysmlSubmodel: true` package, `agent-guide` (Markdown, JSON and each
   harness file) shall carry one rule that names those packages and states: that their elements are read from
   `.sysml` files and are changed by editing that text, never through a `.md` file, `set`, `move` or an MCP write
   tool; how a `satisfy`/`verify` link to a requirement and the `@Syscribe…` annotations are written; and that
   `validate` is run after each edit, with `W541` and `W543` as the codes to look for. A model with no such
   package shall carry no such rule.

## Rationale

GH #646. A design in SysML v2 text suits an agent, but a new project got no hint that it exists: `init` had no
option for it and the generated instructions described Markdown elements only, so an agent wrote the design in
the native format and did not know that `set` cannot write an element of a submodel.
