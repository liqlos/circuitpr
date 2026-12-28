"""Compare closed primitive MIR programs exported by circuit-rustc."""

import itertools
import time


def width(ty):
    if ty == "bool":
        return 1
    if ty.startswith(("isize", "usize")):
        return int(ty[5:])
    return int(ty[1:])


def signed(value, ty):
    bits = width(ty)
    if ty.startswith("i") and value & (1 << (bits - 1)):
        return value - (1 << bits)
    return value


def read(place, locals_):
    local, fields = place
    value = locals_[local]
    for field in fields:
        value = value[field]
    if value is None:
        raise ValueError("uninitialized")
    return clone(value)


def clone(value):
    return [clone(field) for field in value] if isinstance(value, list) else value


def write(place, value, locals_):
    local, fields = place
    if not fields:
        locals_[local] = value
        return
    if locals_.get(local) is None:
        locals_[local] = []
    dest = locals_[local]
    for i, field in enumerate(fields):
        while len(dest) <= field:
            dest.append(None)
        if i == len(fields) - 1:
            dest[field] = value
        else:
            if dest[field] is None:
                dest[field] = []
            dest = dest[field]


def expr(e, locals_):
    kind = e[0]
    if kind == "read":
        return read(e[1], locals_)
    if kind == "const":
        return e[1]
    if kind == "tuple":
        return [expr(x, locals_) for x in e[1]]
    if kind == "cast":
        value = expr(e[2], locals_)
        if isinstance(e[3], str):
            value = signed(value, e[3])
        return value & ((1 << width(e[1])) - 1)
    if kind == "un":
        _, op, ty, a = e
        if op != "Not":
            raise ValueError(op)
        return (~expr(a, locals_)) & ((1 << width(ty)) - 1)
    if kind != "bin":
        raise ValueError(kind)
    _, op, ty, a, b = e
    a, b = expr(a, locals_), expr(b, locals_)
    bits = width(ty)
    mask = (1 << bits) - 1
    sa, sb = signed(a, ty), signed(b, ty) if ty != "bool" else b
    if op == "Eq":
        return int(a == b)
    if op == "Ne":
        return int(a != b)
    if op == "Lt":
        return int(sa < sb)
    if op == "Le":
        return int(sa <= sb)
    if op == "Gt":
        return int(sa > sb)
    if op == "Ge":
        return int(sa >= sb)
    if op in ("Div", "Rem"):
        if sb == 0:
            raise ValueError("division by zero")
        quotient = abs(sa) // abs(sb) * (-1 if (sa < 0) != (sb < 0) else 1)
        if ty.startswith("i") and not -(1 << (bits - 1)) <= quotient < (
            1 << (bits - 1)
        ):
            raise ValueError("division overflow")
        return (quotient if op == "Div" else sa - quotient * sb) & mask
    if op == "BitXor":
        return a ^ b
    if op == "BitAnd":
        return a & b
    if op == "BitOr":
        return a | b
    if op == "Shl":
        return (a << (b % bits)) & mask
    if op == "Shr":
        return (sa >> (b % bits)) & mask
    if op in ("Add", "AddWithOverflow"):
        n = sa + sb
    elif op in ("Sub", "SubWithOverflow"):
        n = sa - sb
    elif op in ("Mul", "MulWithOverflow"):
        n = sa * sb
    else:
        raise ValueError(op)
    if op.endswith("WithOverflow"):
        lower, upper = (
            (-(1 << (bits - 1)), (1 << (bits - 1)) - 1)
            if ty.startswith("i")
            else (0, mask)
        )
        return [n & mask, int(not lower <= n <= upper)]
    return n & mask


def run(program, args, deadline):
    blocks = program["blocks"]
    locals_ = dict(enumerate(clone(list(args)), 1))
    pc = 0
    while True:
        if time.monotonic() >= deadline:
            raise TimeoutError
        stmts, term = blocks[pc]
        for place, value in stmts:
            write(place, expr(value, locals_), locals_)
        kind = term[0]
        if kind == "return":
            if program["result"] == []:
                return []
            if isinstance(program["result"], dict) and "token" in program["result"]:
                return 0
            return locals_[0]
        if kind == "call":
            values = [expr(arg, locals_) for arg in term[2]]
            result = program["context"].apply(term[1], values, deadline)
            write(term[3], clone(result), locals_)
            pc = term[4]
        elif kind == "string":
            _, method, shape, args, destination, next_pc = term
            values = string_values(shape)
            raw = [expr(arg, locals_) for arg in args]
            if len(raw) != 2 or any(
                not isinstance(value, int)
                or isinstance(value, bool)
                or not 0 <= value < len(values)
                for value in raw
            ):
                raise ValueError("invalid string predicate input")
            left, right = (values[value] for value in raw)
            if method == "starts_with":
                result = left.startswith(right)
            elif method == "ends_with":
                result = left.endswith(right)
            elif method == "contains":
                result = right in left
            else:
                raise ValueError(method)
            write(destination, int(result), locals_)
            pc = next_pc
        elif kind == "goto":
            pc = term[1]
        elif kind == "switch":
            val = expr(term[1], locals_)
            pc = next((target for n, target in term[2] if n == val), term[3])
        elif kind == "assert":
            if bool(expr(term[1], locals_)) != term[2]:
                raise ValueError("panic")
            pc = term[3]
        else:
            raise ValueError(kind)


def string_values(ty):
    if not isinstance(ty, dict):
        raise ValueError("invalid string shape")
    spec = ty.get("string")
    if not isinstance(spec, dict):
        raise ValueError("invalid string shape")
    alphabet = spec.get("alphabet")
    max_len = spec.get("max_len")
    if (
        not isinstance(alphabet, list)
        or not alphabet
        or any(not isinstance(value, str) or len(value) != 1 for value in alphabet)
        or len(set(alphabet)) != len(alphabet)
        or not isinstance(max_len, int)
        or isinstance(max_len, bool)
        or not 0 <= max_len <= 8
    ):
        raise ValueError("invalid string shape")
    values = [
        "".join(chars)
        for length in range(max_len + 1)
        for chars in itertools.product(alphabet, repeat=length)
    ]
    if len(values) > 1024:
        raise ValueError("string domain too large")
    return values


def type_key(ty):
    if isinstance(ty, list):
        return ("tuple", tuple(map(type_key, ty)))
    if isinstance(ty, dict):
        if "reference" in ty:
            return ("reference", type_key(ty["reference"]))
        if "string" in ty:
            return ("string", tuple(string_values(ty)))
        if "token" in ty:
            if "fields" not in ty:
                raise ValueError("incomplete token shape")
            return (
                "token",
                ty["token"],
                tuple(type_key(field) for field in ty["fields"]),
            )
        if "atomic" in ty:
            return ("atomic", ty["atomic"], type_key(ty["value"]))
        if "record" in ty:
            return (
                "record",
                ty["record"],
                tuple(type_key(field) for field in ty["fields"]),
            )
        return (
            "enum",
            ty["enum"],
            ty["ref"],
            tuple(sorted(name for name, _ in ty["variants"])),
        )
    return ty


def domain(ty):
    if isinstance(ty, list):
        total = 1
        for field in ty:
            total *= domain(field)
        return total
    if isinstance(ty, dict):
        if "reference" in ty:
            return domain(ty["reference"])
        if "string" in ty:
            return len(string_values(ty))
        if "token" in ty:
            return 1
        if "atomic" in ty:
            return domain(ty["value"])
        if "record" in ty:
            total = 1
            for field in ty["fields"]:
                total *= domain(field)
            return total
        return len(ty["variants"])
    return 1 << width(ty)


def input_at(ty, index):
    """Return the logical input and its representation in this revision."""
    if isinstance(ty, list):
        logical, raw = [], []
        for field in ty:
            size = domain(field)
            name, value = input_at(field, index % size)
            logical.append(name)
            raw.append(value)
            index //= size
        return logical, raw
    if isinstance(ty, dict):
        if "reference" in ty:
            return input_at(ty["reference"], index)
        if "string" in ty:
            values = string_values(ty)
            if not 0 <= index < len(values):
                raise ValueError("invalid string input")
            return values[index], index
        if "token" in ty:
            return ty["token"], 0
        if "atomic" in ty:
            return input_at(ty["value"], index)
        if "record" in ty:
            logical, raw = [], []
            for field in ty["fields"]:
                size = domain(field)
                name, value = input_at(field, index % size)
                logical.append(name)
                raw.append(value)
                index //= size
            return logical, raw
        name = sorted(name for name, _ in ty["variants"])[index]
        return name, dict(ty["variants"])[name]
    return signed(index, ty) if ty.startswith("i") else index, index


def encode(ty, logical):
    if isinstance(ty, list):
        return [encode(field, value) for field, value in zip(ty, logical)]
    if isinstance(ty, dict):
        if "reference" in ty:
            return encode(ty["reference"], logical)
        if "string" in ty:
            try:
                return string_values(ty).index(logical)
            except ValueError:
                raise ValueError("invalid string") from None
        if "token" in ty:
            if logical != ty["token"]:
                raise ValueError("invalid token")
            return 0
        if "atomic" in ty:
            return encode(ty["value"], logical)
        if "record" in ty:
            if not isinstance(logical, list) or len(ty["fields"]) != len(logical):
                raise ValueError("invalid record")
            return [
                encode(field, value)
                for field, value in zip(ty["fields"], logical, strict=True)
            ]
        return dict(ty["variants"])[logical]
    return logical & ((1 << width(ty)) - 1)


def output(ty, value):
    if isinstance(ty, list):
        if not isinstance(value, list) or len(ty) != len(value):
            raise ValueError("invalid tuple")
        return [output(field, item) for field, item in zip(ty, value, strict=True)]
    if isinstance(ty, dict):
        if "reference" in ty:
            return output(ty["reference"], value)
        if "string" in ty:
            values = string_values(ty)
            if (
                not isinstance(value, int)
                or isinstance(value, bool)
                or not 0 <= value < len(values)
            ):
                raise ValueError("invalid string value")
            return values[value]
        if "token" in ty:
            if value != 0:
                raise ValueError("invalid token")
            return ty["token"]
        if "atomic" in ty:
            return output(ty["value"], value)
        if "record" in ty:
            if not isinstance(value, list) or len(ty["fields"]) != len(value):
                raise ValueError("invalid record")
            return [
                output(field, item)
                for field, item in zip(ty["fields"], value, strict=True)
            ]
        for name, discr in ty["variants"]:
            if discr == value:
                return name
        raise ValueError("invalid enum discriminant")
    return signed(value, ty)


def restricted_shapes(ty):
    if isinstance(ty, list):
        return set().union(*(restricted_shapes(field) for field in ty))
    if isinstance(ty, dict):
        if "string" in ty:
            return {"bounded_strings"}
        if "atomic" in ty:
            return {"atomic_snapshot"}
        if "reference" in ty:
            return restricted_shapes(ty["reference"])
        if "fields" in ty:
            return restricted_shapes(ty["fields"])
    return set()


def string_domains(ty):
    if isinstance(ty, list):
        return [domain for field in ty for domain in string_domains(field)]
    if isinstance(ty, dict):
        if "string" in ty:
            string_values(ty)
            return [ty["string"]]
        if "reference" in ty:
            return string_domains(ty["reference"])
        if "fields" in ty:
            return string_domains(ty["fields"])
    return []


def compare(left, right, seconds=2.0):
    if not left or not right:
        return {"status": "unknown", "reason": "unsupported MIR", "checked": 0}
    try:
        left_types = list(map(type_key, left["inputs"]))
        right_types = list(map(type_key, right["inputs"]))
        left_result = type_key(left["result"])
        right_result = type_key(right["result"])
    except ValueError as error:
        return {"status": "unknown", "reason": str(error), "checked": 0}
    if left_types != right_types or left_result != right_result:
        return {"status": "unknown", "reason": "different types", "checked": 0}
    scopes = set().union(*(restricted_shapes(t) for t in left["inputs"]))
    scopes.update(restricted_shapes(left["result"]) - {"atomic_snapshot"})
    contexts = [p.get("context") for p in (left, right)]
    loads = [getattr(c, "atomic_loads", 0) for c in contexts]

    def finding(result):
        if any(getattr(c, "atomic_loads", 0) != n for c, n in zip(contexts, loads)):
            scopes.add("atomic_snapshot")
        if not scopes:
            return result
        bounded = dict(result, scope=sorted(scopes))
        if "bounded_strings" in scopes:
            domains = []
            for ty in [*left["inputs"], left["result"]]:
                for spec in string_domains(ty):
                    if spec not in domains:
                        domains.append(spec)
            bounded["string_domains"] = domains
        if "atomic_snapshot" in scopes:
            bounded["atomic_assumption"] = (
                "All loads observe the fixed input value; synchronization and ordering effects are ignored."
            )
        if result["status"] == "different" and scopes == {"bounded_strings"}:
            return dict(result, bounded=bounded)
        return {
            "status": "unknown",
            "reason": "restricted comparison domain or effects",
            "checked": result["checked"],
            "bounded": bounded,
        }

    checked = 0
    deadline = time.monotonic() + seconds
    try:
        sizes = [domain(t) for t in left["inputs"]]
        total = 1
        for size in sizes:
            total *= size
        for index in range(total):
            if time.monotonic() >= deadline:
                raise TimeoutError
            n = index
            logical, args = [], []
            for ty, size in zip(left["inputs"], sizes):
                name, value = input_at(ty, n % size)
                logical.append(name)
                args.append(value)
                n //= size
            other = [encode(ty, value) for ty, value in zip(right["inputs"], logical)]
            a = output(left["result"], run(left, args, deadline))
            b = output(right["result"], run(right, other, deadline))
            checked += 1
            if a != b:
                return finding({
                    "status": "different",
                    "witness": logical,
                    "left": a,
                    "right": b,
                    "checked": checked,
                })
        return finding({"status": "equal", "checked": checked})
    except (
        RecursionError,
        TimeoutError,
        AttributeError,
        ValueError,
        KeyError,
        IndexError,
        TypeError,
        ZeroDivisionError,
        OverflowError,
    ) as error:
        return {
            "status": "unknown",
            "reason": type(error).__name__ + ": " + str(error),
            "checked": checked,
        }


def main():
    import argparse
    import json
    from pathlib import Path

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("path", help="exact compiler path, e.g. rtc::byte_to_bcd2")
    parser.add_argument("--seconds", type=float, default=5)
    args = parser.parse_args()

    def select(file):
        with file.open() as rows:
            matches = [
                r
                for r in map(json.loads, rows)
                if r["path"] == args.path and not r["expanded"]
            ]
        if len(matches) != 1:
            parser.error(
                f"{file}: expected one direct definition, found {len(matches)}"
            )
        row = matches[0]
        if row["program"]:
            from composition import Context
            row["program"]["context"] = Context(file.parent)
        return row

    left, right = select(args.before), select(args.after)
    if any(left[key] != right[key] for key in ("crate", "target")):
        parser.error("different crates or targets")
    print(
        json.dumps(
            compare(left["program"], right["program"], args.seconds), ensure_ascii=False
        )
    )


if __name__ == "__main__":
    main()
