#!/usr/bin/env python3
# Independent verifier for a DTM<=N strategy certificate
# N and the initial SFEN are read from the certificate.
# Shares no code with src/: own SFEN parser, move generation, apply.
# Usage: verify_strategy.py docs/strategy-20.json
import json
import sys

# Board: list of 81 chars, index y*9+x; x=0 is file 9, y=0 is rank 1.
# Sente pieces uppercase, gote lowercase, promoted prefixed '+' in SFEN
# but stored here as e.g. '+P' / '+p' in a parallel list of strings.
INITIAL = "4k4/9/9/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w -"

STEP = {
    "P": [(0, -1)],
    "L": [],
    "N": [(-1, -2), (1, -2)],
    "S": [(-1, -1), (0, -1), (1, -1), (-1, 1), (1, 1)],
    "G": [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (0, 1)],
    "K": [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)],
    "B": [],
    "R": [],
}
SLIDE = {
    "L": [(0, -1)],
    "B": [(-1, -1), (1, -1), (-1, 1), (1, 1)],
    "R": [(0, -1), (0, 1), (-1, 0), (1, 0)],
}
PROMOTABLE = set("PLNSBR")


def parse_sfen(sfen):
    parts = sfen.split()
    board = [""] * 81
    y = 0
    for row in parts[0].split("/"):
        x = 0
        i = 0
        while i < len(row):
            c = row[i]
            if c.isdigit():
                x += int(c)
                i += 1
            elif c == "+":
                board[y * 9 + x] = "+" + row[i + 1]
                x += 1
                i += 2
            else:
                board[y * 9 + x] = c
                x += 1
                i += 1
        y += 1
    turn = parts[1]  # 'b' sente, 'w' gote
    hands = {"b": {}, "w": {}}
    if len(parts) > 2 and parts[2] != "-":
        i = 0
        while i < len(parts[2]):
            n = ""
            while i < len(parts[2]) and parts[2][i].isdigit():
                n += parts[2][i]
                i += 1
            c = parts[2][i]
            i += 1
            owner = "b" if c.isupper() else "w"
            hands[owner][c.upper()] = int(n or "1")
    return board, turn, hands


def to_sfen(board, turn, hands):
    rows = []
    for y in range(9):
        row, empty = "", 0
        for x in range(9):
            c = board[y * 9 + x]
            if not c:
                empty += 1
            else:
                if empty:
                    row += str(empty)
                    empty = 0
                row += c
        if empty:
            row += str(empty)
        rows.append(row)
    hand = ""
    for owner in "bw":
        for kind in "RBGSNLP":
            n = hands[owner].get(kind, 0)
            if n:
                hand += (str(n) if n > 1 else "") + (
                    kind if owner == "b" else kind.lower()
                )
    return "/".join(rows) + " " + turn + " " + (hand or "-")


def owner_of(c):
    return "b" if c[-1].isupper() else "w"


def moves_for(board, x, y):
    c = board[y * 9 + x]
    kind = c[-1].upper()
    promoted = c.startswith("+")
    sign = 1 if owner_of(c) == "b" else -1  # sente forward is -y
    steps = list(STEP[kind])
    slides = list(SLIDE.get(kind, []))
    if promoted and kind in "PLNS":
        steps = list(STEP["G"])
        slides = []
    if promoted and kind == "B":
        steps = [(0, -1), (0, 1), (-1, 0), (1, 0)]
    if promoted and kind == "R":
        steps = [(-1, -1), (1, -1), (-1, 1), (1, 1)]
    out = []
    for dx, dy in steps:
        nx, ny = x + dx, y + dy * sign
        if 0 <= nx < 9 and 0 <= ny < 9:
            out.append((nx, ny))
    for dx, dy in slides:
        nx, ny = x, y
        while True:
            nx += dx
            ny += dy * sign
            if not (0 <= nx < 9 and 0 <= ny < 9):
                break
            out.append((nx, ny))
            if board[ny * 9 + nx]:
                break
    return out


def attacked(board, tx, ty, by):
    for y in range(9):
        for x in range(9):
            c = board[y * 9 + x]
            if c and owner_of(c) == by and (tx, ty) in moves_for(board, x, y):
                return True
    return False


def king_pos(board, owner):
    target = "K" if owner == "b" else "k"
    i = board.index(target)
    return i % 9, i // 9


def pseudo_moves(board, turn, hands):
    # Yields (from_xy or None, to_xy, kind, promote).
    for y in range(9):
        for x in range(9):
            c = board[y * 9 + x]
            if not c or owner_of(c) != turn:
                continue
            kind = c[-1].upper()
            for nx, ny in moves_for(board, x, y):
                t = board[ny * 9 + nx]
                if t and owner_of(t) == turn:
                    continue
                if t and t[-1].upper() == "K":
                    continue
                zone = (ny <= 2 if turn == "b" else ny >= 6) or (
                    y <= 2 if turn == "b" else y >= 6
                )
                can_promote = kind in PROMOTABLE and not c.startswith("+") and zone
                # Dead-square rule binds unpromoted pieces only;
                # a tokin on rank 1 still moves as gold.
                dead = not c.startswith("+") and (
                    (kind in "PL" and (ny == 0 if turn == "b" else ny == 8))
                    or (kind == "N" and (ny <= 1 if turn == "b" else ny >= 7))
                )
                if can_promote:
                    yield (x, y), (nx, ny), kind, True
                if not dead:
                    yield (x, y), (nx, ny), kind, False
    for kind, n in hands[turn].items():
        if n <= 0:
            continue
        for y in range(9):
            for x in range(9):
                if board[y * 9 + x]:
                    continue
                if kind in "PL" and (y == 0 if turn == "b" else y == 8):
                    continue
                if kind == "N" and (y <= 1 if turn == "b" else y >= 7):
                    continue
                if kind == "P" and any(
                    board[yy * 9 + x] == ("P" if turn == "b" else "p")
                    for yy in range(9)
                ):
                    continue
                yield None, (x, y), kind, False


def apply(board, turn, hands, mv):
    frm, (tx, ty), kind, promote = mv
    board = list(board)
    hands = {o: dict(h) for o, h in hands.items()}
    captured = board[ty * 9 + tx]
    if captured:
        ck = captured[-1].upper()
        hands[turn][ck] = hands[turn].get(ck, 0) + 1
    if frm is None:
        hands[turn][kind] -= 1
        board[ty * 9 + tx] = kind if turn == "b" else kind.lower()
    else:
        c = board[frm[1] * 9 + frm[0]]
        board[frm[1] * 9 + frm[0]] = ""
        if promote and not c.startswith("+"):
            c = "+" + c
        board[ty * 9 + tx] = c
    return board, ("w" if turn == "b" else "b"), hands


def legal_moves(board, turn, hands, uchifuzume_check=True):
    out = []
    for mv in pseudo_moves(board, turn, hands):
        nb, nt, nh = apply(board, turn, hands, mv)
        kx, ky = king_pos(nb, turn)
        if attacked(nb, kx, ky, nt):
            continue
        # Uchifuzume: pawn drop mate is illegal.
        if uchifuzume_check and mv[0] is None and mv[2] == "P":
            okx, oky = king_pos(nb, nt)
            if attacked(nb, okx, oky, turn) and not legal_moves(
                nb, nt, nh, uchifuzume_check=False
            ):
                continue
        out.append(mv)
    return out


def usi_of(mv):
    frm, (tx, ty), kind, promote = mv
    dest = f"{9 - tx}{chr(ord('a') + ty)}"
    if frm is None:
        return f"{kind}*{dest}"
    return f"{9 - frm[0]}{chr(ord('a') + frm[1])}{dest}{'+' if promote else ''}"


INITIALS = {
    "19": INITIAL,
    "10": "4k4/9/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w -",
    "fu-sanbyo": "4k4/9/9/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w 3p",
}


def main():
    cert = json.load(open(sys.argv[1]))
    strategy = cert["strategy"]
    # The certificate does not get to name its own starting
    # position, rule convention, or terminal counts: the
    # initial SFEN is pinned by the handicap, stalemate-is-
    # loss is the convention this verifier implements, and
    # header counts are checked against the traversal below.
    # A certificate for an easier position, or one padded
    # with unreachable entries, fails here, not passes.
    expected_initial = INITIALS.get(cert.get("handicap"))
    if expected_initial is None or cert.get("initial_sfen") != expected_initial:
        print("FAIL: initial_sfen does not match the named handicap")
        sys.exit(1)
    if cert.get("stalemate_is_win") is not True:
        print("FAIL: stalemate_is_win must be true")
        sys.exit(1)
    board, turn, hands = parse_sfen(expected_initial)
    stats = {"nodes": 0, "checkmate": 0, "stalemate": 0}
    used = set()
    memo = {}

    def verify(board, turn, hands, plies):
        key = (to_sfen(board, turn, hands), plies)
        if key in memo:
            return memo[key]
        stats["nodes"] += 1
        moves = legal_moves(board, turn, hands)
        if not moves:
            kx, ky = king_pos(board, turn)
            if attacked(board, kx, ky, "w" if turn == "b" else "b"):
                stats["checkmate"] += 1
            else:
                stats["stalemate"] += 1
            result = turn == "w"
        elif plies == 0:
            result = False
        elif turn == "b":
            if key[0] in strategy:
                used.add(key[0])
            usi = strategy.get(key[0])
            chosen = [m for m in moves if usi_of(m) == usi]
            result = bool(chosen) and verify(*apply(board, turn, hands, chosen[0]), plies - 1)
            if not chosen:
                print("FAIL: no strategy move at", key[0], "want", usi)
        else:
            result = all(
                verify(*apply(board, turn, hands, m), plies - 1) for m in moves
            )
        memo[key] = result
        return result

    claim = cert.get("claim", "")
    if not claim.startswith("DTM <= ") or not claim[7:].isdigit():
        print("FAIL: claim must be 'DTM <= N'")
        sys.exit(1)
    depth = int(claim[7:])
    ok = verify(board, turn, hands, depth)
    # Header terminal counts and entry reachability are part
    # of the certificate: a pure-checkmate claim with a
    # stalemate terminal inside, or entries the strategy
    # never reaches, is a false certificate even when the
    # mate itself verifies.
    if cert.get("checkmate_terminals") != stats["checkmate"]:
        print("FAIL: checkmate_terminals header does not match traversal")
        ok = False
    if cert.get("stalemate_terminals") != stats["stalemate"]:
        print("FAIL: stalemate_terminals header does not match traversal")
        ok = False
    if used != set(strategy):
        print(
            f"FAIL: {len(strategy) - len(used)} strategy entries unreachable, "
            f"{len(used - set(strategy))} reached positions unlisted"
        )
        ok = False
    print(
        f"{'PASS' if ok else 'FAIL'} DTM<={depth} nodes={stats['nodes']} "
        f"checkmate_terminals={stats['checkmate']} "
        f"stalemate_terminals={stats['stalemate']} "
        f"strategy_entries={len(strategy)}"
    )
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
