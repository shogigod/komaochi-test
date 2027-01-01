//! DAG / line output for both-optimal enumeration:
//! counting lives in the parent module; this module only
//! walks cached adjacency and streams results.
use super::{KingSet, rss_mb};
use super::super::enum_state::EnumState;
use crate::{FastBuildHasher, Move, Position, UWATE, apply, legal_moves, position_hash};
use std::io::{self, Write};

impl KingSet {
    /// Build DAG, count lines, write DAG JSON:
    /// {"dtm":N,"lines":"...","nodes":N,"edges":N,
    ///  "dag":{"<SFEN>|<remaining>":["USI",...]}}
    /// Returns (lines, nodes, edges). No line expansion.
    pub fn write_optimal_dag_json(&mut self, start: &Position, dtm: u32,
                                  out: &mut dyn Write) -> io::Result<(u128, usize, usize)> {
        let mut st = self.enum_state(start, dtm)?;
        let lines = self.count_lines(&mut st, start, dtm);
        self.save_enum(&mut st);
        // Stream the DAG in two walks over cached adjacency
        // (optimal_moves is a cache hit after count_lines):
        // pass 1 counts nodes/edges for the header, pass 2
        // writes each entry as visited and flushes every
        // 8192 entries. No entries Vec duplicating adjacency,
        // no SFEN-string seen set: seen is keyed by the
        // exact-orientation hash + remaining (mirror twins
        // stay distinct nodes, DAG closed under exact SFEN
        // lookup), so write-phase memory is one hash set of
        // 24-byte keys plus the DFS stack, not O(nodes)
        // strings and move lists on top of EnumState.
        let (nodes, edges) = self.dag_walk(&mut st, start, dtm, None)?;
        writeln!(out, "{{\"dtm\":{dtm},\"lines\":\"{lines}\",\"nodes\":{nodes},\"edges\":{edges},\"dag\":{{")?;
        out.flush()?;
        let (written, _) = self.dag_walk(&mut st, start, dtm, Some((out, nodes)))?;
        assert_eq!(written, nodes, "dag write walk diverged from count walk");
        writeln!(out, "}}}}")?;
        out.flush()?;
        self.save_enum(&mut st);
        Ok((lines, nodes, edges))
    }
    /// One reachable-node walk. With `write = Some((out,
    /// total_nodes))` each entry is streamed as visited
    /// (flush + progress log every 8192 entries); with
    /// None it only counts. Returns (nodes, edges).
    fn dag_walk(&mut self, st: &mut EnumState, start: &Position, dtm: u32,
                mut write: Option<(&mut dyn Write, usize)>)
                -> io::Result<(usize, usize)> {
        let mut seen: std::collections::HashSet<((u64, u64), u32), FastBuildHasher> =
            std::collections::HashSet::default();
        let mut stack = vec![(*start, dtm)];
        let (mut nodes, mut edges) = (0usize, 0usize);
        while let Some((pos, rem)) = stack.pop() {
            if rem == 0 { continue; }
            if !seen.insert((position_hash(&pos).normal, rem)) { continue; }
            let moves = self.optimal_moves(st, &pos, rem);
            for mv in &moves { stack.push((apply(&pos, *mv), rem - 1)); }
            nodes += 1;
            edges += moves.len();
            if let Some((out, total)) = &mut write {
                write!(out, "\"{}|{rem}\":[", pos.to_sfen())?;
                for (i, mv) in moves.iter().enumerate() {
                    if i > 0 { write!(out, ",")?; }
                    write!(out, "\"{}\"", mv.to_usi())?;
                }
                writeln!(out, "]{}", if nodes < *total { "," } else { "" })?;
                if nodes % 8192 == 0 {
                    out.flush()?;
                    eprintln!("dag-write nodes={nodes}/{total} edges={edges} rss_mb={}", rss_mb());
                }
            }
        }
        Ok((nodes, edges))
    }
    /// Stream both-optimal lines, one USI line per row.
    pub fn stream_optimal_lines(&mut self, start: &Position, dtm: u32,
                                 out: &mut dyn Write) -> io::Result<u128> {
        let mut st = self.enum_state(start, dtm)?;
        let count = self.count_lines(&mut st, start, dtm);
        self.save_enum(&mut st);
        let mut line = Vec::new();
        self.stream_lines(&mut st, start, dtm, &mut line, out)?;
        Ok(count)
    }
    /// Collecting wrapper for small cases / tests only.
    pub fn optimal_lines(&mut self, start: &Position, dtm: u32) -> Vec<Vec<Move>> {
        fn go(ks: &mut KingSet, st: &mut EnumState, pos: &Position, rem: u32,
              line: &mut Vec<Move>, out: &mut Vec<Vec<Move>>) {
            if rem == 0 {
                if pos.turn == UWATE && legal_moves(pos).is_empty() { out.push(line.clone()); }
                return;
            }
            for mv in ks.optimal_moves(st, pos, rem) {
                line.push(mv); go(ks, st, &apply(pos, mv), rem - 1, line, out); line.pop();
            }
        }
        let mut st = self.enum_state(start, dtm)
            .expect("enum checkpoint load (see error; move .enum aside to restart)");
        let mut out = Vec::new(); let mut line = Vec::new();
        go(self, &mut st, start, dtm, &mut line, &mut out);
        out
    }
}
