# Generator Example: Android aconfig flags from a staged Configuration (Python)

The reference **variability generator** (GH #592, `REQ-TRS-GENVAR-009`,
`ADR-SYS-GEN-002`): it writes an Android [aconfig](https://source.android.com/docs/setup/build/feature-flagging)
declarations file and a flag values textproto from a staged `Configuration`.
It reads the request's `variability` and `options` objects **only** — never
`elements` — which shows that the resolved contract Syscribe sends is enough
to write a platform configuration file. Syscribe has no aconfig format of its
own; the protocol is documented in `docs/model-guide/generators.md`,
`syscribe help generate` and `syscribe schema generator-request`.

## Layout

```
aconfig_gen.py               the generator: standard-library Python 3, no install step
model/
  .syscribe.toml             [plugins.aconfig] (kind = "generator") and its [plugins.aconfig.options]
  Features/                  six features and one parameter constraint, each with a binding window
  Configurations/            build (compile) -> deploy (load) -> flight (runtime)
generated/                   what `generate` wrote, checked in
  .syscribe-generated.json   the manifest
  flags.aconfig              the flag declarations
  flag_values.textproto      the flag values
```

## Running it

```bash
cargo build -p syscribe   # once
S=./target/debug/syscribe
M=examples/generators/aconfig/model

$S -m $M generate aconfig --config CONF-UAV-FLIGHT-001 --print-request   # what the generator reads
$S -m $M generate aconfig --config CONF-UAV-FLIGHT-001                   # write the files and the manifest
$S -m $M generate aconfig --check                                        # exit 0: up to date; 2: stale or edited
```

Feeding the printed request to the script by hand gives a response whose `files` are
exactly what `generate` writes:

```bash
$S -m $M generate aconfig --config CONF-UAV-FLIGHT-001 --print-request | python3 examples/generators/aconfig/aconfig_gen.py
```

## What it writes

| Item | Flag | state | permission | Why |
|---|---|---|---|---|
| `Telemetry` | `feat_uav_telem` | ENABLED | READ_ONLY | selected at `load`: closed |
| `Telemetry.encrypted` | `feat_uav_telem_encrypted` | ENABLED | READ_ONLY | bound `true` at `load`: closed |
| `LegacyLink` | `feat_uav_legacy` | DISABLED | READ_ONLY | deselected at `load`: closed |
| `Geofence` | `feat_uav_geofence` | ENABLED | READ_WRITE | selected by the `runtime` Configuration: an initial value, open |
| `Geofence.strictMode` | `feat_uav_geofence_strict_mode` | DISABLED | READ_WRITE | only a `default:`: open |
| `DiagnosticsLog` | `feat_uav_diaglog` | DISABLED | READ_WRITE | no stage decides it: undecided, open |
| `Propulsion`, `Camera` | — | | | mandatory, or bound at `compile` only |

aconfig flags are Boolean and independent, so the generator names in its
diagnostics what it cannot express: `Telemetry.rateHz` (a `Real`), `Geofence
requires Telemetry`, `LegacyLink excludes Telemetry` and the constraint
`PC-UAV-GEOFENCE-RATE`. A runtime change through aconfig can break any of
them; Syscribe does not enforce them on the running system. The request's
`variability.guards[]` (GH #620) lists the ones the open flags can actually
break — at `CONF-UAV-FLIGHT-001` only `PC-UAV-GEOFENCE-RATE` — each as a small
expression tree, and the diagnostic names the guard id and the stages to check it
at, so a hand-written runtime check can be tested against `params check --json`.
`../guards/guard_eval.py` is the reference evaluator of that tree.

## Options

```toml
[plugins.aconfig.options]
package = "com.example.uav.flags"   # required
container = "system"                # optional, default "system"
namespace = "uav_flight"            # required
```

The table reaches the generator unchanged as `options`. It lives in the
repository: never put a secret there.

## Drift

Change the state of a late-bound feature — for example set
`Features::DiagnosticsLog: true` in `CONF-UAV-DEPLOY-001` — and
`generate aconfig --check` exits 2 (`stale:` for the changed Configuration,
`differs:` for both files). `generate aconfig --config CONF-UAV-FLIGHT-001`
regenerates them.
