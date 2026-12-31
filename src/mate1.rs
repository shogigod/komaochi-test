//! Analytic mate-in-one by escape-square coverage.

use crate::{
    KING, Move, Position, SHITATE, UWATE, apply, cell_kind, cell_owner, cell_promoted, file_of,
    has_any_non_king_move, has_king_escape, is_attacked_override, on_board, piece_attacks_override,
    rank_of, sq,
};

// Attack geometry as 81-bit masks in u128: the prefilter
// below runs per move per mate-in-1 call (315k calls at
// depth 12), and a mask superset test replaces a loop over
// escapes with step/slide table scans. Bit s is square s.
// ATTACK_MASK[kind][promoted][from] ignores blockers, exactly
// can_attack; a unit test pins the two equal everywhere, so
// the survivor set is unchanged by construction.
static ATTACK_MASK: [[[u128; 81]; 2]; 9] = build_attack_masks();
// Squares sharing a file, rank, or diagonal with each square:
// a discovered attack can only cover an aligned escape.
static ALIGNED_MASK: [u128; 81] = build_aligned_masks();

const fn build_attack_masks() -> [[[u128; 81]; 2]; 9] {
    let mut table = [[[0u128; 81]; 2]; 9];
    let mut kind = 0;
    while kind < 9 {
        let mut promoted = 0;
        while promoted < 2 {
            let mut from = 0;
            while from < 81 {
                let mut mask = 0u128;
                let mut to = 0;
                while to < 81 {
                    let df = to % 9 - from % 9;
                    let dr = to / 9 - from / 9;
                    if geometry_attacks(kind as u8, promoted == 1, df, dr) {
                        mask |= 1u128 << to as u32;
                    }
                    to += 1;
                }
                table[kind as usize][promoted as usize][from as usize] = mask;
                from += 1;
            }
            promoted += 1;
        }
        kind += 1;
    }
    table
}

const fn build_aligned_masks() -> [u128; 81] {
    let mut table = [0u128; 81];
    let mut from = 0;
    while from < 81 {
        let mut mask = 0u128;
        let mut to = 0;
        while to < 81 {
            let df: i32 = to % 9 - from % 9;
            let dr: i32 = to / 9 - from / 9;
            if df == 0 || dr == 0 || df.abs() == dr.abs() {
                mask |= 1u128 << to as u32;
            }
            to += 1;
        }
        table[from as usize] = mask;
        from += 1;
    }
    table
}

// Step and slide geometry by kind, shitate perspective,
// mirroring attacks::steps and attacks::slides. Kinds:
// 1 pawn, 2 lance, 3 knight, 4 silver, 5 gold, 6 bishop,
// 7 rook, 8 king.
const fn geometry_attacks(kind: u8, promoted: bool, df: i32, dr: i32) -> bool {
    // Gold steps: promoted minor pieces and gold itself.
    let gold = (dr == -1 && df >= -1 && df <= 1)
        || (dr == 0 && (df == -1 || df == 1))
        || (df == 0 && dr == 1);
    if promoted && (kind == 1 || kind == 2 || kind == 3 || kind == 4) {
        return gold;
    }
    let step = match kind {
        1 => df == 0 && dr == -1,
        3 => (df == -1 || df == 1) && dr == -2,
        4 => (dr == -1 && df >= -1 && df <= 1) || (dr == 1 && (df == -1 || df == 1)),
        5 => gold,
        8 => df >= -1 && df <= 1 && dr >= -1 && dr <= 1 && (df != 0 || dr != 0),
        6 if promoted => (df == 0 && (dr == -1 || dr == 1)) || (dr == 0 && (df == -1 || df == 1)),
        7 if promoted => (df == -1 || df == 1) && (dr == -1 || dr == 1),
        _ => false,
    };
    let slide = match kind {
        2 if !promoted => df == 0 && dr < 0,
        6 => df != 0 && df.abs() == dr.abs(),
        7 => (df == 0) != (dr == 0),
        _ => false,
    };
    step || slide
}

// Exact mate-in-1 test without recursing into depth-0
// children (78% of depth-12 nodes were those leaves).
// U = the uwate king's currently legal escape squares. A
// shitate move mates only if every u in U stops being an
// escape: u is not attacked now, so new coverage comes only
// from the moved piece, a discovered sliding attack through
// the vacated square, or landing on u defended (landing
// undefended lets the king capture; the landing piece's
// defence must survive the move, including when its sole
// defender was the moving piece's origin square). Moves
// failing coverage are rejected without a child node;
// survivors get the full legal-reply test, which also
// covers stalemate (no legal move loses, check or not),
// defender drops/other pieces, and squares that were
// defended only by the vacated piece.
pub(crate) fn mate_in_1(
    pos: &Position,
    king: usize,
    moves: &[Move],
    stats: &mut (u64, u64),
) -> bool {
    stats.0 += 1;
    let (kf, kr) = (file_of(king), rank_of(king));
    let mut escapes = [0usize; 8];
    let mut n_escapes = 0;
    let mut escape_mask = 0u128;
    for df in -1..=1 {
        for dr in -1..=1 {
            if (df, dr) == (0, 0) || !on_board(kf + df, kr + dr) {
                continue;
            }
            let u = sq(kf + df, kr + dr);
            let dest = pos.board[u];
            if dest != 0 && (cell_owner(dest) == UWATE || cell_kind(dest) == KING) {
                continue;
            }
            if !is_attacked_override(pos, u, SHITATE, Some((king, u))) {
                escapes[n_escapes] = u;
                n_escapes += 1;
                escape_mask |= 1u128 << u;
            }
        }
    }
    'moves: for &mv in moves {
        // Geometric prefilter (over-approximate, no apply):
        // every escape must be landable-on, attackable from
        // the landing square by this piece kind, or aligned
        // with the vacated square for a discovered attack.
        // One mask superset test per move.
        let promoted = mv.promote() || mv.from().is_some_and(|f| cell_promoted(pos.board[f]));
        let mut covered =
            ATTACK_MASK[mv.kind() as usize][promoted as usize][mv.to()] | (1u128 << mv.to());
        if let Some(from) = mv.from() {
            covered |= ALIGNED_MASK[from];
        }
        if escape_mask & !covered != 0 {
            continue 'moves;
        }
        stats.1 += 1;
        let next = apply(pos, mv);
        for &u in &escapes[..n_escapes] {
            if u == mv.to() {
                // King captures the landing piece unless defended.
                if !is_attacked_override(&next, u, SHITATE, Some((king, u))) {
                    continue 'moves;
                }
            } else if piece_attacks_override(&next, mv.to(), u, Some((king, u))) {
                // Covered by the moved piece.
            } else if mv
                .from()
                .is_some_and(|from| ALIGNED_MASK[from] >> u & 1 == 1)
                && is_attacked_override(&next, u, SHITATE, Some((king, u)))
            {
                // Covered by a discovered attack.
            } else {
                continue 'moves;
            }
        }
        // Cheap verify first: king escape early-exits. Full
        // reply generation only when the king is trapped but
        // other defender pieces or drops might still move.
        if !has_king_escape(&next, king) && !has_any_non_king_move(&next) {
            return true;
        }
    }
    false
}

#[cfg(test)]
use crate::{slides, steps};

// Could a shitate piece of this kind on `from` attack `to`,
// ignoring blockers? Reference form for the mask pin below.
#[cfg(test)]
fn can_attack(kind: u8, promoted: bool, from: usize, to: usize) -> bool {
    let df = file_of(to) - file_of(from);
    let dr = rank_of(to) - rank_of(from);
    if steps(kind, promoted).contains(&(df, dr)) {
        return true;
    }
    slides(kind, promoted).iter().any(|&(sf, sr)| {
        df.signum() == sf && dr.signum() == sr && (sf == 0 || sr == 0 || df.abs() == dr.abs())
    })
}

#[cfg(test)]
mod tests {
    use super::{ALIGNED_MASK, ATTACK_MASK, can_attack};
    use crate::{file_of, rank_of};

    // Mask geometry equals the step/slide reference on every
    // kind, promotion, and square pair; aligned mask equals
    // file/rank/diagonal sharing. The prefilter survivor set
    // is therefore identical to the loop form it replaced.
    #[test]
    fn masks_match_reference_geometry() {
        for kind in 1..=8u8 {
            for promoted in [false, true] {
                for (from, mask) in ATTACK_MASK[kind as usize][promoted as usize]
                    .iter()
                    .enumerate()
                {
                    for to in 0..81 {
                        assert_eq!(
                            mask >> to & 1 == 1,
                            can_attack(kind, promoted, from, to),
                            "kind {kind} promoted {promoted} {from}->{to}"
                        );
                    }
                }
            }
        }
        for (from, mask) in ALIGNED_MASK.iter().enumerate() {
            for to in 0..81 {
                let aligned = file_of(from) == file_of(to)
                    || rank_of(from) == rank_of(to)
                    || (file_of(from) - file_of(to)).abs() == (rank_of(from) - rank_of(to)).abs();
                assert_eq!(mask >> to & 1 == 1, aligned);
            }
        }
    }
}
