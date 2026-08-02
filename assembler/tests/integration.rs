// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

use std::cell::RefCell;
use std::io::Write;
use std::path::Path;
use std::rc::Rc;

use cris_as::{assemble, assemble_with_base};
use cris_devices::{Rng, Uart, RNG_BASE, RNG_SIZE, UART_BASE, UART_IRQ, UART_SIZE};
use cris_emu::Cpu;

struct SharedVec(Rc<RefCell<Vec<u8>>>);

impl Write for SharedVec {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn load_segments(cpu: &mut Cpu, segs: &[(u32, Vec<u8>)]) {
    for (addr, data) in segs {
        cpu.load_program(*addr, data).unwrap();
    }
}

#[test]
fn hello_world_via_uart() {
    let src = "\
main: la x1, msg
      la x3, 0xF0000000
      li x4, 1
loop: lbu x2, [x1 + 0]
      beq x2, x0, done
      sb [x3 + 0], x2
      add x1, x1, x4
      jmp loop
done: halt
msg:  .byte 'H', 'e', 'l', 'l', 'o', 0
";
    let segs = assemble(src).unwrap();
    let out = Rc::new(RefCell::new(Vec::new()));
    let mut cpu = Cpu::new();
    cpu.attach_device(UART_BASE, UART_SIZE, Some(UART_IRQ), Uart::new(Box::new(SharedVec(out.clone()))));
    load_segments(&mut cpu, &segs);
    cpu.run(1000).unwrap();
    assert_eq!(*out.borrow(), b"Hello");
}

#[test]
fn irq_handler_from_assembled_ivt() {
    let src = "\
.org 0
      ei
loop: jmp loop
.org 0x80
      la x1, 0xF0000000
      lb x3, [x1 + 0]
      reti
.org 0xFFFC00
.word 0, 0, 0, 0x80
";
    let segs = assemble(src).unwrap();
    let mut uart = Uart::new(Box::new(std::io::sink()));
    uart.push_rx(b'Q');
    let mut cpu = Cpu::new();
    cpu.attach_device(UART_BASE, UART_SIZE, Some(UART_IRQ), uart);
    load_segments(&mut cpu, &segs);
    let err = cpu.run(1000);
    assert_eq!(err, Err(cris_emu::Error::StepLimit));
    assert_eq!(cpu.regs[3], b'Q' as u32);
}

fn tmpdir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("cris_as_int_{}_{}", std::process::id(), name));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn macro_in_included_file_is_usable() {
    let dir = tmpdir("int_macro");
    std::fs::write(dir.join("macros.s"), ".macro set r, v\n  li \\r, \\v\n.endm\n").unwrap();
    let src = ".include \"macros.s\"\nset x1, 42\nhalt\n";
    let segs = assemble_with_base(src, &dir).unwrap();
    assert_eq!(segs[0].1.len(), 2 * 4);
}

#[test]
fn include_stdlib_and_print() {
    let src = "\
.org 0
      la x1, 0xF0000000
      li x2, 3
      call x9, uart_init
      la x1, msg
      call x9, puts
      li x1, '!'
      call x9, putc
      halt
      .include \"stdlib/uart.s\"
msg:  .asciiz \"Hello\"
";
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let segs = assemble_with_base(src, &base).unwrap();
    let out = Rc::new(RefCell::new(Vec::new()));
    let mut cpu = Cpu::new();
    cpu.attach_device(UART_BASE, UART_SIZE, Some(UART_IRQ), Uart::new(Box::new(SharedVec(out.clone()))));
    load_segments(&mut cpu, &segs);
    cpu.run(1000).unwrap();
    assert_eq!(*out.borrow(), b"Hello!");
}

#[test]
fn itoa_formats_values() {
    let src = "\
.org 0
      la x1, 0xF0000000
      li x2, 3
      call x9, uart_init
      li x1, 0
      la x2, buf
      call x9, itoa
      la x1, buf
      call x9, puts
      li x1, '|'
      call x9, putc
      li x1, 12345
      la x2, buf
      call x9, itoa
      la x1, buf
      call x9, puts
      li x1, '|'
      call x9, putc
      la x1, -42
      la x2, buf
      call x9, itoa
      la x1, buf
      call x9, puts
      li x1, '|'
      call x9, putc
      la x1, 0x7FFFFFFF
      la x2, buf
      call x9, itoa
      la x1, buf
      call x9, puts
      li x1, '|'
      call x9, putc
      la x1, 0x80000000
      la x2, buf
      call x9, itoa
      la x1, buf
      call x9, puts
      halt
.include \"stdlib/uart.s\"
.include \"stdlib/itoa.s\"
buf:  .space 16
";
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let segs = assemble_with_base(src, &base).unwrap();
    let out = Rc::new(RefCell::new(Vec::new()));
    let mut cpu = Cpu::new();
    cpu.attach_device(UART_BASE, UART_SIZE, Some(UART_IRQ), Uart::new(Box::new(SharedVec(out.clone()))));
    load_segments(&mut cpu, &segs);
    cpu.run(2000).unwrap();
    assert_eq!(*out.borrow(), b"0|12345|-42|2147483647|-2147483648");
}

#[test]
fn sort_example_runs() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("examples");
    let src = std::fs::read_to_string(base.join("sort.s")).unwrap();
    let segs = assemble_with_base(&src, &base).unwrap();
    let out = Rc::new(RefCell::new(Vec::new()));
    let mut cpu = Cpu::new();
    cpu.attach_device(UART_BASE, UART_SIZE, Some(UART_IRQ), Uart::new(Box::new(SharedVec(out.clone()))));
    cpu.attach_device(RNG_BASE, RNG_SIZE, None, Rng::new());
    load_segments(&mut cpu, &segs);
    cpu.run(2_000_000).unwrap();
    let s = String::from_utf8_lossy(&out.borrow()).into_owned();
    assert!(s.contains("Unsorted:"), "missing unsorted header");
    assert!(s.contains("Sorted:"), "missing sorted header");
    assert!(s.contains("sorted: OK"), "sort self-check failed");
}
