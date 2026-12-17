#!/usr/bin/env python3
"""Reference AIDL import plugin for Syscribe (stdio protocol, ADR-SYS-PLUGIN-002).

Standard-library Python 3 only: no install step.

Reads one JSON request from stdin, parses every ``*.aidl`` file under
``packageDir`` and writes one ``{"elements": [...], "diagnostics": [...]}``
envelope to stdout. Logging goes to stderr; stdout carries the envelope only.

Mapping (see docs/model-guide/stdio-plugins.md, "Interface-description plugins"):

    package a.b.c          -> Package a, a::b, a::b::c under the foreign package
    interface I            -> InterfaceDef with operations:
      method               -> operation (parameters with direction/typedBy/
                              multiplicity, returnType unless void)
      oneway               -> isAsync: true (on the interface: every method)
      const                -> feature with isConstant: true and value
    parcelable P { ... }   -> ItemDef with features:
    union U { ... }        -> ItemDef, every field multiplicity 0..1
    enum E { ... }         -> EnumerationDef with values:
    import x.y.Z           -> types named Z resolve to <foreign pkg>::x::y::Z

Every declaration element carries ``implementedBy: <path>.aidl#<Name>``, the
path relative to the model root. The output is deterministic: files are read
in sorted order and declarations are emitted in file order.

Anything the plugin cannot parse or map becomes a diagnostic naming the file
and line; the plugin never fails on its input. A request it cannot read at all
(no packageDir) is the only non-zero exit.
"""

import json
import os
import re
import sys
from pathlib import Path

# --------------------------------------------------------------------------
# Type and annotation tables
# --------------------------------------------------------------------------

PRIMITIVES = {
    "boolean": "ScalarValues::Boolean",
    "byte": "ScalarValues::Integer",
    "int": "ScalarValues::Integer",
    "long": "ScalarValues::Integer",
    "float": "ScalarValues::Real",
    "double": "ScalarValues::Real",
    "char": "ScalarValues::String",
    "String": "ScalarValues::String",
    "CharSequence": "ScalarValues::String",
}

# Android platform types with no equivalent in the model: typedBy is left out.
PLATFORM_TYPES = {
    "IBinder",
    "FileDescriptor",
    "ParcelFileDescriptor",
    "ParcelableHolder",
}

# Annotations with a mapping (nullable) or with meaning only to the AIDL code
# generators (no model equivalent): accepted without a diagnostic.
KNOWN_ANNOTATIONS = {
    "nullable",
    "Backing",
    "utf8InCpp",
    "VintfStability",
    "JavaDerive",
    "JavaOnlyStableParcelable",
    "NdkOnlyStableParcelable",
    "JavaOnlyImmutable",
    "JavaPassthrough",
    "JavaDefault",
    "JavaDelegator",
    "JavaSuppressLint",
    "RustDerive",
    "FixedSize",
    "Descriptor",
    "SuppressWarnings",
    "Hide",
    "UnsupportedAppUsage",
    "SystemApi",
    "EnforcePermission",
    "RequiresNoPermission",
    "PermissionManuallyEnforced",
    "PropagateAllowBlocking",
    "SensitiveData",
    "Deprecated",
}

DECL_KEYWORDS = ("interface", "parcelable", "enum", "union")

# --------------------------------------------------------------------------
# Lexer
# --------------------------------------------------------------------------

TOKEN_RE = re.compile(
    r"""
      (?P<ws>[ \t\r\f\v]+)
    | (?P<nl>\n)
    | (?P<doc>/\*\*(?!/).*?\*/)
    | (?P<block>/\*.*?\*/)
    | (?P<line>//[^\n]*)
    | (?P<str>"(?:\\.|[^"\\\n])*")
    | (?P<chr>'(?:\\.|[^'\\\n])')
    | (?P<num>0[xX][0-9a-fA-F]+[lL]?|\d+\.\d*(?:[eE][+-]?\d+)?[fFdD]?|\.\d+(?:[eE][+-]?\d+)?[fFdD]?|\d+(?:[eE][+-]?\d+)?[lLfFdD]?)
    | (?P<id>[A-Za-z_][A-Za-z0-9_]*)
    | (?P<punct><<|>>|[{}()\[\]<>;,.=@+\-*/%&|^~!?:])
    """,
    re.VERBOSE | re.DOTALL,
)


class Tok:
    __slots__ = ("kind", "text", "line", "doc")

    def __init__(self, kind, text, line, doc=None):
        self.kind = kind
        self.text = text
        self.line = line
        self.doc = doc  # the /** */ comment immediately before this token

    def __repr__(self):
        return f"Tok({self.kind},{self.text!r},{self.line})"


def clean_doc(raw):
    """The text of a /** ... */ comment, leading '*'s removed."""
    body = raw[3:-2]
    lines = []
    for line in body.split("\n"):
        line = line.strip()
        if line.startswith("*"):
            line = line[1:].strip()
        lines.append(line)
    while lines and not lines[0]:
        lines.pop(0)
    while lines and not lines[-1]:
        lines.pop()
    return " ".join(l for l in lines if l) or None


def tokenize(text, diag):
    toks = []
    line = 1
    pending_doc = None
    pos = 0
    while pos < len(text):
        m = TOKEN_RE.match(text, pos)
        if not m:
            diag(line, f"unexpected character {text[pos]!r}, skipped")
            pos += 1
            continue
        kind = m.lastgroup
        val = m.group(kind)
        if kind == "nl":
            line += 1
        elif kind == "doc":
            pending_doc = clean_doc(val)
        elif kind in ("ws", "block", "line"):
            pass
        else:
            toks.append(Tok(kind, val, line, pending_doc))
            pending_doc = None
        line += val.count("\n") if kind in ("doc", "block") else 0
        pos = m.end()
    toks.append(Tok("eof", "", line))
    return toks


# --------------------------------------------------------------------------
# Parser: tokens -> declaration dictionaries
# --------------------------------------------------------------------------


class ParseError(Exception):
    def __init__(self, line, message):
        super().__init__(message)
        self.line = line
        self.message = message


class Parser:
    def __init__(self, toks, diag):
        self.toks = toks
        self.i = 0
        self.diag = diag

    # -- token helpers --
    def peek(self, k=0):
        return self.toks[min(self.i + k, len(self.toks) - 1)]

    def tok_at(self, j):
        return self.toks[min(j, len(self.toks) - 1)]

    def next(self):
        t = self.peek()
        if t.kind != "eof":
            self.i += 1
        return t

    def at(self, text):
        return self.peek().text == text and self.peek().kind in ("punct", "id")

    def accept(self, text):
        if self.at(text):
            return self.next()
        return None

    def expect(self, text):
        t = self.peek()
        if not self.at(text):
            raise ParseError(t.line, f"expected '{text}', found '{t.text or 'end of file'}'")
        return self.next()

    def ident(self, what="a name"):
        t = self.peek()
        if t.kind != "id":
            raise ParseError(t.line, f"expected {what}, found '{t.text or 'end of file'}'")
        return self.next()

    def dotted(self):
        parts = [self.ident().text]
        while self.at(".") and self.peek(1).kind == "id":
            self.next()
            parts.append(self.next().text)
        return ".".join(parts)

    def skip_balanced(self, open_, close):
        """Consume tokens through the matching `close` (the `open_` is current)."""
        depth = 0
        while self.peek().kind != "eof":
            t = self.next()
            if t.text == open_:
                depth += 1
            elif t.text == close:
                depth -= 1
                if depth == 0:
                    return

    def recover(self):
        """Skip to just after the next ';' or balanced '{...}' at this depth,
        stopping before a '}' that closes the enclosing body."""
        while self.peek().kind != "eof":
            t = self.peek()
            if t.text == ";":
                self.next()
                return
            if t.text == "}":
                return
            if t.text == "{":
                self.skip_balanced("{", "}")
                self.accept(";")
                return
            self.next()

    # -- annotations --
    def annotations(self):
        out = []
        while self.at("@"):
            at = self.next()
            name = self.ident("an annotation name").text
            args = None
            if self.at("("):
                start = self.i
                self.skip_balanced("(", ")")
                args = " ".join(t.text for t in self.toks[start + 1 : self.i - 1])
            out.append({"name": name, "args": args, "line": at.line})
        return out

    # -- types --
    def type_ref(self):
        line = self.peek().line
        annos = self.annotations()
        name = self.dotted()
        args = []
        if self.accept("<"):
            while True:
                args.append(self.type_ref())
                if self.accept(","):
                    continue
                if self.at(">>"):
                    # `List<List<T>>`: split the shift token into two '>'.
                    self.toks[self.i] = Tok("punct", ">", self.peek().line)
                    self.toks.insert(self.i, Tok("punct", ">", self.peek().line))
                self.expect(">")
                break
        dims = []
        while self.accept("["):
            if self.at("]"):
                dims.append(None)
            else:
                size = self.next()
                dims.append(size.text)
            self.expect("]")
        return {"name": name, "args": args, "dims": dims, "annos": annos, "line": line}

    # -- constant expressions --
    def expression(self, stops):
        parts = []
        depth = 0
        while self.peek().kind != "eof":
            t = self.peek()
            if depth == 0 and t.text in stops:
                break
            if t.text in ("(", "{", "["):
                depth += 1
            elif t.text in (")", "}", "]"):
                if depth == 0:
                    break
                depth -= 1
            parts.append(self.next())
        if not parts:
            raise ParseError(self.peek().line, "expected a value")
        return parts

    # -- compilation unit --
    def unit(self):
        result = {"package": None, "imports": [], "decls": []}
        while self.peek().kind != "eof":
            start = self.i
            try:
                if self.at("package"):
                    t = self.next()
                    result["package"] = self.dotted()
                    result["package_line"] = t.line
                    self.expect(";")
                elif self.at("import"):
                    t = self.next()
                    result["imports"].append((self.dotted(), t.line))
                    self.expect(";")
                else:
                    d = self.declaration()
                    if d is not None:
                        result["decls"].append(d)
            except ParseError as e:
                self.diag(e.line, e.message + "; skipped to the next declaration")
                if self.i == start:
                    self.next()
                self.recover()
                if self.at("}"):
                    self.next()
        return result

    def declaration(self):
        first = self.peek()
        doc = first.doc
        annos = self.annotations()
        oneway = False
        if self.at("oneway"):
            self.next()
            oneway = True
        kw = self.peek()
        if kw.text not in DECL_KEYWORDS:
            raise ParseError(kw.line, f"expected a declaration, found '{kw.text or 'end of file'}'")
        self.next()
        name = self.ident("a declaration name")
        decl = {
            "kind": kw.text,
            "name": name.text,
            "line": name.line,
            "doc": doc,
            "annos": annos,
            "oneway": oneway,
            "type_params": [],
            "members": [],
            "nested": [],
            "structured": True,
        }
        if oneway and kw.text != "interface":
            self.diag(kw.line, f"'oneway' on {kw.text} {name.text} has no meaning, ignored")
        if self.accept("<"):
            while True:
                decl["type_params"].append(self.ident("a type parameter").text)
                if not self.accept(","):
                    break
            self.expect(">")
        # Unstructured parcelable: `parcelable Foo [cpp_header "x.h"] [ndk_header ...];`
        while self.peek().kind == "id" and self.peek().text.endswith(("_header", "_type")):
            self.next()
            if self.peek().kind == "str":
                self.next()
        if self.accept(";"):
            decl["structured"] = False
            return decl
        self.expect("{")
        if kw.text == "enum":
            self.enum_body(decl)
        else:
            self.body(decl)
        self.expect("}")
        self.accept(";")
        return decl

    def enum_body(self, decl):
        while not self.at("}") and self.peek().kind != "eof":
            try:
                t = self.peek()
                doc = t.doc
                annos = self.annotations()
                name = self.ident("an enumerator")
                value = None
                if self.accept("="):
                    value = self.expression((",", "}"))
                decl["members"].append(
                    {"kind": "enumerator", "name": name.text, "line": name.line, "doc": doc, "annos": annos, "value": value}
                )
                if not self.accept(","):
                    if not self.at("}"):
                        raise ParseError(self.peek().line, f"expected ',' or '}}' after enumerator {name.text}")
            except ParseError as e:
                self.diag(e.line, e.message + "; skipped")
                while not self.at(",") and not self.at("}") and self.peek().kind != "eof":
                    self.next()
                self.accept(",")

    def body(self, decl):
        while not self.at("}") and self.peek().kind != "eof":
            start = self.i
            try:
                self.member(decl)
            except ParseError as e:
                self.diag(e.line, e.message + "; member skipped")
                if self.i == start:
                    self.next()
                self.recover()

    def member(self, decl):
        first = self.peek()
        doc = first.doc
        # Nested declaration?
        j = self.i
        while self.tok_at(j).text == "@":  # look past annotations
            j += 2
            if self.tok_at(j).text == "(":
                depth = 0
                while self.tok_at(j).kind != "eof":
                    if self.tok_at(j).text == "(":
                        depth += 1
                    elif self.tok_at(j).text == ")":
                        depth -= 1
                        if depth == 0:
                            j += 1
                            break
                    j += 1
        if self.tok_at(j).text == "oneway":
            j += 1
        if self.tok_at(j).text in DECL_KEYWORDS and self.tok_at(j + 1).kind == "id" and self.tok_at(j + 1).text not in ("{",):
            # `interface`/`enum` are keywords, so `enum foo;` cannot be a field.
            decl["nested"].append(self.declaration())
            return
        if self.at("const"):
            self.next()
            ty = self.type_ref()
            name = self.ident("a constant name")
            self.expect("=")
            value = self.expression((";",))
            self.expect(";")
            decl["members"].append(
                {"kind": "const", "name": name.text, "line": name.line, "doc": doc, "type": ty, "value": value}
            )
            return
        annos = self.annotations()
        oneway = bool(self.accept("oneway"))
        ty = self.type_ref()
        ty["annos"] = annos + ty["annos"]
        name = self.ident("a member name")
        if self.accept("("):
            params = []
            if not self.at(")"):
                while True:
                    params.append(self.param())
                    if not self.accept(","):
                        break
            self.expect(")")
            txn = None
            if self.accept("="):
                txn = self.next().text
            self.expect(";")
            decl["members"].append(
                {"kind": "method", "name": name.text, "line": name.line, "doc": doc, "type": ty,
                 "params": params, "oneway": oneway, "txn": txn}
            )
            return
        if oneway:
            raise ParseError(name.line, f"'oneway' on field {name.text}")
        default = None
        if self.accept("="):
            default = self.expression((";",))
        self.expect(";")
        decl["members"].append(
            {"kind": "field", "name": name.text, "line": name.line, "doc": doc, "type": ty, "default": default}
        )

    def param(self):
        annos = self.annotations()
        direction = None
        if self.peek().text in ("in", "out", "inout") and self.peek(1).kind == "id":
            direction = self.next().text
        ty = self.type_ref()
        ty["annos"] = annos + ty["annos"]
        name = self.ident("a parameter name")
        return {"name": name.text, "line": name.line, "direction": direction, "type": ty}


# --------------------------------------------------------------------------
# Generation: declarations -> envelope elements
# --------------------------------------------------------------------------


def literal(tokens):
    """A YAML-friendly value for a constant expression."""
    if len(tokens) == 2 and tokens[0].text == "-" and tokens[1].kind == "num":
        v = literal(tokens[1:])
        if isinstance(v, (int, float)):
            return -v
    if len(tokens) == 1:
        t = tokens[0]
        if t.kind == "num":
            s = t.text.rstrip("lL")
            try:
                if s.lower().startswith("0x"):
                    return int(s, 16)
                if re.fullmatch(r"\d+", s):
                    return int(s)
                return float(s.rstrip("fFdD"))
            except ValueError:
                return t.text
        if t.kind == "str":
            return json.loads(t.text)
        if t.kind == "chr":
            return t.text[1:-1]
        if t.text in ("true", "false"):
            return t.text == "true"
    return " ".join(t.text for t in tokens)


class Generator:
    def __init__(self, pkg_qname, model_root):
        self.pkg_qname = pkg_qname
        self.model_root = model_root
        self.elements = []
        self.diagnostics = []
        self.declared = {}  # fq AIDL name ('a.b.C' / 'a.b.C.D') -> qname
        self.packages = set()

    def diag(self, rel, line, message, severity="warning"):
        self.diagnostics.append(
            {"severity": severity, "message": f"{rel}:{line}: {message}", "source_ref": f"{rel}:{line}"}
        )

    def qname_of(self, fq):
        return "::".join(fq.split("."))

    def full_qname(self, fq):
        return f"{self.pkg_qname}::{self.qname_of(fq)}" if self.pkg_qname else self.qname_of(fq)

    # -- pass 1: index every declaration --
    def index(self, units):
        for rel, unit in units:
            pkg = unit["package"]
            prefix = f"{pkg}." if pkg else ""
            if pkg:
                parts = pkg.split(".")
                for k in range(1, len(parts) + 1):
                    self.packages.add(".".join(parts[:k]))

            def walk(decls, outer):
                kept = []
                for d in decls:
                    fq = f"{outer}{d['name']}"
                    if fq in self.declared:
                        self.diag(rel, d["line"], f"{d['kind']} {fq} is declared again; this one is skipped")
                        continue
                    self.declared[fq] = self.full_qname(fq)
                    d["fq"] = fq
                    d["nested"] = walk(d["nested"], f"{fq}.")
                    kept.append(d)
                return kept

            unit["decls"] = walk(unit["decls"], prefix)

    # -- type resolution --
    def resolve(self, name, ctx):
        """The model qname for an AIDL type name, or None with a diagnostic."""
        rel, unit, scope, type_params = ctx
        if name in PRIMITIVES:
            return PRIMITIVES[name]
        if name in type_params:
            return None
        head, _, rest = name.partition(".")
        imports = {fq.rsplit(".", 1)[-1]: fq for fq, _ in unit["imports"]}
        candidates = []
        if head in imports:
            candidates.append(imports[head] + ("." + rest if rest else ""))
        for outer in scope:  # enclosing declarations, innermost first
            candidates.append(f"{outer}.{name}")
        if unit["package"]:
            candidates.append(f"{unit['package']}.{name}")
        candidates.append(name)
        for c in candidates:
            if c in self.declared:
                return self.declared[c]
        # Not declared anywhere: the imported name, else a simple name in this
        # file's package, else the dotted name as written (fully qualified).
        if head in imports:
            return candidates[0]
        if not rest and unit["package"]:
            return f"{unit['package']}.{name}"
        return name  # caller reports it

    def map_type(self, ty, ctx, where):
        """(typedBy or None, multiplicity or None) for a type reference."""
        rel = ctx[0]
        nullable = any(a["name"] == "nullable" for a in ty["annos"])
        self.check_annos(ty["annos"], rel)
        name, args, dims = ty["name"], ty["args"], ty["dims"]
        multiplicity = None
        if name in ("List", "java.util.List"):
            if not args:
                self.diag(rel, ty["line"], f"{where}: raw List has no element type; typedBy left out")
                return None, "0..*"
            elem = args[0]
            if elem["args"] or elem["dims"]:
                self.diag(rel, ty["line"], f"{where}: nested collection flattened to its innermost element type")
            while elem["args"] or elem["dims"]:
                elem = elem["args"][0] if elem["args"] else dict(elem, dims=[])
            name, dims, multiplicity = elem["name"], [], "0..*"
        elif name in ("Map", "java.util.Map"):
            self.diag(rel, ty["line"], f"{where}: Map has no mapping; typedBy left out")
            return None, "0..*"
        elif args:
            self.diag(rel, ty["line"], f"{where}: type arguments of {name} are not mapped")
        if dims:
            if len(dims) > 1:
                self.diag(rel, ty["line"], f"{where}: multi-dimensional array flattened to 0..*")
                multiplicity = "0..*"
            elif dims[0] is None:
                multiplicity = "0..*"
            else:
                multiplicity = dims[0]  # @FixedSize T[N]
        if multiplicity is None and nullable:
            multiplicity = "0..1"
        if name == "void":
            return None, None
        if name in PLATFORM_TYPES or name.startswith("android."):
            self.diag(rel, ty["line"], f"{where}: platform type {name} has no model equivalent; typedBy left out")
            return None, multiplicity
        typed = self.resolve(name, ctx)
        if typed is None:
            if name in ctx[3]:
                self.diag(rel, ty["line"], f"{where}: type parameter {name} is not mapped; typedBy left out")
            return None, multiplicity
        if not typed.startswith("ScalarValues::") and typed not in self.declared.values():
            self.diag(rel, ty["line"], f"{where}: type {name} is not declared in any .aidl file of this package")
            typed = self.full_qname(typed)
        return typed, multiplicity

    def check_annos(self, annos, rel):
        for a in annos:
            if a["name"] not in KNOWN_ANNOTATIONS:
                self.diag(rel, a["line"], f"unknown annotation @{a['name']} ignored")

    # -- pass 2: emit --
    def emit_packages(self):
        for pkg in sorted(self.packages):
            if pkg in self.declared:
                continue
            self.elements.append(
                {"qname": self.qname_of(pkg), "type": "Package", "name": pkg.rsplit(".", 1)[-1],
                 "doc": f"AIDL package `{pkg}`."}
            )

    def emit_unit(self, rel, unit):
        if unit["package"] is None:
            self.diag(rel, 1, "no package declaration; declarations placed directly in the foreign package")
        for fq, line in unit["imports"]:
            if fq not in self.declared:
                self.diag(rel, line, f"import {fq} does not name a declaration in this package tree")
        for d in unit["decls"]:
            self.emit_decl(rel, unit, d, [])

    def emit_decl(self, rel, unit, d, scope):
        fq = d["fq"]
        scope = [fq] + scope
        ctx = (rel, unit, scope, d["type_params"])
        self.check_annos(d["annos"], rel)
        if d["type_params"]:
            self.diag(rel, d["line"], f"generic {d['kind']} {d['name']}: type parameters are not mapped")
        elem = {"qname": self.qname_of(fq)}
        kind = d["kind"]
        elem["type"] = {"interface": "InterfaceDef", "parcelable": "ItemDef", "union": "ItemDef", "enum": "EnumerationDef"}[kind]
        elem["name"] = d["name"]
        doc = d["doc"]
        if kind == "union":
            doc = ((doc + " ") if doc else "") + "AIDL union: exactly one field is set."
        if not d["structured"]:
            doc = ((doc + " ") if doc else "") + "Unstructured AIDL parcelable: its fields are defined in Java or C++."
        if doc:
            elem["doc"] = doc
        elem["implementedBy"] = f"{rel}#{d['name']}"

        if kind == "enum":
            elem["values"] = self.enum_values(rel, d)
        else:
            features, operations = [], []
            for m in d["members"]:
                where = f"{d['name']}.{m['name']}"
                if m["kind"] == "const":
                    f = {"name": m["name"]}
                    typed, mult = self.map_type(m["type"], ctx, where)
                    if typed:
                        f["typedBy"] = typed
                    f["isConstant"] = True
                    f["value"] = literal(m["value"])
                    if m["doc"]:
                        f["doc"] = m["doc"]
                    features.append(f)
                elif m["kind"] == "field":
                    if kind == "interface":
                        self.diag(rel, m["line"], f"field {where} in an interface is not AIDL; skipped")
                        continue
                    f = {"name": m["name"]}
                    typed, mult = self.map_type(m["type"], ctx, where)
                    if typed:
                        f["typedBy"] = typed
                    if kind == "union":
                        mult = "0..1" if mult in (None, "0..1") else mult
                    if mult:
                        f["multiplicity"] = mult
                    if m["default"] is not None:
                        f["default"] = literal(m["default"])
                    if m["doc"]:
                        f["doc"] = m["doc"]
                    features.append(f)
                elif m["kind"] == "method":
                    if kind != "interface":
                        self.diag(rel, m["line"], f"method {where} outside an interface; skipped")
                        continue
                    operations.append(self.operation(ctx, d, m))
            if operations:
                elem["operations"] = operations
            if features:
                elem["features"] = features
        self.elements.append(elem)
        for n in d["nested"]:
            self.emit_decl(rel, unit, n, scope)

    def enum_values(self, rel, d):
        values = []
        nxt = 0
        for m in d["members"]:
            self.check_annos(m["annos"], rel)
            v = {"name": m["name"]}
            if m["value"] is not None:
                lit = literal(m["value"])
                if isinstance(lit, int) and not isinstance(lit, bool):
                    nxt = lit
                else:
                    v["value"] = str(lit)
                    nxt = None
            if nxt is not None:
                v["value"] = str(nxt)
                nxt += 1
            elif m["value"] is None:
                self.diag(rel, m["line"], f"value of {d['name']}.{m['name']} follows a non-literal value; left out")
            if m["doc"]:
                v["doc"] = m["doc"]
            values.append(v)
        if not values:
            self.diag(rel, d["line"], f"enum {d['name']} has no enumerators")
        return values

    def operation(self, ctx, d, m):
        rel = ctx[0]
        where = f"{d['name']}.{m['name']}"
        is_async = d["oneway"] or m["oneway"]
        op = {"name": m["name"]}
        if m["doc"]:
            op["doc"] = m["doc"]
        if is_async:
            op["isAsync"] = True
        params = []
        for p in m["params"]:
            pw = f"{where}({p['name']})"
            typed, mult = self.map_type(p["type"], ctx, pw)
            direction = p["direction"] or "in"
            if is_async and direction != "in":
                self.diag(rel, p["line"], f"{pw}: oneway method with an '{direction}' parameter is not valid AIDL")
            entry = {"name": p["name"]}
            if typed:
                entry["typedBy"] = typed
            entry["direction"] = direction
            if mult:
                entry["multiplicity"] = mult
            params.append(entry)
        op["parameters"] = params
        ret_typed, ret_mult = self.map_type(m["type"], ctx, f"{where} result")
        if m["type"]["name"] != "void":
            if is_async:
                self.diag(rel, m["line"], f"{where}: oneway method must return void; result left out")
            elif ret_typed:
                op["returnType"] = ret_typed
                if ret_mult == "0..*":
                    note = "Returns a list (0..*)."
                elif ret_mult == "0..1":
                    note = "May return null."
                else:
                    note = None
                if note:
                    op["doc"] = f"{op['doc']} {note}" if "doc" in op else note
        return op


# --------------------------------------------------------------------------
# Entry points
# --------------------------------------------------------------------------


def convert(package_dir, model_root, pkg_qname=""):
    """The envelope for every .aidl file under package_dir. Pure: same files,
    same output."""
    package_dir = Path(package_dir)
    model_root = Path(model_root)
    gen = Generator(pkg_qname, model_root)
    units = []
    for path in sorted(package_dir.rglob("*.aidl"), key=lambda p: p.relative_to(package_dir).as_posix()):
        rel = Path(os.path.relpath(path, model_root)).as_posix()
        try:
            text = path.read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError) as e:
            gen.diag(rel, 1, f"cannot read file: {e}", "error")
            continue

        def diag(line, message, _rel=rel):
            gen.diag(_rel, line, message)

        try:
            unit = Parser(tokenize(text, diag), diag).unit()
        except RecursionError:
            gen.diag(rel, 1, "nesting too deep; file skipped", "error")
            continue
        units.append((rel, unit))
    gen.index(units)
    gen.emit_packages()
    for rel, unit in units:
        gen.emit_unit(rel, unit)
    # Diagnostics in file and line order (a stable sort keeps same-line order).
    def where(d):
        path, _, line = d["source_ref"].rpartition(":")
        return (path, int(line))

    diagnostics = sorted(gen.diagnostics, key=where)
    return {"elements": gen.elements, "diagnostics": diagnostics}


def main():
    try:
        request = json.load(sys.stdin)
        package_dir = request["packageDir"]
        model_root = request.get("modelRoot") or package_dir
        pkg_qname = request.get("packageQname", "")
    except (ValueError, KeyError, TypeError) as e:
        print(f"aidl plugin: bad request: {e}", file=sys.stderr)
        return 2
    envelope = convert(package_dir, model_root, pkg_qname)
    json.dump(envelope, sys.stdout, indent=1, ensure_ascii=False)
    sys.stdout.write("\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
