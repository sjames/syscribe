---
type: Requirement
id: REQ-TRS-SAMPLE-003
name: "sample --write writes each proposal as a draft Configuration through the guarded-write engine"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-SAMPLE-000]
breakdownAdr: ADR-SYS-SAMPLE-001
tags:
  - variability
  - feature-model
  - verification
---

With `--write <dir>`, `syscribe sample` shall write each proposal as a `Configuration` with `status: draft`, an id allocated as `next-id <id-prefix>` allocates it (default `CONF-SAMPLE`), the catalogue root as `featureModel:`, a `features:` map that names only the proposal's choices, `tags: [sampled]` and a body recording the command, `t`, the seed, the binary version and the tuples the proposal covers (`ADR-SYS-SAMPLE-001` decision 7).

1. {#guarded} **Guarded write.** The files are written through the guarded-write engine; a proposal that does not validate is not written and is listed, and the exit status is then 1.
2. {#inside} **Location.** A directory outside the model root is refused and nothing is written.
3. {#notice} **Evidence notice.** When `[results] transfer` is on and the write adds complete Configurations, the command prints one notice that global evidence is now judged over more products.

**Acceptance criteria:**
- `sample --t 2 --write Configurations/Sampled` on a copy of `model_gti/` writes 5 or fewer files, after which `validate` reports no error and `sample --t 2` reports full coverage and proposes nothing.
- Each written file's effective selection equals the proposal's selection.
- `--write /tmp/x` is refused with exit status 1 and no file written.
