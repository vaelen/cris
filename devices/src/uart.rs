// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

use std::collections::VecDeque;
use std::io::Write;

use crate::mmio::{AccessSize, MmioDevice};

/// Base address of the UART window.
pub const UART_BASE: u32 = 0xF000_0000;
/// Size of the UART window in bytes.
pub const UART_SIZE: u32 = 8;
/// IRQ vector raised when a byte is received.
pub const UART_IRQ: u8 = 3;
/// Receive/transmit data register: byte access only.
pub const UART_DATA: u32 = 0x00;
/// Status register: bit 0 = TX ready, bit 1 = RX available.
pub const UART_STATUS: u32 = 0x04;

pub struct Uart {
    tx: Box<dyn Write>,
    rx: VecDeque<u8>,
    pending_irq: bool,
}

impl Uart {
    pub fn new(tx: Box<dyn Write>) -> Self {
        Uart {
            tx,
            rx: VecDeque::new(),
            pending_irq: false,
        }
    }

    pub fn push_rx(&mut self, byte: u8) {
        self.rx.push_back(byte);
        self.pending_irq = true;
    }
}

impl MmioDevice for Uart {
    fn read(&mut self, offset: u32, size: AccessSize) -> u32 {
        match (offset, size) {
            (UART_DATA, AccessSize::Byte) => self.rx.pop_front().unwrap_or(0) as u32,
            (UART_STATUS, _) => {
                let rx_bit = if self.rx.is_empty() { 0 } else { 2 };
                1 | rx_bit | 4 // bit 2: DCD, always asserted
            }
            _ => 0,
        }
    }

    fn write(&mut self, offset: u32, size: AccessSize, value: u32) {
        if offset == UART_DATA && size == AccessSize::Byte {
            let _ = self.tx.write_all(&[value as u8]);
        }
    }

    fn irq_pending(&mut self) -> bool {
        std::mem::take(&mut self.pending_irq)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::io;
    use std::rc::Rc;

    struct SharedVec(Rc<RefCell<Vec<u8>>>);

    impl Write for SharedVec {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.borrow_mut().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn uart_transmit() {
        let out = Rc::new(RefCell::new(Vec::new()));
        let mut uart = Uart::new(Box::new(SharedVec(out.clone())));
        uart.write(UART_DATA, AccessSize::Byte, b'H' as u32);
        uart.write(UART_DATA, AccessSize::Byte, b'i' as u32);
        assert_eq!(*out.borrow(), b"Hi");
    }

    #[test]
    fn uart_receive() {
        let mut uart = Uart::new(Box::new(io::sink()));
        uart.push_rx(b'A');
        assert_eq!(uart.read(UART_DATA, AccessSize::Byte), b'A' as u32);
        assert_eq!(uart.read(UART_DATA, AccessSize::Byte), 0);
    }

    #[test]
    fn uart_status() {
        let mut uart = Uart::new(Box::new(io::sink()));
        assert_eq!(uart.read(UART_STATUS, AccessSize::Word), 5); // TX ready + DCD
        uart.push_rx(b'x');
        assert_eq!(uart.read(UART_STATUS, AccessSize::Word), 7); // TX ready + RX + DCD
    }

    #[test]
    fn uart_irq_pending() {
        let mut uart = Uart::new(Box::new(io::sink()));
        assert!(!uart.irq_pending());
        uart.push_rx(b'x');
        assert!(uart.irq_pending());
        assert!(!uart.irq_pending());
    }
}
