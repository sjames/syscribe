---
type: Requirement
id: REQ-TRS-CAPS-003
name: "Every version string names the build: commit, dirty state and release"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-CAPS-001]
breakdownAdr: ADR-SYS-CAPS-001
tags:
  - cli
  - release
---

`syscribe --version` shall print `syscribe <version>+<8-hex commit>`, with `.dirty` appended to the
build metadata when tracked files differed from the commit at build time, and `syscribe <version>`
when no commit is known (GH #629).

1. {#json} `capabilities --json` shall carry `build` with `commit` (40 hex digits or null), `dirty`
   (boolean or null), `release` (true when the version has no pre-release identifier and the tree was
   not dirty) and `source` (`git`, `env`, `cargo-vcs-info`, `archive` or `unknown`).
2. {#nogit} A build with no `.git` shall take the commit from `SYSCRIBE_BUILD_COMMIT`, then
   `.cargo_vcs_info.json`, then a `git archive` `export-subst` file, and shall build when none of them
   is present.
3. {#same} The MCP and LSP `serverInfo.version`, `export --resolved` `meta`, baseline
   `tool_version` and coverage `Basis.tool_version` shall carry the same string, from one function.
4. {#compare} No version comparison shall read the build metadata.
