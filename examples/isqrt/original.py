"""The largest integer whose square is not above n, by Newton's method."""
import json
import sys
import time


def isqrt(n):
    if n < 2:
        return n
    x = n
    y = x // 2 + x % 2
    while y < x:
        x = y
        y = (x + n // x) // 2
    return x


if __name__ == "__main__":
    for line in sys.stdin:
        request = json.loads(line)
        if "bench" in request:
            cases, reps = request["bench"], range(request["reps"])
            start = time.perf_counter_ns()
            for _ in reps:
                for args in cases:
                    isqrt(*args)
            reply = {"ns": time.perf_counter_ns() - start}
        else:
            reply = {"ok": isqrt(*request["args"])}
        print(json.dumps(reply), flush=True)
