# feature — one feature's card

## SYNOPSIS
    syscribe -m <root> feature <qname|name|FEAT-id> [--json]

## DESCRIPTION
Shows a single FeatureDef's card (a PLE feature, not a SysML `features:` usage entry):
its doc, groupKind, requires/excludes,
parameters (with binding times), the Configurations that select it, and every
element it gates (whose appliesWhen names it). Inline usage entries (`features:`) and
connection entries gated by it, or by a PLE feature beneath it, are listed under Gates as `Elem.entry (inline entry)` (`--json`: a
gate with `"type": "features entry"` and `"entry": <path>`; GH #601). Consumers include
the elements whose `features:` usage entry or Attribute value is bound to a parameter
(`value: "{{Features::F.p}}"`), listed per entry (`rateHz: Design::Drone.telemRate`, GH #612);
an element that reads the parameter in text is listed by its qualified name. `--json` keeps
`parameterConsumers` (elements) and adds `parameterConsumerEntries` (per entry) when they differ. The argument may be the qualified name, the bare name or the stable `FEAT-*` id.
A `## Realisations` section lists the realisations that consume the feature's selection
`(selection)` or a parameter, each with its stage (`motorKV: Design::Esc [compile], buildVar MOTOR_KV
[compile, derived]`; GH #616, ADR-SYS-BT-003); `--json` adds `realisations` (`""` keys the
selection) when there is one.
A feature that is not active (ADR-SYS-FEATLIFE-001) shows `- status:` and
`- replacedBy: … (end of the chain: …)`, and `## Selected in` groups the Configurations by their
status (`- approved: CONF-…`), so the products to migrate stand out; `--json` adds `lifecycle`
(`{status, replacedBy, replacement, selectedBy}`).
Errors (exit 1) on a non-FeatureDef arg.

## EXAMPLES
    syscribe -m model/ feature Features::Payload::Delivery

## SEE ALSO
    features, list --feature, why-active
