---
type: Requirement
id: REQ-TRS-FEATLIFE-006
name: "Readers, the browser feature editor and the generator contract show the lifecycle of a feature"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-FEATLIFE-000]
breakdownAdr: ADR-SYS-FEATLIFE-001
tags:
  - variability
  - feature-model
---

Syscribe shall present the status and replacement of a feature wherever the feature is shown, without changing the output for a model that declares no lifecycle field (`ADR-SYS-FEATLIFE-001` decision 6).

1. {#cli} **Commands.** `show <FEAT>` and `feature <F>` print the status, the resolved `replacedBy:` and the Configurations that select the feature grouped by their status; `features` and `configure` mark deprecated and retired features.
2. {#browser} **Browser.** The `/features` editor shows the status, writes `status:` and `replacedBy:` through the guarded-write engine, and its configurator offers no retired feature for selection.
3. {#contract} **Generator contract.** A `features[]` item of the resolved variability contract carries `lifecycle: {status, replacedBy}` for a feature that is not `active`, and omits the key for an active one.
4. {#orphans} **Orphan checks.** `W011` and `W024` are not raised for a retired feature.
5. {#set} **Mutation.** `set <FEAT> status=<value>` and `set <FEAT> replacedBy.add <ref>` are accepted on a `FeatureDef` file and refuse a value that `REQ-TRS-FEATLIFE-001` or `REQ-TRS-FEATLIFE-002` rejects.

**Acceptance criteria:**
- `feature <F> --json` of a deprecated feature contains its status, its replacement and the selecting Configurations by status.
- `generate --print-request` of a model with no lifecycle field has the same `contractHash` before and after the change.
- A retired feature selected by no Configuration raises no `W011` and no `W024`.
- `set FEAT-X status=obsolete` writes nothing and exits 1.
