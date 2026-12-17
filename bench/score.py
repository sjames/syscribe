#!/usr/bin/env python3
"""Score a generated Syscribe model against a reference (REQ-TRS-BENCH-003, ADR-SYS-BENCH-001).

    score.py <generated-dir> <reference-dir> [--json] [--syscribe <path>]

Reads both models only through `syscribe export` and `syscribe validate --json`. Reports
validity (errors, warnings, codes) and precision / recall / F1 over typed claims, per claim
class and micro-averaged. `validF1` is the micro F1 when the generated model has no error,
otherwise 0. Standard library only.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys

CLASSES = ("element", "feature", "relation", "connection", "value")

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import align  # noqa: E402

# Fields whose value is a reference (or list of references) to another element.
RELATION_FIELDS = (
    "supertype", "typedBy", "subsets", "redefines", "satisfies", "verifies",
    "derivedFrom", "refines", "allocatedTo", "allocatedFrom",
)  # allocatedFrom is scored as the equivalent allocatedTo

# Types that never carry a claim of their own: where an element is placed is style.
CONTAINER_TYPES = {"Package", "Namespace", "LibraryPackage"}

# Usage types that become a feature of an owning (non-package) element.
USAGE_TYPES = {
    "Part", "Port", "Attribute", "Item", "Action", "State", "Connection", "Interface",
    "Requirement", "Constraint", "Calculation", "Flow", "Reference", "Occurrence",
    "Allocation", "UseCase", "View", "Viewpoint", "Enumeration",
}


def norm(s):
    """Lower case, letters and digits only."""
    return re.sub(r"[^a-z0-9]", "", str(s).lower())


def leaf(ref):
    """The last `::` (or `.`) segment of a reference, normalised."""
    s = str(ref).strip()
    s = s.split("::")[-1]
    return norm(s)


def scalar_type(v):
    """The ScalarValues type a literal value implies, or None for anything else."""
    if isinstance(v, bool):
        return "Boolean"
    if isinstance(v, int):
        return "Integer"
    if isinstance(v, float):
        return "Real"
    if isinstance(v, str):
        return "String"
    return None


def value_key(v):
    """A value for comparison: a number by its numeric value (90 == 90.0), else normalised."""
    if isinstance(v, bool):
        return str(v).lower()
    try:
        f = float(str(v).replace("_", ""))
        return repr(int(f)) if f.is_integer() else repr(f)
    except ValueError:
        return norm(v)


def endpoint(ref, owner=""):
    """A connection end `a::b.c` → `a.b.c`, each segment normalised.

    An end qualified by its owner's own qualified name (`::Pkg::Owner::a::b`, as SysML v2
    ingestion writes it) is made relative to the owner first, so it reads `a.b` like a
    hand-written end.
    """
    s = str(ref).strip().lstrip(":")
    owner = owner.lstrip(":")
    for sep in ("::", "."):
        if owner and s.startswith(owner + sep):
            s = s[len(owner) + len(sep):]
            break
    parts = re.split(r"::|\.", s)
    return ".".join(norm(p) for p in parts if p)


# Usage types a `connections:`/`flowConnections:` entry can also stand for.
CONNECTION_USAGES = {"Connection", "Interface", "Flow"}


def connection_names(e):
    """Normalised names of an element's named `connections:`/`flowConnections:` entries."""
    fm = e.get("frontmatter") or {}
    return {norm(c["name"]) for c in as_list(fm.get("connections")) + as_list(fm.get("flowConnections"))
            if isinstance(c, dict) and c.get("name")}


def as_list(v):
    if v is None:
        return []
    if isinstance(v, list):
        return v
    return [v]


def find_syscribe(explicit):
    if explicit:
        return explicit
    env = os.environ.get("SYSCRIBE")
    if env:
        return env
    here = os.path.dirname(os.path.abspath(__file__))
    # The more recently built of the workspace's release and debug binaries.
    built = [os.path.normpath(os.path.join(here, c))
             for c in ("../target/release/syscribe", "../target/debug/syscribe")]
    built = [p for p in built if os.access(p, os.X_OK)]
    if built:
        return max(built, key=os.path.getmtime)
    found = shutil.which("syscribe")
    if found:
        return found
    sys.exit("score.py: no syscribe binary (pass --syscribe, set SYSCRIBE, or build the workspace)")


def run_json(syscribe, root, args):
    """Run syscribe on a model root; return parsed JSON or None."""
    if not os.path.isdir(root):
        return None
    try:
        p = subprocess.run(
            [syscribe, "-m", root] + args,
            capture_output=True, text=True, timeout=300,
        )
    except (OSError, subprocess.TimeoutExpired):
        return None
    try:
        return json.loads(p.stdout)
    except ValueError:
        return None


def load(syscribe, root):
    """Return (elements, findings) — elements None when the model cannot be loaded."""
    exp = run_json(syscribe, root, ["export"])
    elements = exp.get("elements") if isinstance(exp, dict) else None
    if not elements:
        elements = None
    findings = run_json(syscribe, root, ["validate", "--json"])
    if not isinstance(findings, list):
        findings = None
    return elements, findings


def element_key(e):
    fm = e.get("frontmatter") or {}
    if fm.get("id"):
        return norm(fm["id"])
    name = e.get("qname", "").split("::")[-1] or e.get("name") or fm.get("name") or ""
    return norm(name)


def extract(elements):
    """Typed claims of one model, as a dict class → set of tuples."""
    claims = {c: set() for c in CLASSES}
    if not elements:
        return claims
    by_qname = {e.get("qname", ""): e for e in elements}
    # A reference may name an element by id, by qname or by name; map each to the element's key.
    ref_key = {}
    for e in elements:
        if e.get("type") in CONTAINER_TYPES:
            continue
        k = element_key(e)
        fm = e.get("frontmatter") or {}
        for alias in (fm.get("id"), e.get("qname"), e.get("name"), fm.get("name")):
            if alias:
                ref_key.setdefault(leaf(alias), k)

    def target(ref):
        lf = leaf(ref)
        return ref_key.get(lf, lf)

    for e in elements:
        etype = e.get("type")
        if etype in CONTAINER_TYPES:
            continue
        fm = e.get("frontmatter") or {}
        key = element_key(e)
        # The allocation forms are equivalent (spec §12.9): an Allocation element with one
        # source and one target scores as `<source> allocatedTo <target>`, nothing more.
        if etype == "Allocation":
            srcs, tgts = as_list(fm.get("allocatedFrom")), as_list(fm.get("allocatedTo"))
            if len(srcs) == 1 and len(tgts) == 1:
                claims["relation"].add((target(srcs[0]), "allocatedTo", target(tgts[0])))
                continue
        # A usage owned by a non-package element is a feature of that owner, exactly as if it
        # were written as a `features:` entry there: no element claim of its own, and its
        # relations keyed `<owner>.<name>`.
        subject = key
        qn = e.get("qname", "")
        owner = by_qname.get(qn.rsplit("::", 1)[0]) if "::" in qn else None
        if (etype in USAGE_TYPES and not fm.get("id") and owner is not None
                and owner.get("type") not in CONTAINER_TYPES):
            # A named connection usage that is also its owner's `connections:` entry is one
            # connection, scored as the connection claim alone.
            if etype in CONNECTION_USAGES and norm(e.get("name") or key) in connection_names(owner):
                continue
            claims["feature"].add((element_key(owner), key))
            subject = element_key(owner) + "." + key
            # An owned attribute with a value scores like a `features:` entry with one.
            val = fm.get("value", fm.get("default"))
            if val is not None and not isinstance(val, (dict, list)):
                claims["value"].add((element_key(owner), key, value_key(val),
                                     leaf(fm.get("unit", ""))))
        else:
            claims["element"].add((etype, key))

        for field in RELATION_FIELDS:
            for ref in as_list(fm.get(field)):
                if not isinstance(ref, (str, int, float)):
                    continue
                if field == "allocatedFrom":
                    # Legacy form on the target: `T allocatedFrom S` is `S allocatedTo T`.
                    claims["relation"].add((target(ref), "allocatedTo", subject))
                else:
                    claims["relation"].add((subject, field, target(ref)))

        def add_features(key, feats):
            for f in as_list(feats):
                if not isinstance(f, dict) or not f.get("name"):
                    continue
                fname = norm(f["name"])
                claims["feature"].add((key, fname))
                # `type: Port` + `typedBy: X` and `type: X` are the same typing: score one claim,
                # the explicit typedBy when present, otherwise a type that is not a usage keyword.
                ftype = f.get("type")
                ftyping = f.get("typedBy")
                if not isinstance(ftyping, str) and isinstance(ftype, str) and ftype not in USAGE_TYPES:
                    ftyping = ftype
                val = f.get("value", f.get("default"))
                if not ftyping and ftype is None and val is not None:
                    # A value with no type is typed by the value: 120 Integer, 2.5 Real, true Boolean.
                    ftyping = scalar_type(val)
                if isinstance(ftyping, str) and ftyping:
                    claims["relation"].add((key + "." + fname, "typedBy", target(ftyping)))
                for field in RELATION_FIELDS:
                    if field == "typedBy":
                        continue
                    for ref in as_list(f.get(field)):
                        if isinstance(ref, (str, int, float)):
                            claims["relation"].add((key + "." + fname, field, target(ref)))
                if val is not None and not isinstance(val, (dict, list)):
                    claims["value"].add((key, fname, value_key(val), leaf(f.get("unit", ""))))

                # A nested `features:` list is the inline usage's own features, keyed by its
                # name exactly as if the usage were written as its own file under the owner.
                if f.get("features"):
                    add_features(fname, f["features"])

        add_features(key, fm.get("features"))

        for c in as_list(fm.get("connections")) + as_list(fm.get("flowConnections")):
            if not isinstance(c, dict):
                continue
            if "from" in c and "to" in c:
                claims["connection"].add((endpoint(c["from"], qn), endpoint(c["to"], qn)))
            elif isinstance(c.get("ends"), list):
                ends = [endpoint(x.get("binds", ""), qn) for x in c["ends"]
                        if isinstance(x, dict)]
                if len(ends) == 2:
                    claims["connection"].add((ends[0], ends[1]))
    return claims


def names(elements):
    """Alignable names: (element key -> raw name, feature key -> raw name).

    An element with a stable id is left out: ids are named verbatim in every description, so
    they must match exactly.
    """
    enames, fnames = {}, {}
    for e in elements or []:
        if e.get("type") in CONTAINER_TYPES:
            continue
        fm = e.get("frontmatter") or {}
        raw = e.get("qname", "").split("::")[-1] or e.get("name") or ""
        if not fm.get("id"):
            enames.setdefault(norm(raw), raw)
            if e.get("type") in USAGE_TYPES:
                fnames.setdefault(norm(raw), raw)
        for f in as_list(fm.get("features")):
            if isinstance(f, dict) and f.get("name"):
                fnames.setdefault(norm(f["name"]), str(f["name"]))
    return enames, fnames


def compare(gclaims, rclaims, loaded):
    classes = {}
    gall, rall = set(), set()
    for c in CLASSES:
        if not loaded:
            classes[c] = {"tp": 0, "generated": 0, "reference": len(rclaims[c]),
                          "precision": 0.0, "recall": 0.0, "f1": 0.0}
        else:
            classes[c] = prf(gclaims[c], rclaims[c])
        gall |= {(c,) + t for t in gclaims[c]}
        rall |= {(c,) + t for t in rclaims[c]}
    micro = prf(gall, rall) if loaded else {
        "tp": 0, "generated": 0, "reference": len(rall),
        "precision": 0.0, "recall": 0.0, "f1": 0.0}
    return classes, micro


def prf(gen, ref):
    tp = len(gen & ref)
    p = tp / len(gen) if gen else (1.0 if not ref else 0.0)
    r = tp / len(ref) if ref else (1.0 if not gen else 0.0)
    f = 2 * p * r / (p + r) if p + r else 0.0
    return {"tp": tp, "generated": len(gen), "reference": len(ref),
            "precision": round(p, 4), "recall": round(r, 4), "f1": round(f, 4)}


def score(syscribe, generated, reference, strict=False):
    ref_elements, _ = load(syscribe, reference)
    if ref_elements is None:
        raise SystemExit("score.py: the reference %s cannot be loaded" % reference)
    gen_elements, gen_findings = load(syscribe, generated)
    loaded = gen_elements is not None
    gclaims = extract(gen_elements)
    rclaims = extract(ref_elements)
    strict_classes, strict_micro = compare(gclaims, rclaims, loaded)

    # Aligned scoring: pair the generated names with the reference's (align.py) first.
    pairs = {}
    if strict:
        classes, micro = strict_classes, strict_micro
    else:
        ge, gf = names(gen_elements)
        re_, rf = names(ref_elements)
        emap, fmap = align.pair(ge, re_), align.pair(gf, rf)
        classes, micro = compare(align.rewrite(gclaims, emap, fmap), rclaims, loaded)
        for kind, m, gn, rn in (("element", emap, ge, re_), ("feature", fmap, gf, rf)):
            for g, r in sorted(m.items()):
                if g != r:
                    pairs.setdefault(kind, []).append([gn[g], rn[r]])

    findings = gen_findings or []
    n_err = sum(1 for f in findings if f.get("severity") == "error")
    n_warn = sum(1 for f in findings if f.get("severity") == "warning")
    codes = {}
    for f in findings:
        codes[f.get("code", "?")] = codes.get(f.get("code", "?"), 0) + 1
    valid = loaded and gen_findings is not None and n_err == 0
    return {
        "aligned": not strict,
        "alignment": pairs,
        "strict": {"classes": strict_classes, "micro": strict_micro, "f1": strict_micro["f1"],
                   "validF1": strict_micro["f1"] if valid else 0.0},
        "loaded": loaded,
        "valid": valid,
        "errors": n_err,
        "warnings": n_warn,
        "codes": dict(sorted(codes.items())),
        "classes": classes,
        "micro": micro,
        "f1": micro["f1"],
        "validF1": micro["f1"] if valid else 0.0,
    }


def markdown(rep, generated, reference):
    out = ["# Score: `%s` against `%s`" % (generated, reference), ""]
    out.append("| | Value |")
    out.append("|---|---|")
    out.append("| loaded | %s |" % ("yes" if rep["loaded"] else "no"))
    out.append("| valid | %s |" % ("yes" if rep["valid"] else "no"))
    out.append("| errors | %d |" % rep["errors"])
    out.append("| warnings | %d |" % rep["warnings"])
    out.append("| codes | %s |" % (", ".join("%s×%d" % kv for kv in rep["codes"].items()) or "—"))
    out.append("| **F1** | %.3f |" % rep["f1"])
    out.append("| **validF1** | %.3f |" % rep["validF1"])
    out.append("| strict F1 (no name alignment) | %.3f |" % rep["strict"]["f1"])
    for kind, ps in sorted(rep.get("alignment", {}).items()):
        out.append("| aligned %s names | %s |" % (kind, ", ".join("%s→%s" % tuple(p) for p in ps)))
    out.append("")
    out.append("| Class | Generated | Reference | Matched | Precision | Recall | F1 |")
    out.append("|---|---|---|---|---|---|---|")
    for c in CLASSES + ("micro",):
        s = rep["micro"] if c == "micro" else rep["classes"][c]
        out.append("| %s | %d | %d | %d | %.3f | %.3f | %.3f |" % (
            c, s["generated"], s["reference"], s["tp"], s["precision"], s["recall"], s["f1"]))
    return "\n".join(out) + "\n"


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("generated")
    ap.add_argument("reference")
    ap.add_argument("--json", action="store_true", help="print the report as JSON")
    ap.add_argument("--syscribe", help="path to the syscribe binary")
    ap.add_argument("--strict", action="store_true",
                    help="no name alignment: the headline scores are the strict ones")
    a = ap.parse_args(argv)
    rep = score(find_syscribe(a.syscribe), a.generated, a.reference, strict=a.strict)
    if a.json:
        print(json.dumps(rep, indent=2, sort_keys=True))
    else:
        sys.stdout.write(markdown(rep, a.generated, a.reference))
    return 0


if __name__ == "__main__":
    sys.exit(main())
