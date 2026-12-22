# Knockout screens

A model states many design values: a battery capacity, a trip limit, a scan period. A value
reference (`{{Battery.capacityWh}}`, see [Value references](value-references.md)) keeps the text in
step with the value, but it says nothing about whether anything **checks** the value. A requirement
can cite a number that no constraint, budget, parameter constraint or scenario ever reads; change the
number and the model still validates, every scenario still passes.

`syscribe knockout` finds those values the way a gene-essentiality screen finds genes: change one at
a time and see what notices (GH #585, `ADR-SYS-KNOCKOUT-001`). Everything happens in memory; the
model files are never written.

## Running a screen

```bash
syscribe -m model/ knockout                              # the base model, every non-draft value
syscribe -m model/ knockout --config CONF-US             # one product
syscribe -m model/ knockout --all-configs                # every product: subject × Configuration matrix
syscribe -m model/ knockout Battery.capacityWh --slack   # one value, with the exact flip point
syscribe -m model/ knockout Features::Grid.clearingMs --config CONF-US
```

A subject is `<Elem>.<attr>` (any attribute a value reference can name) or `<Feature>.<param>` (a
feature parameter; its binding under `--config`, otherwise its fixed value or default). `--under
<package>` restricts a whole-model screen.

## The probe ladder

Each numeric value is probed on a fixed ladder computed in decimal on the written text, so the result
is the same every run and `0.1 × 3` never becomes `0.30000000000000004`:

| Ring | Probes |
|---|---|
| near | ×1.1 and ×0.9, rounded to one more decimal than written (an integer stays an integer and moves by at least 1; 0 moves by one unit of its last digit) |
| far | ×2 and ×0.5, and the bounds of a declared `range:` (only the given end of a one-sided range such as `[0, *)`) |
| knockout | 0 and −v (no sign flip for a non-negative range or an affine temperature such as °C, whose factors apply in kelvin) |

A boolean is negated and an enumeration takes every other literal (near ring). Probes stay inside a
declared range and keep their unit. `--rings near` or `--rings far` stops early.

## What notices

| Detector | Noticed when |
|---|---|
| constraint | a `constraints check` result moves between pass and fail/error |
| budget | a budget roll-up row goes over or under its limit, or a `budgetChecks:` outcome changes |
| parameterConstraint | a `parameterConstraints:` entry of the Configuration changes state |
| scenario | an executable scenario of an active TestCase whose subject reads the value fails (scenarios that fail before any probe are excluded and listed) |
| finding (`--findings`) | the validation findings change, except codes that react to any edit (W090, W091, W095, W096, W324, W520, E520, E331, W333) |

Recorded alongside, never counted: the Requirements and TestCases that cite the value, the build
variables it changes (`buildVar:`), and **unwired copies** — a numeric literal equal to the value in a
machine or action, a scenario step, or a constraint the holder links to. An unwired copy in a machine
is the classic bug: the machine says `after: "600 s"` while the product binds a 300 s scan period.

**Which scenarios read a value.** A machine reads a feature parameter through a placeholder
(`{{Features::Mppt.scanPeriodS}}`, which needs `--config`) and a design value through a value
reference (`after: "{{Tracker.scanPeriodS}}"`, which also runs on the base model; see
[value references](value-references.md#in-executable-machines-and-scenario-steps)). A scenario step can
read a design value as well (`When {{Tracker.scanPeriodS}} elapses`), and, under `--config`, a feature
parameter (`When {{Features::Mppt.scanPeriodS}} s elapses`, GH #609, `REQ-TRS-PHOLD-004`). The screen
re-runs a subject's scenarios when a probe changes the lowered machine or the substituted steps of its
TestCases (`REQ-TRS-KNOCKOUT-011`); a machine that writes the number instead is not re-run and stays an
unwired copy.

**A step that reads the same value as the machine cannot kill it.** When the machine waits
`{{Features::Mppt.scanPeriodS}} s` and the step waits `{{Features::Mppt.scanPeriodS}} s` too, a probe
moves both: the scenario passes for any period. Reading the value in a step is right against a machine
that hard-codes it (the step then catches the machine), but to check a machine that reads the value
you still need a scenario that states the expected value independently, such as `When 599 s elapses
/ Then MpptTracker is in state Tracking`.

## Values that differ between products

A value that follows a feature selection is written as same-name `features:` entries gated by
`appliesWhen:` (an *alternative group*), and a value that is a product parameter is bound to it with
`value: "{{Features::F.p}}"` ([variability](variability.md#a-value-that-differs-between-products-gh-601),
GH #601, `REQ-TRS-VARVAL-007`). The screen handles both:

- **By position.** A design value is addressed by the position of its `features:` entry, not by its
  name, so the in-memory probe, the projected view and the edited file `--findings` re-validates all
  change the same entry.
- **Each alternative on the base model.** Without `--config` every entry of an alternative group is its
  own subject, keyed `Elem.attr[when <condition>]` (`[ungated]` for an ungated member). It is screened
  in its holder reduced to that alternative, so a constraint, a machine or a step reading
  `{{Elem.attr}}` reads this alternative's value. On the unreduced base model such a reference is
  variant-dependent, so its scenarios are listed as failing before any probe, with the reason.
- **The projected entry under `--config`.** The subject is `Elem.attr`, holding the product's value.
- **A bound value is its parameter's.** It is `not-screened` with `bound to <Feature>.<param>`; probe
  the parameter (`knockout Features::Inv.limitV --config CONF-US`), and the checks read the
  substituted value.

```bash
syscribe -m model/ knockout Inverter.maxV                                  # one subject per alternative
syscribe -m model/ knockout 'Inverter.maxV[when Features::Grid::US]'       # one alternative
syscribe -m model/ knockout Inverter.maxV --config CONF-US                 # the US product's entry
```

`refs Inverter.maxV` shows one knockout grade per alternative.

## Grades and score

| Grade | Meaning |
|---|---|
| killed | a near probe (±10 %) was noticed: the value is checked tightly |
| loose | only a far or knockout probe was noticed: checked, with slack |
| exported | nothing noticed, but the value reaches the build |
| mentioned-only | nothing noticed or exports it; a Requirement or TestCase cites it |
| unnoticed | nothing in the model reads it |
| not-screened | not a number, boolean or enumeration literal; inactive in the lens; or past a cap |

The score is (killed + loose) ÷ (counted − not-screened), over the values cited as `{{X.y}}` and the
feature parameters; other values are reported but not counted. `[references] knockout_ring = "near"`
in `.syscribe.toml` stops counting `loose`. `--min-score <pct>` exits 2 below it.

The bracket `[last survived, first killed]` on each side shows how much room a check leaves; `--slack`
bisects it to the written precision (at most 20 runs a side).

## Recording and W333

`knockout --record` keeps each grade in `<model>/.syscribe/knockout.json`, with a hash over every
element it rests on (the holder, the elements whose checks noticed it, the machines and TestCases that
read it). An edit to any of them makes the entry stale.

With `[references] knockout = true`, `validate` raises `W333` for a value cited by a non-draft
Requirement or TestCase, or a parameter bound by a non-draft Configuration, that is `unnoticed` or
`mentioned-only`. `validate` runs the constraint, budget and parameter-constraint detectors itself and
takes scenario kills from fresh records, so in CI:

```bash
syscribe -m model/ knockout --all-configs --record
syscribe -m model/ validate --deny W333
```

`refs <Elem>.<attr>`, `trace <REQ>` and `requirement-coverage` show the grades of the values a
requirement and its tests cite. A grade never changes a verdict.

## MCP

The read-only `knockout` tool returns the same JSON as `knockout --json`, capped at `max_subjects`
(default 200) and `timeout_s` (default 60); recording stays a CLI action.

## Worked example

`examples/knockout/` is a small grid-tied inverter with one value of each grade: a heatsink limit a
constraint checks tightly (killed), a battery capacity far above its minimum (loose), an over-voltage
limit a protection machine reads (killed by a scenario), a reconnection delay a parameter constraint
bounds (killed), a power rating exported to the build, a nominal frequency only a requirement
mentions, an island-clearing time nothing reads, and a scan period the MPPT machine hard-codes as
`600 s` (unnoticed, with the machine listed as an unwired copy).
