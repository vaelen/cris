// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

fn r_type(op: u32, rd: u8, rs1: u8, rs2: u8, funct: u32) -> u32 {
    (op << 27)
        | ((rd as u32 & 0xF) << 20)
        | ((rs1 as u32 & 0xF) << 16)
        | ((rs2 as u32 & 0xF) << 12)
        | (funct & 0xF)
}

fn i_type(op: u32, rd: u8, rs1: u8, imm: i32) -> u32 {
    (op << 27) | ((rd as u32 & 0xF) << 20) | ((rs1 as u32 & 0xF) << 16) | (imm as u32 & 0xFFFF)
}

fn sb_type(op: u32, rs1: u8, rs2: u8, imm: i32) -> u32 {
    (op << 27) | ((rs1 as u32 & 0xF) << 20) | ((rs2 as u32 & 0xF) << 16) | (imm as u32 & 0xFFFF)
}

fn sign_extend16(v: i32) -> i32 {
    (v << 16) >> 16
}

const ALU_ADD: u32 = 0;
const ALU_SUB: u32 = 1;
const ALU_MUL: u32 = 2;
const ALU_DIV: u32 = 3;
const ALU_AND: u32 = 4;
const ALU_OR: u32 = 5;
const ALU_XOR: u32 = 6;
const ALU_REM: u32 = 7;
const ALU_ADC: u32 = 8;
const ALU_SBC: u32 = 9;

#[derive(Debug, Clone, PartialEq)]
pub enum Instruction {
    // R-type ALU (opcode 0x01, funct selects operation)
    Add { rd: u8, rs1: u8, rs2: u8 },
    Sub { rd: u8, rs1: u8, rs2: u8 },
    Mul { rd: u8, rs1: u8, rs2: u8 },
    Div { rd: u8, rs1: u8, rs2: u8 },
    And { rd: u8, rs1: u8, rs2: u8 },
    Or  { rd: u8, rs1: u8, rs2: u8 },
    Xor { rd: u8, rs1: u8, rs2: u8 },
    Rem { rd: u8, rs1: u8, rs2: u8 },
    Adc { rd: u8, rs1: u8, rs2: u8 },
    Sbc { rd: u8, rs1: u8, rs2: u8 },

    // Other R-type
    Halt,            // 0x00
    Ret { rs1: u8 }, // 0x02
    Reti,            // 0x03
    Ei,              // 0x04
    Di,              // 0x05

    // I-type
    Sll  { rd: u8, rs1: u8, imm: i32 }, // 0x06
    Srl  { rd: u8, rs1: u8, imm: i32 }, // 0x07
    Sra  { rd: u8, rs1: u8, imm: i32 }, // 0x08
    Li   { rd: u8, imm: i32 },          // 0x09
    Lui  { rd: u8, imm: i32 },          // 0x0A
    Lb   { rd: u8, rs1: u8, imm: i32 }, // 0x0B
    Lh   { rd: u8, rs1: u8, imm: i32 }, // 0x0C
    Lw   { rd: u8, rs1: u8, imm: i32 }, // 0x0D
    Lbu  { rd: u8, rs1: u8, imm: i32 }, // 0x0E
    Lhu  { rd: u8, rs1: u8, imm: i32 }, // 0x0F
    Push { rd: u8 },                    // 0x10
    Pop  { rd: u8 },                    // 0x11
    Call { rd: u8, imm: i32 },          // 0x12
    Int  { imm: i32 },                  // 0x13

    // S/B-type
    Sb   { rs1: u8, rs2: u8, imm: i32 }, // 0x14
    Sh   { rs1: u8, rs2: u8, imm: i32 }, // 0x15
    Sw   { rs1: u8, rs2: u8, imm: i32 }, // 0x16
    Beq  { rs1: u8, rs2: u8, imm: i32 }, // 0x17
    Bne  { rs1: u8, rs2: u8, imm: i32 }, // 0x18
    Bgt  { rs1: u8, rs2: u8, imm: i32 }, // 0x19
    Blt  { rs1: u8, rs2: u8, imm: i32 }, // 0x1A
    Jmp  { imm: i32 },                  // 0x1B
}

impl Instruction {
    pub fn encode(&self) -> u32 {
        match self {
            // R-type ALU
            Instruction::Add { rd, rs1, rs2 } => r_type(0x01, *rd, *rs1, *rs2, ALU_ADD),
            Instruction::Sub { rd, rs1, rs2 } => r_type(0x01, *rd, *rs1, *rs2, ALU_SUB),
            Instruction::Mul { rd, rs1, rs2 } => r_type(0x01, *rd, *rs1, *rs2, ALU_MUL),
            Instruction::Div { rd, rs1, rs2 } => r_type(0x01, *rd, *rs1, *rs2, ALU_DIV),
            Instruction::And { rd, rs1, rs2 } => r_type(0x01, *rd, *rs1, *rs2, ALU_AND),
            Instruction::Or  { rd, rs1, rs2 } => r_type(0x01, *rd, *rs1, *rs2, ALU_OR),
            Instruction::Xor { rd, rs1, rs2 } => r_type(0x01, *rd, *rs1, *rs2, ALU_XOR),
            Instruction::Rem { rd, rs1, rs2 } => r_type(0x01, *rd, *rs1, *rs2, ALU_REM),
            Instruction::Adc { rd, rs1, rs2 } => r_type(0x01, *rd, *rs1, *rs2, ALU_ADC),
            Instruction::Sbc { rd, rs1, rs2 } => r_type(0x01, *rd, *rs1, *rs2, ALU_SBC),

            // Other R-type
            Instruction::Halt => 0,
            Instruction::Ret { rs1 } => (0x02 << 27) | ((*rs1 as u32 & 0xF) << 16),
            Instruction::Reti => 0x03 << 27,
            Instruction::Ei => 0x04 << 27,
            Instruction::Di => 0x05 << 27,

            // I-type
            Instruction::Sll  { rd, rs1, imm } => i_type(0x06, *rd, *rs1, *imm),
            Instruction::Srl  { rd, rs1, imm } => i_type(0x07, *rd, *rs1, *imm),
            Instruction::Sra  { rd, rs1, imm } => i_type(0x08, *rd, *rs1, *imm),
            Instruction::Li   { rd, imm } => i_type(0x09, *rd, 0, *imm),
            Instruction::Lui  { rd, imm } => i_type(0x0A, *rd, 0, *imm),
            Instruction::Lb   { rd, rs1, imm } => i_type(0x0B, *rd, *rs1, *imm),
            Instruction::Lh   { rd, rs1, imm } => i_type(0x0C, *rd, *rs1, *imm),
            Instruction::Lw   { rd, rs1, imm } => i_type(0x0D, *rd, *rs1, *imm),
            Instruction::Lbu  { rd, rs1, imm } => i_type(0x0E, *rd, *rs1, *imm),
            Instruction::Lhu  { rd, rs1, imm } => i_type(0x0F, *rd, *rs1, *imm),
            Instruction::Push { rd } => (0x10 << 27) | ((*rd as u32 & 0xF) << 20),
            Instruction::Pop  { rd } => (0x11 << 27) | ((*rd as u32 & 0xF) << 20),
            Instruction::Call { rd, imm } => i_type(0x12, *rd, 0, *imm),
            Instruction::Int  { imm } => i_type(0x13, 0, 0, *imm),

            // S/B-type
            Instruction::Sb  { rs1, rs2, imm } => sb_type(0x14, *rs1, *rs2, *imm),
            Instruction::Sh  { rs1, rs2, imm } => sb_type(0x15, *rs1, *rs2, *imm),
            Instruction::Sw  { rs1, rs2, imm } => sb_type(0x16, *rs1, *rs2, *imm),
            Instruction::Beq { rs1, rs2, imm } => sb_type(0x17, *rs1, *rs2, *imm),
            Instruction::Bne { rs1, rs2, imm } => sb_type(0x18, *rs1, *rs2, *imm),
            Instruction::Bgt { rs1, rs2, imm } => sb_type(0x19, *rs1, *rs2, *imm),
            Instruction::Blt { rs1, rs2, imm } => sb_type(0x1A, *rs1, *rs2, *imm),
            Instruction::Jmp { imm } => sb_type(0x1B, 0, 0, *imm),
        }
    }

    pub fn decode(bits: u32) -> Option<Self> {
        let f20 = ((bits >> 20) & 0xF) as u8;
        let f16 = ((bits >> 16) & 0xF) as u8;
        let f12 = ((bits >> 12) & 0xF) as u8;
        let funct = bits & 0xF;
        let imm = sign_extend16((bits & 0xFFFF) as i32);
        match bits >> 27 {
            // R-type
            0x00 => Some(Instruction::Halt),
            0x01 => match funct {
                ALU_ADD => Some(Instruction::Add { rd: f20, rs1: f16, rs2: f12 }),
                ALU_SUB => Some(Instruction::Sub { rd: f20, rs1: f16, rs2: f12 }),
                ALU_MUL => Some(Instruction::Mul { rd: f20, rs1: f16, rs2: f12 }),
                ALU_DIV => Some(Instruction::Div { rd: f20, rs1: f16, rs2: f12 }),
                ALU_AND => Some(Instruction::And { rd: f20, rs1: f16, rs2: f12 }),
                ALU_OR  => Some(Instruction::Or  { rd: f20, rs1: f16, rs2: f12 }),
                ALU_XOR => Some(Instruction::Xor { rd: f20, rs1: f16, rs2: f12 }),
                ALU_REM => Some(Instruction::Rem { rd: f20, rs1: f16, rs2: f12 }),
                ALU_ADC => Some(Instruction::Adc { rd: f20, rs1: f16, rs2: f12 }),
                ALU_SBC => Some(Instruction::Sbc { rd: f20, rs1: f16, rs2: f12 }),
                _ => None,
            },
            0x02 => Some(Instruction::Ret { rs1: f16 }),
            0x03 => Some(Instruction::Reti),
            0x04 => Some(Instruction::Ei),
            0x05 => Some(Instruction::Di),

            // I-type
            0x06 => Some(Instruction::Sll  { rd: f20, rs1: f16, imm }),
            0x07 => Some(Instruction::Srl  { rd: f20, rs1: f16, imm }),
            0x08 => Some(Instruction::Sra  { rd: f20, rs1: f16, imm }),
            0x09 => Some(Instruction::Li   { rd: f20, imm }),
            0x0A => Some(Instruction::Lui  { rd: f20, imm }),
            0x0B => Some(Instruction::Lb   { rd: f20, rs1: f16, imm }),
            0x0C => Some(Instruction::Lh   { rd: f20, rs1: f16, imm }),
            0x0D => Some(Instruction::Lw   { rd: f20, rs1: f16, imm }),
            0x0E => Some(Instruction::Lbu  { rd: f20, rs1: f16, imm }),
            0x0F => Some(Instruction::Lhu  { rd: f20, rs1: f16, imm }),
            0x10 => Some(Instruction::Push { rd: f20 }),
            0x11 => Some(Instruction::Pop  { rd: f20 }),
            0x12 => Some(Instruction::Call { rd: f20, imm }),
            0x13 => Some(Instruction::Int  { imm }),

            // S/B-type
            0x14 => Some(Instruction::Sb   { rs1: f20, rs2: f16, imm }),
            0x15 => Some(Instruction::Sh   { rs1: f20, rs2: f16, imm }),
            0x16 => Some(Instruction::Sw   { rs1: f20, rs2: f16, imm }),
            0x17 => Some(Instruction::Beq  { rs1: f20, rs2: f16, imm }),
            0x18 => Some(Instruction::Bne  { rs1: f20, rs2: f16, imm }),
            0x19 => Some(Instruction::Bgt  { rs1: f20, rs2: f16, imm }),
            0x1A => Some(Instruction::Blt  { rs1: f20, rs2: f16, imm }),
            0x1B => Some(Instruction::Jmp  { imm }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_all_instructions() {
        let insts = [
            Instruction::Halt,
            Instruction::Reti,
            Instruction::Ei,
            Instruction::Di,
            Instruction::Add { rd: 1, rs1: 2, rs2: 3 },
            Instruction::Sub { rd: 4, rs1: 5, rs2: 6 },
            Instruction::Mul { rd: 7, rs1: 8, rs2: 9 },
            Instruction::Div { rd: 10, rs1: 11, rs2: 12 },
            Instruction::And { rd: 13, rs1: 14, rs2: 15 },
            Instruction::Or { rd: 1, rs1: 2, rs2: 3 },
            Instruction::Xor { rd: 4, rs1: 5, rs2: 6 },
            Instruction::Rem { rd: 7, rs1: 8, rs2: 9 },
            Instruction::Adc { rd: 10, rs1: 11, rs2: 12 },
            Instruction::Sbc { rd: 13, rs1: 14, rs2: 15 },
            Instruction::Ret { rs1: 10 },
            Instruction::Sll { rd: 1, rs1: 2, imm: -3 },
            Instruction::Srl { rd: 3, rs1: 4, imm: 7 },
            Instruction::Sra { rd: 5, rs1: 6, imm: -100 },
            Instruction::Li { rd: 7, imm: -4096 },
            Instruction::Lui { rd: 8, imm: 0x1234 },
            Instruction::Lb { rd: 9, rs1: 10, imm: 100 },
            Instruction::Lh { rd: 11, rs1: 12, imm: -100 },
            Instruction::Lw { rd: 13, rs1: 14, imm: 0x7FFF },
            Instruction::Lbu { rd: 15, rs1: 1, imm: 1 },
            Instruction::Lhu { rd: 2, rs1: 3, imm: -1 },
            Instruction::Push { rd: 4 },
            Instruction::Pop { rd: 5 },
            Instruction::Call { rd: 6, imm: -4096 },
            Instruction::Int { imm: 0x1234 },
            Instruction::Sb { rs1: 1, rs2: 2, imm: 100 },
            Instruction::Sh { rs1: 3, rs2: 4, imm: -50 },
            Instruction::Sw { rs1: 5, rs2: 6, imm: 0 },
            Instruction::Beq { rs1: 7, rs2: 8, imm: 12 },
            Instruction::Bne { rs1: 9, rs2: 10, imm: -12 },
            Instruction::Bgt { rs1: 11, rs2: 12, imm: 4 },
            Instruction::Blt { rs1: 13, rs2: 14, imm: -4 },
            Instruction::Jmp { imm: 0x1234 },
        ];
        for inst in insts {
            assert_eq!(Instruction::decode(inst.encode()), Some(inst.clone()), "for {inst:?}");
        }
    }

    #[test]
    fn decode_rejects_unknown() {
        assert_eq!(Instruction::decode(0x1F << 27), None);
        assert_eq!(Instruction::decode((0x01 << 27) | 10), None);
    }
}
