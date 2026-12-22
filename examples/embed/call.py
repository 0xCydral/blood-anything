import ctypes

lib = ctypes.CDLL("./libembed.so")


class Mod(ctypes.Structure):
    _fields_ = [("value", ctypes.c_double), ("kind", ctypes.c_uint32), ("flags", ctypes.c_uint32)]


mods = (Mod * 3)((50.0, 1, 0), (9.0, 2, 0), (20.0, 1, 0))
starts = (ctypes.c_uint64 * 2)(0, 2)
out = (ctypes.c_double * 2)()
size = ctypes.c_size_t
lib.embed_totals.restype = ctypes.c_uint64
lib.embed_totals(mods, size(3), starts, size(2), out, size(2))
if lib.blood_cdylib_last_trap():
    raise RuntimeError("the port trapped; use the original")
print(out[0], out[1])
