// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessSize {
    Byte,
    HalfWord,
    Word,
}

pub trait MmioDevice {
    fn read(&mut self, offset: u32, size: AccessSize) -> u32;
    fn write(&mut self, offset: u32, size: AccessSize, value: u32);
    fn irq_pending(&mut self) -> bool {
        false
    }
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
    fn access_size_is_copy_and_compareable() {
        assert_eq!(AccessSize::Byte, AccessSize::Byte);
        assert_ne!(AccessSize::Byte, AccessSize::Word);
        let s = AccessSize::HalfWord;
        let s2 = s;
        assert_eq!(s, s2);
    }
}
