#!/usr/bin/env python3
# Independent exact AND-OR mate search in Python, sharing no
# code with src/ (move generation from verify_strategy.py).
# Usage: verify_exact.py DEPTH [SFEN]
# Prints proven/disproven for mate within DEPTH plies.
import sys
import time

from verify_strategy import INITIAL, apply, legal_moves, parse_sfen, to_sfen

INF = 10**9


def main():
    depth = int(sys.argv[1])
    sfen = sys.argv[2] if len(sys.argv) > 2 else INITIAL
    board, turn, hands = parse_sfen(sfen)
    memo = {}
    nodes = 0

    def solve(board, turn, hands, d, path):
        nonlocal nodes
        nodes += 1
        key = to_sfen(board, turn, hands)
        if key in path:
            return False, path.index(key)
        proven, disproven = memo.get(key, (None, None))
        if proven is not None and proven <= d:
            return True, INF
        if disproven is not None and disproven >= d:
            return False, INF
        moves = legal_moves(board, turn, hands)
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
    result, _ = solve(board, turn, hands, depth, [])
    print(
        f"{'proven' if result else 'disproven'} depth={depth} "
        f"nodes={nodes} memo={len(memo)} time={time.time() - start:.2f}s"
    )


if __name__ == "__main__":
    main()
