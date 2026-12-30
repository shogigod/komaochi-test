#!/usr/bin/env python3
# Differential legal-move check: this package's independent
# Python move generation (verify_strategy.py) against the Rust
# legal_moves binary, over certificate positions, rule
# fixtures, and deterministic random playouts from the
# 19-piece initial position. A movegen defect shared by the
# solver and the Rust certificate test cannot pass both.
# Usage: differential_movegen.py [BIN] [PLAYOUT_POSITIONS]
# BIN defaults to target/release/legal_moves in the repo root.
import json
import os
import random
import subprocess
import sys

from verify_strategy import INITIAL, apply, legal_moves, parse_sfen, to_sfen, usi_of

# Rule fixtures: uchifuzume, nifu/dead drops, a pinned silver,
# double check, promoted sliders, uwate nifu, both hands.
FIXTURES = [
    "8k/9/6NG1/9/9/9/9/9/4K4 b PG",
    "4k4/9/9/9/9/9/4P4/9/4K4 b PN",
    "4r3k/9/9/9/9/9/9/4S4/4K4 b -",
    "4k4/4G4/4R4/9/9/9/9/9/4K4 w -",
    "4k4/9/9/9/4+R4/9/9/9/4K4 b -",
    "4k4/9/9/9/4+B4/9/9/9/4K4 b -",
    "4k4/9/4p4/9/9/9/9/9/4K4 w p",
    "4k4/9/9/9/9/9/9/9/4K4 b RBGSNLP2r2b2g2s2n2l2p",
    "k8/1G7/9/9/9/9/9/9/4K4 w -",
    "4k4/9/9/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w -",
]


def certificate_positions():
    path = os.path.join(os.path.dirname(__file__), "..", "docs", "strategy-20.json")
    cert = json.load(open(path))
    out = {cert["initial_sfen"]}
    out.update(cert["strategy"])
    # Every uwate reply position in the certificate tree too:
    # expand the strategy exactly as the verifier does.
    board, turn, hands = parse_sfen(cert["initial_sfen"])
    seen = set()

    def walk(board, turn, hands, plies):
        key = (to_sfen(board, turn, hands), plies)
        if key in seen or plies == 0:
            return
        seen.add(key)
        out.add(key[0])
        moves = legal_moves(board, turn, hands)
        if turn == "b":
            chosen = [m for m in moves if usi_of(m) == cert["strategy"].get(key[0])]
            if chosen:
                walk(*apply(board, turn, hands, chosen[0]), plies - 1)
        else:
            for mv in moves:
                walk(*apply(board, turn, hands, mv), plies - 1)

    walk(board, turn, hands, 20)
    return out


def playout_positions(count, seed=20261231):
    # Random legal playouts; captures and promotions are
    # weighted up so hands, drops and promoted pieces (the
    # movegen corners a bare-king line rarely reaches) occur.
    rng = random.Random(seed)
    out = set()
    while len(out) < count:
        board, turn, hands = parse_sfen(INITIAL)
        for _ in range(120):
            out.add(to_sfen(board, turn, hands))
            moves = legal_moves(board, turn, hands)
            if not moves or len(out) >= count:
                break
            weights = []
            for frm, (tx, ty), kind, promote in moves:
                w = 1.0
                if board[ty * 9 + tx]:
                    w += 6.0  # capture: creates hand pieces
                if promote:
                    w += 4.0
                if frm is None:
                    w += 3.0  # drop
                weights.append(w)
            mv = rng.choices(moves, weights)[0]
            board, turn, hands = apply(board, turn, hands, mv)
    return out


def main():
    repo = os.path.join(os.path.dirname(__file__), "..")
    binary = sys.argv[1] if len(sys.argv) > 1 else os.path.join(
        repo, "target", "release", "legal_moves"
    )
    playouts = int(sys.argv[2]) if len(sys.argv) > 2 else 4000
    groups = {
        "fixtures": set(FIXTURES),
        "certificate": certificate_positions(),
        "playouts": playout_positions(playouts),
    }
    positions = sorted(set().union(*groups.values()))
    proc = subprocess.run(
        [binary],
        input="\n".join(positions) + "\n",
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        print("FAIL: legal_moves binary:", proc.stderr.strip())
        return 1
    lines = proc.stdout.splitlines()
    if len(lines) != len(positions):
        print(f"FAIL: {len(lines)} output lines for {len(positions)} positions")
        return 1
    mismatches = 0
    total_moves = 0
    for sfen, line in zip(positions, lines):
        rust = set(line.split())
        board, turn, hands = parse_sfen(sfen)
        python = {usi_of(mv) for mv in legal_moves(board, turn, hands)}
        total_moves += len(python)
        if rust != python:
            mismatches += 1
            if mismatches <= 10:
                print(f"MISMATCH {sfen}")
                print(f"  rust-only:   {sorted(rust - python)}")
                print(f"  python-only: {sorted(python - rust)}")
    counts = " ".join(f"{name}={len(s)}" for name, s in groups.items())
    print(
        f"{'PASS' if mismatches == 0 else 'FAIL'} positions={len(positions)} "
        f"({counts}) moves={total_moves} mismatches={mismatches}"
    )
    return 0 if mismatches == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
