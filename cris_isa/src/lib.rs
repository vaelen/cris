fn r_type(op: u32, rd: &u8, rs1: &u8, rs2: &u8) -> u32 {
    (op << 27) | ((*rd as u32 & 0xF) << 20) | ((*rs1 as u32 & 0xF) << 16) | ((*rs2 as u32 & 0xF) << 12)
}

fn i_type(op: u32, rd: &u8, rs1: &u8, imm: &i32) -> u32 {
    (op << 27) | ((*rd as u32 & 0xF) << 20) | ((*rs1 as u32 & 0xF) << 16) | (*imm as u32 & 0xFFFF)
}

fn sb_type(op: u32, rs1: &u8, rs2: &u8, imm: &i32) -> u32 {
    (op << 27) | ((*rs1 as u32 & 0xF) << 20) | ((*rs2 as u32 & 0xF) << 16) | (*imm as u32 & 0xFFFF)
}

fn sign_extend16(v: i32) -> i32 {
    (v << 16) >> 16
}

pub enum Instruction {
    // R-type: [InstrNum:5][Rd:4][Rs1:4][Rs2:4]
    Add { rd: u8, rs1: u8, rs2: u8 },       // 0x01
    Sub { rd: u8, rs1: u8, rs2: u8 },       // 0x02
    Mul { rd: u8, rs1: u8, rs2: u8 },       // 0x03
    Div { rd: u8, rs1: u8, rs2: u8 },       // 0x04
    And { rd: u8, rs1: u8, rs2: u8 },       // 0x05
    Or  { rd: u8, rs1: u8, rs2: u8 },       // 0x06
    Xor { rd: u8, rs1: u8, rs2: u8 },       // 0x07
    Jr  { rs1: u8 },                         // 0x08

    // I-type: [InstrNum:5][Rd:4][Rs1:4][Imm:16]
    Sll  { rd: u8, rs1: u8, imm: i32 },     // 0x09
    Srl  { rd: u8, rs1: u8, imm: i32 },     // 0x0A
    Sra  { rd: u8, rs1: u8, imm: i32 },     // 0x0B
    Lb   { rd: u8, rs1: u8, imm: i32 },     // 0x0C
    Lh   { rd: u8, rs1: u8, imm: i32 },     // 0x0D
    Lw   { rd: u8, rs1: u8, imm: i32 },     // 0x0E
    Push { rd: u8 },                         // 0x0F
    Pop  { rd: u8 },                         // 0x10
    Jal  { rd: u8, imm: i32 },              // 0x18

    // S/B-type: [InstrNum:5][Rs1:4][Rs2:4][Imm:16]
    Sb   { rs1: u8, rs2: u8, imm: i32 },    // 0x11
    Sh   { rs1: u8, rs2: u8, imm: i32 },    // 0x12
    Sw   { rs1: u8, rs2: u8, imm: i32 },    // 0x13
    Beq  { rs1: u8, rs2: u8, imm: i32 },    // 0x14
    Bne  { rs1: u8, rs2: u8, imm: i32 },    // 0x15
    Bgt  { rs1: u8, rs2: u8, imm: i32 },    // 0x16
    Blt  { rs1: u8, rs2: u8, imm: i32 },    // 0x17
}

impl Instruction {
    pub fn encode(&self) -> u32 {
        match self {
            // R-type
            Instruction::Add { rd, rs1, rs2 } => r_type(0x01, rd, rs1, rs2),
            Instruction::Sub { rd, rs1, rs2 } => r_type(0x02, rd, rs1, rs2),
            Instruction::Mul { rd, rs1, rs2 } => r_type(0x03, rd, rs1, rs2),
            Instruction::Div { rd, rs1, rs2 } => r_type(0x04, rd, rs1, rs2),
            Instruction::And { rd, rs1, rs2 } => r_type(0x05, rd, rs1, rs2),
            Instruction::Or  { rd, rs1, rs2 } => r_type(0x06, rd, rs1, rs2),
            Instruction::Xor { rd, rs1, rs2 } => r_type(0x07, rd, rs1, rs2),
            Instruction::Jr  { rs1 } => (0x08 << 27) | ((*rs1 as u32 & 0xF) << 16),

            // I-type
            Instruction::Sll  { rd, rs1, imm } => i_type(0x09, rd, rs1, imm),
            Instruction::Srl  { rd, rs1, imm } => i_type(0x0A, rd, rs1, imm),
            Instruction::Sra  { rd, rs1, imm } => i_type(0x0B, rd, rs1, imm),
            Instruction::Lb   { rd, rs1, imm } => i_type(0x0C, rd, rs1, imm),
            Instruction::Lh   { rd, rs1, imm } => i_type(0x0D, rd, rs1, imm),
            Instruction::Lw   { rd, rs1, imm } => i_type(0x0E, rd, rs1, imm),
            Instruction::Push { rd } => (0x0F << 27) | ((*rd as u32 & 0xF) << 20),
            Instruction::Pop  { rd } => (0x10 << 27) | ((*rd as u32 & 0xF) << 20),
            Instruction::Jal  { rd, imm } => i_type(0x18, rd, &0, imm),

            // S/B-type
            Instruction::Sb   { rs1, rs2, imm } => sb_type(0x11, rs1, rs2, imm),
            Instruction::Sh   { rs1, rs2, imm } => sb_type(0x12, rs1, rs2, imm),
            Instruction::Sw   { rs1, rs2, imm } => sb_type(0x13, rs1, rs2, imm),
            Instruction::Beq  { rs1, rs2, imm } => sb_type(0x14, rs1, rs2, imm),
            Instruction::Bne  { rs1, rs2, imm } => sb_type(0x15, rs1, rs2, imm),
            Instruction::Bgt  { rs1, rs2, imm } => sb_type(0x16, rs1, rs2, imm),
            Instruction::Blt  { rs1, rs2, imm } => sb_type(0x17, rs1, rs2, imm),
        }
    }

    pub fn decode(bits: u32) -> Option<Self> {
        let f20 = ((bits >> 20) & 0xF) as u8;
        let f16 = ((bits >> 16) & 0xF) as u8;
        let f12 = ((bits >> 12) & 0xF) as u8;
        let imm = sign_extend16((bits & 0xFFFF) as i32);
        match bits >> 27 {
            // R-type
            0x01 => Some(Instruction::Add { rd: f20, rs1: f16, rs2: f12 }),
            0x02 => Some(Instruction::Sub { rd: f20, rs1: f16, rs2: f12 }),
            0x03 => Some(Instruction::Mul { rd: f20, rs1: f16, rs2: f12 }),
            0x04 => Some(Instruction::Div { rd: f20, rs1: f16, rs2: f12 }),
            0x05 => Some(Instruction::And { rd: f20, rs1: f16, rs2: f12 }),
            0x06 => Some(Instruction::Or  { rd: f20, rs1: f16, rs2: f12 }),
            0x07 => Some(Instruction::Xor { rd: f20, rs1: f16, rs2: f12 }),
            0x08 => Some(Instruction::Jr  { rs1: f16 }),

            // I-type
            0x09 => Some(Instruction::Sll  { rd: f20, rs1: f16, imm }),
            0x0A => Some(Instruction::Srl  { rd: f20, rs1: f16, imm }),
            0x0B => Some(Instruction::Sra  { rd: f20, rs1: f16, imm }),
            0x0C => Some(Instruction::Lb   { rd: f20, rs1: f16, imm }),
            0x0D => Some(Instruction::Lh   { rd: f20, rs1: f16, imm }),
            0x0E => Some(Instruction::Lw   { rd: f20, rs1: f16, imm }),
            0x0F => Some(Instruction::Push { rd: f20 }),
            0x10 => Some(Instruction::Pop  { rd: f20 }),
            0x18 => Some(Instruction::Jal  { rd: f20, imm }),

            // S/B-type
            0x11 => Some(Instruction::Sb   { rs1: f20, rs2: f16, imm }),
            0x12 => Some(Instruction::Sh   { rs1: f20, rs2: f16, imm }),
            0x13 => Some(Instruction::Sw   { rs1: f20, rs2: f16, imm }),
            0x14 => Some(Instruction::Beq  { rs1: f20, rs2: f16, imm }),
            0x15 => Some(Instruction::Bne  { rs1: f20, rs2: f16, imm }),
            0x16 => Some(Instruction::Bgt  { rs1: f20, rs2: f16, imm }),
            0x17 => Some(Instruction::Blt  { rs1: f20, rs2: f16, imm }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add() {
        let inst = Instruction::Add { rd: 1, rs1: 2, rs2: 3 };
        let decoded = Instruction::decode(inst.encode()).unwrap();
        if let Instruction::Add { rd, rs1, rs2 } = decoded {
            assert_eq!(rd, 1);
            assert_eq!(rs1, 2);
            assert_eq!(rs2, 3);
        } else {
            panic!("Decoded wrong instruction type");
        }
    }

    #[test]
    fn test_jr() {
        let inst = Instruction::Jr { rs1: 10 };
        let decoded = Instruction::decode(inst.encode()).unwrap();
        if let Instruction::Jr { rs1 } = decoded {
            assert_eq!(rs1, 10);
        } else {
            panic!("Decoded wrong instruction type");
        }
    }

    #[test]
    fn test_jal() {
        let inst = Instruction::Jal { rd: 5, imm: -4096 };
        let decoded = Instruction::decode(inst.encode()).unwrap();
        if let Instruction::Jal { rd, imm } = decoded {
            assert_eq!(rd, 5);
            assert_eq!(imm, -4096);
        } else {
            panic!("Decoded wrong instruction type");
        }
    }

    #[test]
    fn test_sw() {
        let inst = Instruction::Sw { rs1: 2, rs2: 3, imm: 100 };
        let decoded = Instruction::decode(inst.encode()).unwrap();
        if let Instruction::Sw { rs1, rs2, imm } = decoded {
            assert_eq!(rs1, 2);
            assert_eq!(rs2, 3);
            assert_eq!(imm, 100);
        } else {
            panic!("Decoded wrong instruction type");
        }
    }
}
