"""Uses every type a signature may name: records, lists, optional values, text, bool, integers and both floats."""
import json
import sys
import time

SPECIAL = {"NaN": float("nan"), "Infinity": float("inf"), "-Infinity": float("-inf")}


def summary(first, hits, tag, small, mid, ratio, on, big, raw):
    total = 0.0
    best = None
    sizes = []
    for hit in [first] + hits:
        total += hit["power"] * hit["count"]
        sizes.append(len(hit["name"].encode()))
        if hit["power"] > (best["power"] if best else 0.0):
            best = hit
    return {
        "total": total,
        "best": best,
        "label": tag + ("!" if on else "") + first["name"],
        "sizes": sizes,
        "quiet": not hits,
        "mid": -1 if mid is None else mid // 2,
        "small": -1 - small,
        "ratio": ratio,
        "big": big ^ 255,
        "raw": raw[::-1],
    }


def number(x):
    return SPECIAL[x] if isinstance(x, str) else float(x)


def text(x):
    if x != x:
        return "NaN"
    return {float("inf"): "Infinity", float("-inf"): "-Infinity"}.get(x, x)


def read(args):
    first, hits, tag, small, mid, ratio, on, big, raw = args
    hit = lambda h: {**h, "power": number(h["power"])}
    return hit(first), [hit(h) for h in hits], tag, small, mid, number(ratio), on, big, raw


def write(r):
    best = r["best"] and {**r["best"], "power": text(r["best"]["power"])}
    return {**r, "total": text(r["total"]), "ratio": text(r["ratio"]), "best": best}


if __name__ == "__main__":
    for line in sys.stdin:
        request = json.loads(line)
        if "bench" in request:
            cases, reps = [read(a) for a in request["bench"]], range(request["reps"])
            start = time.perf_counter_ns()
            for _ in reps:
                for args in cases:
                    summary(*args)
            reply = {"ns": time.perf_counter_ns() - start}
        else:
            reply = {"ok": write(summary(*read(request["args"])))}
        print(json.dumps(reply), flush=True)
