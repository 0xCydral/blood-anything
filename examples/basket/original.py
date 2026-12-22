"""Prices a basket: skips bad lines, sums per article, applies a code and writes a receipt."""
import json
import sys
import time

SPECIAL = {"NaN": float("nan"), "Infinity": float("inf"), "-Infinity": float("-inf")}


def basket(lines, code):
    code = code.strip().upper()
    percent = 0
    if code.startswith("SAVE"):
        digits = code[4:]
        if digits and all(c in "0123456789" for c in digits) and len(digits) <= 2:
            percent = int(digits)
    sums = {}
    skipped = 0
    for line in lines:
        if line["qty"] <= 0 or not line["price"] >= 0.0:
            skipped += 1
            continue
        sums[line["sku"]] = sums.get(line["sku"], 0.0) + line["price"] * line["qty"]
        if len(sums) > 5:
            return {"total": 0.0, "skipped": skipped, "best": None, "text": "too many articles"}
    total = 0.0
    best = None
    for sku, amount in sums.items():
        total += amount
        if best is None or amount > sums[best]:
            best = sku
    total = round(total * (1 - percent / 100), 2)
    parts = [f"{sku}={amount:.2f}" for sku, amount in sorted(sums.items())]
    return {"total": total, "skipped": skipped, "best": best, "text": "; ".join(parts) + f" -> {total}"}


def number(x):
    return SPECIAL[x] if isinstance(x, str) else float(x)


def text(x):
    if x != x:
        return "NaN"
    return {float("inf"): "Infinity", float("-inf"): "-Infinity"}.get(x, x)


def read(args):
    lines, code = args
    return [{**line, "price": number(line["price"])} for line in lines], code


if __name__ == "__main__":
    for request in map(json.loads, sys.stdin):
        if "bench" in request:
            cases, reps = [read(a) for a in request["bench"]], range(request["reps"])
            start = time.perf_counter_ns()
            for _ in reps:
                for args in cases:
                    basket(*args)
            reply = {"ns": time.perf_counter_ns() - start}
        else:
            result = basket(*read(request["args"]))
            reply = {"ok": {**result, "total": text(result["total"])}}
        print(json.dumps(reply), flush=True)
