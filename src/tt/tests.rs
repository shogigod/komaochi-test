//! Bound-table replacement and growth tests.

use super::*;

// Capacity is a hard bound, replacement keeps the table
// full instead of clearing it, and the strongest bound
// survives pressure.
#[test]
fn bucket_replacement_never_clears() {
    assert_eq!(std::mem::size_of::<Entry>(), 24);
    let mut table = BoundTable::new();
    table.set_capacity(64);
    for i in 0..10_000u64 {
        // Increasing disproven depth: later bounds are
        // stronger and must displace weaker occupants.
        table.store_bound(
            (i.wrapping_mul(0x9e37_79b9_7f4a_7c15), i),
            (i % 128) as u32,
            false,
            0,
            0,
        );
        assert!(table.len() <= 64);
    }
    assert_eq!(table.len(), 64);
    let last = (9_999u64.wrapping_mul(0x9e37_79b9_7f4a_7c15), 9_999);
    assert_eq!(table.get(last), Some((None, Some(9_999 % 128), None, 0)));
    // Merging tightens both sides in place.
    table.store_bound(last, 3, true, 0, 0);
    table.store_bound(last, 120, false, 0, 0);
    assert_eq!(table.get(last), Some((Some(3), Some(120), None, 0)));
    // Limited bound merges beside exact bounds; a smaller
    // class at no less depth dominates a larger class.
    table.store_bound(last, 10, false, 3, 0);
    assert_eq!(table.get(last).unwrap().2, Some((10, 3)));
    table.store_bound(last, 9, false, 2, 0);
    assert_eq!(table.get(last).unwrap().2, Some((10, 3)));
    table.store_bound(last, 12, false, 2, 0);
    assert_eq!(table.get(last).unwrap().2, Some((12, 2)));
    assert_eq!(table.len(), 64);
}

// Growth from a small initial table: new keys past half
// load double the buckets (presence scan path), merges
// of held keys do not, and every bound stays readable
// until capacity pressure evicts it.
#[test]
fn table_grows_from_small_initial() {
    let mut table = BoundTable::with_initial(4, 1 << 20);
    for i in 0..10_000u64 {
        table.store_bound(
            (i.wrapping_mul(0x9e37_79b9_7f4a_7c15), i ^ 0x5a5a),
            7,
            false,
            0,
            0,
        );
    }
    // Bucket collisions evict some entries even below
    // capacity, so len is near but not exactly 10,000.
    assert!(table.len() > 9_000, "len {}", table.len());
    assert!(table.buckets.len() >= 4096);
    let held = (0..10_000u64)
        .filter(|&i| {
            table
                .get((i.wrapping_mul(0x9e37_79b9_7f4a_7c15), i ^ 0x5a5a))
                .is_some()
        })
        .count();
    assert_eq!(held, table.len());
    // Merging a held key tightens in place.
    let key = (0, 0x5a5a);
    table.store_bound(key, 3, true, 0, 0);
    assert_eq!(table.get(key).unwrap().0, Some(3));
}
