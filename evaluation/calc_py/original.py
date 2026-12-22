"""A small sheet calculator: evaluates formulas with cell references and reports each cell as text.

Formulas know numbers, cell names, + - * / %, unary minus, parentheses and the functions min, max, round, sum.
"""
import json
import sys
import time

SPECIAL = {"NaN": float("nan"), "Infinity": float("inf"), "-Infinity": float("-inf")}
LEVEL = {"+": 1, "-": 1, "*": 2, "/": 2, "%": 2, "neg": 3}


class Fault(Exception):
    pass


def tokens(text):
    out = []
    i = 0
    while i < len(text):
        c = text[i]
        if c == " ":
            i += 1
        elif c in "0123456789.":
            start = i
            while i < len(text) and text[i] in "0123456789.":
                i += 1
            if text[start:i].count(".") > 1 or text[start:i] == ".":
                raise Fault(f"bad number at {start}")
            out.append(("num", float(text[start:i]), start))
        elif "a" <= c <= "z":
            start = i
            while i < len(text) and ("a" <= text[i] <= "z" or text[i] in "0123456789"):
                i += 1
            out.append(("name", text[start:i], start))
        elif c in "+-*/%(),":
            out.append(("op", c, i))
            i += 1
        else:
            raise Fault(f"unexpected {c!r} at {i}" if c.isascii() and c.isprintable() else f"unexpected character at {i}")
    return out


def apply(op, stack):
    b = stack.pop()
    if op == "neg":
        stack.append(-b)
        return
    a = stack.pop()
    if op == "+":
        stack.append(a + b)
    elif op == "-":
        stack.append(a - b)
    elif op == "*":
        stack.append(a * b)
    elif b == 0:
        raise Fault("division by zero")
    else:
        stack.append(a / b if op == "/" else a % b)


def call(name, args):
    if name == "min":
        return min(args)
    if name == "max":
        return max(args)
    if name == "round":
        if len(args) > 2:
            raise Fault("round takes 1 or 2 values")
        places = int(args[1]) if len(args) == 2 else 0
        if places < 0 or places > 9:
            raise Fault("bad places")
        return round(args[0], places)
    total = 0.0
    for a in args:
        total += a
    return total


def evaluate(text, cells):
    values, ops, counts = [], [], []
    want_value = True
    items = tokens(text)
    if not items:
        raise Fault("empty")
    for k, (kind, value, at) in enumerate(items):
        if want_value:
            if kind == "num":
                values.append(value)
                want_value = False
            elif kind == "name":
                if k + 1 < len(items) and items[k + 1][1] == "(" and value in ("min", "max", "round", "sum"):
                    ops.append(value)
                elif value in cells:
                    values.append(cells[value])
                    want_value = False
                else:
                    raise Fault(f"unknown name {value}")
            elif value == "-":
                ops.append("neg")
            elif value == "(":
                ops.append("(")
                counts.append(1)
            else:
                raise Fault(f"value expected at {at}")
        elif kind == "op" and value in LEVEL:
            while ops and ops[-1] in LEVEL and LEVEL[ops[-1]] >= LEVEL[value]:
                apply(ops.pop(), values)
            ops.append(value)
            want_value = True
        elif kind == "op" and value in "),":
            while ops and ops[-1] != "(":
                apply(ops.pop(), values)
            if not ops:
                raise Fault(f"unexpected {value} at {at}")
            is_call = len(ops) > 1 and ops[-2] in ("min", "max", "round", "sum")
            if value == ",":
                if not is_call:
                    raise Fault(f"unexpected , at {at}")
                counts[-1] += 1
                want_value = True
            else:
                ops.pop()
                n = counts.pop()
                if is_call:
                    args = values[-n:]
                    del values[-n:]
                    values.append(float(call(ops.pop(), args)))
        else:
            raise Fault(f"operator expected at {at}")
    if want_value:
        raise Fault("formula ends early")
    while ops:
        if ops[-1] == "(":
            raise Fault("missing )")
        apply(ops.pop(), values)
    return values[-1]


def sheet(rows, limit):
    """Evaluates the rows in order. A row that fails has no value; more than `limit` failures end the run."""
    cells, out, failures, total = {}, [], 0, 0.0
    for row in rows:
        name = row["name"]
        try:
            value = evaluate(row["formula"], cells)
        except Fault as e:
            failures += 1
            out.append(f"{name}: error, {e}")
            if failures > limit:
                return {"lines": out, "total": None, "largest": None}
            continue
        cells[name] = value
        total += value * row["weight"]
        out.append(f"{name} = {value}" if row["places"] is None else f"{name} = {value:.{row['places']}f}")
    largest = None
    for name in cells:
        if largest is None or cells[name] > cells[largest]:
            largest = name
    return {"lines": out, "total": total, "largest": largest}


def number(x):
    return SPECIAL[x] if isinstance(x, str) else float(x)


def text(x):
    if x is None:
        return None
    if x != x:
        return "NaN"
    return {float("inf"): "Infinity", float("-inf"): "-Infinity"}.get(x, x)


def read(args):
    return [{**r, "weight": number(r["weight"])} for r in args[0]], args[1]


if __name__ == "__main__":
    for request in map(json.loads, sys.stdin):
        if "bench" in request:
            cases, reps = [read(a) for a in request["bench"]], range(request["reps"])
            start = time.perf_counter_ns()
            for _ in reps:
                for args in cases:
                    sheet(*args)
            reply = {"ns": time.perf_counter_ns() - start}
        else:
            r = sheet(*read(request["args"]))
            reply = {"ok": {**r, "total": text(r["total"])}}
        print(json.dumps(reply), flush=True)
