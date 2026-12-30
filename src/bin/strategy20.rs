//! Upper-bound strategy certificate (HANDICAP/TARGET/FIXED):
//! fixed shitate moves, exhaustive tail, JSON for checking.

use komaochi_test::{
    Certificate, MateSolver, Move, Position, SearchOutcome, Strategy, UWATE, apply, audit_strategy,
    certificate_json, handicap, in_check, legal_moves, require_checkpoint_or_exit,
};
use std::collections::BTreeMap;
// Fixed shitate moves: 78R 76P 75P 74P 73P+ 72+P 73R+ 33B+.
const FIXED: [&str; 8] = [
    "2h7h", "7g7f", "7f7e", "7e7d", "7d7c+", "7c7b", "7h7c+", "8h3c+",
];
fn env_num<T: std::str::FromStr>(k: &str) -> Option<T> {
    std::env::var(k).ok().and_then(|v| v.parse().ok())
}
// Parse a USI move against the legal move list.
fn parse_usi(pos: &Position, usi: &str) -> Option<Move> {
    legal_moves(pos).into_iter().find(|mv| mv.to_usi() == usi)
}
#[derive(Default)]
struct Cert {
    strategy: BTreeMap<String, String>,
    nodes: u64,
    stalemate_terminals: u64,
    checkmate_terminals: u64,
    king_squares_17: std::collections::BTreeSet<String>,
    // (mate forced, stalemate-free) per position+plies.
    memo: std::collections::HashMap<(String, u32), (bool, bool)>,
}
// Solve the tail: shitate to move with `plies` left (even, >= 2),
// recording the chosen move. Returns (mate forced,
// stalemate-free): the memo must remember both, or a
// stalemate-dependent hit reads as pure checkmate.
fn solve_tail(cert: &mut Cert, pos: &Position, plies: u32) -> (bool, bool) {
    cert.nodes += 1;
    let key = (pos.to_sfen(), plies);
    if let Some(&hit) = cert.memo.get(&key) {
        return hit;
    }
    let result = solve_tail_uncached(cert, pos, plies);
    cert.memo.insert(key, result);
    result
}
fn solve_tail_uncached(cert: &mut Cert, pos: &Position, plies: u32) -> (bool, bool) {
    // Prefer a pure checkmate subtree over stalemate-dependent wins.
    let mut fallback: Option<Move> = None;
    for mv in legal_moves(pos) {
        let next = apply(pos, mv);
        let (mate, pure) = mate_after(cert, &next, plies - 1);
        if mate && pure {
            cert.strategy.insert(pos.to_sfen(), mv.to_usi());
            return (true, true);
        }
        if mate {
            fallback.get_or_insert(mv);
        }
    }
    if let Some(mv) = fallback {
        cert.strategy.insert(pos.to_sfen(), mv.to_usi());
        return (true, false);
    }
    (false, false)
}
// Uwate to move with `plies` left after a shitate move.
fn mate_after(cert: &mut Cert, pos: &Position, plies: u32) -> (bool, bool) {
    cert.nodes += 1;
    let replies = legal_moves(pos);
    if replies.is_empty() {
        // No legal move loses, in check or not
        // (stalemate_is_win); pure only when in check.
        return (true, in_check(pos, UWATE));
    }
    if plies == 0 {
        return (false, false);
    }
    // Every uwate reply must still lose; shitate replies at plies-1.
    let mut pure = true;
    for &reply in &replies {
        let next = apply(pos, reply);
        let (mate, reply_pure) = if plies >= 2 {
            solve_tail(cert, &next, plies - 1)
        } else {
            (false, false)
        };
        if !mate {
            return (false, false);
        }
        pure &= reply_pure;
    }
    (true, pure)
}
// Audit the recorded strategy in the library: terminal
// counts from the memoised DAG, entries pruned to those
// reached. False when the map is not a complete strategy.
fn audit_and_prune(cert: &mut Cert, start: &Position, target: u32) -> bool {
    let mut strategy = Strategy::default();
    for (sfen, usi) in &cert.strategy {
        let Some(pos) = Position::from_sfen(sfen) else {
            return false;
        };
        let Some(mv) = parse_usi(&pos, usi) else {
            return false;
        };
        strategy.insert(pos, mv);
    }
    let Some(audit) = audit_strategy(start, target, &strategy) else {
        return false;
    };
    cert.checkmate_terminals = audit.checkmate_terminals as u64;
    cert.stalemate_terminals = audit.stalemate_terminals as u64;
    cert.strategy
        .retain(|sfen, _| Position::from_sfen(sfen).is_some_and(|p| audit.reachable.contains(&p)));
    true
}
fn main() {
    // Probe parameters; defaults are the published 20-ply form.
    let target: u32 = env_num("TARGET").unwrap_or(20);
    let fixed: Vec<String> = match std::env::var("FIXED_SEQ") {
        Ok(seq) => seq.split(',').map(str::to_string).collect(),
        Err(_) => {
            let count: usize = env_num("FIXED_COUNT").unwrap_or(FIXED.len());
            FIXED[..count].iter().map(|s| s.to_string()).collect()
        }
    };
    // Plies left after the fixed prefix and one uwate reply.
    let tail = target - (2 * fixed.len() as u32 + 1);
    assert!(tail % 2 == 1, "tail must end on a shitate move");
    // HANDICAP selects the standard form; default is the
    // published 19-piece certificate.
    let name = std::env::var("HANDICAP").unwrap_or_else(|_| "19".to_string());
    let start = handicap(&name).expect("known handicap");
    let mut cert = Cert::default();
    // Solver tail: exact MateSolver per frontier root (TT,
    // guide, checkpoint, node cap); SFEN-memo tail cannot
    // reach k = 4. Env: CHECKPOINT(_NODES), NODES, TABLE_CAP.
    if std::env::var("SOLVER_TAIL").is_ok() {
        let mut solver = MateSolver::new();
        if let Some(cap) = env_num("TABLE_CAP") {
            solver.table_capacity = cap;
        }
        solver.node_limit = env_num("NODES").unwrap_or(0);
        // CAND: limited tail proof is a complete strategy;
        // limited failure is unknown, never a refutation.
        solver.candidate_limit = env_num("CAND").unwrap_or(0);
        solver.guide_admit = std::env::var("GUIDE_ADMIT").is_ok();
        solver.guide_only = std::env::var("GUIDE_ONLY").is_ok();
        // Checkpoint gate: a solver-tail probe is a long
        // program and refuses to start without CHECKPOINT.
        let checkpoint = require_checkpoint_or_exit(10_000_000);
        solver.checkpoint_path = Some(checkpoint.path);
        solver.checkpoint_interval = checkpoint.interval;
        let fixed_refs: Vec<&str> = fixed.iter().map(String::as_str).collect();
        // GUIDE=usi,... overrides the tail guide (ordering
        // only); default is the rest of the published line.
        let guide_env: Vec<String> = match std::env::var("GUIDE") {
            Ok(seq) if !seq.is_empty() => seq.split(',').map(str::to_string).collect(),
            _ => Vec::new(),
        };
        let guide: Vec<&str> = if !guide_env.is_empty() {
            guide_env.iter().map(String::as_str).collect()
        } else if fixed_refs == FIXED[..fixed.len()] {
            FIXED[fixed.len()..].to_vec()
        } else {
            Vec::new()
        };
        let probe = solver.probe_fixed_prefix(&start, &fixed_refs, &guide, target);
        let mut ok = probe
            .as_ref()
            .is_some_and(|p| p.outcome == SearchOutcome::Proven);
        if let Some(p) = &probe {
            if let Some(pos) = &p.refuting {
                eprintln!("FAIL: fixed class refuted at {}", pos.to_sfen());
            }
            if let Some(map) = &p.strategy {
                cert.strategy = map
                    .iter()
                    .map(|(pos, mv)| (pos.to_sfen(), mv.to_usi()))
                    .collect();
            }
        }
        cert.nodes = solver.nodes;
        if ok {
            ok = audit_and_prune(&mut cert, &start, target);
        }
        eprintln!(
            "ok={ok} nodes={} strategy_entries={} checkmate_terminals={} stalemate_terminals={} frontier={}",
            cert.nodes,
            cert.strategy.len(),
            cert.checkmate_terminals,
            cert.stalemate_terminals,
            probe.as_ref().map_or(0, |p| p.frontier)
        );
        emit(&cert, target, &fixed, &name, &start);
        std::process::exit(if ok { 0 } else { 1 });
    }
    // The memo tail has no checkpoint/resume, so it may only
    // regenerate the published 19-piece 20-ply certificate, a
    // known-short deterministic computation. Every other
    // probe must use SOLVER_TAIL=1, which is checkpoint-gated
    // above; a long memo search checkpoint-free is refused.
    let published = name == "19"
        && target == 20
        && fixed.len() == FIXED.len()
        && fixed.iter().map(String::as_str).eq(FIXED);
    if !published {
        eprintln!(
            "refusing to start: memo tail cannot checkpoint; use \
             SOLVER_TAIL=1 with CHECKPOINT=<path> for probes"
        );
        std::process::exit(2);
    }
    // Expand every uwate reply through the fixed shitate moves.
    let mut frontier = vec![start];
    for (i, usi) in fixed.iter().enumerate() {
        let mut next_frontier = Vec::new();
        for pos in &frontier {
            for reply in legal_moves(pos) {
                let after_reply = apply(pos, reply);
                // A probe sequence may be illegal against some
                // reply (captured piece, blocked path): that
                // sequence fails, it is not a program error.
                let Some(mv) = parse_usi(&after_reply, usi) else {
                    eprintln!(
                        "FAIL: fixed move {usi} illegal at ply {}: {}",
                        2 * i + 2,
                        after_reply.to_sfen()
                    );
                    std::process::exit(1);
                };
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
    // Next uwate move: every reply; then mate within the tail.
    let mut ok = true;
    for pos in &frontier {
        for reply in legal_moves(pos) {
            let after = apply(pos, reply);
            if let Some(k) = after.king_square(UWATE) {
                cert.king_squares_17.insert(format!(
                    "{}{}",
                    9 - (k % 9),
                    (b'a' + (k / 9) as u8) as char
                ));
            }
            if !solve_tail(&mut cert, &after, tail).0 {
                eprintln!("FAIL: no mate in {tail} after {}", after.to_sfen());
                ok = false;
            }
        }
    }
    // Audit terminals inside the chosen strategy only, and
    // only when a complete strategy exists to audit.
    if ok {
        ok = audit_and_prune(&mut cert, &start, target);
    }
    eprintln!(
        "ok={ok} nodes={} strategy_entries={} checkmate_terminals={} stalemate_terminals={} king_squares_17={:?}",
        cert.nodes,
        cert.strategy.len(),
        cert.checkmate_terminals,
        cert.stalemate_terminals,
        cert.king_squares_17
    );
    emit(&cert, target, &fixed, &name, &start);
    std::process::exit(if ok { 0 } else { 1 });
}
// Emit the certificate JSON on stdout.
fn emit(cert: &Cert, target: u32, fixed: &[String], name: &str, start: &Position) {
    let entries: Vec<(String, String)> = cert
        .strategy
        .iter()
        .map(|(sfen, usi)| (sfen.clone(), usi.clone()))
        .collect();
    let initial_sfen = start.to_sfen();
    print!(
        "{}",
        certificate_json(&Certificate {
            handicap: name,
            depth: target,
            initial_sfen: &initial_sfen,
            moves_label: "fixed_shitate_moves",
            moves: fixed,
            checkmate_terminals: cert.checkmate_terminals as usize,
            stalemate_terminals: cert.stalemate_terminals as usize,
            entries: &entries,
        })
    );
}
