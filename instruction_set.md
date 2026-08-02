# CRIS Instruction Set (as implemented)

This document describes the instruction set exactly as implemented by the
`cris_isa` encoder/decoder and the `cris_emu` emulator. It is the authoritative
reference for the ISA.

## Conventions
- Words are 32 bits, little-endian in memory and on disk.
- Memory is 16 MB (`MEM_SIZE = 16 * 1024 * 1024`), byte-addressed.
- Immediate fields are 16 bits, sign-extended for use; `LI` is the exception
  (see below).
- All arithmetic is on 32-bit values; division/remainder and the branch tests
  `BGT`/`BLT` are signed.
- The `IP` advances by 4 before each instruction executes; branches and
  `CALL`/`JMP` overwrite it. `HALT` (opcode `0x00`) stops execution.

## Registers
| Register   | Alias   | Purpose                                          |
| ---------- | ------- | ------------------------------------------------ |
| `x0`       | —       | Hardwired zero; writes are ignored               |
| `x1`–`x13` | —       | General purpose                                  |
| `x14`      | `SR`    | Status Register                                  |
| `x15`      | `SP`    | Stack Pointer (grows down; default `0x00FFFBFC`) |
| `IP`       | —       | Instruction pointer (implicit, not addressable)  |

### Status Register (SR)
| Bit   | Name   | Description                          |
| ----- | ------ | ------------------------------------ |
| 0     | `Z`    | Last ALU result was 0                |
| 1     | `N`    | Last ALU result had the sign bit set |
| 2     | `I`    | Interrupt Enable                     |
| 3     | `C`    | Carry from ADD/SUB (see notes)       |
| 4     | `V`    | Reserved, never set                  |

Note: `Z`, `N`, `C` are informational — no instruction branches on them. Only
`ADC`/`SBC` read the `C` bit.

## Instruction Formats
Instructions are 32 bits; the opcode is bits 31–27.

- **R-type**: `[op:5][rd:4][rs1:4][rs2:4][funct:4]`
    - `funct` (bits 3–0) selects the operation for opcode `0x01`; otherwise reserved.
- **I-type**: `[op:5][rd:4][rs1:4][imm:16]`
- **S/B-type**: `[op:5][rs1:4][rs2:4][imm:16]`

## Opcode Map
| Opcode    | Format     | Mnemonic                |
| --------- | ---------- | ----------------------- |
| 0x00      | R-type     | `HALT`                  |
| 0x01      | R-type     | ALU (see Funct table)   |
| 0x02      | R-type     | `RET`                   |
| 0x03      | R-type     | `RETI`                  |
| 0x04      | R-type     | `EI`                    |
| 0x05      | R-type     | `DI`                    |
| 0x06      | I-type     | `SLL`                   |
| 0x07      | I-type     | `SRL`                   |
| 0x08      | I-type     | `SRA`                   |
| 0x09      | I-type     | `LI`                    |
| 0x0A      | I-type     | `LUI`                   |
| 0x0B      | I-type     | `LB`                    |
| 0x0C      | I-type     | `LH`                    |
| 0x0D      | I-type     | `LW`                    |
| 0x0E      | I-type     | `LBU`                   |
| 0x0F      | I-type     | `LHU`                   |
| 0x10      | I-type     | `PUSH`                  |
| 0x11      | I-type     | `POP`                   |
| 0x12      | I-type     | `CALL`                  |
| 0x13      | I-type     | `INT`                   |
| 0x14      | S/B-type   | `SB`                    |
| 0x15      | S/B-type   | `SH`                    |
| 0x16      | S/B-type   | `SW`                    |
| 0x17      | S/B-type   | `BEQ`                   |
| 0x18      | S/B-type   | `BNE`                   |
| 0x19      | S/B-type   | `BGT`                   |
| 0x1A      | S/B-type   | `BLT`                   |
| 0x1B      | S/B-type   | `JMP`                   |
| 0x1C–0x1F | —          | reserved (decode fails) |

## ALU Funct Codes (opcode 0x01)
| Funct   | Mnemonic   | Semantics                   |
| ------- | ---------- | --------------------------- |
| 0       | `ADD`      | `rd = rs1 + rs2`            |
| 1       | `SUB`      | `rd = rs1 - rs2`            |
| 2       | `MUL`      | `rd = rs1 * rs2` (wrapping) |
| 3       | `DIV`      | `rd = rs1 / rs2` (signed)   |
| 4       | `AND`      | `rd = rs1 & rs2`            |
| 5       | `OR`       | `rd = rs1 \| rs2`           |
| 6       | `XOR`      | `rd = rs1 ^ rs2`            |
| 7       | `REM`      | `rd = rs1 % rs2` (signed)   |
| 8       | `ADC`      | `rd = rs1 + rs2 + carry`    |
| 9       | `SBC`      | `rd = rs1 - rs2 - borrow`   |
| 10–15   | —          | reserved (decode fails)     |

Flag updates: `ADD`/`ADC` set `C` when the 33-bit sum overflows; `SUB`/`SBC`
set `C` on borrow (`rs1 < rs2 + borrow`). `DIV`/`REM` by zero trap to exception
vector 0. `MUL`, `AND`, `OR`, `XOR`, and the shifts clear `C`.

## Individual Instructions

### Shifts and Immediates
| Mnemonic           | Semantics                                                  |
| ------------------ | ---------------------------------------------------------- |
| `SLL rd, rs1, imm` | `rd = rs1 << (imm & 31)`                                   |
| `SRL rd, rs1, imm` | `rd = rs1 >> (imm & 31)` (logical)                         |
| `SRA rd, rs1, imm` | `rd = rs1 >> (imm & 31)` (arithmetic)                      |
| `LI rd, imm`       | `rd = zero_extend(imm)` (imm 16 bits, never sign-extended) |
| `LUI rd, imm`      | `rd = (imm & 0xFFFF) << 16`                                |

### Memory Access
| Mnemonic              | Semantics                  |
| --------------------- | -------------------------- |
| `LB rd, [rs1 + imm]`  | load byte, sign-extend     |
| `LH rd, [rs1 + imm]`  | load halfword, sign-extend |
| `LW rd, [rs1 + imm]`  | load word                  |
| `LBU rd, [rs1 + imm]` | load byte, zero-extend     |
| `LHU rd, [rs1 + imm]` | load halfword, zero-extend |
| `SB [rs1 + imm], rs2` | store low 8 bits           |
| `SH [rs1 + imm], rs2` | store low 16 bits          |
| `SW [rs1 + imm], rs2` | store word                 |
| `PUSH rd`             | `M[SP] = rd; SP -= 4`      |
| `POP rd`              | `SP += 4; rd = M[SP]`      |

`PUSH`/`POP` form a full-descending stack (`SP` points at the last stored
word). Out-of-bounds accesses trap to exception vector 2.

### Control Flow
| Mnemonic            | Semantics                            |
| ------------------- | ------------------------------------ |
| `RET rs1`           | `PC = rs1`                           |
| `CALL rd, imm`      | `rd = PC + 4; PC = PC + imm`         |
| `BEQ rs1, rs2, imm` | `if rs1 == rs2: PC += imm`           |
| `BNE rs1, rs2, imm` | `if rs1 != rs2: PC += imm`           |
| `BGT rs1, rs2, imm` | `if rs1 > rs2` (signed): `PC += imm` |
| `BLT rs1, rs2, imm` | `if rs1 < rs2` (signed): `PC += imm` |
| `JMP imm`           | `PC = PC + imm`                      |

Branches and `CALL`/`JMP` compute the target relative to the instruction's own
address (`PC + imm`), using the sign-extended immediate.

### System
| Mnemonic   | Semantics                                    |
| ---------- | -------------------------------------------- |
| `HALT`     | Stop execution; the machine reports success. |
| `RETI`     | `SP += 4; SR = M[SP]; SP += 4; PC = M[SP]`   |
| `EI`       | `SR.I = 1`                                   |
| `DI`       | `SR.I = 0`                                   |
| `INT imm`  | Trap to vector `imm & 0xFF`                  |

## Interrupts and Exceptions

`INT`, external IRQs, and CPU exceptions share one delivery path.

### Vector Table
- Located at the top of memory: `IVT_BASE = 0x00FFFC00` (16 MB − 1 KB), 256
  entries of 4 bytes each holding handler addresses.
- Fixed exception vectors: `0` = division by zero, `1` = invalid instruction,
  `2` = out-of-bounds memory access.
- External IRQs use vectors `3` and up, raised by the host via `raise_irq`.
- `SP` starts at `IVT_BASE − 4` (0x00FFFBFC) and grows down, so the stack can
  never overwrite the table.

### Delivery
- `SR.I` is cleared on trap entry; interrupt nesting only happens if a handler
  re-enables it with `EI`.
- External IRQs are checked only at instruction boundaries and only while
  `SR.I` is set; otherwise they stay pending.
- Exceptions and `INT` are always delivered; `SR.I` does not mask them.
- A trap pushes the return `PC` (the next instruction, so the faulting
  instruction is never retried), then `SR`, then jumps to the vector entry.
- If a vector entry is zero, no handler is installed and the machine stops with
  a hard error (`UnhandledInterrupt { vector }`, `UnknownInstruction`,
  `DivisionByZero`, or `OutOfBounds`).

## Memory-Mapped I/O (MMIO)

Devices live at and above `MMIO_BASE = 0xF0000000`, above the 16 MB RAM
region. Addresses there dispatch to a registered device; addresses in the gap
between the end of RAM and `MMIO_BASE`, or within the MMIO region with no
device (or a device window that does not fully contain the access), trap to
the out-of-bounds exception vector 2 (or error if unhandled).

| Region    | Addresses                      |
| --------- | ------------------------------ |
| RAM       | `0x00000000` – `0x00FFFFFF`    |
| MMIO      | `0xF0000000` and above         |

Devices are attached with `Cpu::attach_device(base, size, irq, device)`.
Adding a device: implement the `cris_devices::MmioDevice` trait (`read`,
`write`, optional `irq_pending`), pick a free IRQ vector (3 or higher; 0–2 are
reserved for CPU exceptions), and attach it. A device has at most one IRQ line;
a handler is installed by writing its address to `IVT_BASE + 4 * vector`. When
`irq_pending` reports true, the device MUST clear its pending-interrupt state,
so the interrupt is not re-delivered at every instruction boundary.

### UART (vector 3)

- Base `0xF0000000`, window 8 bytes.
- `UART_DATA` (offset 0x00): write a byte to transmit; read pops a received
  byte (0 if none). Byte access only.
- `UART_STATUS` (offset 0x04): bit 0 = TX ready, bit 1 = RX available,
  bit 2 = DCD (always 1). Any-width read.
- Transmit output goes to the emulator's host stdout; received bytes are
  injected by the host (`Uart::push_rx`), which raises vector 3.

### Network UART (vector 4)

- Base `0xF000000C`, window 8 bytes, enabled with `--net-port N`.
- `NET_UART_DATA` (offset 0x00): write a byte to transmit; read pops a
  received byte (0 if none). Byte access only.
- `NET_UART_STATUS` (offset 0x04): bit 0 = TX ready, bit 1 = RX available,
  bit 2 = connected. Any-width read.
- Listens on TCP port `N` (loopback). Accepts one client at a time; further
  connection attempts are rejected. Connection open, connection close, and
  received bytes all raise vector 4; the handler reads `NET_UART_STATUS` to
  tell them apart.

## Errors
`Cpu::run` returns an error that halts the machine:
- `UnknownInstruction { word, ip }` — opcode or funct not decoded, no handler.
- `OutOfBounds { address }` — memory access outside 16 MB, no handler.
- `DivisionByZero` — `DIV`/`REM` with a zero divisor, no handler.
- `UnhandledInterrupt { vector }` — trap vector with no installed handler.
- `StepLimit` — `run(max_steps)` exhausted.

## Tooling

The assembly language, the `cris_as` assembler, and the `cris_emu`
emulator are documented in [assembler.md](assembler.md). See
[Instruction Formats](#instruction-formats) for the machine-level
instruction encodings.
