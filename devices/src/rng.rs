// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

use std::time::{SystemTime, UNIX_EPOCH};

use crate::mmio::{AccessSize, MmioDevice};

/// Base address of the RNG window.
pub const RNG_BASE: u32 = 0xF000_0008;
/// Size of the RNG window in bytes.
pub const RNG_SIZE: u32 = 4;

/// A device that returns a random 32-bit word on every read.
pub struct Rng {
    state: u32,
}

impl Rng {
    pub fn new() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u32)
            .unwrap_or(0x9E37_79B9);
        Rng::from_seed(seed)
    }

    fn from_seed(seed: u32) -> Self {
        Rng { state: seed | 1 }
    }
}

impl Default for Rng {
    fn default() -> Self {
        Self::new()
    }
}

impl MmioDevice for Rng {
    fn read(&mut self, _offset: u32, _size: AccessSize) -> u32 {
        // xorshift32: cheap, tiny, self-contained.
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }

    fn write(&mut self, _offset: u32, _size: AccessSize, _value: u32) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_reads_are_deterministic_per_seed_and_vary() {
        let mut a = Rng::from_seed(0x1234_5678);
        let mut b = Rng::from_seed(0x1234_5678);
        let mut c = Rng::from_seed(0x0bad_f00d);
        let (a1, a2) = (a.read(0, AccessSize::Word), a.read(0, AccessSize::Word));
        assert_eq!(a1, b.read(0, AccessSize::Word), "same seed, same stream");
        assert_eq!(a2, b.read(0, AccessSize::Word));
        assert_ne!(a1, c.read(0, AccessSize::Word), "different seed, different stream");
        assert_ne!(a1, a2, "successive reads differ");
    }
}
