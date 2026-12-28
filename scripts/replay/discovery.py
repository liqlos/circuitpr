"""Propose external Rust expressions from callable signatures, without using new tests."""

import itertools
import re


def plans(lib, pairs):
    doc = lib.public_api()
    index = doc["index"]
    changed = {s["flow"]["name"].split("::")[-1] for s, _ in pairs}
    strings = ["", "a", " ", "0", "é", "a b", "()", "(a)", "a+", "::", "/", "@"]
    for section, _ in pairs:
        strings.extend(re.findall(r'"([^"\\\n]*)"', section["source"]))
    # Basic lexical boundaries and short structured strings for parser entry points.
    strings.extend(chr(i) for i in range(128))
    strings.extend(
        a + b
        for a in ("0", "a", "r", "b", "1.0", '"a"', "'a'", "_Z1a", "_ZN1aE")
        for b in ("_", '"x"', "'x'", "#", "$", "$a", "!", " ")
    )
    strings.extend(
        scheme + "://" + host + suffix
        for scheme in ("a", "http", "file")
        for host in ("", "a", "@", ":@", "a@", "a:1", "a:1@")
        for suffix in ("", "/", "?", "#", ":1", ":1/", "\\")
    )

    def literal(s):
        return (
            '"'
            + "".join(
                {'"': '\\"', "\\": "\\\\"}.get(
                    c, c if c.isprintable() else "\\u{" + format(ord(c), "x") + "}"
                )
                for c in s
            )
            + '"'
        )

    strings = list(dict.fromkeys(map(literal, strings)))
    aliases = {}
    methods = []
    constants = {}

    def visit(i, prefix):
        item = index.get(str(i), {})
        inner = item.get("inner", {})
        if "use" in inner or "import" in inner:
            u = inner.get("use") or inner["import"]
            aliases[u["id"]] = prefix + u["name"]
        elif item.get("visibility") == "public" or i == doc["root"]:
            if "module" in inner:
                for child in inner["module"]["items"]:
                    visit(child, prefix if i == doc["root"] else prefix + item["name"] + "::")
            elif item.get("name"):
                aliases[i] = prefix + item["name"]

    visit(doc["root"], lib.name + "::")
    for item in index.values():
        impl = item["inner"].get("impl")
        if not impl or impl["trait"]:
            continue
        owner = aliases.get(impl["for"].get("resolved_path", {}).get("id"))
        if not owner:
            continue
        for idx in impl["items"]:
            f = index[str(idx)]
            if "assoc_const" in f["inner"] and f["visibility"] == "public":
                constants.setdefault(owner, []).append(owner + "::" + f["name"])
            fun = f["inner"].get("function")
            if fun and f["visibility"] == "public" and not fun["header"]["is_unsafe"]:
                methods.append((owner, f["name"], fun["sig"]["inputs"]))

    def values(t, owner):
        if "borrowed_ref" in t:
            t = t["borrowed_ref"]["type"]
        p = t.get("primitive")
        if p == "str":
            return strings
        if p == "bool":
            return ["false", "true"]
        if p and re.fullmatch("[iu](8|16|32|64|128|size)", p):
            return ["0", "1", f"{p}::MIN", f"{p}::MAX"] + (["-1"] if p.startswith("i") else [])
        if (
            t.get("generic") == "Self"
            or aliases.get(t.get("resolved_path", {}).get("id")) == owner
            and owner
        ):
            return sorted(set(constants.get(owner, [])))
        return []

    # Public constructors can reach changed private helpers. Execution filters the guesses.
    parsers = [
        ty
        for ty, method, inputs in methods
        if method == "parse"
        and len(inputs) == 1
        and inputs[0][1].get("borrowed_ref", {}).get("type") == {"primitive": "str"}
    ]
    for f in index.values():
        fun = f["inner"].get("function")
        if not fun or f["id"] not in aliases or f["name"] not in changed or fun["header"]["is_unsafe"]:
            continue
        inputs = fun["sig"]["inputs"]
        rows = itertools.product(*(values(t, None) for _, t in inputs))
        yield [aliases[f["id"]] + "(" + ", ".join(row) + ")" for row in rows]

    for owner, name, args in methods:
        if name not in changed:
            continue
        instance = args and args[0][0] == "self"
        params = args[1:] if instance else args
        receivers = [owner]
        if instance:
            receivers = values({"generic": "Self"}, owner)
            for ty, method, inputs in methods:
                if ty == owner and method in ("new", "default") and not inputs:
                    receivers.insert(0, owner + "::" + method + "()")
            if owner in parsers and not params:
                yield [
                    f'{owner}::parse({s}).map(|obj| format!("{{:?}}", obj.{name}()))' for s in strings
                ]
        for rec in receivers:
            rows = itertools.product(*(values(t, owner) for _, t in params))
            suffixes = [name + "(" + ", ".join(row) + ")" for row in rows]
            if not suffixes:
                continue
            yield [rec + ("." if instance else "::") + suffix for suffix in suffixes]
            # Probe reuse of a single receiver, including state left by a failed first call.
            if (
                instance
                and rec.endswith("()")
                and params
                and params[0][1].get("borrowed_ref", {}).get("type") == {"primitive": "str"}
            ):
                yield [
                    f"{{ let mut obj = {rec}; let _ = obj.{suffix}; obj.{suffix} }}"
                    for suffix in suffixes
                ]

    for owner in dict.fromkeys(parsers):
        if "parse" not in changed:
            yield [f"{owner}::parse({s})" for s in strings]
