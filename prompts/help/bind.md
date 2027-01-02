# bind — write one binding or selection into a Configuration, checked first

## SYNOPSIS
    syscribe -m <root> bind <Configuration> <feature | feature.parameter> <value> [--override] [--dry-run] [--json]

## DESCRIPTION
Writes a `parameterBindings:` value (`Features::Propulsion.motorKV 1000`) or a `features:` selection
(`Features::Telemetry true`) into a Configuration, at the stage that Configuration is bound. The target is a feature
or `<feature>.<parameter>`, by qualified name or `FEAT-*` id; a name the model does not have is refused with a
suggestion. A selection takes `true` or `false`; a binding takes a number or text.

The change is **previewed first** on a candidate copy of the model by the guarded-write engine. The model's own
checks decide whether it is acceptable — the parameter's `range` and `enumValues`, the cross-parameter `parameterConstraints:` (`E221`; one still undetermined because parameters are open is allowed), its unit, the stage window it may
be bound in, and the narrowing a `derivedFrom:` chain allows — so the result is exactly what `validate` would say.
The report carries the value it replaces and where that came from, the unified diff, and the errors and warnings the
change would add or resolve. A new error refuses the write — nothing is written and the command exits 1 — with
the one exception below. Otherwise the file is updated in place (an existing entry keeps its spelling) unless
`--dry-run` is given.

**Errors that do not refuse a write** (GH #641, `ADR-SYS-CFGVAL-001` decision 7). The configuration-validity errors
— `E216` mandatory feature deselected, `E217` alternative group, `E218` or-group cardinality, `E219` `requires:`,
`E220` `excludes:`, `E244` feature selected under a deselected parent — are listed as new errors but never refuse:
a selection is often changed in several steps (select `AutoClose`, then the `SafetyEdge` it requires; switch an
alternative by turning one member off and the other on), and the intermediate state is invalid. The file is
written, the command exits 0, and the report ends with a note naming the codes and saying that the Configuration is
invalid until the next change; `validate` fails until then. Every other new error refuses the write. Use
`--dry-run` to see the errors first, and `configure <Configuration>` to see which features a selection forces.

**Overrides** (GH #626, `ADR-SYS-CFGVAL-003`). In a Configuration with `derivedFrom:`, a value that differs from the
one the nearest ancestor naming the key gave it is an *override*. An override must be declared in the
Configuration's `overrides:` list, or `validate` raises `W234`. With `--override` the key is added to `overrides:` in
the same write, so the result is clean; without it the write still goes ahead and the report lists the new `W234`
and names the flag. `--override` on a value that overrides nothing (no ancestor sets the key, or it already has this
value) writes nothing and exits 1. A decision of a staged ancestor (`bindingStage:`) stays closed: changing it is
`E754` with or without `--override`, and is refused.

The report (`--json`, schema `bind`) carries the previous value, the diff, the errors and warnings added or
resolved, `validityErrors` — the configuration-validity codes among the new errors, which did not refuse the write
(`written: true` with a non-empty list means the Configuration is now invalid) — and `override` — `{from, was, declared, closed}` when the value overrides an inherited one (`closed`: the
ancestor is staged, so the change is `E754` and refused), else `null`. The MCP tool `bind` returns the standard
guarded-write result (`written`, `validationDelta`, `diff`, `reason`) with the same `target`, `previous`, `stage` and
`override`, takes `override: true` for `--override`, and previews unless `dry_run` is false. Use `timeline` to see
what each stage of a `derivedFrom:` chain decided.

## OPTIONS
    --override  the value overrides an inherited decision on purpose: add the key to overrides: in the same write
    --dry-run   preview only; nothing is written (the global flag)
    --json      machine-readable report
Exit 0 on success (also when the write added only configuration-validity errors, see above), 1 when refused or the
target is unknown, 2 on a usage error.

## EXAMPLES
    # against the bundled staged-configuration model
    syscribe -m examples/staged-configuration/model/ bind CONF-UAV-DEPLOY-001 Features::Propulsion.motorKV 1100 --dry-run
    syscribe -m examples/staged-configuration/model/ bind CONF-UAV-DEPLOY-001 FEAT-UAV-TELEM true --dry-run --json
    # a child that changes its base's binding on purpose, declared in the same write
    syscribe -m <root> bind CONF-CHILD-001 Features::Wdt.timeoutMs 250 --override
    # a selection in two steps: the first is written with E219 listed, the second resolves it
    syscribe -m <root> bind CONF-BASIC-001 Features::AutoClose true
    syscribe -m <root> bind CONF-BASIC-001 Features::SafetyEdge true

## SEE ALSO
    timeline, residual, params, configure, set, validate
