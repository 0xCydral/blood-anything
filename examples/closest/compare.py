"""Compare both callers with a plain Python version on random cases: python compare.py"""
import json
import random
import subprocess
from functools import cache
from pathlib import Path

from closest import closest, find_raw

HERE = Path(__file__).resolve().parent
LETTERS = "abcé\u0301ñß漢字😀👍\0 "
LARGE = 2**32 - 1


def reference_distance(a, b):
    @cache
    def upto(i, j):
        if i == 0 or j == 0:
            return i + j
        ways = [upto(i - 1, j) + 1, upto(i, j - 1) + 1, upto(i - 1, j - 1) + (a[i - 1] != b[j - 1])]
        if i > 1 and j > 1 and a[i - 2:i] == b[j - 1] + b[j - 2]:
            ways.append(upto(i - 2, j - 2) + 1)
        return min(ways)
    return upto(len(a), len(b))


def reference_closest(word, candidates, limit, max_distance):
    pairs = [(i, reference_distance(word, c)) for i, c in enumerate(candidates)]
    return sorted((p for p in pairs if p[1] <= max_distance), key=lambda p: p[1])[:limit]


def reference_status(word, text, offsets, limit, room):
    if not offsets or offsets[0] != 0 or offsets[-1] != len(text) or offsets != sorted(offsets):
        return 2
    if room < min(limit, len(offsets) - 1):
        return 4
    try:
        for part in [word, *(text[a:b] for a, b in zip(offsets, offsets[1:]))]:
            part.decode()
    except UnicodeDecodeError:
        return 3
    return 1


def random_word(rng, longest=8):
    return "".join(rng.choices(LETTERS, k=rng.randint(0, longest)))


def good_case(rng):
    # Few different letters and short words, so that ties and swaps are common.
    word = random_word(rng)
    near = ["".join(rng.sample(word, len(word))) for _ in range(rng.randint(0, 4))]
    candidates = near + [random_word(rng) for _ in range(rng.randint(0, 12))]
    rng.shuffle(candidates)
    return [word, candidates, rng.choice([0, 1, 3, 20, LARGE]), rng.choice([0, 1, 2, 4, 8, LARGE])]


def raw_case(rng):
    """Valid input with, most of the time, one thing broken."""
    word, candidates, limit, max_distance = good_case(rng)
    parts = [c.encode() for c in candidates]
    word, text, offsets = word.encode(), bytearray(b"".join(parts)), [0]
    for part in parts:
        offsets.append(offsets[-1] + len(part))
    room = min(limit, len(parts))
    broken = rng.choice(["nothing", "offset", "no offsets", "byte", "word", "room"])
    if broken == "offset":
        offsets[rng.randrange(len(offsets))] = rng.choice([0, 1, 2, 5, len(text), len(text) + 1, LARGE])
    elif broken == "no offsets":
        offsets = []
    elif broken == "byte" and text:
        text[rng.randrange(len(text))] = rng.choice([0x80, 0xC3, 0xED, 0xFF])
    elif broken == "word":
        word += rng.choice([b"\xff", b"\xc3", b"\xed\xa0\x80", b"\xc0\x80"])
    elif broken == "room" and room:
        room = rng.randrange(room)
    return [list(word), list(text), offsets, max_distance, limit, room]


def raw_answer(case):
    word, text, offsets, max_distance, limit, room = case
    word, text = bytes(word), bytes(text)
    status = reference_status(word, text, offsets, limit, room)
    if status != 1:
        return status, []
    candidates = [text[a:b].decode() for a, b in zip(offsets, offsets[1:])]
    return status, reference_closest(word.decode(), candidates, limit, max_distance)


def node_answers(good, raw):
    result = subprocess.run(
        ["node", str(HERE / "compare.mjs")], input=json.dumps({"good": good, "raw": raw}),
        capture_output=True, encoding="utf-8", check=True)
    answers = json.loads(result.stdout)
    pairs = lambda matches: [(m["index"], m["distance"]) for m in matches]
    return [pairs(m) for m in answers["good"]], [(a["status"], pairs(a["matches"])) for a in answers["raw"]]


def main():
    rng = random.Random(1)
    good = [good_case(rng) for _ in range(2000)]
    raw = [raw_case(rng) for _ in range(2000)]
    expected = [reference_closest(*case) for case in good]
    expected_raw = [raw_answer(case) for case in raw]

    node_good, node_raw = node_answers(good, raw)
    assert [closest(*case) for case in good] == expected
    assert [find_raw(bytes(w), bytes(t), *rest) for w, t, *rest in raw] == expected_raw
    assert node_good == expected
    assert node_raw == expected_raw

    found = sum(1 for answer in expected if answer)
    statuses = [status for status, _ in expected_raw]
    counts = ", ".join(f"status {s}: {statuses.count(s)}" for s in (1, 2, 3, 4))
    print(f"Python and Node.js agree with the reference: {len(good)} word lists ({found} with matches)")
    print(f"and {len(raw)} raw inputs ({counts})")


if __name__ == "__main__":
    main()
