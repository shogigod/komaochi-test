//! King-Set table sizing and run statistics.

use super::KingSet;
use crate::{PosHash, Position};

#[derive(Clone, Debug)]
pub struct KingSetStats { pub calls: u64, pub tt_hits: u64, pub fallbacks: u64, pub fallback_secs: f64, pub need_total: u64, pub calls_by_d: [u64; 21], pub legacy_probes: u64, pub legacy_probe_secs: f64, pub dominance_checks: u64, pub dominance_skips: u64, pub safe_d1_skips: u64 }
impl Default for KingSetStats { fn default() -> Self { Self { calls: 0, tt_hits: 0, fallbacks: 0, fallback_secs: 0.0, need_total: 0, calls_by_d: [0; 21], legacy_probes: 0, legacy_probe_secs: 0.0, dominance_checks: 0, dominance_skips: 0, safe_d1_skips: 0 } } }

/// Table sizing: shallow TT (d=3..4), deep TT (d>=5),
/// d=2 cache, legacy cap. Deep entries are few but the
/// costliest to recompute, so they get a dedicated
/// table the shallow flood cannot evict (2027-01-01:
/// d=3/4 were 89% of main-TT stores and evicted the
/// deep bounds). Production: shallow 1792MiB + deep
/// 512MiB (= the old 2304MiB main), d2 384MiB,
/// legacy 16,777,216 (384MiB).
#[derive(Clone, Copy, Debug)]
pub struct KingSetConfig { pub main_tt_bytes: usize, pub deep_tt_bytes: usize, pub d2_tt_bytes: usize, pub legacy_table_capacity: usize, pub fallback_cache_cap: usize, pub checkpoint_secs: u64, pub set_cover: bool, pub set_cover_min_d: u32, pub hand_dominance: bool, pub safe_d1: bool, pub cross_depth_tt: bool }
impl KingSetConfig { pub fn production() -> Self { Self { main_tt_bytes: 1792 << 20, deep_tt_bytes: 512 << 20, d2_tt_bytes: 384 << 20, legacy_table_capacity: 16_777_216, fallback_cache_cap: usize::MAX, checkpoint_secs: 120, set_cover: true, set_cover_min_d: 4, hand_dominance: true, safe_d1: true, cross_depth_tt: true } } }
impl Default for KingSetConfig { fn default() -> Self { Self { main_tt_bytes: 48 << 20, deep_tt_bytes: 16 << 20, d2_tt_bytes: 16 << 20, legacy_table_capacity: 16_777_216, fallback_cache_cap: usize::MAX, checkpoint_secs: 120, set_cover: true, set_cover_min_d: 4, hand_dominance: true, safe_d1: true, cross_depth_tt: true } } }

impl Default for KingSet { fn default() -> Self { Self::new() } }

/// Per-node search context: position, hash, occupancy, shitate
/// king square, and the cached uwate-king attack mask.
#[derive(Clone, Copy)]
pub(super) struct Ctx {
    pub(super) pos: Position, pub(super) hash: PosHash, pub(super) occ: u128,
    pub(super) sk: usize, pub(super) atk: u128, pub(super) atk_valid: bool,
}
