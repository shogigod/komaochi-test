#!/usr/bin/env python3
# Independent exact AND-OR mate search in Python, sharing no
# code with src/ (move generation from verify_strategy.py).
# Usage: verify_exact.py DEPTH [SFEN] [--checkpoint PATH]
#        [--every NODES] [--nodes CAP]
# Prints proven/disproven for mate within DEPTH plies, or
# unknown when the node cap aborts the search. Long runs
# checkpoint the memo to disk and resume from it: only
# bounds untainted by an ancestor repetition are ever stored,
# so a resumed memo is exact evidence, never a guess. A
# checkpoint for a different depth or root is refused.
import os
import pickle
import sys
import time

from verify_strategy import INITIAL, apply, legal_moves, parse_sfen, to_sfen

INF = 10**9


class Aborted(Exception):
    pass


def main():
    args = sys.argv[1:]
    depth = int(args[0])
    sfen = INITIAL
    checkpoint = None
    every = 200_000
    node_cap = 0
    i = 1
    while i < len(args):
        if args[i] == "--checkpoint":
            checkpoint = args[i + 1]
            i += 2
        elif args[i] == "--every":
            every = int(args[i + 1])
            i += 2
        elif args[i] == "--nodes":
            node_cap = int(args[i + 1])
            i += 2
        else:
            sfen = args[i]
            i += 1
    board, turn, hands = parse_sfen(sfen)
    memo = {}
    resumed = 0
    if checkpoint and os.path.exists(checkpoint):
        with open(checkpoint, "rb") as f:
            saved = pickle.load(f)
        if saved["depth"] != depth or saved["sfen"] != sfen:
            print(
                f"FAIL: checkpoint is for depth={saved['depth']} "
                f"sfen={saved['sfen']}, not depth={depth} sfen={sfen}"
            )
            return 2
        memo = saved["memo"]
        resumed = len(memo)
    nodes = 0
    last_saved = 0

    def save():
        if not checkpoint:
            return
        tmp = checkpoint + ".tmp"
        with open(tmp, "wb") as f:
            pickle.dump({"depth": depth, "sfen": sfen, "memo": memo}, f)
        os.replace(tmp, checkpoint)

    def solve(board, turn, hands, d, path):
        nonlocal nodes, last_saved
        nodes += 1
        if node_cap and nodes >= node_cap:
            raise Aborted
        if checkpoint and nodes - last_saved >= every:
            last_saved = nodes
            save()
        key = to_sfen(board, turn, hands)
        if key in path:
            return False, path.index(key)
        proven, disproven = memo.get(key, (None, None))
        if proven is not None and proven <= d:
            return True, INF
        if disproven is not None and disproven >= d:
            return False, INF
        moves = legal_moves(board, turn, hands)
        # Captures first for both sides: for uwate a capture
        # is the likeliest escape, for shitate the likeliest
        # mate. Ordering only; every move is still searched.
        moves.sort(key=lambda mv: board[mv[1][1] * 9 + mv[1][0]] != "", reverse=True)
        if not moves:
            result, dirty = turn == "w", INF
        elif d == 0:
            result, dirty = False, INF
        elif turn == "b":
            result, dirty = False, INF
            for mv in moves:
                child, cd = solve(*apply(board, turn, hands, mv), d - 1, path + [key])
                if child:
                    result, dirty = True, cd
                    break
                dirty = min(dirty, cd)
        else:
            result, dirty = True, INF
            for mv in moves:
                child, cd = solve(*apply(board, turn, hands, mv), d - 1, path + [key])
                if not child:
                    result, dirty = False, cd
                    break
                dirty = min(dirty, cd)
        # Store only bounds untainted by an ancestor repetition.
        if dirty >= len(path):
            if result:
                proven = d if proven is None else min(proven, d)
            else:
                disproven = d if disproven is None else max(disproven, d)
            memo[key] = (proven, disproven)
        return result, dirty

    start = time.time()
    try:
        result, _ = solve(board, turn, hands, depth, [])
    except Aborted:
        save()
        print(
            f"unknown depth={depth} nodes={nodes} memo={len(memo)} "
            f"resumed={resumed} aborted=node-cap time={time.time() - start:.2f}s"
        )
        return 3
    save()
    print(
        f"{'proven' if result else 'disproven'} depth={depth} "
        f"nodes={nodes} memo={len(memo)} resumed={resumed} "
        f"time={time.time() - start:.2f}s"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
