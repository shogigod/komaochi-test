#!/usr/bin/env python3
"""
NOTE: legacy format only. This tool reads KSENUM01
enumeration checkpoints; the current solver writes
KSENUM02 (bundle cache added) and this tool cannot read
it. Kept for inspecting old checkpoint snapshots.

Merge two KSENUM01 enumeration checkpoints.

Preparation for splitting enumeration across processes
(e.g. one per rem19 subtree): each worker checkpoints its
own EnumState, and the results are merged here. Merge
semantics follow the state invariants in
src/kingset/enum_state.rs:

- header (dtm, start key) must match exactly;
- adjacency: union by (exact-orientation key, remaining);
  the same key with a different move set is a loud error
  (it would mean one worker enumerated a wrong set);
- bounds: ub = min (proven within ub), lb = max
  (disproven within lb); ub <= lb is a contradiction and
  a loud error, never silently kept;
- counts: union by (canonical key, remaining); differing
  counts for the same key are a loud error.

Output is deterministic (sorted keys), written atomically
(.tmp + fsync + rename), and inputs are never overwritten.
The FNV-1a trailer of each input is verified.

Usage: enum_merge.py <a.enum> <b.enum> <out.enum>
       enum_merge.py --self-test
"""
import os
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
    dtm, start1, start2 = struct.unpack_from("<IQQ", data, off)
    off += 4 + 16
    adj_len, bounds_len, counts_len = struct.unpack_from("<QQQ", data, off)
    off += 24
    adj = {}
    for _ in range(adj_len):
        k1, k2, rem, n = struct.unpack_from("<QQII", data, off)
        off += 24
        moves = struct.unpack_from(f"<{n}I", data, off) if n else ()
        off += 4 * n
        adj[(k1, k2, rem)] = tuple(moves)
    bounds = {}
    for _ in range(bounds_len):
        k1, k2, ub, lb = struct.unpack_from("<QQIq", data, off)
        off += 28
        bounds[(k1, k2)] = (ub, lb)
    counts = {}
    for _ in range(counts_len):
        k1, k2, rem = struct.unpack_from("<QQI", data, off)
        off += 20
        counts[(k1, k2, rem)] = int.from_bytes(data[off:off + 16], "little")
        off += 16
    if off != len(data) - 8:
        raise ValueError(f"length mismatch: parsed to {off}, file {len(data)}")
    return {"dtm": dtm, "start": (start1, start2),
            "adj": adj, "bounds": bounds, "counts": counts}


def merge(a: dict, b: dict) -> dict:
    if a["dtm"] != b["dtm"] or a["start"] != b["start"]:
        raise ValueError(
            f"header mismatch: dtm {a['dtm']} vs {b['dtm']}, "
            f"start {a['start']} vs {b['start']}")
    adj = dict(a["adj"])
    for key, moves in b["adj"].items():
        if key in adj and set(adj[key]) != set(moves):
            raise ValueError(f"adjacency conflict at {key}: "
                             f"{adj[key]} vs {moves}")
        adj.setdefault(key, moves)
    bounds = dict(a["bounds"])
    for key, (ub, lb) in b["bounds"].items():
        if key in bounds:
            ub = min(ub, bounds[key][0])
            lb = max(lb, bounds[key][1])
        if ub <= lb:
            raise ValueError(f"bounds contradiction at {key}: "
                             f"proven within {ub}, disproven within {lb}")
        bounds[key] = (ub, lb)
    for key, (ub, lb) in bounds.items():
        if ub <= lb:
            raise ValueError(f"bounds contradiction at {key}: "
                             f"proven within {ub}, disproven within {lb}")
    counts = dict(a["counts"])
    for key, count in b["counts"].items():
        if key in counts and counts[key] != count:
            raise ValueError(f"count conflict at {key}: "
                             f"{counts[key]} vs {count}")
        counts.setdefault(key, count)
    return {"dtm": a["dtm"], "start": a["start"],
            "adj": adj, "bounds": bounds, "counts": counts}


def serialize(st: dict) -> bytes:
    out = bytearray(MAGIC)
    out += struct.pack("<IQQ", st["dtm"], *st["start"])
    out += struct.pack("<QQQ", len(st["adj"]), len(st["bounds"]),
                       len(st["counts"]))
    for (k1, k2, rem), moves in sorted(st["adj"].items()):
        out += struct.pack("<QQII", k1, k2, rem, len(moves))
        out += struct.pack(f"<{len(moves)}I", *moves)
    for (k1, k2), (ub, lb) in sorted(st["bounds"].items()):
        out += struct.pack("<QQIq", k1, k2, ub, lb)
    for (k1, k2, rem), count in sorted(st["counts"].items()):
        out += struct.pack("<QQI", k1, k2, rem)
        out += count.to_bytes(16, "little")
    out += struct.pack("<Q", fnv1a(bytes(out)))
    return bytes(out)


def fixture(adj, bounds, counts, dtm=20, start=(11, 22)) -> bytes:
    return serialize({"dtm": dtm, "start": start,
                      "adj": adj, "bounds": bounds, "counts": counts})


def expect_error(fn, what: str) -> None:
    try:
        fn()
    except ValueError:
        return
    raise AssertionError(f"{what} accepted")


def self_test() -> None:
    a = parse(fixture({(1, 2, 20): (100, 200)},
                      {(3, 4): (INF_UB, 12), (5, 6): (18, 16)},
                      {(9, 10, 20): 7}))
    b = parse(fixture({(1, 2, 20): (200, 100), (7, 8, 19): (300,)},
                      {(3, 4): (14, 10), (5, 6): (INF_UB, 16)},
                      {(9, 10, 20): 7, (1, 1, 19): 3}))
    m = merge(a, b)
    assert m["adj"][(7, 8, 19)] == (300,) and len(m["adj"]) == 2
    assert m["bounds"][(3, 4)] == (14, 12)  # ub min, lb max
    assert m["bounds"][(5, 6)] == (18, 16)
    assert m["counts"][(1, 1, 19)] == 3 and len(m["counts"]) == 2
    # Round-trip and idempotence: merge(x, x) == x content.
    assert parse(serialize(m)) == m
    assert merge(m, parse(serialize(m))) == m
    # Conflicts are loud.
    bad_adj = parse(fixture({(1, 2, 20): (100,)}, {}, {}))
    expect_error(lambda: merge(a, bad_adj), "adjacency conflict")
    bad_count = parse(fixture({}, {}, {(9, 10, 20): 8}))
    expect_error(lambda: merge(a, bad_count), "count conflict")
    contra = parse(fixture({}, {(3, 4): (12, -1)}, {}))
    expect_error(lambda: merge(a, contra), "bounds contradiction")
    other = parse(fixture({}, {}, {}, dtm=18))
    expect_error(lambda: merge(a, other), "header mismatch")
    corrupt = bytearray(fixture({}, {(3, 4): (INF_UB, 12)}, {}))
    corrupt[40] ^= 1
    expect_error(lambda: parse(bytes(corrupt)), "corrupt input")
    print("enum_merge self-test PASS")


def main(argv) -> int:
    if argv[1:] == ["--self-test"]:
        self_test()
        return 0
    if len(argv) != 4:
        print(__doc__)
        return 2
    paths = [os.path.abspath(p) for p in argv[1:]]
    if paths[2] in paths[:2]:
        print("refusing to overwrite an input", file=sys.stderr)
        return 2
    states = []
    for path in paths[:2]:
        with open(path, "rb") as f:
            states.append(parse(f.read()))
    merged = merge(*states)
    data = serialize(merged)
    tmp = paths[2] + ".tmp"
    with open(tmp, "wb") as f:
        f.write(data)
        f.flush()
        os.fsync(f.fileno())
    os.rename(tmp, paths[2])
    print(f"merged adj={len(merged['adj'])} "
          f"bounds={len(merged['bounds'])} "
          f"counts={len(merged['counts'])} bytes={len(data)} "
          f"-> {paths[2]}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
