//! Streaming reader for cooperative checkpoints.

use std::collections::BTreeMap;
use std::io::{self, BufReader, Read};
use std::path::Path;

// Streaming cursor over the checkpoint file; fixed-size
// reads only, so load memory is the frontier map plus a
// 1 MiB buffer regardless of checkpoint size.
pub(super) struct Reader {
    inner: BufReader<std::fs::File>,
}

pub(super) fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_string())
}

impl Reader {
    // Open with a 1 MiB buffer: fixed-size reads over a
    // multi-gigabyte frontier stay sequential.
    pub(super) fn open(path: &Path) -> io::Result<Self> {
        Ok(Self {
            inner: BufReader::with_capacity(1 << 20, std::fs::File::open(path)?),
        })
    }
    // Read exactly N bytes; a short file is truncation.
    pub(super) fn array<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let mut buf = [0u8; N];
        self.inner.read_exact(&mut buf).map_err(|e| {
            if e.kind() == io::ErrorKind::UnexpectedEof {
                invalid("cooperative checkpoint truncated")
            } else {
                e
            }
        })?;
        Ok(buf)
    }
    // True when any byte remains after the frontier.
    pub(super) fn has_more(&mut self) -> io::Result<bool> {
        Ok(self.inner.read(&mut [0u8; 1])? == 1)
    }
    pub(super) fn u8(&mut self) -> io::Result<u8> {
        Ok(self.array::<1>()?[0])
    }
    pub(super) fn u64(&mut self) -> io::Result<u64> {
        Ok(u64::from_le_bytes(self.array()?))
    }
    pub(super) fn u128(&mut self) -> io::Result<u128> {
        Ok(u128::from_le_bytes(self.array()?))
    }
    pub(super) fn string(&mut self) -> io::Result<String> {
        let len = self.u64()? as usize;
        // Templates and first-move keys are short; a huge
        // length is corruption, not an allocation request.
        if len > 4096 {
            return Err(invalid("cooperative checkpoint bad string"));
        }
        let mut buf = vec![0u8; len];
        self.inner
            .read_exact(&mut buf)
            .map_err(|_| invalid("cooperative checkpoint truncated"))?;
        String::from_utf8(buf).map_err(|_| invalid("cooperative checkpoint bad string"))
    }
    pub(super) fn usize_map(&mut self) -> io::Result<BTreeMap<usize, u128>> {
        (0..self.u64()?)
            .map(|_| Ok((self.u64()? as usize, self.u128()?)))
            .collect()
    }
    pub(super) fn str_map(&mut self) -> io::Result<BTreeMap<String, u128>> {
        (0..self.u64()?)
            .map(|_| Ok((self.string()?, self.u128()?)))
            .collect()
    }
}
