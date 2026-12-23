#!/usr/bin/env python3
"""Reference Android aconfig generator for Syscribe (GH #592, REQ-TRS-GENVAR-009, ADR-SYS-GEN-002).

Standard-library Python 3 only: no install step.

Reads one ``syscribe generate --config <C>`` request from stdin and writes one
``{"files": [...], "diagnostics": [...]}`` response to stdout. It reads the
request's ``variability`` and ``options`` objects only -- never ``elements``
or ``effectiveParameters`` -- which shows that the resolved contract is enough
to write a platform configuration file. Syscribe writes the files, not this
script.

Usage (in ``.syscribe.toml``)::

    [plugins.aconfig]
    kind = "generator"
    command = "python3"
    args = ["../aconfig_gen.py"]

    [plugins.aconfig.options]
    package = "com.example.uav.flags"   # required: an aconfig package (dotted, lower case)
    container = "system"                # optional, default "system"
    namespace = "uav_flight"            # required

Output:

    flags.aconfig           the flag declarations (aconfig.proto ``flag_declarations``)
    flag_values.textproto   the flag values      (aconfig.proto ``flag_values``)

Mapping:

    a feature that is a real choice (not abstract, not mandatory) and whose
    binding window goes beyond the first stage          -> one flag
    a Boolean parameter whose window goes beyond it     -> one flag
    name        the stable id in lower case, ``-`` as ``_`` (``FEAT-UAV-TELEM``
                -> ``feat_uav_telem``), then ``_`` and the parameter name in
                snake case (``strictMode`` -> ``strict_mode``)
    state       ENABLED for a selected feature or a true parameter, else DISABLED
                (an undecided feature is DISABLED: off until the system decides)
    permission  READ_WRITE for an open item, READ_ONLY for a closed one
    description the feature's name (and the parameter's)
    bug         the feature's first extRef, else ``<none>``

aconfig cannot express a non-Boolean parameter, a ``requires:``/``excludes:``
between flags or a parameter constraint. Each one that involves an emitted flag
is named in ``diagnostics``: nothing is dropped silently. When the rule is one of
the request's runtime guards (``variability.guards[]``, ADR-SYS-GEN-003) the
diagnostic names the guard id and the stages it must be checked at, so the
check can be written against ``params check``; a guard this script did not
already name is listed on its own.

Fails (non-zero exit) when the request has no ``variability`` (no ``--config``),
when ``options`` lacks ``package`` or ``namespace``, when a name breaks the
aconfig grammar, or when two items give the same flag name.
"""

import json
import re
import sys

NAME = re.compile(r"^[a-z][a-z0-9_]*$")


def fail(msg):
    sys.stderr.write("aconfig: " + msg + "\n")
    sys.exit(1)


def valid_name(s):
    """aconfig's identifier grammar: [a-z][a-z0-9_]*, no consecutive underscores."""
    return bool(NAME.match(s)) and "__" not in s


def valid_package(s):
    """A package is at least two dot-separated identifiers."""
    return "." in s and all(valid_name(p) for p in s.split("."))


def snake(s):
    s = re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", s)
    s = re.sub(r"[^A-Za-z0-9]+", "_", s)
    return re.sub(r"_+", "_", s).strip("_").lower()


def quote(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'


def main():
    try:
        req = json.load(sys.stdin)
    except ValueError as e:
        fail("the request is not JSON: %s" % e)
    var = req.get("variability")
    if not var:
        fail("no variability in the request: run `syscribe generate <alias> --config <Configuration>`")
    opts = req.get("options") or {}
    package, namespace = opts.get("package"), opts.get("namespace")
    container = opts.get("container", "system")
    if not package or not namespace:
        fail("[plugins.<alias>.options] needs `package` and `namespace`")
    if not valid_package(package):
        fail("options.package %r is not an aconfig package (dot-separated [a-z][a-z0-9_]* identifiers)" % package)
    if not (valid_name(container) or valid_package(container)):
        fail("options.container %r is not an aconfig container" % container)

    order = {s["name"]: i for i, s in enumerate(var["stages"])}
    first = var["stages"][0]["name"] if var["stages"] else "compile"

    def late(window):
        return window is not None and order.get(window["latest"], 0) > order.get(first, 0)

    features = {f["qualifiedName"]: f for f in var["features"]}
    flags = []  # (name, description, bug, enabled, open, source qname)
    emitted = set()  # qualified names (features) and "<qname>.<param>" keys behind a flag
    diagnostics = []

    def flag_base(f):
        return (f["id"] or f["qualifiedName"]).lower().replace("-", "_").replace("::", "_")

    def bug_of(f):
        return f["extRef"][0] if f["extRef"] else "<none>"

    for f in var["features"]:
        if f["isAbstract"] or f["mandatory"] or not late(f["window"]):
            continue
        flags.append((flag_base(f), f["name"], bug_of(f), f["state"] == "selected", f["open"], f["qualifiedName"]))
        emitted.add(f["qualifiedName"])
    for p in var["parameters"]:
        if not late(p["window"]):
            continue
        key = "%s.%s" % (p["featureQualifiedName"], p["name"])
        f = features.get(p["featureQualifiedName"])
        if p["type"].rsplit("::", 1)[-1] != "Boolean" or p["isArray"]:
            diagnostics.append("%s (%s) is not Boolean: aconfig flags are Boolean, so it has no flag" % (key, p["type"] or "untyped"))
            continue
        name = flag_base(f) + "_" + snake(p["name"])
        flags.append((name, "%s: %s" % (f["name"], p["name"]), bug_of(f), p["value"] is True, p["open"], p["featureQualifiedName"]))
        emitted.add(key)

    seen = {}
    for fl in flags:
        if not valid_name(fl[0]):
            fail("flag name %r breaks the aconfig grammar [a-z][a-z0-9_]* (no '__')" % fl[0])
        if fl[0] in seen:
            fail("two items give the flag name %r: %s and %s" % (fl[0], seen[fl[0]], fl[1]))
        seen[fl[0]] = fl[1]
    flags.sort(key=lambda fl: fl[0])

    guards = {g["id"]: g for g in var.get("guards") or []}
    named = set()
    ids = {f["qualifiedName"]: f["id"] or f["qualifiedName"] for f in var["features"]}

    def guard_note(gid):
        g = guards.get(gid)
        if g is None:
            return ""
        named.add(gid)
        return " (guard %s, %s, check at %s)" % (gid, g["status"], ", ".join(g["checkAt"]) or "no later stage")

    for f in var["features"]:
        for kind in ("requires", "excludes"):
            for other in f[kind]:
                if f["qualifiedName"] in emitted or other in emitted:
                    gid = "rule:%s:%s:%s" % (kind, ids[f["qualifiedName"]], ids.get(other, other))
                    diagnostics.append("%s %s %s: aconfig cannot express it; a runtime change can break it%s" % (f["qualifiedName"], kind, other, guard_note(gid)))

    def involves(text):
        return any(re.search(r"(?<![\w:.])" + re.escape(k) + r"(?![\w.])", text or "") for k in emitted)

    for c in var["constraints"]:
        if involves(c["expression"]) or involves(c["appliesWhen"]):
            when = " when %s" % c["appliesWhen"] if c["appliesWhen"] else ""
            diagnostics.append("constraint %s (%s%s, %s) involves a flag: aconfig cannot express it%s" % (c["id"], c["expression"], when, c["state"], guard_note(c["id"])))

    for gid, g in guards.items():
        if gid not in named:
            diagnostics.append("guard %s (%s, %s): aconfig cannot express it; check it at %s" % (gid, g["kind"], g["status"], ", ".join(g["checkAt"]) or "no later stage"))

    chain = [var["configuration"]] + var["derivedFrom"]
    used = sorted({fl[5] for fl in flags})
    head = "# GENERATED by syscribe generate %s from %s — do not edit\n# configuration: %s (derived from: %s), stage: %s\n# contract: %s\n" % (
        req["alias"],
        ", ".join(chain),
        var["configuration"],
        ", ".join(var["derivedFrom"]) or "nothing",
        var["stage"] or "none",
        var["contractHash"],
    )

    decl = [head, "package: %s\n" % quote(package), "container: %s\n" % quote(container)]
    for name, desc, bug, _on, _open, _src in flags:
        decl.append("\nflag {\n    name: %s\n    namespace: %s\n    description: %s\n    bug: %s\n}\n" % (quote(name), quote(namespace), quote(desc), quote(bug)))

    values = [head]
    for name, _desc, _bug, on, is_open, _src in flags:
        values.append(
            "\nflag_value {\n    package: %s\n    name: %s\n    state: %s\n    permission: %s\n}\n"
            % (quote(package), quote(name), "ENABLED" if on else "DISABLED", "READ_WRITE" if is_open else "READ_ONLY")
        )

    sources = chain + used
    json.dump(
        {
            "files": [
                {"path": "flags.aconfig", "content": "".join(decl), "sources": sources},
                {"path": "flag_values.textproto", "content": "".join(values), "sources": sources},
            ],
            "diagnostics": diagnostics,
        },
        sys.stdout,
        indent=1,
        sort_keys=True,
    )
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
