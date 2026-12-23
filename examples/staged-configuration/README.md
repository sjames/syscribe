# Staged configuration

A UAV product line configured in three stages (`ADR-SYS-BT-001`, spec §9.7–§9.8):

| Configuration | Stage | Binds |
|---|---|---|
| `CONF-UAV-BUILD-001` | `compile` | the propulsion family; narrows `motorKV` to `900..1100` |
| `CONF-UAV-DEPLOY-001` | `load` (derived from build) | `motorKV`, `maxCurrentA`, the telemetry feature and its `mode` |
| `CONF-UAV-FLIGHT-001` | `runtime` (derived from deploy) | `Telemetry.rateHz` |

```bash
syscribe -m examples/staged-configuration/model/ validate
syscribe -m examples/staged-configuration/model/ binding-times
syscribe -m examples/staged-configuration/model/ residual --config CONF-UAV-BUILD-001
syscribe -m examples/staged-configuration/model/ configure CONF-UAV-DEPLOY-001
syscribe -m examples/staged-configuration/model/ feature-check --deep
syscribe -m examples/staged-configuration/model/ params export --config CONF-UAV-FLIGHT-001 --schema flight.schema.json
syscribe -m examples/staged-configuration/model/ params export --config CONF-UAV-BUILD-001   # fails: motorKV is not bound yet
```

`params export` writes the YAML file the running system reads its `load`- and `runtime`-bound
parameters from (and, with `--schema`, a JSON Schema for it); `params check <file> --config …`
validates such a file against the model and flags one generated from an older model as stale.
Exporting the build Configuration fails by design: `motorKV` is required and no stage has bound it.

`residual` on the build Configuration lists what deployment and flight still have to
decide; on the flight Configuration it lists nothing. `configure` on the deployment
Configuration shows where every value came from and at which stage it was bound.

## Build variables at a stage

`motorKV` is also a build variable (`buildVar: MOTOR_KV`). The firmware image is assembled for an
airframe at deployment, so the model's `.syscribe.toml` sets the **build stage** to `load`
(`[variability] build_stage = "load"`, `ADR-SYS-BT-003`, spec §9.10a). `build-config` writes only
what a Configuration has decided at its own stage:

```bash
M=examples/staged-configuration/model/
syscribe -m $M build-config --config CONF-UAV-BUILD-001 --format env
#   stderr: build-config: 'CONF-UAV-BUILD-001' (bindingStage compile) leaves 1 build variable(s) open — not written (--allow-open writes them marked):
#             MOTOR_KV — 'Features::Propulsion.motorKV', binding window compile..load, open at compile
#   stdout: no MOTOR_KV; exit 0
syscribe -m $M build-config --config CONF-UAV-BUILD-001 --format env --allow-open
#   # open: MOTOR_KV — 'Features::Propulsion.motorKV', binding window compile..load is not decided at this stage; no value
syscribe -m $M build-config --config CONF-UAV-DEPLOY-001 --format env
#   export MOTOR_KV=1000
```

With the default build stage (`compile`) the same model would be refused: the build would read
`MOTOR_KV` at `compile`, but its window reaches `load` (`W758`) and the build Configuration leaves
it open there (`E766`, reported on `CONF-UAV-BUILD-001`), so `build-config` exits 1 rather than
write a value nothing decided. `show Features::Propulsion` and `feature Features::Propulsion`
list the build variable among the consumers of `motorKV`.
