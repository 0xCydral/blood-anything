"""Find the most similar words ("did you mean ...?") with the Blood library `closest`.

Build the library first:
    Windows: blood build closest --emit cdylib -o closest.dll
    Linux:   blood build closest --emit cdylib -o libclosest.so
"""
import ctypes
import sys
from itertools import accumulate
from pathlib import Path

OK = 1
PROBLEMS = {2: "bad offsets", 3: "text is not UTF-8", 4: "too little room for the results"}
LARGEST_U32 = 2**32 - 1


class Match(ctypes.Structure):
    _fields_ = [("index", ctypes.c_uint32), ("distance", ctypes.c_uint32)]


_file = "closest.dll" if sys.platform == "win32" else "libclosest.so"
_lib = ctypes.CDLL(str(Path(__file__).resolve().with_name(_file)))
_lib.closest_find.restype = ctypes.c_uint32
_lib.closest_find.argtypes = [
    ctypes.c_char_p, ctypes.c_size_t,  # word
    ctypes.c_char_p, ctypes.c_size_t,  # text
    ctypes.POINTER(ctypes.c_uint32), ctypes.c_size_t,  # offsets
    ctypes.c_uint32, ctypes.c_uint32,  # max_distance, limit
    ctypes.POINTER(Match), ctypes.c_size_t,  # out
    ctypes.POINTER(ctypes.c_uint32), ctypes.c_size_t,  # out_count
]


def find_raw(word, text, offsets, max_distance, limit, room):
    """Call the library with bytes and offsets as they are. Returns the status and the matches."""
    out, count = (Match * room)(), (ctypes.c_uint32 * 1)()
    status = _lib.closest_find(
        word, len(word), text, len(text), (ctypes.c_uint32 * len(offsets))(*offsets), len(offsets),
        max_distance, limit, out, room, count, 1)
    # A trap also returns 0, and only this call tells what happened.
    if _lib.blood_cdylib_last_trap():
        raise RuntimeError("closest_find trapped")
    return status, [(match.index, match.distance) for match in out[:count[0]]]


def closest(word, candidates, limit=3, max_distance=2):
    """Return up to `limit` pairs (index, distance), nearest first, none beyond `max_distance`."""
    # ctypes would silently turn -1 into a very large number.
    if not (0 <= limit <= LARGEST_U32 and 0 <= max_distance <= LARGEST_U32):
        raise ValueError("limit and max_distance must be between 0 and 2**32 - 1")
    words = [candidate.encode() for candidate in candidates]
    offsets = [0, *accumulate(map(len, words))]
    status, matches = find_raw(
        word.encode(), b"".join(words), offsets, max_distance, limit, min(limit, len(words)))
    if status != OK:
        raise ValueError(PROBLEMS.get(status, f"unknown status {status}"))
    return matches


if __name__ == "__main__":
    commands = ["status", "start", "stop", "señal", "restart"]
    for typed in ["statr", "senal", "xyzzy"]:
        names = [f"{commands[index]} ({distance})" for index, distance in closest(typed, commands)]
        print(typed, "->", ", ".join(names) or "nothing similar")
