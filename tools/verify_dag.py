#!/usr/bin/env python3
"""Independent verifier for an optimal-lines DAG JSON file.

Format (src/kingset/optimal.rs write_optimal_dag_json):
  {"dtm": N, "lines": "...", "nodes": N, "edges": N,
   "dag": {"<SFEN>|<remaining>": ["<USI>", ...], ...}}
Terminal positions (remaining 0) are not stored; an edge at
remaining 1 must land on a position with no legal moves.

Checked, with move generation from verify_strategy.py (own
SFEN parser / movegen / apply, no shared code with src/):
  * header dtm/lines/nodes/edges match the DAG body;
  * the root is the pinned 19-piece initial SFEN at
    remaining == dtm (overridable only for fixture tests);
  * every stored SFEN is in canonical form, its side to move
    matches remaining parity (uwate at even remaining), and
    1 <= remaining <= dtm;
  * every edge is a legal move in its node, moves are not
    duplicated, and no node has an empty move list;
  * every edge at remaining > 1 lands on a stored node at
    remaining - 1 (exact SFEN closure: a mirror image stored
    instead of the reached SFEN fails here);
  * every edge at remaining 1 lands on uwate to move with no
    legal moves (checkmate and stalemate counted separately;
    stalemate is a loss under this project's convention);
  * every stored node is reachable from the root;
  * the DP line count from the root equals header lines.

NOT checked: optimal-set completeness. That every listed
move is both-optimal and no both-optimal move is missing
cannot be verified without search; it rests on the solver
plus the exact18 disproof and the strategy-20 upper bound.

Usage: verify_dag.py optimal-dag.json
       verify_dag.py --self-test
Exit 0 on PASS, 1 on FAIL.
"""
import json
import os
import sys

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


def verify(data, root_sfen=INITIAL, dtm=20):
    """Return stats dict, or raise Fail with the first defect."""
    if data.get("dtm") != dtm:
        raise Fail(f"header dtm {data.get('dtm')!r} != {dtm}")
    dag = data.get("dag")
    if not isinstance(dag, dict) or not dag:
        raise Fail("dag missing or empty")
    if data.get("nodes") != len(dag):
        raise Fail(f"header nodes {data.get('nodes')!r} != {len(dag)}")
    edges = sum(len(v) for v in dag.values() if isinstance(v, list))
    if data.get("edges") != edges:
        raise Fail(f"header edges {data.get('edges')!r} != {edges}")
    root_key = f"{root_sfen}|{dtm}"
    if root_key not in dag:
        raise Fail(f"root node {root_key!r} not in dag")

    stats = {"nodes": len(dag), "edges": edges, "checkmate": 0,
             "stalemate": 0, "terminals": 0}
    counts = {}   # node key -> DP line count
    visited = set()

    def count(key):
        if key in counts:
            return counts[key]
        if key in visited:
            raise Fail(f"cycle through {key!r}")
        visited.add(key)
        sfen, rem = parse_key(key)
        if not 1 <= rem <= dtm:
            raise Fail(f"remaining out of range at {key!r}")
        board, turn, hands = vs.parse_sfen(sfen)
        if vs.to_sfen(board, turn, hands) != sfen:
            raise Fail(f"SFEN not canonical: {sfen!r}")
        want_turn = "w" if rem % 2 == 0 else "b"
        if turn != want_turn:
            raise Fail(f"turn {turn} != {want_turn} at {key!r}")
        moves = dag[key]
        if not isinstance(moves, list) or not moves:
            raise Fail(f"empty move list at {key!r}")
        if len(set(moves)) != len(moves):
            raise Fail(f"duplicate moves at {key!r}")
        legal = {vs.usi_of(m): m for m in vs.legal_moves(board, turn, hands)}
        total = 0
        for usi in moves:
            if usi not in legal:
                raise Fail(f"illegal move {usi!r} at {key!r}")
            nb, nt, nh = vs.apply(board, turn, hands, legal[usi])
            if rem == 1:
                if nt != "w":
                    raise Fail(f"terminal not uwate to move after {usi!r} at {key!r}")
                if vs.legal_moves(nb, nt, nh):
                    raise Fail(f"remaining-1 edge {usi!r} at {key!r} is not terminal")
                kx, ky = vs.king_pos(nb, nt)
                stats["terminals"] += 1
                if vs.attacked(nb, kx, ky, "b"):
                    stats["checkmate"] += 1
                else:
                    stats["stalemate"] += 1
                total += 1
            else:
                child = f"{vs.to_sfen(nb, nt, nh)}|{rem - 1}"
                if child not in dag:
                    raise Fail(f"child node missing: {child!r} (via {usi!r} at {key!r})")
                total += count(child)
        visited.discard(key)
        counts[key] = total
        return total

    # Recursion depth is dtm (20); node count does not deepen it.
    sys.setrecursionlimit(max(sys.getrecursionlimit(), dtm * 4 + 100))
    lines = count(root_key)
    if len(counts) != len(dag):
        raise Fail(f"{len(dag) - len(counts)} stored nodes unreachable from root")
    if str(lines) != str(data.get("lines")):
        raise Fail(f"DP lines {lines} != header lines {data.get('lines')!r}")
    stats["lines"] = lines
    return stats


# Fixture: uwate king steps into rook mate in 1 (two rook
# moves, promote or not). Hand-derived; see --self-test.
FIXTURE_ROOT = "6k2/3+P5/6+B2/9/9/9/PP1PPPPPP/2R6/LNSGKGSNL w -"
FIXTURE_CHILD = "5k3/3+P5/6+B2/9/9/9/PP1PPPPPP/2R6/LNSGKGSNL b -"
FIXTURE = {
    "dtm": 2, "lines": "2", "nodes": 2, "edges": 3,
    "dag": {FIXTURE_ROOT + "|2": ["3a4a"],
            FIXTURE_CHILD + "|1": ["7h7a+", "7h7a"]},
}


def self_test():
    import copy
    stats = verify(copy.deepcopy(FIXTURE), FIXTURE_ROOT, 2)
    assert stats == {"nodes": 2, "edges": 3, "checkmate": 2,
                     "stalemate": 0, "terminals": 2, "lines": 2}, stats

    def expect_fail(mutate, why):
        data = copy.deepcopy(FIXTURE)
        mutate(data)
        try:
            verify(data, FIXTURE_ROOT, 2)
        except Fail:
            return
        raise AssertionError(f"expected FAIL: {why}")

    expect_fail(lambda d: d.update(lines="3"), "wrong line count")
    expect_fail(lambda d: d.update(nodes=3), "wrong node count")
    expect_fail(lambda d: d.update(edges=2), "wrong edge count")
    expect_fail(lambda d: d.update(dtm=20), "wrong dtm")
    expect_fail(lambda d: d["dag"].update(
        {FIXTURE_ROOT + "|2": ["3a2a"]}), "non-terminal mate edge")
    expect_fail(lambda d: d["dag"].update(
        {FIXTURE_CHILD + "|1": ["7h7a", "7h7a"]}), "duplicate move")
    expect_fail(lambda d: d["dag"].update(
        {FIXTURE_CHILD + "|1": ["9i9h"]}), "illegal move")
    # Mirror-image child stored instead of the reached SFEN:
    # exact closure must reject it.
    def mirror_child(d):
        moves = d["dag"].pop(FIXTURE_CHILD + "|1")
        d["dag"]["3k5/5+P3/2+B6/9/9/9/PPPPPP1PP/6R2/LNSGKGSNL b -|1"] = moves
    expect_fail(mirror_child, "mirror child not closed")
    # Unreachable padding node.
    def pad(d):
        d["dag"][FIXTURE_CHILD + "|2"] = ["7h7a"]
        d["nodes"] = 3
        d["edges"] = 4
    expect_fail(pad, "unreachable node")
    print("self-test PASS (fixture lines=2 nodes=2 edges=3, "
          "9 corrupted variants rejected)")
    return 0


def main(argv):
    if argv[1:] == ["--self-test"]:
        return self_test()
    if len(argv) != 2:
        print(__doc__)
        return 2
    with open(argv[1]) as f:
        data = json.load(f)
    try:
        stats = verify(data)
    except Fail as e:
        print(f"FAIL {e}")
        return 1
    print(f"PASS dtm=20 lines={stats['lines']} nodes={stats['nodes']} "
          f"edges={stats['edges']} terminals={stats['terminals']} "
          f"checkmate={stats['checkmate']} stalemate={stats['stalemate']}")
    print("note: optimal-set completeness is not verified "
          "(requires search); see module docstring")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
