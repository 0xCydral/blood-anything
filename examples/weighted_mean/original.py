"""A weighted mean with Kahan summation. Extra items of the longer list are ignored; no weight gives NaN."""
import json
import sys
import time

SPECIAL = {"NaN": float("nan"), "Infinity": float("inf"), "-Infinity": float("-inf")}


def mean(values, weights):
    total = weight = lost_total = lost_weight = 0.0
    for value, w in zip(values, weights):
        y = value * w - lost_total
        t = total + y
        lost_total = (t - total) - y
        total = t
        y = w - lost_weight
        t = weight + y
        lost_weight = (t - weight) - y
        weight = t
    return total / weight if weight != 0.0 else float("nan")


def number(x):
    return SPECIAL[x] if isinstance(x, str) else float(x)


def text(x):
    if x != x:
        return "NaN"
    return {float("inf"): "Infinity", float("-inf"): "-Infinity"}.get(x, x)


if __name__ == "__main__":
    for line in sys.stdin:
        request = json.loads(line)
        if "bench" in request:
            cases = [[[number(x) for x in xs] for xs in args] for args in request["bench"]]
            reps = range(request["reps"])
            start = time.perf_counter_ns()
            for _ in reps:
                for values, weights in cases:
                    mean(values, weights)
            reply = {"ns": time.perf_counter_ns() - start}
        else:
            reply = {"ok": text(mean(*[[number(x) for x in xs] for xs in request["args"]]))}
        print(json.dumps(reply), flush=True)
