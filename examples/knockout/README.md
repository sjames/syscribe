# Knockout screens — worked example

A small grid-tied inverter for `syscribe knockout` (GH #585, `ADR-SYS-KNOCKOUT-001`). Each value
gets a different grade:

| Value | Grade under `CONF-KO-US` | Why |
|---|---|---|
| `Heatsink.maxTempC` | killed | `REQ-KO-002`'s constraint `maxTempC <= junctionLimitC` breaks at +10 % |
| `Battery.capacityWh` | loose | 133.56 Wh against a 50 Wh minimum: only the knockout probe (0) breaks it |
| `Features::Grid.overVoltagePu` | killed | `GridMonitor` reads it; `TC-KO-001`'s scenarios fail at ±10 % |
| `Features::Grid.reconnectDelayS` | killed | `PC-KO-RECONNECT` (`>= 300`) breaks at −10 % |
| `Features::Grid.maxPowerW` | exported | nothing checks it, but it is the build variable `MAX_POWER_W` |
| `Features::Grid.nominalFrequencyHz` | mentioned-only | only `REQ-KO-003` cites it |
| `Features::Grid.islandClearS` | unnoticed | nothing reads it |
| `Features::Mppt.scanPeriodS` | unnoticed | `MpptTracker` hard-codes `600 s` instead of reading it: an unwired copy |

```bash
syscribe -m examples/knockout/model knockout --config CONF-KO-US
syscribe -m examples/knockout/model knockout --all-configs
syscribe -m examples/knockout/model knockout Heatsink.maxTempC --slack --config CONF-KO-US   # without --config, TC-KO-001 is listed under "Scenarios failing before any probe" (W933: it reads a feature parameter)
syscribe -m examples/knockout/model validate          # W333, since .syscribe.toml sets [references] knockout = true
```

`validate` computes the constraint, budget and parameter-constraint checks itself, so before a
recorded screen it also warns about `overVoltagePu`, which only a scenario checks. Run
`knockout --all-configs --record` (on a copy: it writes `model/.syscribe/knockout.json`) and that
warning goes away; the remaining `W333`s are the values nothing checks.
