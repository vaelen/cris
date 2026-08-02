// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use cris_devices::{
    NetUart, Uart, NET_UART_BASE, NET_UART_IRQ, NET_UART_SIZE, UART_BASE, UART_IRQ, UART_SIZE,
};
use cris_emu::Cpu;

const MONITOR_S: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../monitor/monitor.s");
const DEMO_S: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../monitor/demo.s");

fn load_source(cpu: &mut Cpu, path: &str) {
    let src =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"));
    let segments = cris_as::assemble(&src).unwrap();
    for (addr, data) in segments {
        cpu.load_program(addr, &data).unwrap();
    }
}

struct Machine {
    cpu: Cpu,
    client: TcpStream,
    port: u16,
    out: Vec<u8>,
}

impl Machine {
    fn pump(&mut self, n: u64) -> bool {
        for _ in 0..n {
            if self.cpu.run(64).is_ok() {
                return true;
            }
        }
        false
    }

    fn read_available(&mut self) {
        let mut buf = [0u8; 4096];
        loop {
            match self.client.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => self.out.extend_from_slice(&buf[..n]),
                Err(_) => break,
            }
        }
    }

    fn send(&mut self, data: &str) {
        self.client.write_all(data.as_bytes()).unwrap();
        self.pump(2);
    }

    fn expect_prefix(&mut self, prefix: &[u8]) {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            self.pump(1);
            self.read_available();
            if self.out.starts_with(prefix) {
                return;
            }
            if self.out.len() > prefix.len() {
                panic!(
                    "output mismatch: want prefix {:?}, got {:?}",
                    String::from_utf8_lossy(prefix),
                    String::from_utf8_lossy(&self.out)
                );
            }
            if Instant::now() > deadline {
                panic!(
                    "timeout waiting for {:?}; got {:?}",
                    String::from_utf8_lossy(prefix),
                    String::from_utf8_lossy(&self.out)
                );
            }
        }
    }

    fn command_prefix(&mut self, cmd: &str, prefix: &str) {
        self.out.clear();
        self.send(cmd);
        self.expect_prefix(prefix.as_bytes());
    }

    #[allow(dead_code)] // used by later tasks (dump/register/set/jump tests)
    fn command_exact(&mut self, cmd: &str, expected: &str) {
        self.out.clear();
        self.send(cmd);
        let e = expected.as_bytes();
        self.expect_prefix(e);
        for _ in 0..16 {
            self.pump(1);
            self.read_available();
        }
        assert_eq!(self.out, e, "unexpected trailing output after {cmd:?}");
    }
}

fn boot() -> Machine {
    let mut cpu = Cpu::new();
    cpu.attach_device(
        UART_BASE,
        UART_SIZE,
        Some(UART_IRQ),
        Uart::new(Box::new(std::io::sink())),
    );
    let net = NetUart::bind(0).unwrap();
    let port = net.port();
    cpu.attach_device(NET_UART_BASE, NET_UART_SIZE, Some(NET_UART_IRQ), net);
    load_source(&mut cpu, MONITOR_S);
    load_source(&mut cpu, DEMO_S);
    for _ in 0..20 {
        let _ = cpu.run(64); // let the demo reach `ei`
    }
    let client = TcpStream::connect(("127.0.0.1", port)).unwrap();
    client.set_nonblocking(true).unwrap();
    let mut m = Machine {
        cpu,
        client,
        port,
        out: Vec::new(),
    };
    for _ in 0..40 {
        m.pump(1); // accept the connection; process the connect IRQ
    }
    m
}

#[test]
fn help_prints_usage() {
    let mut m = boot();
    m.command_prefix("?\n", "CRIS monitor");
}

#[test]
fn unknown_command_shows_hint() {
    let mut m = boot();
    m.command_prefix("z abc\n", "type ? for help");
}

#[test]
fn connect_clears_partial_line() {
    let mut m = boot();
    // Buffer a partial command (no newline) on the first connection.
    m.out.clear();
    m.send("d 100 16");
    for _ in 0..20 {
        m.pump(1);
    }
    // Disconnect and reconnect; the connection-state change clears the buffer.
    drop(m.client);
    let new = TcpStream::connect(("127.0.0.1", m.port)).unwrap();
    new.set_nonblocking(true).unwrap();
    m.client = new;
    m.out.clear();
    for _ in 0..40 {
        m.pump(1);
    }
    // An empty line must produce no output if the buffer was cleared; if it
    // was not cleared, "d 100 16\r\n" would print a dump.
    m.out.clear();
    m.send("\r\n");
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        m.pump(1);
        m.read_available();
    }
    assert!(
        m.out.is_empty(),
        "expected no output, got {:?}",
        String::from_utf8_lossy(&m.out)
    );
}
