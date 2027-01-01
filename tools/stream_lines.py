#!/usr/bin/env python3
"""Stream every both-optimal line from an optimal-lines DAG.

Reads the DAG JSON written by src/kingset/optimal.rs (same
format as tools/verify_dag.py), first recomputes the line
count by DP and refuses to stream unless it equals the
header, then writes one line per row (space-joined USI
moves) while hashing the exact bytes written. Lines are
never collected in memory: only the DAG adjacency (node ->
child keys) is held, so memory is O(nodes + edges), not
O(lines). Move application uses verify_strategy.py (own
SFEN parser / movegen / apply, no shared code with src/);
child keys are derived once during the DP pass and reused
while streaming.

Move order within a node is sorted lexicographically, so
the output bytes (and SHA-256) are deterministic for a
given DAG regardless of the order moves were stored in.

This tool does not verify legality of terminals, parity,
reachability, or optimal-set completeness; run
tools/verify_dag.py for structural verification first.
It does reject a missing child node, a header/body count
mismatch, and a DP count that disagrees with the header.

Usage: stream_lines.py optimal-dag.json lines.txt
       stream_lines.py --self-test
Exit 0 on success, 1 on a rejected DAG.
"""
import hashlib
import json
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import verify_strategy as vs  # noqa: E402

INITIAL = vs.INITIAL  # 19-piece handicap, uwate to move.


class Fail(Exception):
    pass


def parse_key(key):
    sfen, sep, rem = key.rpartition("|")
    if not sep or not rem.isdigit():
        raise Fail(f"bad node key: {key!r}")
    return sfen, int(rem)


def build_edges(data, root_sfen=INITIAL, dtm=20):
    """Return (root_key, edges, counts).

    edges[key] is a list of (usi, child_key or None) sorted
    by usi; child is None exactly at remaining 1 (terminal).
    counts[key] is the DP number of lines from that node.
    """
    if data.get("dtm") != dtm:
        raise Fail(f"header dtm {data.get('dtm')!r} != {dtm}")
    dag = data.get("dag")
    if not isinstance(dag, dict) or not dag:
        raise Fail("dag missing or empty")
    if data.get("nodes") != len(dag):
        raise Fail(f"header nodes {data.get('nodes')!r} != {len(dag)}")
    n_edges = sum(len(v) for v in dag.values() if isinstance(v, list))
    if data.get("edges") != n_edges:
        raise Fail(f"header edges {data.get('edges')!r} != {n_edges}")
    root_key = f"{root_sfen}|{dtm}"
    if root_key not in dag:
        raise Fail(f"root node {root_key!r} not in dag")

    # Remaining strictly decreases along every edge, so
    # processing nodes in ascending remaining order makes
    # every child count available before its parents.
    keys = sorted(dag, key=lambda k: parse_key(k)[1])
    edges = {}
    counts = {}
    for key in keys:
        sfen, rem = parse_key(key)
        if not 1 <= rem <= dtm:
            raise Fail(f"remaining out of range at {key!r}")
        moves = dag[key]
        if not isinstance(moves, list) or not moves:
            raise Fail(f"empty move list at {key!r}")
        if len(set(moves)) != len(moves):
            raise Fail(f"duplicate moves at {key!r}")
        board, turn, hands = vs.parse_sfen(sfen)
        legal = {vs.usi_of(m): m
                 for m in vs.legal_moves(board, turn, hands)}
        node_edges = []
        total = 0
        for usi in sorted(moves):
            if usi not in legal:
                raise Fail(f"illegal move {usi!r} at {key!r}")
            if rem == 1:
                node_edges.append((usi, None))
                total += 1
            else:
                nb, nt, nh = vs.apply(board, turn, hands, legal[usi])
                child = f"{vs.to_sfen(nb, nt, nh)}|{rem - 1}"
                if child not in dag:
                    raise Fail(f"child node missing: {child!r} "
                               f"(via {usi!r} at {key!r})")
                node_edges.append((usi, child))
                total += counts[child]
        edges[key] = node_edges
        counts[key] = total
    if str(counts[root_key]) != str(data.get("lines")):
        raise Fail(f"DP lines {counts[root_key]} != header "
                   f"lines {data.get('lines')!r}")
    return root_key, edges, counts


def stream(data, out, root_sfen=INITIAL, dtm=20):
    """Write all lines to binary file object `out`.

    Returns (lines_written, sha256_hex, first_move_counts).
    Iterative DFS with an explicit stack; only the current
    line prefix is held, never the set of lines.
    """
    root_key, edges, counts = build_edges(data, root_sfen, dtm)
    digest = hashlib.sha256()
    written = 0
    first_move_counts = {}
    # Stack entries: (node_key, next_edge_index). `prefix`
    # holds the moves chosen along the current path; its
    # length is always dtm - remaining(node_key).
    prefix = []
    stack = [(root_key, 0)]
    while stack:
        key, idx = stack[-1]
        node_edges = edges[key]
        if idx >= len(node_edges):
            stack.pop()
            if prefix:
                prefix.pop()
            continue
        stack[-1] = (key, idx + 1)
        usi, child = node_edges[idx]
        if child is None:
            line = " ".join(prefix + [usi]) + "\n"
            raw = line.encode("ascii")
            out.write(raw)
            digest.update(raw)
            written += 1
            first = prefix[0] if prefix else usi
            first_move_counts[first] = \
                first_move_counts.get(first, 0) + 1
        else:
            prefix.append(usi)
            stack.append((child, 0))
    if written != counts[root_key]:
        raise Fail(f"streamed {written} lines, DP count "
                   f"{counts[root_key]}")
    return written, digest.hexdigest(), first_move_counts


def self_test():
    import copy
    import verify_dag as vd

    data = copy.deepcopy(vd.FIXTURE)
    with tempfile.TemporaryFile() as f:
        written, sha, first = stream(data, f, vd.FIXTURE_ROOT, 2)
        f.seek(0)
        body = f.read()
    # Sorted move order: 7h7a before 7h7a+.
    expect = b"3a4a 7h7a\n3a4a 7h7a+\n"
    assert body == expect, body
    assert written == 2, written
    assert sha == hashlib.sha256(expect).hexdigest(), sha
    assert first == {"3a4a": 2}, first

    def expect_fail(mutate, why):
        bad = copy.deepcopy(vd.FIXTURE)
        mutate(bad)
        try:
            with tempfile.TemporaryFile() as f:
                stream(bad, f, vd.FIXTURE_ROOT, 2)
        except Fail:
            return
        raise AssertionError(f"expected Fail: {why}")

    expect_fail(lambda d: d.update(lines="3"), "wrong line count")
    expect_fail(lambda d: d.update(nodes=3), "wrong node count")
    expect_fail(lambda d: d.update(edges=2), "wrong edge count")
    def drop_child(d):
        d["dag"].pop(vd.FIXTURE_CHILD + "|1")
        d["nodes"] = 1
        d["edges"] = 1
    expect_fail(drop_child, "missing child")
    expect_fail(lambda d: d["dag"].update(
        {vd.FIXTURE_CHILD + "|1": ["7h7a", "7h7a"]}),
        "duplicate move")
    print("self-test PASS (fixture lines=2 streamed in sorted "
          "order, sha256 matches, 5 corrupted variants rejected)")
    return 0


def main(argv):
    if argv[1:] == ["--self-test"]:
        return self_test()
    if len(argv) != 3:
        print(__doc__)
        return 2
    with open(argv[1]) as f:
        data = json.load(f)
    try:
        with open(argv[2], "wb") as out:
            written, sha, first = stream(data, out)
    except Fail as e:
        print(f"FAIL {e}")
        return 1
    print(f"lines={written} sha256={sha} file={argv[2]}")
    for usi in sorted(first):
        print(f"first_move {usi} lines={first[usi]}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
