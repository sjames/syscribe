---
type: Requirement
id: REQ-TRS-HARNESS-001
name: "guard answers whether an agent may write each path, by the protected_paths rule the guarded-write engine applies"
status: draft
reqDomain: software
reqClass: system
breakdownAdr: Decisions::HarnessADR
tags:
  - cli
  - agents
---

`syscribe guard <path>…` shall answer, for each path, whether an agent may write it under `[agents] protected_paths`
of `.syscribe.toml`, applying the same rule as the guarded-write engine: the path is matched against every glob
both relative to the repository and relative to the model root (`ADR-SYS-AGENTPOLICY-001`), and a refusal is worded
as the write guard words it. A path outside the repository and the model shall be allowed; without an `[agents]`
table, or with no `protected_paths`, every path shall be allowed. The model root shall be found as for every other
command (`-m`, `SYSCRIBE_MODEL`, the nearest `.syscribe.toml`), and only `.syscribe.toml` shall be read. `guard`
shall exit `0` when every path is allowed and `1` with one reason per refused path (or on a usage error); `--json`
shall give `{schemaVersion, configured, allowed, paths: [{path, allowed, outsideRepository?, rule?, pattern?,
reason?}]}` (GH #485, `ADR-SYS-HARNESS-001` decision 1).
