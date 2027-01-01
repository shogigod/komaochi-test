//! A5p king-safety override equivalence test.

use super::pseudo_moves_into;
use crate::{
    KING, apply, handicap, in_check_at, is_attacked_after_move, legal_moves,
};

// A5p: king safety after a move by board override (no
// apply() copy) must equal in_check_at on the applied
// position for every pseudo-legal move along random
// playouts, including king moves, captures, drops and
// positions already in check (all counted, nonzero).
#[test]
fn king_safety_override_matches_apply() {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let (mut checked, mut king_moves, mut captures, mut drops, mut in_check) =
        (0u64, 0u64, 0u64, 0u64, 0u64);
    for name in ["19", "10", "fu-sanbyo"] {
        for _ in 0..30 {
            let mut pos = handicap(name).unwrap();
            for _ in 0..80 {
                let moves = legal_moves(&pos);
                if moves.is_empty() {
                    break;
                }
                if let Some(king) = pos.king_square(pos.turn) {
                    in_check += u64::from(in_check_at(&pos, pos.turn, king));
                    let mut pseudo = Vec::new();
                    pseudo_moves_into(&pos, &mut pseudo);
                    for &mv in &pseudo {
                        let k = if mv.kind() == KING { mv.to() } else { king };
                        let want = in_check_at(&apply(&pos, mv), pos.turn, k);
                        assert_eq!(
                            is_attacked_after_move(&pos, k, 1 - pos.turn, mv),
                            want,
                            "{mv:?}"
                        );
                        checked += 1;
                        king_moves += u64::from(mv.kind() == KING);
                        captures += u64::from(pos.board[mv.to()] != 0);
                        drops += u64::from(mv.from().is_none());
                    }
                }
                pos = apply(&pos, moves[(next() as usize) % moves.len()]);
            }
        }
    }
    assert!(
        checked > 10_000 && king_moves > 100 && captures > 100 && drops > 100 && in_check > 10,
        "{checked} {king_moves} {captures} {drops} {in_check}"
    );
}
