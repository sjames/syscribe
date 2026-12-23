# Runtime guards — reference evaluator

A staged `Configuration` leaves some features and parameters open: a later stage, or the
running system, decides them. A flat values file cannot say `requires:`, `excludes:` or a
`parameterConstraints:` entry, so whoever sets those values can build a product the feature
model forbids. The generator contract therefore lists, in `variability.guards[]`, every rule
the open items can still break (`ADR-SYS-GEN-003`, GH #620):

```sh
syscribe -m ../aconfig/model generate aconfig --config CONF-UAV-BUILD-001 --print-request \
  | python3 -c 'import json,sys; print(json.dumps(json.load(sys.stdin)["variability"]["guards"], indent=1))'
```

Each guard has a stable `id` (the constraint's id, or `rule:<kind>:<FEAT-id>[:<FEAT-id>]`), the
`items` it reads, the stages it must be checked at (`checkAt`) and the rule itself as a small
JSON tree (`expr`) over the open items only — closed items are already substituted, derived
parameters inlined and literals converted to the declared unit. A generator translates the tree
into a check in its own language; `expr` is `null` (with a `reason`) when the rule uses something
the tree cannot express, and the generator should then say so in its `diagnostics`.

`guard_eval.py` is the reference meaning of the tree: about a hundred lines of standard-library
Python that evaluate it against a values file (`params export`'s shape). Port it, or test a
generated check against it.

```sh
python3 guard_eval.py --self-test
python3 guard_eval.py --request request.json --values values.json   # {guard id: true|false|null}
```

`params check --json` is the reference checker: its `E763`/`E764`/`W755` findings carry a `guard`
key, and a guard's tree is false exactly when `params check` reports that guard. The repository's
own test (`crates/syscribe/tests/runtime_guards.rs`, `TC-TRS-BT-053`/`054`) checks that on the
aconfig example for this evaluator and for the Rust one.
