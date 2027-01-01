//! Strategy certificate audit and JSON emission: the one
//! format `tools/verify_strategy.py` independently checks.

use crate::{FastBuildHasher, Position, SHITATE, Strategy, UWATE, apply, in_check, legal_moves};
use std::collections::HashSet;

// Traversal accounting for a complete strategy: terminal
// kinds over the memoised (position, plies) DAG, matching
// the independent verifier, plus every strategy position
// actually reached (unreached entries are padding and the
// verifier rejects them).
pub struct StrategyAudit {
    pub checkmate_terminals: usize,
    pub stalemate_terminals: usize,
    pub reachable: HashSet<Position, FastBuildHasher>,
}

// Audit a strategy against every defender reply. None when
// a reached shitate position has no legal strategy move,
// the depth runs out before mate, or shitate is mated:
// such a map is not a certificate, whatever search said.
pub fn audit_strategy(start: &Position, depth: u32, strategy: &Strategy) -> Option<StrategyAudit> {
    let mut audit = StrategyAudit {
        checkmate_terminals: 0,
        stalemate_terminals: 0,
        reachable: HashSet::default(),
    };
    let mut seen: HashSet<(Position, u32), FastBuildHasher> = HashSet::default();
    walk(start, depth, strategy, &mut seen, &mut audit)?;
    Some(audit)
}

// One audit node, memoised on (position, plies).
fn walk(
    pos: &Position,
    plies: u32,
    strategy: &Strategy,
    seen: &mut HashSet<(Position, u32), FastBuildHasher>,
    audit: &mut StrategyAudit,
) -> Option<()> {
    if !seen.insert((*pos, plies)) {
        return Some(());
    }
    let moves = legal_moves(pos);
    if moves.is_empty() {
        // A terminal counts only as uwate mated or stalemated.
        if pos.turn != UWATE {
            return None;
        }
        if in_check(pos, UWATE) {
            audit.checkmate_terminals += 1;
        } else {
            audit.stalemate_terminals += 1;
        }
        return Some(());
    }
    if plies == 0 {
        return None;
    }
    if pos.turn == SHITATE {
        audit.reachable.insert(*pos);
        let mv = strategy.get(pos).copied()?;
        if !moves.contains(&mv) {
            return None;
        }
        walk(&apply(pos, mv), plies - 1, strategy, seen, audit)
    } else {
        for mv in moves {
            walk(&apply(pos, mv), plies - 1, strategy, seen, audit)?;
        }
        Some(())
    }
}

// One upper-bound certificate as issued. The header pins
// handicap, claim, rule convention, initial SFEN, and
// terminal counts; the verifier re-derives every one of
// them, so a certificate for an easier position, or with
// padded entries, fails there instead of passing.
pub struct Certificate<'a> {
    pub handicap: &'a str,
    pub depth: u32,
    pub initial_sfen: &'a str,
    // Informational move list label: fixed prefix or guide.
    pub moves_label: &'a str,
    pub moves: &'a [String],
    pub checkmate_terminals: usize,
    pub stalemate_terminals: usize,
    // (SFEN, USI) strategy entries, any order.
    pub entries: &'a [(String, String)],
}

// Serialise a certificate in the published JSON shape.
pub fn certificate_json(cert: &Certificate) -> String {
    let mut entries: Vec<&(String, String)> = cert.entries.iter().collect();
    entries.sort();
    let mut out = format!(
        "{{\n  \"handicap\": {:?},\n  \"claim\": \"DTM <= {}\",\n  \"stalemate_is_win\": true,\n  \"initial_sfen\": {:?},\n  {:?}: {:?},\n  \"checkmate_terminals\": {},\n  \"stalemate_terminals\": {},\n  \"strategy\": {{\n",
        cert.handicap,
        cert.depth,
        cert.initial_sfen,
        cert.moves_label,
        cert.moves,
        cert.checkmate_terminals,
        cert.stalemate_terminals,
    );
    for (i, (sfen, usi)) in entries.iter().enumerate() {
        out += &format!(
            "    {sfen:?}: {usi:?}{}\n",
            if i + 1 == entries.len() { "" } else { "," }
        );
    }
    out += "  }\n}\n";
    out
}

/// Parse the published strategy JSON shape (the exact
/// format `certificate_json` emits and the independent
/// verifier checks): `"strategy": { "<SFEN>": "<USI>" }`.
/// Returns None on any malformed entry; callers must
/// still audit the map before trusting it as a bound.
pub fn parse_strategy_json(text: &str) -> Option<Strategy> {
    let body = text.split("\"strategy\"").nth(1)?;
    let mut out = Strategy::default();
    for line in body.lines() {
        let line = line.trim().trim_end_matches(',');
        if !line.starts_with('"') { continue; }
        let (sfen, usi) = line.split_once("\": \"")?;
        let sfen = sfen.trim_start_matches('"');
        let usi = usi.trim_end_matches('"');
        let pos = Position::from_sfen(sfen)?;
        let parsed = crate::Move::from_usi(usi)?;
        let mv = legal_moves(&pos).into_iter().find(|m| {
            m.from() == parsed.from() && m.to() == parsed.to()
                && m.promote() == parsed.promote()
                && (parsed.from().is_some() || m.kind() == parsed.kind())
        })?;
        out.insert(pos, mv);
    }
    if out.is_empty() { None } else { Some(out) }
}
