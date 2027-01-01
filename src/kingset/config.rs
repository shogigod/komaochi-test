//! King-Set table sizing and run statistics.

use super::KingSet;
use crate::{PosHash, Position};

#[derive(Clone, Debug, Default)]
pub struct KingSetStats {
    pub calls: u64,
    pub tt_hits: u64,
    pub fallbacks: u64,
    pub fallback_secs: f64,
    pub need_total: u64,
    pub calls_by_d: [u64; 21],
    pub legacy_probes: u64,
    pub legacy_probe_secs: f64,
    pub dominance_checks: u64,
    pub dominance_skips: u64,
    pub safe_d1_skips: u64,
}

/// Table sizing: shallow TT (d=3..4), deep TT (d>=5),
/// d=2 cache, legacy cap. Deep entries are few but the
/// costliest to recompute, so they get a dedicated
/// table the shallow flood cannot evict (2027-01-01:
/// d=3/4 were 89% of main-TT stores and evicted the
/// deep bounds). Production: shallow 1792MiB + deep
/// 512MiB (= the old 2304MiB main), d2 384MiB,
/// legacy 16,777,216 (384MiB). Enlarging the d2 cache
/// at the shallow table's expense was measured worse
/// on wall clock (see BENCHMARKS.md, 2027-01-01):
/// random-access unit cost dominates eviction savings.
#[derive(Clone, Copy, Debug)]
pub struct KingSetConfig {
    pub main_tt_bytes: usize,
    pub deep_tt_bytes: usize,
    pub d2_tt_bytes: usize,
    pub legacy_table_capacity: usize,
    pub fallback_cache_cap: usize,
    pub checkpoint_secs: u64,
    pub set_cover: bool,
    pub set_cover_min_d: u32,
    pub hand_dominance: bool,
    pub safe_d1: bool,
    pub cross_depth_tt: bool,
}

impl KingSetConfig {
    fn sized(main_mb: usize, deep_mb: usize, d2_mb: usize) -> Self {
        Self {
            main_tt_bytes: main_mb << 20,
            deep_tt_bytes: deep_mb << 20,
            d2_tt_bytes: d2_mb << 20,
            legacy_table_capacity: 16_777_216,
            fallback_cache_cap: usize::MAX,
            checkpoint_secs: 120,
            set_cover: true,
            set_cover_min_d: 4,
            hand_dominance: true,
            safe_d1: true,
            cross_depth_tt: true,
        }
    }
    pub fn production() -> Self {
        Self::sized(1792, 512, 384)
    }
}

impl Default for KingSetConfig {
    fn default() -> Self {
        Self::sized(48, 16, 16)
    }
}

impl Default for KingSet {
    fn default() -> Self {
        Self::new()
    }
}

/// Per-node search context: position, hash, occupancy, shitate
/// king square, and the cached uwate-king attack mask.
#[derive(Clone, Copy)]
pub(super) struct Ctx {
    pub(super) pos: Position,
    pub(super) hash: PosHash,
    pub(super) occ: u128,
    pub(super) sk: usize,
    pub(super) atk: u128,
    pub(super) atk_valid: bool,
}
