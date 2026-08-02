// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use crate::mmio::{AccessSize, MmioDevice};

/// Base address of the network UART window.
pub const NET_UART_BASE: u32 = 0xF000_000C;
/// Size of the network UART window in bytes.
pub const NET_UART_SIZE: u32 = 8;
/// IRQ vector raised on connection state changes and received data.
pub const NET_UART_IRQ: u8 = 4;
/// Receive/transmit data register: byte access only.
pub const NET_UART_DATA: u32 = 0x00;
/// Status register: bit 0 = TX ready, bit 1 = RX available, bit 2 = connected.
pub const NET_UART_STATUS: u32 = 0x04;

/// How many CPU steps between socket pumps.
const STEP_EVERY: u64 = 64;

/// A UART backed by a TCP socket. Listens on a port, serves a single client,
/// and rejects additional connections. Connects, disconnects, and received
/// bytes all raise the same edge-triggered IRQ.
pub struct NetUart {
    listener: TcpListener,
    conn: Option<TcpStream>,
    rx: VecDeque<u8>,
    tx: VecDeque<u8>,
    pending_irq: bool,
    step_count: u64,
}

impl NetUart {
    /// Bind the listener to `port` on the loopback interface (`port` 0 picks
    /// a free port; use `port()` to learn it).
    pub fn bind(port: u16) -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", port))?;
        listener.set_nonblocking(true)?;
        Ok(NetUart {
            listener,
            conn: None,
            rx: VecDeque::new(),
            tx: VecDeque::new(),
            pending_irq: false,
            step_count: 0,
        })
    }

    /// The port the listener is bound to.
    pub fn port(&self) -> u16 {
        self.listener.local_addr().map(|a| a.port()).unwrap_or(0)
    }

    fn pump(&mut self) {
        self.accept();
        self.read_rx();
        self.flush_tx();
    }

    fn accept(&mut self) {
        loop {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    let _ = stream.set_nonblocking(true);
                    if self.conn.is_none() {
                        self.conn = Some(stream);
                        self.pending_irq = true;
                    }
                    // A connection received while already connected is
                    // dropped, rejecting it.
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }
    }

    fn read_rx(&mut self) {
        let Some(conn) = &mut self.conn else { return };
        let mut buf = [0u8; 256];
        loop {
            match conn.read(&mut buf) {
                Ok(0) => {
                    self.conn = None;
                    self.tx.clear();
                    self.pending_irq = true;
                    break;
                }
                Ok(n) => {
                    self.rx.extend(&buf[..n]);
                    self.pending_irq = true;
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(_) => {
                    self.conn = None;
                    self.tx.clear();
                    self.pending_irq = true;
                    break;
                }
            }
        }
    }

    fn flush_tx(&mut self) {
        let Some(conn) = &mut self.conn else { return };
        let buf: Vec<u8> = self.tx.iter().copied().collect();
        self.tx.clear();
        let mut i = 0;
        while i < buf.len() {
            match conn.write(&buf[i..]) {
                Ok(0) => break,
                Ok(n) => i += n,
                Err(_) => break,
            }
        }
        for b in buf[i..].iter().rev() {
            self.tx.push_front(*b);
        }
    }
}

impl MmioDevice for NetUart {
    fn read(&mut self, offset: u32, size: AccessSize) -> u32 {
        match (offset, size) {
            (NET_UART_DATA, AccessSize::Byte) => self.rx.pop_front().unwrap_or(0) as u32,
            (NET_UART_STATUS, _) => {
                let rx_bit = if self.rx.is_empty() { 0 } else { 2 };
                let conn_bit = if self.conn.is_some() { 4 } else { 0 };
                1 | rx_bit | conn_bit
            }
            _ => 0,
        }
    }

    fn write(&mut self, offset: u32, size: AccessSize, value: u32) {
        if offset == NET_UART_DATA && size == AccessSize::Byte {
            self.tx.push_back(value as u8);
        }
    }

    fn step(&mut self) {
        self.step_count = self.step_count.wrapping_add(1);
        if self.step_count % STEP_EVERY == 0 {
            self.pump();
        }
    }

    fn irq_pending(&mut self) -> bool {
        std::mem::take(&mut self.pending_irq)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mmio::AccessSize;
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::{Duration, Instant};

    fn pump(net: &mut NetUart) {
        for _ in 0..STEP_EVERY {
            net.step();
        }
    }

    #[test]
    fn connect_sets_status_and_raises_irq() {
        let mut net = NetUart::bind(0).unwrap();
        let _client = TcpStream::connect(("127.0.0.1", net.port())).unwrap();
        pump(&mut net);
        assert_ne!(net.read(NET_UART_STATUS, AccessSize::Word) & 4, 0);
        assert!(net.irq_pending());
    }

    #[test]
    fn receive_queues_bytes_and_raises_irq() {
        let mut net = NetUart::bind(0).unwrap();
        let mut client = TcpStream::connect(("127.0.0.1", net.port())).unwrap();
        pump(&mut net);
        client.write_all(b"A").unwrap();
        pump(&mut net);
        assert_ne!(net.read(NET_UART_STATUS, AccessSize::Word) & 2, 0);
        assert!(net.irq_pending());
        assert_eq!(net.read(NET_UART_DATA, AccessSize::Byte), b'A' as u32);
    }

    #[test]
    fn transmit_reaches_client() {
        let mut net = NetUart::bind(0).unwrap();
        let mut client = TcpStream::connect(("127.0.0.1", net.port())).unwrap();
        client.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        pump(&mut net);
        net.write(NET_UART_DATA, AccessSize::Byte, b'H' as u32);
        net.write(NET_UART_DATA, AccessSize::Byte, b'i' as u32);
        pump(&mut net);
        let mut buf = [0u8; 2];
        client.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"Hi");
    }

    #[test]
    fn disconnect_clears_status_and_raises_irq() {
        let mut net = NetUart::bind(0).unwrap();
        let client = TcpStream::connect(("127.0.0.1", net.port())).unwrap();
        pump(&mut net);
        assert_ne!(net.read(NET_UART_STATUS, AccessSize::Word) & 4, 0);
        drop(client);
        pump(&mut net);
        assert_eq!(net.read(NET_UART_STATUS, AccessSize::Word) & 4, 0);
        assert!(net.irq_pending());
    }

    #[test]
    fn disconnect_drains_tx_before_later_client() {
        let mut net = NetUart::bind(0).unwrap();
        let client = TcpStream::connect(("127.0.0.1", net.port())).unwrap();
        pump(&mut net);
        net.write(NET_UART_DATA, AccessSize::Byte, b'X' as u32);
        drop(client);
        pump(&mut net);
        let mut client2 = TcpStream::connect(("127.0.0.1", net.port())).unwrap();
        client2.set_read_timeout(Some(Duration::from_millis(500))).unwrap();
        pump(&mut net);
        let mut buf = [0u8; 1];
        let deadline = Instant::now() + Duration::from_secs(1);
        let leaked = loop {
            match client2.read(&mut buf) {
                Ok(0) => break false,
                Ok(_) => break true,
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    if Instant::now() > deadline {
                        break false;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break false,
            }
        };
        assert!(!leaked, "stale TX bytes must not be delivered to a later client");
    }

    #[test]
    fn second_connection_is_rejected() {
        let mut net = NetUart::bind(0).unwrap();
        let _client1 = TcpStream::connect(("127.0.0.1", net.port())).unwrap();
        pump(&mut net);
        let mut client2 = TcpStream::connect(("127.0.0.1", net.port())).unwrap();
        client2.set_read_timeout(Some(Duration::from_millis(500))).unwrap();
        pump(&mut net);
        let mut buf = [0u8; 1];
        let deadline = Instant::now() + Duration::from_secs(1);
        let rejected = loop {
            match client2.read(&mut buf) {
                Ok(0) => break true,
                Ok(_) => break false,
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    if Instant::now() > deadline {
                        break false;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break true,
            }
        };
        assert!(rejected, "the second connection must be closed by the device");
    }
}
