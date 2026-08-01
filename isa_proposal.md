# Initial ISA Proposal - Custom RISC (CRIS)

## Register Set
- `x0`-`x15`: General Purpose Registers (16 total).
- `SP`: Stack Pointer.
- `IP`: Instruction Pointer.
- `SR`: Status Register.

## Instruction Formats
Instructions are 32 bits wide. The instruction number (bits 27-31) uniquely identifies both the instruction and its format, so no separate addressing-mode field is needed.

Formats:
- **R-type**: `[InstrNum:5][Rd:4][Rs1:4][Rs2:4]`
- **I-type**: `[InstrNum:5][Rd:4][Rs1:4][Imm:16]`
- **S/B-type**: `[InstrNum:5][Rs1:4][Rs2:4][Imm:16]`

## Arithmetic & Logic
| Mnemonic | Description | Format | Details |
|----------|-------------|--------|--------|
| `ADD`    | `rd = rs1 + rs2` | R-type | Addition |
| `SUB`    | `rd = rs1 - rs2` | R-type | Subtraction |
| `MUL`    | `rd = rs1 * rs2` | R-type | Multiplication |
| `DIV`    | `rd = rs1 / rs2` | R-type | Division (Quotient) |
| `AND`    | `rd = rs1 & rs2` | R-type | Bitwise AND |
| `OR`  | `rd = rs1 \| rs2` | R-type | Bitwise OR |
| `XOR`  | `rd = rs1 ^ rs2` | R-type | Bitwise XOR |
| `SLL`   | `rd = rs1 << imm` | I-type | Shift Left Logical |
| `SRL`   | `rd = rs1 >> imm` | I-type | Shift Right Logical |
| `SRA`   | `rd = rs1 >> imm` | I-type | Shift Right Arithmetic |

## Memory Access
| Mnemonic | Description | Format | Details |
|----------|-------------|--------|--------|
| `LB`     | `rd = [rs1 + imm]` | I-type | Load Byte |
| `LH`     | `rd = [rs1 + imm]` | I-type | Load Halfword |
| `LW`     | `rd = [rs1 + imm]` | I-type | Load Word |
| `SB`     | `[rs1 + imm] = rs2` | S/B-type | Store Byte |
| `SH`     | `[rs1 + imm] = rs2` | S/B-type | Store Halfword |
| `SW`     | `[rs1 + imm] = rs2` | S/B-type | Store Word |
| `PUSH`   | `M[SP] = rd; SP -= 4` | I-type | Push register to stack |
| `POP`    | `SP += 4; rd = M[SP]` | I-type | Pop register from stack |

## Control Flow
| Mnemonic | Description | Format | Details |
|----------|-------------|--------|--------|
| `BEQ`    | `if (rs1 == rs2) PC += imm` | S/B-type | Branch if Equal |
| `BNE`    | `if (rs1 != rs2) PC += imm` | S/B-type | Branch if Not Equal |
| `BGT`    | `if (Greater) PC += imm` | S/B-type | Branch if Greater Than |
| `BLT`    | `if (Less)     PC += imm` | S/B-type | Branch if Less Than |
| `JAL`    | `PC = target; rd = current_pc` | I-type | Jump and Link (16-bit offset) |
| `JR`     | `PC = rs1` | R-type | Jump Register |

## Interrupts
- **Vectored IRQs**: The `SR` register contains an Interupt Enable bit.
- **Interrupt Vector Table (IVT)**: A reserved region in memory starting at a fixed address where the CPU looks up the handler for each IRQ index.
