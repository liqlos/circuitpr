"""Exact observed counts for fresh local vectors. Forget them on unsupported use."""

import re


class Sizes:
    def __init__(self, decl):
        self.decl = decl
        self.count = {}
        self.refs = {}

    def step(self, out, expr):
        rhs = expr.removesuffix(";")
        self.count.pop(out, None)
        self.refs.pop(out, None)
        if re.fullmatch(
            r"Vec::<.+>::(?:new|with_capacity)\(.*\) -> .*", expr
        ) and re.match(r"(std|alloc)::vec::Vec<", self.decl.get(out, "")):
            self.count[out] = 0
            return
        if move := re.fullmatch(r"move (_\d+)", rhs):
            if move[1] in self.count:
                self.count[out] = self.count.pop(move[1])
            return
        if ref := re.fullmatch(r"&(?:mut )?(?:\(\*)?(_\d+)\)?", rhs):
            source = self.refs.pop(ref[1], ref[1])
            if source in self.count:
                self.refs[out] = source
            return
        if consume := re.fullmatch(
            r"(?:<Vec<.+> as IntoIterator>::into_iter|<std::vec::IntoIter<.+> as Iterator>::rev)\(move (_\d+)\) -> .*",
            expr,
        ):
            if consume[1] in self.count:
                self.count[out] = self.count.pop(consume[1])
            return
        if call := re.fullmatch(
            r"(?:Vec::<.+>|<(?:Rev<)?std::vec::IntoIter<.+> as Iterator>)::(len|is_empty|push|clear|pop|next|retain)(?:::.+)?\(move (_\d+)(?:, .*)?\) -> .*",
            expr,
        ):
            v = self.refs.pop(call[2], None)
            if v in self.count:
                n = self.count[v]
                if call[1] == "push":
                    self.count[v] = n + 1
                elif call[1] == "clear":
                    self.count[v] = 0
                elif call[1] in ("pop", "next"):
                    self.count[v] = max(0, n - 1)
                    return int(n > 0)
                elif call[1] == "retain":
                    if n:
                        self.count.pop(v)
                elif call[1] == "len":
                    return n
                else:
                    return int(n == 0)
                return
        for x in re.findall(r"\b_\d+\b", rhs):
            self.count.pop(self.refs.pop(x, x), None)

    def boundary(self):
        for v in self.refs.values():
            self.count.pop(v, None)
        self.refs.clear()
