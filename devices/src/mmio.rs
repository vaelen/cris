// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

/// The width of a memory-mapped access, matching the ISA load/store sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessSize {
    /// 1 byte (LB/SB).
    Byte,
    /// 2 bytes (LH/SH).
    HalfWord,
    /// 4 bytes (LW/SW).
    Word,
}

/// A device that lives in the MMIO window and handles CPU accesses.
pub trait MmioDevice {
    /// Read `size` bytes at `offset` relative to this device's base.
    fn read(&mut self, offset: u32, size: AccessSize) -> u32;
    /// Write `value` at `offset` relative to this device's base.
    fn write(&mut self, offset: u32, size: AccessSize, value: u32);
    /// Whether this device currently has a pending interrupt.
    /// Called once per instruction boundary; devices MUST clear their pending
    /// state when reporting true (edge semantics: one report per interrupt).
    fn irq_pending(&mut self) -> bool {
        false
    }
    /// Advance the device one CPU step (e.g., pump a socket).
    /// Called once per instruction boundary before `irq_pending()`.
    fn step(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Stub;

    impl MmioDevice for Stub {
        fn read(&mut self, _offset: u32, _size: AccessSize) -> u32 {
            0
        }
        fn write(&mut self, _offset: u32, _size: AccessSize, _value: u32) {}
    }

    #[test]
    fn default_irq_pending_is_false() {
        let mut d = Stub;
        assert!(!d.irq_pending());
    }

    #[test]
    fn default_step_is_noop() {
        let mut d = Stub;
        d.step();
    }

    #[test]
    fn access_size_is_copy_and_comparable() {
        assert_eq!(AccessSize::Byte, AccessSize::Byte);
        assert_ne!(AccessSize::Byte, AccessSize::Word);
        let s = AccessSize::HalfWord;
        let s2 = s;
        assert_eq!(s, s2);
    }
}
