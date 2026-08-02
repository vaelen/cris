// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use cris_devices::{
    NetUart, Uart, NET_UART_BASE, NET_UART_IRQ, NET_UART_SIZE, UART_BASE, UART_IRQ, UART_SIZE,
};
use cris_emu::Cpu;
use cris_isa::Instruction;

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
        let mut matched = false;
        let mut idle = 0;
        loop {
            let before = self.out.len();
            self.pump(1);
            self.read_available();
            idle = if self.out.len() > before { 0 } else { idle + 1 };
            if self.out.starts_with(prefix) {
                matched = true;
            }
            // The NetUART delivers TX to the socket in batches (once per 64
            // CPU steps), so a matched message may still be partly in flight.
            // Keep reading until delivery settles so no stale bytes leak into
            // the next command's output.
            if matched && idle >= 2 {
                return;
            }
            if self.out.len() > prefix.len() && !self.out.starts_with(prefix) {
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
    m.client.shutdown(std::net::Shutdown::Both).unwrap();
    // Pump so the disconnect is detected (FIN read, conn = None, disconnect
    // IRQ delivered) before reconnecting; otherwise the NetUART's accept()
    // drops the new connection while the old one is still current, and the
    // reconnect never reaches the monitor.
    for _ in 0..20 {
        m.pump(1);
    }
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
        if !m.out.is_empty() {
            break;
        }
    }
    assert!(
        m.out.is_empty(),
        "expected no output, got {:?}",
        String::from_utf8_lossy(&m.out)
    );
}

#[test]
fn dump_prints_exact_rows() {
    let mut m = boot();
    let known = [
        0xDE, 0xAD, 0xBE, 0xEF, 0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99,
        0xAA, 0xBB,
    ];
    m.cpu.load_program(0x100, &known).unwrap();
    let header = format!(
        "{}0  1  2  3  4  5  6  7  8  9  A  B  C  D  E  F\r\n",
        " ".repeat(12)
    );
    let expected =
        format!("{header}00000100: DE AD BE EF 00 11 22 33 44 55 66 77 88 99 AA BB\r\n");
    m.command_exact("d 100 16\n", &expected);
}

#[test]
fn dump_partial_last_row() {
    let mut m = boot();
    m.cpu
        .load_program(0x110, &[0xAA, 0xBB, 0xCC, 0xDD, 0xEE])
        .unwrap();
    let header = format!(
        "{}0  1  2  3  4  5  6  7  8  9  A  B  C  D  E  F\r\n",
        " ".repeat(12)
    );
    let expected = format!("{header}00000110: AA BB CC DD EE\r\n");
    m.command_exact("d 110 5\n", &expected);
}

#[test]
fn dump_defaults_to_256_bytes() {
    let mut m = boot();
    // Load known data at a clean address; the dump default (no count given)
    // must print 16 rows = 256 bytes.
    let data: Vec<u8> = (0..256u32).map(|i| (i % 256) as u8).collect();
    m.cpu.load_program(0x100000, &data).unwrap();
    let mut expected = format!(
        "{}0  1  2  3  4  5  6  7  8  9  A  B  C  D  E  F\r\n",
        " ".repeat(12)
    );
    for row in 0..16u32 {
        expected.push_str(&format!("001000{:02X}: ", row * 16));
        for col in 0..16u32 {
            expected.push_str(&format!("{:02X}", data[(row * 16 + col) as usize]));
            if col < 15 {
                expected.push(' ');
            }
        }
        expected.push_str("\r\n");
    }
    m.command_exact("d 100000\n", &expected);
}

#[test]
fn dump_out_of_range_errors() {
    let mut m = boot();
    m.command_prefix("d 1000000 16\n", "error:");
    m.command_prefix("d 0 20000000\n", "error:");
}

const REGS: [u32; 13] = [
    0x11110000, 0x22220000, 0x33330000, 0x44440000, 0x55550000, 0x66660000, 0x77770000,
    0x88880000, 0x99990000, 0x0a0a0000, 0x0b0b0000, 0x0c0c0000, 0x0d0d0000,
];

#[test]
fn registers_list_values() {
    let mut m = boot();
    let mut expected = String::from("x00 = 0x00000000\r\n");
    for (i, v) in REGS.iter().enumerate() {
        expected.push_str(&format!("x{:02} = 0x{:08X}\r\n", i + 1, v));
    }
    expected.push_str("SR  = 0x00000004\r\n");
    expected.push_str("SP  = 0x00FFFBFC\r\n");
    m.command_prefix("r\n", &expected);
}

#[test]
fn registers_preserved_across_commands() {
    let mut m = boot();
    m.command_prefix("r\n", "x00 = ");
    let header = format!(
        "{}0  1  2  3  4  5  6  7  8  9  A  B  C  D  E  F\r\n",
        " ".repeat(12)
    );
    // The demo program occupies 0x00..0xa4; 0x100 is past it, so the dump is
    // all zeros. Verify the dump command still works after `r`.
    m.command_exact("d 100 4\n", &format!("{header}00000100: 00 00 00 00\r\n"));
    m.command_prefix("?\n", "CRIS monitor");
    // The demo loop re-stores x1..x13 every iteration; after several handler
    // invocations they must be unchanged in the CPU and in memory.
    for (i, v) in REGS.iter().enumerate() {
        assert_eq!(m.cpu.regs[i + 1], *v, "register x{} changed", i + 1);
    }
    let mut expected = Vec::new();
    for v in REGS {
        expected.extend_from_slice(&v.to_le_bytes());
    }
    assert_eq!(&m.cpu.mem[0x1000..0x1034], &expected[..]);
}

#[test]
fn set_bare_form_writes_memory() {
    let mut m = boot();
    m.out.clear();
    m.send("100: DE AD BE EF\n");
    for _ in 0..20 {
        m.pump(1);
    }
    m.out.clear();
    let header = format!(
        "{}0  1  2  3  4  5  6  7  8  9  A  B  C  D  E  F\r\n",
        " ".repeat(12)
    );
    let expected = format!("{header}00000100: DE AD BE EF\r\n");
    m.command_exact("d 100 4\n", &expected);
}

#[test]
fn set_s_form_writes_memory() {
    let mut m = boot();
    m.out.clear();
    m.send("s 110 DE AD\n");
    for _ in 0..20 {
        m.pump(1);
    }
    m.out.clear();
    let header = format!(
        "{}0  1  2  3  4  5  6  7  8  9  A  B  C  D  E  F\r\n",
        " ".repeat(12)
    );
    let expected = format!("{header}00000110: DE AD\r\n");
    m.command_exact("d 110 2\n", &expected);
}

#[test]
fn set_odd_digits_errors() {
    let mut m = boot();
    m.command_prefix("100: D\n", "error:");
}

#[test]
fn set_bad_address_errors() {
    let mut m = boot();
    m.command_prefix("FFFFFFFF: 12\n", "error:");
    m.command_prefix("1000000: 12\n", "error:");
}

#[test]
fn jump_resumes_at_address() {
    let mut m = boot();
    m.cpu
        .load_program(0x100, &Instruction::Li { rd: 5, imm: 0xDEAD }.encode().to_le_bytes())
        .unwrap();
    m.cpu
        .load_program(0x104, &Instruction::Halt.encode().to_le_bytes())
        .unwrap();
    m.out.clear();
    m.send("j 100\n");
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut halted = false;
    while !halted && Instant::now() < deadline {
        halted = m.pump(8);
    }
    assert!(halted, "machine did not halt after `j 100`");
    assert_eq!(m.cpu.regs[5], 0xDEAD);
    // The handler must pop the 13 saved registers and `reti` before jumping;
    // a jump from inside the handler would leave SP at 0x00FFFBC0.
    assert_eq!(m.cpu.regs[15], 0x00FFFBFC);
}

#[test]
fn jump_bad_address_errors() {
    let mut m = boot();
    m.command_prefix("j 1000000\n", "error:");
}
