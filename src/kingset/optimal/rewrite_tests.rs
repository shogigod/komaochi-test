//! Bundling and strategy-seed tests.
use super::*;

    // Strategy certificate: parse + audit the published
    // JSON, and confirm every rem=19 node has the same
    // strategy reply seeded with ub=18 in enumeration.
    #[test]
    fn strategy_certificate_parse_audit_seed() {
        let text = std::fs::read_to_string("docs/strategy-20.json").unwrap();
        let strategy = crate::parse_strategy_json(&text).expect("parse");
        assert_eq!(strategy.len(), 241);
        let start = crate::handicap("19").unwrap();
        let audit = crate::audit_strategy(&start, 20, &strategy).expect("audit");
        assert_eq!(audit.checkmate_terminals, 21);
        assert_eq!(audit.stalemate_terminals, 0);
        for mv in legal_moves(&start) {
            let node = apply(&start, mv);
            let reply = strategy.get(&node).expect("strategy reply at rem19");
            assert_eq!(reply.to_usi(), "2h7h");
        }
    }
    // Bundling soundness differential: whenever
    // bundle_escape fires on a random near-5a position,
    // the child must really be disproven within
    // remaining-1 by the legacy solver.
    #[test]
    fn bundle_escape_sound_random() {
        let mut seed = 0x4528_21e6_38d0_1377u64;
        let mut rnd = move || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed };
        let kinds = [crate::PAWN, crate::SILVER, crate::GOLD, crate::BISHOP, crate::ROOK];
        let (mut fired, mut checked) = (0usize, 0usize);
        for _ in 0..400 {
            let mut pos = Position::empty();
            pos.turn = crate::SHITATE;
            pos.board[76] = crate::cell(crate::KING, crate::SHITATE, false);
            // Uwate king next to 5a (square 4).
            let k = [3usize, 5, 12, 13, 14][(rnd() % 5) as usize];
            pos.board[k] = crate::cell(crate::KING, UWATE, false);
            for _ in 0..(4 + rnd() % 7) {
                let s = (rnd() % 81) as usize;
                if pos.board[s] == 0 && s != 4 {
                    pos.board[s] = crate::cell(kinds[(rnd() % 5) as usize], crate::SHITATE, rnd() % 3 == 0);
                }
            }
            let mut ks = KingSet::new();
            for mv in legal_moves(&pos) {
                checked += 1;
                if ks.bundle_escape(None, &pos, mv, 5) {
                    fired += 1;
                    let child = apply(&pos, mv);
                    let mut legacy = crate::MateSolver::new();
                    assert_ne!(legacy.prove_within_loaded(&child, 4),
                        SearchOutcome::Proven,
                        "bundle unsound: {} {}", pos.to_sfen(), mv.to_usi());
                }
            }
        }
        assert!(checked > 1000 && fired > 0, "checked={checked} fired={fired}");
    }
