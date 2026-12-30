// 公開された20手手順 20-ply upper-bound certificate for the 19-piece handicap.
// Fixed shitate moves on even plies 2..=16, then exhaustive search
// for the last three plies against every uwate reply. Emits the
// complete strategy as JSON (SFEN -> USI) for independent checking.
use komaochi_test::*;
use std::collections::BTreeMap;

// Fixed shitate moves: 78R 76P 75P 74P 73P+ 72+P 73R+ 33B+.
const FIXED: [&str; 8] = [
    "2h7h", "7g7f", "7f7e", "7e7d", "7d7c+", "7c7b", "7h7c+", "8h3c+",
];

// Parse a USI move against the legal move list.
fn parse_usi(pos: &Position, usi: &str) -> Option<Move> {
    legal_moves(pos).into_iter().find(|mv| mv.to_usi() == usi)
}

struct Cert {
    strategy: BTreeMap<String, String>,
    nodes: u64,
    stalemate_terminals: u64,
    checkmate_terminals: u64,
    king_squares_17: std::collections::BTreeSet<String>,
    memo: std::collections::HashMap<(String, u32), bool>,
}

// Solve the tail: sente to move with `plies` left (even, >= 2),
// recording the chosen move; returns true iff mate is forced.
fn solve_tail(cert: &mut Cert, pos: &Position, plies: u32) -> bool {
    cert.nodes += 1;
    let key = (pos.to_sfen(), plies);
    if let Some(&hit) = cert.memo.get(&key) {
        return hit;
    }
    let result = solve_tail_uncached(cert, pos, plies);
    cert.memo.insert(key, result);
    result
}

fn solve_tail_uncached(cert: &mut Cert, pos: &Position, plies: u32) -> bool {
    // Prefer a pure checkmate subtree over stalemate-dependent wins.
    let mut fallback: Option<Move> = None;
    for mv in legal_moves(pos) {
        let stale_before = cert.stalemate_terminals;
        let next = apply(pos, mv);
        if mate_after(cert, &next, plies - 1) {
            if cert.stalemate_terminals == stale_before {
                cert.strategy.insert(pos.to_sfen(), mv.to_usi());
                return true;
            }
            fallback.get_or_insert(mv);
        }
    }
    if let Some(mv) = fallback {
        cert.strategy.insert(pos.to_sfen(), mv.to_usi());
        return true;
    }
    false
}

// Uwate to move with `plies` left after a shitate move.
fn mate_after(cert: &mut Cert, pos: &Position, plies: u32) -> bool {
    cert.nodes += 1;
    let replies = legal_moves(pos);
    if replies.is_empty() {
        if in_check(pos, GOTE) {
            cert.checkmate_terminals += 1;
        } else {
            cert.stalemate_terminals += 1;
        }
        return true;
    }
    if plies == 0 {
        return false;
    }
    // Every uwate reply must still lose; sente replies at plies-1.
    replies.iter().all(|&reply| {
        let next = apply(pos, reply);
        plies >= 2 && solve_tail(cert, &next, plies - 1)
    })
}

// Traverse the recorded strategy, counting terminal kinds.
fn recount(
    cert: &mut Cert,
    pos: &Position,
    plies: u32,
    seen: &mut std::collections::HashSet<(String, u32)>,
) {
    if !seen.insert((pos.to_sfen(), plies)) {
        return;
    }
    let moves = legal_moves(pos);
    if moves.is_empty() {
        if in_check(pos, GOTE) {
            cert.checkmate_terminals += 1;
        } else {
            cert.stalemate_terminals += 1;
        }
        return;
    }
    assert!(plies > 0, "strategy exceeds depth at {}", pos.to_sfen());
    if pos.turn == SENTE {
        let usi = cert.strategy.get(&pos.to_sfen()).expect("strategy entry");
        let mv = parse_usi(pos, usi).expect("legal strategy move");
        recount(cert, &apply(pos, mv), plies - 1, seen);
    } else {
        for mv in moves {
            recount(cert, &apply(pos, mv), plies - 1, seen);
        }
    }
}

fn main() {
    let start = handicap("19").expect("19-piece handicap");
    let mut cert = Cert {
        strategy: BTreeMap::new(),
        nodes: 0,
        stalemate_terminals: 0,
        checkmate_terminals: 0,
        king_squares_17: Default::default(),
        memo: Default::default(),
    };
    // Expand every uwate reply through the fixed shitate moves.
    let mut frontier = vec![start];
    for (i, usi) in FIXED.iter().enumerate() {
        let mut next_frontier = Vec::new();
        for pos in &frontier {
            for reply in legal_moves(pos) {
                let after_reply = apply(pos, reply);
                let mv = parse_usi(&after_reply, usi).unwrap_or_else(|| {
                    panic!(
                        "fixed move {usi} illegal at ply {}: {}",
                        2 * i + 2,
                        after_reply.to_sfen()
                    )
                });
                cert.strategy.insert(after_reply.to_sfen(), usi.to_string());
                next_frontier.push(apply(&after_reply, mv));
            }
        }
        // Deduplicate: king paths converge heavily.
        let mut seen = std::collections::HashSet::new();
        frontier = next_frontier
            .into_iter()
            .filter(|p| seen.insert(p.to_sfen()))
            .collect();
        eprintln!("after ply {}: {} positions", 2 * i + 2, frontier.len());
    }
    // Ply 17: every uwate move; then mate within plies 18..=20.
    let mut ok = true;
    for pos in &frontier {
        for reply in legal_moves(pos) {
            let after = apply(pos, reply);
            if let Some(k) = after.king_square(GOTE) {
                cert.king_squares_17.insert(format!(
                    "{}{}",
                    9 - (k % 9),
                    (b'a' + (k / 9) as u8) as char
                ));
            }
            if !solve_tail(&mut cert, &after, 3) {
                eprintln!("FAIL: no mate in 3 after {}", after.to_sfen());
                ok = false;
            }
        }
    }
    // Recount terminals inside the chosen strategy tree only.
    cert.checkmate_terminals = 0;
    cert.stalemate_terminals = 0;
    recount(&mut cert, &start, 20, &mut Default::default());
    eprintln!(
        "ok={ok} nodes={} strategy_entries={} checkmate_terminals={} stalemate_terminals={} king_squares_17={:?}",
        cert.nodes,
        cert.strategy.len(),
        cert.checkmate_terminals,
        cert.stalemate_terminals,
        cert.king_squares_17
    );
    // Emit the certificate JSON on stdout.
    println!("{{");
    println!("  \"handicap\": \"19\",");
    println!("  \"claim\": \"DTM <= 20\",");
    println!("  \"fixed_shitate_moves\": {:?},", FIXED);
    println!("  \"checkmate_terminals\": {},", cert.checkmate_terminals);
    println!("  \"stalemate_terminals\": {},", cert.stalemate_terminals);
    println!("  \"strategy\": {{");
    let n = cert.strategy.len();
    for (i, (sfen, usi)) in cert.strategy.iter().enumerate() {
        println!(
            "    {:?}: {:?}{}",
            sfen,
            usi,
            if i + 1 == n { "" } else { "," }
        );
    }
    println!("  }}");
    println!("}}");
    std::process::exit(if ok { 0 } else { 1 });
}
