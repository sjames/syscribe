# build-config — generate build-system artifacts from a Configuration

## SYNOPSIS
    syscribe -m <root> build-config --config <id> --format <fmt> [--prefix <p>] [--no-validate]
    syscribe -m <root> build-config --all-configs [--format json] [--prefix <p>] [--no-validate]

## DESCRIPTION
Resolves a Configuration's feature selections and parameter bindings into a set of
named build variables and emits them in the requested format. The selections are the
Configuration's effective selection (spec §9.8, ADR-SYS-CFGVAL-002): a feature it does not
name but the feature tree implies — an ancestor of a selected feature, a mandatory member
of a selected parent, a mandatory top-level feature — is selected and emits `whenSelected`. By default the
configuration is validated before output; use --no-validate to skip.

The validation judges the named Configuration only: an error of the feature model itself, of the
Configuration, or of a Configuration it consolidates through `subConfigurations:` stops the build
(exit 1, the errors on stderr, nothing on stdout). An error of any other Configuration does not.
With --all-configs an error of the feature model itself stops the command before any output; an
error of one Configuration (a validity error, or one that stops its variables resolving, such as
`E050`) is written to that Configuration's `"error"` entry, the whole array is still emitted, and
the command exits 1.

Variable resolution order (last writer wins):
  1. buildExports: on selected FeatureDefs (whenSelected / whenDeselected)
  2. parameterBindings: → buildVar: on FeatureDef parameters
  3. buildOverrides: on the Configuration

Output variables are emitted in alphabetical order for reproducible diffs.

## OPTIONS
    --config <id>      Named Configuration to project (id or qualified name).
    --format <fmt>     Output format: cmake | c-header | makefile | env | json | kconfig
                       Default: json. Any other value is a usage error (exit 1); with
                       --all-configs only json is valid (the output is always a JSON array).
    --prefix <str>     Prepend <str> to every emitted variable name.
    --no-validate      Skip the validation before generating output.
    --all-configs      Generate output for every Configuration (JSON array, for CI matrix).

An unknown option is a usage error (exit 1, message on stderr, nothing on stdout).

## FORMATS
    cmake      set(VAR value) — include() in CMakeLists.txt
    c-header   #define VAR value — include in C/C++ source
    makefile   VAR := value — include in Makefile
    env        export VAR=value — source in shell
    json       {"config":…, "vars":{…}} — any build system
    kconfig    CONFIG_VAR=y/n/value — Zephyr/Linux Kconfig

## EXAMPLES
    syscribe -m model/ build-config --config CONF-UAV-DELIVERY-001 --format cmake
    syscribe -m model/ build-config --config CONF-UAV-DELIVERY-001 --format c-header --prefix UAV_
    syscribe -m model/ build-config --all-configs --format json

## SEE ALSO
    configure, feature-check, validate --config, export

## DIAGNOSTICS
    E050   Two selected features export the same variable name with conflicting values.
           Resolve by adding a buildOverrides: entry on the Configuration.
    W050   A selected feature contributes no build variable. Catalogued but not
           currently emitted: no command surfaces it, so --deny W050 has no effect.
