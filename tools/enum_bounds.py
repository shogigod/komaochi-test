#!/usr/bin/env python3
"""Inspect a KSENUM01 enumeration checkpoint without the solver.

Reports adjacency size and the proven-upper-bound (ub) /
disproven-lower-bound (lb) distribution of cached bounds, so
enumeration progress can be judged from a checkpoint snapshot
(copy or .bak) while production keeps running. The FNV-1a
trailer is verified; a corrupt file is a loud error.

Usage: enum_bounds.py <checkpoint.enum> [--json]
       enum_bounds.py --self-test
"""
import collections
import json
import struct
import sys

MAGIC = b"KSENUM01"
INF_UB = 0xFFFFFFFF


def fnv1a(data: bytes) -> int:
    h = 0xCBF29CE484222325
    for b in data:
        h = ((h ^ b) * 0x00000100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def parse(data: bytes) -> dict:
    if len(data) < 8 + 4 + 16 + 24 + 8 or data[:8] != MAGIC:
        raise ValueError("bad magic or truncated header")
    trailer, = struct.unpack_from("<Q", data, len(data) - 8)
    if trailer != fnv1a(data[:-8]):
        raise ValueError("checksum mismatch (corrupt/truncated)")
    off = 8
    dtm, = struct.unpack_from("<I", data, off)
    off += 4 + 16  # dtm, start key
    adj_len, bounds_len, counts_len = struct.unpack_from("<QQQ", data, off)
    off += 24
    adj_rem = collections.Counter()
    adj_moves = 0
    for _ in range(adj_len):
        _k1, _k2, rem, n = struct.unpack_from("<QQII", data, off)
        off += 24 + 4 * n
        adj_rem[rem] += 1
        adj_moves += n
    lb = collections.Counter()
    ub = collections.Counter()
    proven = disproven_only = 0
    for _ in range(bounds_len):
        _k1, _k2, u, l = struct.unpack_from("<QQIq", data, off)
        off += 28
        lb[l] += 1
        ub["inf" if u == INF_UB else u] += 1
        if u != INF_UB:
            proven += 1
        elif l >= 0:
            disproven_only += 1
    counts_rem = collections.Counter()
    for _ in range(counts_len):
        _k1, _k2, rem = struct.unpack_from("<QQI", data, off)
        off += 20 + 16
        counts_rem[rem] += 1
    if off != len(data) - 8:
        raise ValueError(f"length mismatch: parsed to {off}, file {len(data)}")
    return {
        "dtm": dtm,
        "adj": adj_len,
        "adj_moves": adj_moves,
        "adj_by_remaining": dict(sorted(adj_rem.items())),
        "bounds": bounds_len,
        "bounds_proven_ub": proven,
        "bounds_disproven_only": disproven_only,
        "lb_hist": {str(k): v for k, v in sorted(lb.items())},
        "ub_hist": {str(k): v for k, v in sorted(ub.items(), key=lambda x: str(x[0]))},
        "counts": counts_len,
        "counts_by_remaining": dict(sorted(counts_rem.items())),
        "bytes": len(data),
    }


def build_fixture() -> bytes:
    out = bytearray(MAGIC)
    out += struct.pack("<IQQ", 20, 11, 22)
    out += struct.pack("<QQQ", 1, 3, 1)
    out += struct.pack("<QQII", 1, 2, 20, 2) + struct.pack("<II", 100, 200)
    out += struct.pack("<QQIq", 3, 4, INF_UB, 12)
    out += struct.pack("<QQIq", 5, 6, 18, 16)
    out += struct.pack("<QQIq", 7, 8, INF_UB, -1)
    out += struct.pack("<QQI", 9, 10, 20) + (7).to_bytes(16, "little")
    out += struct.pack("<Q", fnv1a(bytes(out)))
    return bytes(out)


def self_test() -> None:
    r = parse(build_fixture())
    assert r["dtm"] == 20 and r["adj"] == 1 and r["adj_moves"] == 2
    assert r["bounds"] == 3 and r["bounds_proven_ub"] == 1
    assert r["bounds_disproven_only"] == 1
    assert r["lb_hist"] == {"-1": 1, "12": 1, "16": 1}, r["lb_hist"]
    assert r["counts"] == 1 and r["counts_by_remaining"] == {20: 1}
    bad = bytearray(build_fixture())
    bad[40] ^= 1
    try:
        parse(bytes(bad))
    except ValueError:
        pass
    else:
        raise AssertionError("corrupt fixture accepted")
    print("enum_bounds self-test PASS")


def main(argv) -> int:
    if argv[1:] == ["--self-test"]:
        self_test()
        return 0
    if len(argv) < 2:
        print(__doc__)
        return 2
    with open(argv[1], "rb") as f:
        result = parse(f.read())
    if "--json" in argv[2:]:
        print(json.dumps(result, sort_keys=True))
    else:
        for key, value in result.items():
            print(f"{key}={value}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
