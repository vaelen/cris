// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

use std::collections::VecDeque;

use cris_isa::Instruction;
use cris_devices::{AccessSize, MmioDevice};

pub const MEM_SIZE: usize = 16 * 1024 * 1024;
pub const MMIO_BASE: usize = 0xF000_0000;
pub const IVT_BASE: usize = MEM_SIZE - 1024;
pub const REG_SR: u8 = 14;
pub const REG_SP: u8 = 15;

const SR_Z: u32 = 1 << 0;
const SR_N: u32 = 1 << 1;
const SR_I: u32 = 1 << 2;
const SR_C: u32 = 1 << 3;

const EXC_DIV: u8 = 0;
const EXC_INVALID: u8 = 1;
const EXC_OOB: u8 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    UnknownInstruction { word: u32, ip: u32 },
    OutOfBounds { address: u32 },
    DivisionByZero,
    UnhandledInterrupt { vector: u8 },
    StepLimit,
    Load { message: String },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::UnknownInstruction { word, ip } => {
                write!(f, "unknown instruction 0x{word:08x} at 0x{ip:08x}")
            }
            Error::OutOfBounds { address } => write!(f, "memory access out of bounds at 0x{address:08x}"),
            Error::DivisionByZero => write!(f, "division by zero"),
            Error::UnhandledInterrupt { vector } => {
                write!(f, "interrupt vector {vector} has no handler installed")
            }
            Error::StepLimit => write!(f, "step limit exceeded"),
            Error::Load { message } => write!(f, "{message}"),
        }
    }
}

pub struct Cpu {
    pub regs: [u32; 16],
    pub ip: u32,
    pub mem: Vec<u8>,
    pending_irqs: VecDeque<u8>,
    mmio: Vec<MmioSlot>,
}

pub struct MmioSlot {
    pub base: u32,
    pub size: u32,
    pub irq: Option<u8>,
    pub device: Box<dyn MmioDevice>,
}

impl Default for Cpu {
    fn default() -> Self {
        let mut regs = [0u32; 16];
        // x15 (SP) starts just below the IVT so the stack can never overwrite it.
        regs[REG_SP as usize] = (IVT_BASE - 4) as u32;
        Cpu {
            regs,
            ip: 0,
            mem: vec![0; MEM_SIZE],
            pending_irqs: VecDeque::new(),
            mmio: Vec::new(),
        }
    }
}

impl Cpu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load_program(&mut self, addr: u32, data: &[u8]) -> Result<(), Error> {
        let start = addr as usize;
        let end = start.checked_add(data.len()).ok_or(Error::OutOfBounds { address: addr })?;
        if end > MEM_SIZE {
            return Err(Error::OutOfBounds { address: addr });
        }
        self.mem[start..end].copy_from_slice(data);
        Ok(())
    }

    pub fn load_hex(&mut self, text: &str) -> Result<(), Error> {
        let segments = cris_ihex::parse(text).map_err(|e| Error::Load {
            message: format!("line {}: {}", e.line, e.message),
        })?;
        for (addr, data) in segments {
            self.load_program(addr, &data)?;
        }
        Ok(())
    }

    pub fn run(&mut self, max_steps: u64) -> Result<(), Error> {
        for _ in 0..max_steps {
            let mut raised = Vec::new();
            for slot in &mut self.mmio {
                slot.device.step();
                if slot.device.irq_pending() {
                    debug_assert!(
                        slot.irq.is_some(),
                        "device at {:#x} raised an IRQ without an assigned vector",
                        slot.base
                    );
                    if let Some(v) = slot.irq {
                        raised.push(v);
                    }
                }
            }
            self.pending_irqs.extend(raised);
            if self.regs[REG_SR as usize] & SR_I != 0
                && let Some(v) = self.pending_irqs.pop_front()
                && !self.trap(v)?
            {
                return Err(Error::UnhandledInterrupt { vector: v });
            }
            let word = self.read(self.ip, 4)?;
            let pc = self.ip;
            self.ip = pc.wrapping_add(4);
            let Some(inst) = Instruction::decode(word) else {
                if !self.trap(EXC_INVALID)? {
                    return Err(Error::UnknownInstruction { word, ip: pc });
                }
                continue;
            };
            if let Instruction::Halt = inst {
                return Ok(());
            }
            self.exec(inst, pc)?;
        }
        Err(Error::StepLimit)
    }

    pub fn raise_irq(&mut self, vector: u8) {
        self.pending_irqs.push_back(vector);
    }

    pub fn attach_device(
        &mut self,
        base: u32,
        size: u32,
        irq: Option<u8>,
        device: impl MmioDevice + 'static,
    ) {
        assert!(base >= MMIO_BASE as u32, "device base {base:#x} is below MMIO_BASE");
        if let Some(v) = irq {
            assert!(v >= 3, "IRQ vectors 0-2 are reserved for CPU exceptions");
        }
        let lo = base as u64;
        let hi = lo + size as u64;
        for slot in &self.mmio {
            let slo = slot.base as u64;
            let shi = slo + slot.size as u64;
            assert!(
                hi <= slo || lo >= shi,
                "MMIO window {base:#x}..{hi:#x} overlaps existing device at {slo:#x}"
            );
            if let (Some(a), Some(b)) = (irq, slot.irq) {
                assert!(a != b, "IRQ vector {a} already claimed by another device");
            }
        }
        self.mmio.push(MmioSlot {
            base,
            size,
            irq,
            device: Box::new(device),
        });
    }

    fn trap(&mut self, vector: u8) -> Result<bool, Error> {
        let entry = (IVT_BASE as u32).wrapping_add(4 * vector as u32);
        let handler = self.read(entry, 4)?;
        if handler == 0 {
            return Ok(false);
        }
        let sp = self.reg(REG_SP);
        self.write(sp, 4, self.ip)?;
        self.set_reg(REG_SP, sp.wrapping_sub(4));
        let sp = self.reg(REG_SP);
        self.write(sp, 4, self.reg(REG_SR))?;
        self.set_reg(REG_SP, sp.wrapping_sub(4));
        self.regs[REG_SR as usize] &= !SR_I;
        self.ip = handler;
        Ok(true)
    }

    // An out-of-bounds access traps to the OOB exception vector if a handler is
    // installed; otherwise it becomes a hard error.
    fn fault_oob(&mut self, address: u32) -> Result<(), Error> {
        if !self.trap(EXC_OOB)? {
            return Err(Error::OutOfBounds { address });
        }
        Ok(())
    }

    fn exec(&mut self, inst: Instruction, pc: u32) -> Result<(), Error> {
        match inst {
            Instruction::Halt => unreachable!("handled in run"),
            Instruction::Add { rd, rs1, rs2 } => {
                let sum = (self.reg(rs1) as u64) + (self.reg(rs2) as u64);
                let r = sum as u32;
                self.set_reg(rd, r);
                self.set_flags(r, (sum >> 32) as u32);
            }
            Instruction::Sub { rd, rs1, rs2 } => {
                let (a, b) = (self.reg(rs1), self.reg(rs2));
                self.set_reg(rd, a.wrapping_sub(b));
                self.set_flags(a.wrapping_sub(b), (a < b) as u32);
            }
            Instruction::Mul { rd, rs1, rs2 } => {
                let r = self.reg(rs1).wrapping_mul(self.reg(rs2));
                self.set_reg(rd, r);
                self.set_flags(r, 0);
            }
            Instruction::Div { rd, rs1, rs2 } => {
                let divisor = self.reg(rs2);
                if divisor == 0 {
                    if !self.trap(EXC_DIV)? {
                        return Err(Error::DivisionByZero);
                    }
                } else {
                    let r = self.reg(rs1) / divisor;
                    self.set_reg(rd, r);
                    self.set_flags(r, 0);
                }
            }
            Instruction::Rem { rd, rs1, rs2 } => {
                let divisor = self.reg(rs2);
                if divisor == 0 {
                    if !self.trap(EXC_DIV)? {
                        return Err(Error::DivisionByZero);
                    }
                } else {
                    let r = self.reg(rs1) % divisor;
                    self.set_reg(rd, r);
                    self.set_flags(r, 0);
                }
            }
            Instruction::And { rd, rs1, rs2 } => {
                let r = self.reg(rs1) & self.reg(rs2);
                self.set_reg(rd, r);
                self.set_flags(r, 0);
            }
            Instruction::Or { rd, rs1, rs2 } => {
                let r = self.reg(rs1) | self.reg(rs2);
                self.set_reg(rd, r);
                self.set_flags(r, 0);
            }
            Instruction::Xor { rd, rs1, rs2 } => {
                let r = self.reg(rs1) ^ self.reg(rs2);
                self.set_reg(rd, r);
                self.set_flags(r, 0);
            }
            Instruction::Adc { rd, rs1, rs2 } => {
                let cin = (self.regs[REG_SR as usize] & SR_C) != 0;
                let sum = (self.reg(rs1) as u64) + (self.reg(rs2) as u64) + cin as u64;
                let r = sum as u32;
                self.set_reg(rd, r);
                self.set_flags(r, (sum >> 32) as u32);
            }
            Instruction::Sbc { rd, rs1, rs2 } => {
                let bin = (self.regs[REG_SR as usize] & SR_C) != 0;
                let a = self.reg(rs1) as u64;
                let b = (self.reg(rs2) as u64) + bin as u64;
                let r = a.wrapping_sub(b) as u32;
                self.set_reg(rd, r);
                self.set_flags(r, (a < b) as u32);
            }
            Instruction::Ret { rs1 } => {
                self.ip = self.reg(rs1);
            }
            Instruction::Reti => {
                let sp = self.reg(REG_SP).wrapping_add(4);
                self.set_reg(REG_SP, sp);
                let sr = self.read(sp, 4)?;
                let sp = sp.wrapping_add(4);
                self.set_reg(REG_SP, sp);
                let pc = self.read(sp, 4)?;
                self.regs[REG_SR as usize] = sr;
                self.ip = pc;
            }
            Instruction::Ei => {
                self.regs[REG_SR as usize] |= SR_I;
            }
            Instruction::Di => {
                self.regs[REG_SR as usize] &= !SR_I;
            }
            Instruction::Int { imm } => {
                let v = (imm as u32 & 0xFF) as u8;
                if !self.trap(v)? {
                    return Err(Error::UnhandledInterrupt { vector: v });
                }
            }
            Instruction::Sll { rd, rs1, imm } => {
                let r = self.reg(rs1).wrapping_shl((imm as u32) & 31);
                self.set_reg(rd, r);
                self.set_flags(r, 0);
            }
            Instruction::Srl { rd, rs1, imm } => {
                let r = self.reg(rs1).wrapping_shr((imm as u32) & 31);
                self.set_reg(rd, r);
                self.set_flags(r, 0);
            }
            Instruction::Sra { rd, rs1, imm } => {
                let r = (self.reg(rs1) as i32).wrapping_shr((imm as u32) & 31) as u32;
                self.set_reg(rd, r);
                self.set_flags(r, 0);
            }
            Instruction::Li { rd, imm } => {
                self.set_reg(rd, (imm as u16) as u32);
            }
            Instruction::Lui { rd, imm } => {
                self.set_reg(rd, ((imm as u32) & 0xFFFF) << 16);
            }
            Instruction::Lb { rd, rs1, imm } => {
                let addr = self.reg(rs1).wrapping_add(imm as u32);
                let Ok(v) = self.read(addr, 1) else {
                    return self.fault_oob(addr);
                };
                self.set_reg(rd, v as u8 as i8 as i32 as u32);
            }
            Instruction::Lh { rd, rs1, imm } => {
                let addr = self.reg(rs1).wrapping_add(imm as u32);
                let Ok(v) = self.read(addr, 2) else {
                    return self.fault_oob(addr);
                };
                self.set_reg(rd, v as u16 as i16 as i32 as u32);
            }
            Instruction::Lw { rd, rs1, imm } => {
                let addr = self.reg(rs1).wrapping_add(imm as u32);
                let Ok(v) = self.read(addr, 4) else {
                    return self.fault_oob(addr);
                };
                self.set_reg(rd, v);
            }
            Instruction::Lbu { rd, rs1, imm } => {
                let addr = self.reg(rs1).wrapping_add(imm as u32);
                let Ok(v) = self.read(addr, 1) else {
                    return self.fault_oob(addr);
                };
                self.set_reg(rd, v);
            }
            Instruction::Lhu { rd, rs1, imm } => {
                let addr = self.reg(rs1).wrapping_add(imm as u32);
                let Ok(v) = self.read(addr, 2) else {
                    return self.fault_oob(addr);
                };
                self.set_reg(rd, v);
            }
            Instruction::Push { rd } => {
                let sp = self.reg(REG_SP);
                if self.write(sp, 4, self.reg(rd)).is_err() {
                    return self.fault_oob(sp);
                }
                self.set_reg(REG_SP, sp.wrapping_sub(4));
            }
            Instruction::Pop { rd } => {
                let sp = self.reg(REG_SP).wrapping_add(4);
                self.set_reg(REG_SP, sp);
                let Ok(v) = self.read(sp, 4) else {
                    return self.fault_oob(sp);
                };
                self.set_reg(rd, v);
            }
            Instruction::Call { rd, imm } => {
                self.set_reg(rd, pc.wrapping_add(4));
                self.ip = pc.wrapping_add(imm as u32);
            }
            Instruction::Sb { rs1, rs2, imm } => {
                let addr = self.reg(rs1).wrapping_add(imm as u32);
                if self.write(addr, 1, self.reg(rs2)).is_err() {
                    return self.fault_oob(addr);
                }
            }
            Instruction::Sh { rs1, rs2, imm } => {
                let addr = self.reg(rs1).wrapping_add(imm as u32);
                if self.write(addr, 2, self.reg(rs2)).is_err() {
                    return self.fault_oob(addr);
                }
            }
            Instruction::Sw { rs1, rs2, imm } => {
                let addr = self.reg(rs1).wrapping_add(imm as u32);
                if self.write(addr, 4, self.reg(rs2)).is_err() {
                    return self.fault_oob(addr);
                }
            }
            Instruction::Beq { rs1, rs2, imm } => {
                if self.reg(rs1) == self.reg(rs2) {
                    self.ip = pc.wrapping_add(imm as u32);
                }
            }
            Instruction::Bne { rs1, rs2, imm } => {
                if self.reg(rs1) != self.reg(rs2) {
                    self.ip = pc.wrapping_add(imm as u32);
                }
            }
            Instruction::Bgt { rs1, rs2, imm } => {
                if (self.reg(rs1) as i32) > (self.reg(rs2) as i32) {
                    self.ip = pc.wrapping_add(imm as u32);
                }
            }
            Instruction::Blt { rs1, rs2, imm } => {
                if (self.reg(rs1) as i32) < (self.reg(rs2) as i32) {
                    self.ip = pc.wrapping_add(imm as u32);
                }
            }
            Instruction::Jmp { imm } => {
                self.ip = pc.wrapping_add(imm as u32);
            }
        }
        Ok(())
    }

    fn reg(&self, i: u8) -> u32 {
        if i == 0 { 0 } else { self.regs[i as usize] }
    }

    fn set_reg(&mut self, i: u8, v: u32) {
        if i != 0 {
            self.regs[i as usize] = v;
        }
    }

    // SR bits Z(0), N(1), C(3) reflect the last ALU result. Nothing branches on
    // them; they're informational except that ADC/SBC read the C bit.
    fn set_flags(&mut self, result: u32, carry: u32) {
        let sr = self.regs[REG_SR as usize];
        let z = if result == 0 { SR_Z } else { 0 };
        let n = if (result as i32) < 0 { SR_N } else { 0 };
        let c = if carry != 0 { SR_C } else { 0 };
        self.regs[REG_SR as usize] = (sr & !(SR_Z | SR_N | SR_C)) | z | n | c;
    }

    fn read(&mut self, addr: u32, n: usize) -> Result<u32, Error> {
        let start = addr as usize;
        if n <= MEM_SIZE && start <= MEM_SIZE - n {
            let mut v = 0u32;
            for i in 0..n {
                v |= (self.mem[start + i] as u32) << (8 * i);
            }
            return Ok(v);
        }
        if start >= MMIO_BASE {
            let s = addr as u64;
            for slot in &mut self.mmio {
                if s >= slot.base as u64 && s + n as u64 <= slot.base as u64 + slot.size as u64 {
                    return Ok(slot.device.read(addr - slot.base, map_size(n)));
                }
            }
        }
        Err(Error::OutOfBounds { address: addr })
    }

    fn write(&mut self, addr: u32, n: usize, v: u32) -> Result<(), Error> {
        let start = addr as usize;
        if n <= MEM_SIZE && start <= MEM_SIZE - n {
            for i in 0..n {
                self.mem[start + i] = (v >> (8 * i)) as u8;
            }
            return Ok(());
        }
        if start >= MMIO_BASE {
            let s = addr as u64;
            for slot in &mut self.mmio {
                if s >= slot.base as u64 && s + n as u64 <= slot.base as u64 + slot.size as u64 {
                    slot.device.write(addr - slot.base, map_size(n), v);
                    return Ok(());
                }
            }
        }
        Err(Error::OutOfBounds { address: addr })
    }
}

fn map_size(n: usize) -> AccessSize {
    match n {
        1 => AccessSize::Byte,
        2 => AccessSize::HalfWord,
        4 => AccessSize::Word,
        _ => unreachable!("access width must be 1, 2, or 4"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assemble(words: &[u32]) -> Vec<u8> {
        let mut buf = vec![0u8; 4 * words.len()];
        for (i, w) in words.iter().enumerate() {
            buf[4 * i..4 * i + 4].copy_from_slice(&w.to_le_bytes());
        }
        buf
    }

    fn set_ivt(cpu: &mut Cpu, vector: u8, handler: u32) {
        let addr = IVT_BASE + 4 * vector as usize;
        cpu.mem[addr..addr + 4].copy_from_slice(&handler.to_le_bytes());
    }

    #[test]
    fn add_two_memory_constants() {
        let mut prog = vec![0u8; 0x34];
        prog[..16].copy_from_slice(&assemble(&[
            Instruction::Lw { rd: 1, rs1: 0, imm: 0x28 }.encode(),
            Instruction::Lw { rd: 2, rs1: 0, imm: 0x2c }.encode(),
            Instruction::Add { rd: 3, rs1: 1, rs2: 2 }.encode(),
            Instruction::Sw { rs1: 0, rs2: 3, imm: 0x30 }.encode(),
        ]));
        prog[0x28..0x2c].copy_from_slice(&10u32.to_le_bytes());
        prog[0x2c..0x30].copy_from_slice(&32u32.to_le_bytes());

        let mut cpu = Cpu::new();
        cpu.load_program(0, &prog).unwrap();
        cpu.run(1000).unwrap();

        assert_eq!(cpu.regs[3], 42);
        assert_eq!(cpu.read(0x30, 4).unwrap(), 42);
    }

    // Sum 0..N with a branch loop (tests forward and backward branch offsets).
    #[test]
    fn branch_loop_sums_to_n_minus_one() {
        let mut prog = vec![0u8; 0x3c];
        prog[..36].copy_from_slice(&assemble(&[
            Instruction::Lw { rd: 1, rs1: 0, imm: 0x30 }.encode(), // x1 = N
            Instruction::Lw { rd: 5, rs1: 0, imm: 0x34 }.encode(), // x5 = 1
            Instruction::Xor { rd: 2, rs1: 2, rs2: 2 }.encode(),   // x2 = 0
            Instruction::Xor { rd: 3, rs1: 3, rs2: 3 }.encode(),   // x3 = sum
            Instruction::Beq { rs1: 2, rs2: 1, imm: 16 }.encode(), // 0x10: loop
            Instruction::Add { rd: 3, rs1: 3, rs2: 2 }.encode(),   // 0x14
            Instruction::Add { rd: 2, rs1: 2, rs2: 5 }.encode(),   // 0x18
            Instruction::Bne { rs1: 2, rs2: 1, imm: -12 }.encode(),// 0x1c
            Instruction::Sw { rs1: 0, rs2: 3, imm: 0x38 }.encode(),// 0x20: done
        ]));
        prog[0x30..0x34].copy_from_slice(&5u32.to_le_bytes());
        prog[0x34..0x38].copy_from_slice(&1u32.to_le_bytes());

        let mut cpu = Cpu::new();
        cpu.load_program(0, &prog).unwrap();
        cpu.run(1000).unwrap();

        assert_eq!(cpu.read(0x38, 4).unwrap(), 10);
    }

    #[test]
    fn call_and_ret() {
        let mut prog = vec![0u8; 0x38];
        prog[..24].copy_from_slice(&assemble(&[
            Instruction::Lw { rd: 1, rs1: 0, imm: 0x30 }.encode(), // 0x00
            Instruction::Call { rd: 9, imm: 12 }.encode(),         // 0x04 -> 0x10, x9 = 0x08
            Instruction::Sw { rs1: 0, rs2: 10, imm: 0x34 }.encode(), // 0x08
            0,                                                     // 0x0c halt
            Instruction::Add { rd: 10, rs1: 1, rs2: 1 }.encode(),  // 0x10: sub
            Instruction::Ret { rs1: 9 }.encode(),                  // 0x14 -> 0x08
        ]));
        prog[0x30..0x34].copy_from_slice(&7u32.to_le_bytes());

        let mut cpu = Cpu::new();
        cpu.load_program(0, &prog).unwrap();
        cpu.run(1000).unwrap();

        assert_eq!(cpu.read(0x34, 4).unwrap(), 14);
    }

    #[test]
    fn push_and_pop_use_sp() {
        let mut prog = vec![0u8; 0x38];
        prog[..0x14].copy_from_slice(&assemble(&[
            Instruction::Lw { rd: 1, rs1: 0, imm: 0x30 }.encode(),
            Instruction::Push { rd: 1 }.encode(),
            Instruction::Xor { rd: 1, rs1: 1, rs2: 1 }.encode(),
            Instruction::Pop { rd: 2 }.encode(),
            Instruction::Sw { rs1: 0, rs2: 2, imm: 0x34 }.encode(),
        ]));
        prog[0x30..0x34].copy_from_slice(&5u32.to_le_bytes());

        let mut cpu = Cpu::new();
        cpu.load_program(0, &prog).unwrap();
        cpu.run(1000).unwrap();

        assert_eq!(cpu.read(0x34, 4).unwrap(), 5);
        assert_eq!(cpu.regs[REG_SP as usize], (IVT_BASE - 4) as u32);
    }

    #[test]
    fn li_and_lui_build_constants() {
        let mut prog = vec![0u8; 0x14c];
        prog[..0x1c].copy_from_slice(&assemble(&[
            Instruction::Li { rd: 1, imm: 0x7fff }.encode(),
            Instruction::Li { rd: 2, imm: 0xffff }.encode(),
            Instruction::Lui { rd: 3, imm: 0x8000 }.encode(),
            Instruction::Sw { rs1: 0, rs2: 1, imm: 0x140 }.encode(),
            Instruction::Sw { rs1: 0, rs2: 2, imm: 0x144 }.encode(),
            Instruction::Sw { rs1: 0, rs2: 3, imm: 0x148 }.encode(),
            Instruction::Halt.encode(),
        ]));
        let mut cpu = Cpu::new();
        cpu.load_program(0, &prog).unwrap();
        cpu.run(1000).unwrap();

        assert_eq!(cpu.read(0x140, 4).unwrap(), 0x0000_7fff);
        assert_eq!(cpu.read(0x144, 4).unwrap(), 0x0000_ffff);
        assert_eq!(cpu.read(0x148, 4).unwrap(), 0x8000_0000);
    }

    #[test]
    fn unsigned_loads_dont_sign_extend() {
        let mut prog = vec![0u8; 0x158];
        prog[..0x24].copy_from_slice(&assemble(&[
            Instruction::Lb { rd: 1, rs1: 0, imm: 0x140 }.encode(),
            Instruction::Lbu { rd: 2, rs1: 0, imm: 0x140 }.encode(),
            Instruction::Lh { rd: 3, rs1: 0, imm: 0x144 }.encode(),
            Instruction::Lhu { rd: 4, rs1: 0, imm: 0x144 }.encode(),
            Instruction::Sw { rs1: 0, rs2: 1, imm: 0x148 }.encode(),
            Instruction::Sw { rs1: 0, rs2: 2, imm: 0x14c }.encode(),
            Instruction::Sw { rs1: 0, rs2: 3, imm: 0x150 }.encode(),
            Instruction::Sw { rs1: 0, rs2: 4, imm: 0x154 }.encode(),
            Instruction::Halt.encode(),
        ]));
        prog[0x140] = 0x80;
        prog[0x144..0x146].copy_from_slice(&0x8000u16.to_le_bytes());

        let mut cpu = Cpu::new();
        cpu.load_program(0, &prog).unwrap();
        cpu.run(1000).unwrap();

        assert_eq!(cpu.read(0x148, 4).unwrap(), 0xffff_ff80);
        assert_eq!(cpu.read(0x14c, 4).unwrap(), 0x0000_0080);
        assert_eq!(cpu.read(0x150, 4).unwrap(), 0xffff_8000);
        assert_eq!(cpu.read(0x154, 4).unwrap(), 0x0000_8000);
    }

    #[test]
    fn jmp_branches_unconditionally() {
        let mut prog = vec![0u8; 0x144];
        prog[..0x18].copy_from_slice(&assemble(&[
            Instruction::Li { rd: 1, imm: 1 }.encode(),
            Instruction::Jmp { imm: 8 }.encode(),        // 0x04 -> 0x0c
            Instruction::Li { rd: 2, imm: 99 }.encode(), // 0x08 skipped
            Instruction::Li { rd: 2, imm: 5 }.encode(),  // 0x0c
            Instruction::Sw { rs1: 0, rs2: 2, imm: 0x140 }.encode(),
            Instruction::Halt.encode(),
        ]));
        let mut cpu = Cpu::new();
        cpu.load_program(0, &prog).unwrap();
        cpu.run(1000).unwrap();

        assert_eq!(cpu.regs[2], 5);
    }

    #[test]
    fn rem_computes_remainder() {
        let mut prog = vec![0u8; 0x148];
        prog[..0x1c].copy_from_slice(&assemble(&[
            Instruction::Li { rd: 1, imm: 17 }.encode(),
            Instruction::Li { rd: 2, imm: 5 }.encode(),
            Instruction::Div { rd: 3, rs1: 1, rs2: 2 }.encode(),
            Instruction::Rem { rd: 4, rs1: 1, rs2: 2 }.encode(),
            Instruction::Sw { rs1: 0, rs2: 3, imm: 0x140 }.encode(),
            Instruction::Sw { rs1: 0, rs2: 4, imm: 0x144 }.encode(),
            Instruction::Halt.encode(),
        ]));
        let mut cpu = Cpu::new();
        cpu.load_program(0, &prog).unwrap();
        cpu.run(1000).unwrap();

        assert_eq!(cpu.read(0x140, 4).unwrap(), 3);
        assert_eq!(cpu.read(0x144, 4).unwrap(), 2);
    }

    #[test]
    fn adc_sbc_chain_carry() {
        let mut prog = vec![0u8; 0x150];
        prog[..0x38].copy_from_slice(&assemble(&[
            Instruction::Lui { rd: 1, imm: 0xffff }.encode(), // x1 = 0xffff0000
            Instruction::Li { rd: 2, imm: 0xffff }.encode(),  // x2 = 0x0000ffff
            Instruction::Or { rd: 1, rs1: 1, rs2: 2 }.encode(), // x1 = 0xffffffff
            Instruction::Li { rd: 2, imm: 1 }.encode(),       // x2 = 1
            Instruction::Add { rd: 3, rs1: 1, rs2: 2 }.encode(), // x3 = 0, C = 1
            Instruction::Adc { rd: 4, rs1: 1, rs2: 2 }.encode(), // x4 = 1, C = 1
            Instruction::Li { rd: 6, imm: 0 }.encode(),       // x6 = 0
            Instruction::Sub { rd: 5, rs1: 6, rs2: 2 }.encode(), // x5 = 0xffffffff, C = 1
            Instruction::Sbc { rd: 7, rs1: 6, rs2: 2 }.encode(), // x7 = 0xfffffffe
            Instruction::Sw { rs1: 0, rs2: 3, imm: 0x140 }.encode(),
            Instruction::Sw { rs1: 0, rs2: 4, imm: 0x144 }.encode(),
            Instruction::Sw { rs1: 0, rs2: 5, imm: 0x148 }.encode(),
            Instruction::Sw { rs1: 0, rs2: 7, imm: 0x14c }.encode(),
            Instruction::Halt.encode(),
        ]));
        let mut cpu = Cpu::new();
        cpu.load_program(0, &prog).unwrap();
        cpu.run(1000).unwrap();

        assert_eq!(cpu.read(0x140, 4).unwrap(), 0x0000_0000);
        assert_eq!(cpu.read(0x144, 4).unwrap(), 0x0000_0001);
        assert_eq!(cpu.read(0x148, 4).unwrap(), 0xffff_ffff);
        assert_eq!(cpu.read(0x14c, 4).unwrap(), 0xffff_fffe);
    }

    #[test]
    fn int_traps_to_handler_and_reti_resumes() {
        let mut prog = vec![0u8; 0x124];
        prog[..0x20].copy_from_slice(&assemble(&[
            // install handler for vector 5 at 0x100 (IVT entry 0x00fffc14)
            Instruction::Lui { rd: 2, imm: 0x00ff }.encode(),
            Instruction::Li { rd: 3, imm: 0xfc14 }.encode(),
            Instruction::Or { rd: 2, rs1: 2, rs2: 3 }.encode(),
            Instruction::Li { rd: 4, imm: 0x0100 }.encode(),
            Instruction::Sw { rs1: 2, rs2: 4, imm: 0 }.encode(),
            Instruction::Int { imm: 5 }.encode(),
            Instruction::Sw { rs1: 0, rs2: 5, imm: 0x120 }.encode(),
            Instruction::Halt.encode(),
        ]));
        prog[0x100..0x108].copy_from_slice(&assemble(&[
            Instruction::Li { rd: 5, imm: 42 }.encode(),
            Instruction::Reti.encode(),
        ]));

        let mut cpu = Cpu::new();
        cpu.load_program(0, &prog).unwrap();
        cpu.run(1000).unwrap();

        assert_eq!(cpu.read(0x120, 4).unwrap(), 42);
    }

    #[test]
    fn irq_delivered_when_enabled() {
        let mut prog = vec![0u8; 0x110];
        prog[..8].copy_from_slice(&assemble(&[
            Instruction::Ei.encode(),
            Instruction::Halt.encode(),
        ]));
        prog[0x100..0x108].copy_from_slice(&assemble(&[
            Instruction::Li { rd: 6, imm: 99 }.encode(),
            Instruction::Reti.encode(),
        ]));

        let mut cpu = Cpu::new();
        set_ivt(&mut cpu, 5, 0x100);
        cpu.raise_irq(5);
        cpu.load_program(0, &prog).unwrap();
        cpu.run(1000).unwrap();

        assert_eq!(cpu.regs[6], 99);
    }

    #[test]
    fn irq_held_pending_until_enabled() {
        let mut prog = vec![0u8; 8];
        prog[..8].copy_from_slice(&assemble(&[
            Instruction::Li { rd: 1, imm: 1 }.encode(),
            Instruction::Halt.encode(),
        ]));

        let mut cpu = Cpu::new();
        set_ivt(&mut cpu, 5, 0x100);
        cpu.raise_irq(5);
        cpu.load_program(0, &prog).unwrap();
        cpu.run(1000).unwrap();

        assert_eq!(cpu.regs[6], 0, "handler must not run while IE is clear");
    }

    #[test]
    fn exception_traps_to_handler_when_installed() {
        let mut prog = vec![0u8; 0x124];
        prog[..0x28].copy_from_slice(&assemble(&[
            // install handler for vector 0 (div by zero) at 0x100
            Instruction::Lui { rd: 2, imm: 0x00ff }.encode(),
            Instruction::Li { rd: 3, imm: 0xfc00 }.encode(),
            Instruction::Or { rd: 2, rs1: 2, rs2: 3 }.encode(),
            Instruction::Li { rd: 4, imm: 0x0100 }.encode(),
            Instruction::Sw { rs1: 2, rs2: 4, imm: 0 }.encode(),
            Instruction::Li { rd: 1, imm: 10 }.encode(),
            Instruction::Li { rd: 5, imm: 0 }.encode(),
            Instruction::Div { rd: 6, rs1: 1, rs2: 5 }.encode(),
            Instruction::Sw { rs1: 0, rs2: 7, imm: 0x120 }.encode(),
            Instruction::Halt.encode(),
        ]));
        prog[0x100..0x108].copy_from_slice(&assemble(&[
            Instruction::Li { rd: 7, imm: 77 }.encode(),
            Instruction::Reti.encode(),
        ]));

        let mut cpu = Cpu::new();
        cpu.load_program(0, &prog).unwrap();
        cpu.run(1000).unwrap();

        assert_eq!(cpu.read(0x120, 4).unwrap(), 77);
    }

    #[test]
    fn division_by_zero_errors_without_handler() {
        let prog = assemble(&[Instruction::Div { rd: 3, rs1: 1, rs2: 2 }.encode()]);
        let mut cpu = Cpu::new();
        cpu.regs[1] = 10;
        cpu.load_program(0, &prog).unwrap();
        assert_eq!(cpu.run(100), Err(Error::DivisionByZero));
    }

    #[test]
    fn unknown_instruction_errors_without_handler() {
        let prog = assemble(&[0xFFFF_FFFF]);
        let mut cpu = Cpu::new();
        cpu.load_program(0, &prog).unwrap();
        assert!(matches!(cpu.run(100), Err(Error::UnknownInstruction { .. })));
    }

    #[test]
    fn out_of_bounds_store_errors_without_handler() {
        let prog = assemble(&[Instruction::Sw { rs1: 0, rs2: 3, imm: -1 }.encode()]);
        let mut cpu = Cpu::new();
        cpu.load_program(0, &prog).unwrap();
        assert!(matches!(cpu.run(100), Err(Error::OutOfBounds { .. })));
    }

    #[test]
    fn zero_word_halts() {
        let mut cpu = Cpu::new();
        cpu.run(10).unwrap();
        assert_eq!(cpu.ip, 4);
    }

    #[test]
    fn attach_device_validation() {
        use cris_devices::{Uart, UART_BASE, UART_IRQ, UART_SIZE};

        let mut cpu = Cpu::new();
        let panic_on = |cpu: &mut Cpu, base, size, irq| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                cpu.attach_device(base, size, irq, Uart::new(Box::new(std::io::sink())));
            }))
            .is_err()
        };

        assert!(panic_on(&mut cpu, 0x1000, 8, Some(UART_IRQ)), "base below MMIO_BASE must panic");
        assert!(panic_on(&mut cpu, UART_BASE, 8, Some(1)), "reserved IRQ vector must panic");
        assert!(panic_on(&mut cpu, UART_BASE, 8, Some(2)), "reserved IRQ vector must panic");

        cpu.attach_device(UART_BASE, UART_SIZE, Some(UART_IRQ), Uart::new(Box::new(std::io::sink())));
        assert!(panic_on(&mut cpu, 0xF000_0100, 8, Some(UART_IRQ)), "duplicate IRQ must panic");
        assert!(panic_on(&mut cpu, UART_BASE, 8, None), "overlapping window must panic");
        assert!(panic_on(&mut cpu, UART_BASE + 4, 8, None), "overlapping window must panic");
    }

    #[test]
    fn run_calls_device_step() {
        use std::cell::RefCell;
        use std::rc::Rc;

        struct StepCounter(Rc<RefCell<usize>>);
        impl MmioDevice for StepCounter {
            fn read(&mut self, _offset: u32, _size: AccessSize) -> u32 {
                0
            }
            fn write(&mut self, _offset: u32, _size: AccessSize, _value: u32) {}
            fn step(&mut self) {
                *self.0.borrow_mut() += 1;
            }
        }

        let counter = Rc::new(RefCell::new(0usize));
        let mut cpu = Cpu::new();
        cpu.attach_device(MMIO_BASE as u32, 4, None, StepCounter(counter.clone()));
        // All-zero memory decodes as Halt at address 0, so exactly one step runs.
        cpu.run(10).unwrap();
        assert_eq!(*counter.borrow(), 1);
    }

    #[test]
    fn mmio_dispatch_round_trip() {
        use std::cell::RefCell;
        use std::io::Write;
        use std::rc::Rc;
        use cris_devices::{Uart, UART_BASE};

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

        let out = Rc::new(RefCell::new(Vec::new()));
        let prog = assemble(&[
            Instruction::Lui { rd: 1, imm: 0xF000 }.encode(),      // x1 = UART_BASE
            Instruction::Li { rd: 2, imm: b'Z' as i32 }.encode(),  // x2 = 'Z'
            Instruction::Sb { rs1: 1, rs2: 2, imm: 0 }.encode(),   // transmit 'Z'
            Instruction::Lw { rd: 3, rs1: 1, imm: 4 }.encode(),    // x3 = UART_STATUS
            Instruction::Sw { rs1: 0, rs2: 3, imm: 0x140 }.encode(), // stash status in RAM
            Instruction::Halt.encode(),
        ]);
        let mut cpu = Cpu::new();
        cpu.attach_device(UART_BASE, 8, Some(3), Uart::new(Box::new(SharedVec(out.clone()))));
        cpu.load_program(0, &prog).unwrap();
        cpu.run(100).unwrap();

        assert_eq!(*out.borrow(), b"Z");
        assert_eq!(cpu.regs[3], 5); // TX ready + DCD, no RX
    }

    #[test]
    fn straddling_mmio_access_faults() {
        use cris_devices::{Uart, UART_BASE};

        let prog = assemble(&[
            Instruction::Lui { rd: 1, imm: 0xF000 }.encode(), // x1 = UART_BASE
            Instruction::Li { rd: 2, imm: 1 }.encode(),       // x2 = 1
            Instruction::Sw { rs1: 1, rs2: 2, imm: 6 }.encode(), // 4-byte write at +6 straddles the 8-byte window
            Instruction::Halt.encode(),
        ]);
        let mut cpu = Cpu::new();
        cpu.attach_device(UART_BASE, 8, Some(3), Uart::new(Box::new(std::io::sink())));
        cpu.load_program(0, &prog).unwrap();
        let err = cpu.run(100).unwrap_err();
        assert_eq!(err, Error::OutOfBounds { address: 0xF000_0006 });
    }

    #[test]
    fn uart_irq_delivers_to_handler() {
        use cris_devices::{Uart, UART_BASE};

        let mut uart = Uart::new(Box::new(std::io::sink()));
        uart.push_rx(b'Q');

        let prog = assemble(&[
            Instruction::Ei.encode(),          // 0x00
            Instruction::Halt.encode(),        // 0x04
        ]);
        let handler = assemble(&[
            Instruction::Lui { rd: 1, imm: 0xF000 }.encode(), // 0x80
            Instruction::Lbu { rd: 3, rs1: 1, imm: 0 }.encode(), // x3 = UART_DATA (byte-only register)
            Instruction::Reti.encode(),
        ]);

        let mut cpu = Cpu::new();
        cpu.attach_device(UART_BASE, 8, Some(3), uart);
        cpu.load_program(0, &prog).unwrap();
        cpu.load_program(0x80, &handler).unwrap();
        set_ivt(&mut cpu, 3, 0x80);

        cpu.run(20).unwrap();
        assert_eq!(cpu.regs[3], b'Q' as u32);
    }

    #[test]
    fn unmapped_mmio_traps() {
        use cris_devices::{Uart, UART_BASE};

        let prog = assemble(&[
            Instruction::Lui { rd: 1, imm: 0xF000 }.encode(),
            Instruction::Li { rd: 2, imm: 1 }.encode(),
            Instruction::Sw { rs1: 1, rs2: 2, imm: 0x1000 }.encode(), // beyond the 8-byte window
            Instruction::Halt.encode(),
        ]);
        let mut cpu = Cpu::new();
        cpu.attach_device(UART_BASE, 8, Some(3), Uart::new(Box::new(std::io::sink())));
        cpu.load_program(0, &prog).unwrap();
        let err = cpu.run(100).unwrap_err();
        assert_eq!(err, Error::OutOfBounds { address: 0xF000_1000 });
    }

    #[test]
    fn load_hex_multiple_segments() {
        let segments = vec![
            (0u32, vec![1, 2, 3, 4]),
            (0x80u32, b"abcd".to_vec()),
        ];
        let hex = cris_ihex::emit(&segments).unwrap();
        let mut cpu = Cpu::new();
        cpu.load_hex(&hex).unwrap();
        assert_eq!(&cpu.mem[0..4], &[1, 2, 3, 4]);
        assert_eq!(&cpu.mem[0x80..0x84], b"abcd");
    }

    #[test]
    fn load_hex_runs_program() {
        let prog = Instruction::Halt.encode();
        let hex = cris_ihex::emit(&[(0u32, prog.to_le_bytes().to_vec())]).unwrap();
        let mut cpu = Cpu::new();
        cpu.load_hex(&hex).unwrap();
        cpu.run(10).unwrap();
    }

    #[test]
    fn load_hex_bad_input_errors() {
        let mut cpu = Cpu::new();
        let err = cpu.load_hex(":00000001FE\n").unwrap_err();
        assert!(matches!(err, Error::Load { .. }));
    }
}
