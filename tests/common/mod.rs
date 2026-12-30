//! Shared test fixtures: checkpoint file parsing.

// Parse (proven, disproven, limited, limited_class, best)
// out of a version-5 checkpoint file.
pub type CheckpointBounds = (Vec<u8>, Vec<(i32, i32, i32, u16, u16)>);
pub fn checkpoint_bounds(path: &std::path::Path) -> CheckpointBounds {
    let buf = std::fs::read(path).unwrap();
    let count = u64::from_le_bytes(buf[9..17].try_into().unwrap()) as usize;
    let bounds = (0..count)
        .map(|i| {
            let at = 17 + i * 32;
            (
                i32::from_le_bytes(buf[at + 16..at + 20].try_into().unwrap()),
                i32::from_le_bytes(buf[at + 20..at + 24].try_into().unwrap()),
                i32::from_le_bytes(buf[at + 24..at + 28].try_into().unwrap()),
                u16::from_le_bytes(buf[at + 28..at + 30].try_into().unwrap()),
                u16::from_le_bytes(buf[at + 30..at + 32].try_into().unwrap()),
            )
        })
        .collect();
    (buf[..9].to_vec(), bounds)
}
