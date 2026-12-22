"""A fee in basis points, rounded half to even."""
import json
import sys
import time


def fee(amount, bps):
    product = amount * bps
    whole, rest = divmod(product, 10000)
    if rest > 5000 or (rest == 5000 and whole % 2 == 1):
        whole += 1
    return whole


if __name__ == "__main__":
    for line in sys.stdin:
        request = json.loads(line)
        if "bench" in request:
            cases, reps = request["bench"], range(request["reps"])
            start = time.perf_counter_ns()
            for _ in reps:
                for args in cases:
                    fee(*args)
            reply = {"ns": time.perf_counter_ns() - start}
        else:
            reply = {"ok": fee(*request["args"])}
        print(json.dumps(reply), flush=True)
