# PLE fixture

A small product line for **front-end contract tests** (GH #430): the model a VS Code extension, or any other
client, can run against the real `syscribe` binary and assert exact data on. See
[Front-end CI](../../docs/guides/frontend-ci.md) and `crates/syscribe/tests/frontend_contract.rs`.

| It covers | Where |
|---|---|
| a mandatory **alternative** group (`Platform`: `CortexM` / `RiscV`) and a mandatory **or** group (`Link`: `Lora` / `Wifi` / `Cellular`), both abstract | `Features/Platform`, `Features/Link` |
| **cross-tree constraints** (`Camera` requires `CortexM`, excludes `Cellular`) | `Features/Camera.md` |
| **typed parameters** with unit, range, enumeration, default, required flag and a binding window | `Propulsion.motorKV`, `Logging.{levelName,bufferKiB,rateHz}` |
| **parameter constraints** (an error and a warning) | `Features/_index.md` |
| **three binding stages** in a `derivedFrom:` chain with a narrowing, plus an unstaged product | `Configurations/` (`BUILD` compile → `DEPLOY` load → `FLIGHT` runtime; `ALT`) |
| requirements gated by features, tests on two rigs, a requirement with no test | `Requirements/`, `Verification/` |
| a `PlanningItem` tree with an open question | `Planning/` |

`validate` reports **0 errors and 12 warnings**, all by design: `W005` × 5 (orphan requirements), `W300` × 5
(approved leaf requirements with no satisfying element), `W002` and `W015` (the one untested requirement,
`REQ-PLF-005`, overall and in each Configuration it is active in).
`EXPECTED.json` lists exactly what is in it.

```bash
syscribe -m examples/ple-fixture/model validate
syscribe -m examples/ple-fixture/model propagate --select Features::Camera=true
syscribe capabilities --json     # gate on this first: version and features
```

## Which feature pairs no product covers (`sample`)

`sample` (`ADR-SYS-SAMPLE-001`) counts the valid pairs of feature decisions the Configurations contain and
proposes valid Configurations for the rest. It is read-only unless `--write` is given, so the fixture's
`validate` output and `EXPECTED.json` stay as they are.

```bash
syscribe -m examples/ple-fixture/model sample
# Universe: 7 feature(s) ...
# Valid 2-tuples: 79 of 84 candidate(s) (5 in no valid product)
# Covered by the authored Configurations: 41 of 79 (51.9 %) by 3 Configuration(s): ...
# Not counted: CONF-PLF-BUILD-001 (staged with open features)
# ## Proposals (5) ...  each binds Propulsion.motorKV (required, no default) to its lower bound
# Coverage with the proposals: 79 of 79 (100.0 %)

syscribe -m examples/ple-fixture/model sample --base CONF-PLF-BUILD-001
# only what the compile-stage Configuration leaves open (Camera, Cellular, Wifi, Logging): 23 valid pairs,
# 4 proposals, each a child `derivedFrom: CONF-PLF-BUILD-001`
```

To try `--write`, copy the fixture first: the written draft Configurations would change the fixture's
`EXPECTED.json` output. `[variability] interaction_coverage = 2` in a `.syscribe.toml` makes `validate` warn
`W255` while the non-draft Configurations leave valid pairs uncovered.
