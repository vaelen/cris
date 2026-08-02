# CRIS Assembly Language Reference

This document is the reference for the CRIS assembly language and the
`cris_as` assembler. It is self-contained: everything needed to write and
assemble a CRIS program is here. The underlying instruction set is also
documented in [instruction_set.md](instruction_set.md).

## Overview

`cris_as` is a macro assembler for the CRIS RISC processor. It reads a
text source file and produces either a flat binary image (`.bin`) or an
Intel HEX image (`.hex`) that can be run by the `cris_emu` emulator.
Assembly happens in passes: the source is expanded (macros), laid out
(labels and addresses), and encoded (instructions to machine code).

## Building and Running

Build the tools:

```
cargo build
```

Assemble a program:

```
cris_as [-f bin|hex] [-o out] input.s
```

- `-f bin|hex` selects the output format. Default: `bin`.
- `-o out` sets the output path. Default: `input.s` with the `.s` removed,
  plus the format extension (e.g. `prog.s` → `prog.bin`).
- Exit codes: `0` success, `1` assembly or I/O error, `2` usage error.
- Assembly errors print `input:LINE: message` to stderr.

Run a program:

```
cris_emu <file…> [--steps N]
```

- A `.bin` file is loaded at address 0. At most one per invocation.
- A `.hex` file is loaded at the addresses in its records; several `.hex`
  files can load different parts of memory.
- `--steps N` limits execution to `N` steps (default 10,000,000). On
  completion the machine prints `program halted`, all 16 registers, and the
  final instruction pointer.

## Source File Layout

A source file is a sequence of lines. Each line is either blank, a
comment, or a statement:

```
[label:] [statement]
```

- `#` begins a comment that runs to the end of the line.
- Blank lines and comment-only lines are ignored.
- A label is an identifier immediately followed by `:`. It defines a symbol
  whose value is the current address.
- The statement after the label is optional (a line may contain only a
  label).
- There are no line continuations.

## Expressions

Expressions are used everywhere a value is needed: immediate operands,
memory offsets, directive arguments. They are 32-bit wrapping arithmetic.

| Kind      | Example    | Meaning                          |
| --------- | ---------- | -------------------------------- |
| Decimal   | `42`       | decimal integer                  |
| Hex       | `0x2A`     | hexadecimal (also `0X2A`)        |
| Binary    | `0b101010` | binary (also `0B101010`)         |
| Character | `'*'`      | the ASCII value of one character |

Operators, lowest precedence first:

| Operator     | Meaning                                                              |
| ------------ | -------------------------------------------------------------------- |
| `\|`         | bitwise OR                                                           |
| `&`          | bitwise AND                                                          |
| `<<`, `>>`   | shift left, shift right (amount masked with `& 31`)                  |
| `+`, `-`     | addition, subtraction (wrapping)                                     |
| `*`, `/`     | multiplication, division (wrapping; division by zero is an error)    |
| unary `-`    | negation (wrapping)                                                  |

Parentheses group sub-expressions. Symbol names in an expression resolve to
label addresses or `.equ` constants; any undefined symbol is an error.
`sp` and `sr` are NOT valid inside expressions (they are register aliases).

## Registers

| Register   | Alias   | Purpose                            |
| ---------- | ------- | ---------------------------------- |
| `x0`       | —       | Hardwired zero; writes are ignored |
| `x1`–`x13` | —       | General purpose                    |
| `x13`      | —       | Scratch (clobbered by `la`)        |
| `x14`      | `sr`    | Status register                    |
| `x15`      | `sp`    | Stack pointer (grows down)         |

Register aliases are valid only in register slots of an instruction, never
inside expressions.

## Instructions

Instructions are 4 bytes (one machine word) unless noted. Operands are
comma-separated. Registers are `x0`–`x15` or the aliases `sp`/`sr`.

Immediate fields are 16 bits. `li` and `lui` mask their immediate to 16
bits. All other 16-bit immediate fields are range-checked to
`-32768..=32767`; an out-of-range value is an assembly error. `int` uses
the low 8 bits of its immediate. Memory offsets are signed 16-bit
immediates in `[rs1 + imm]`.

### ALU (register)
`rd = rs1 op rs2` for all of these:

| Mnemonic           | Semantics                                    |
| ------------------ | -------------------------------------------- |
| `add rd, rs1, rs2` | `rd = rs1 + rs2` (wrapping)                  |
| `sub rd, rs1, rs2` | `rd = rs1 - rs2` (wrapping)                  |
| `mul rd, rs1, rs2` | `rd = rs1 * rs2` (wrapping)                  |
| `div rd, rs1, rs2` | `rd = rs1 / rs2` (signed; div-by-zero traps) |
| `and rd, rs1, rs2` | `rd = rs1 & rs2`                             |
| `or rd, rs1, rs2`  | `rd = rs1 \| rs2`                            |
| `xor rd, rs1, rs2` | `rd = rs1 ^ rs2`                             |
| `rem rd, rs1, rs2` | `rd = rs1 % rs2` (signed; div-by-zero traps) |
| `adc rd, rs1, rs2` | `rd = rs1 + rs2 + carry`                     |
| `sbc rd, rs1, rs2` | `rd = rs1 - rs2 - borrow`                    |

### Shifts and Immediates

| Mnemonic           | Semantics                                     |
| ------------------ | --------------------------------------------- |
| `sll rd, rs1, imm` | `rd = rs1 << (imm & 31)`                      |
| `srl rd, rs1, imm` | `rd = rs1 >> (imm & 31)` (logical)            |
| `sra rd, rs1, imm` | `rd = rs1 >> (imm & 31)` (arithmetic)         |
| `li rd, imm`       | `rd = zero_extend(imm)` (never sign-extended) |
| `lui rd, imm`      | `rd = (imm & 0xFFFF) << 16`                   |

### Memory Access

| Mnemonic              | Semantics                  |
| --------------------- | -------------------------- |
| `lb rd, [rs1 + imm]`  | load byte, sign-extend     |
| `lh rd, [rs1 + imm]`  | load halfword, sign-extend |
| `lw rd, [rs1 + imm]`  | load word                  |
| `lbu rd, [rs1 + imm]` | load byte, zero-extend     |
| `lhu rd, [rs1 + imm]` | load halfword, zero-extend |
| `sb [rs1 + imm], rs2` | store low 8 bits           |
| `sh [rs1 + imm], rs2` | store low 16 bits          |
| `sw [rs1 + imm], rs2` | store word                 |
| `push rd`             | `M[sp] = rd; sp -= 4`      |
| `pop rd`              | `sp += 4; rd = M[sp]`      |

`push`/`pop` form a full-descending stack (`sp` points at the last stored
word). A bare `[rs1]` is equivalent to `[rs1 + 0]`.

### Control Flow

Branch and call targets are labels or expressions. The assembler computes
`imm = target − instruction_address` (the machine adds `imm` to the
instruction's own address) and errors if the offset does not fit signed
16 bits.

| Mnemonic            | Semantics                            |
| ------------------- | ------------------------------------ |
| `ret rs1`           | `pc = rs1`                           |
| `call rd, imm`      | `rd = pc + 4; pc = pc + imm`         |
| `beq rs1, rs2, imm` | `if rs1 == rs2: pc += imm`           |
| `bne rs1, rs2, imm` | `if rs1 != rs2: pc += imm`           |
| `bgt rs1, rs2, imm` | `if rs1 > rs2` (signed): `pc += imm` |
| `blt rs1, rs2, imm` | `if rs1 < rs2` (signed): `pc += imm` |
| `jmp imm`           | `pc = pc + imm`                      |

### System

| Mnemonic  | Semantics                                   |
| --------- | ------------------------------------------- |
| `halt`    | stop execution; the machine reports success |
| `reti`    | `sp += 4; sr = M[sp]; sp += 4; pc = M[sp]`  |
| `ei`      | enable interrupts (`sr.I = 1`)              |
| `di`      | disable interrupts (`sr.I = 0`)             |
| `int imm` | trap to vector `imm & 0xFF`                 |

## The `la` Pseudo-Instruction

`la rd, expr` loads a 32-bit address into a register. It is not a machine
instruction: it expands to a fixed 3-word sequence (12 bytes) that
clobbers `x13` (the documented scratch register):

```
la rd, expr
  →  lui rd, (expr >> 16) & 0xFFFF
     li x13, expr & 0xFFFF
     or rd, rd, x13
```

The expansion is always 12 bytes, so labels used as the expression resolve
correctly even when they appear later in the file.

## Directives

Directives are statements that control assembly rather than emitting a
machine instruction.

| Directive               | Meaning                                                         |
| ----------------------- | --------------------------------------------------------------- |
| `.byte e1, e2, …`       | emit one byte per expression (the low 8 bits of each value)     |
| `.ascii "s1", "s2", …`  | emit the bytes of each quoted string                            |
| `.asciiz "s1", "s2", …` | like `.ascii`, appending a NUL byte after each string           |
| `.word e1, e2, …`       | emit one 4-byte little-endian word per expression               |
| `.space n`              | emit `n` zero bytes                                             |
| `.org addr`             | set the current address to `addr`; moving backwards is an error |
| `.include "file"`       | insert the raw text of `file` at this point (see below)         |
| `.equ name, expr`       | define constant `name` with the value of `expr`                 |

Notes:

- `.equ` may reference earlier labels and constants. A forward reference
  (to a symbol defined later in the file) is an error.
- `.org` is useful for placing code at a specific address, for example the
  exception vector table at the top of memory.
- `.byte` and `.word` accept comma-separated lists.
- `.ascii` and `.asciiz` accept one or more double-quoted strings. Inside a
  string, C-style escapes are decoded: `\a \b \f \n \r \t \v \\ \' \" \? \0`
  and `\xHH` (1–2 hex digits). `#` inside a string is literal, not a comment.
  `.asciiz` appends a NUL byte after each string.

## `.include`

`.include "file"` inserts the raw text of `file` at the point of the
directive — identical to pasting the file in by hand. One file per
directive.

- The path is relative to the directory of the file containing the
  directive; nested includes resolve relative to their own file.
- Inclusion happens before macro expansion, so a `.macro` defined in an
  included file can be used by the includer (and vice versa).
- A file that includes itself, directly or through another file, is an
  error. Including the same file twice is allowed; duplicate labels or
  constants then error as usual.
- Included lines keep a single running line count (as if pasted), so an
  error inside an included file reports the main input's name and the
  pasted position. Errors naming a missing file or a cycle include the
  path.

## Macros

Macros let you name a block of lines and instantiate it with arguments.

```
.macro name p1, p2, …
  ... body ...
.endm
```

Within the body, a parameter is written as `\p1` (backslash followed by
the parameter name). A macro is invoked like an instruction:

```
name a1, a2, …
```

The arguments are split on commas and trimmed, then substituted for the
`\p` tokens in the body. The number of arguments must match the number of
parameters.

Rules and limitations:

- Macros are expanded before labels and addresses are computed, so a macro
  body may contain labels, instructions, and directives.
- Macro definitions produce no output by themselves.
- Macros cannot be nested (a `.macro` inside a `.macro` body is not
  supported).
- `.endm` without a matching `.macro`, a `.macro` with no `.endm`, a
  duplicate macro name, and a wrong argument count are all assembly errors.

Example:

```asm
.macro store_at r, v
  li x7, \v
  sw [\r], x7
.endm
      la x1, 0x100
      store_at x1, 42
      halt
```

## Limits and Errors

- Program addresses are capped at 16 MB (`0x0100_0000`, the top of RAM).
  `.org` past the cap, or an address that overflows it, is an error.
- Immediate fields are 16 bits: `li`/`lui` mask to 16 bits; all other
  immediates, memory offsets, and branch offsets are range-checked to
  `-32768..=32767`.
- Assembly errors report the source line and a message in the form
  `line: message` (the CLI prefixes the input file name). Common errors:
  unknown instruction or directive, unknown symbol, duplicate label,
  duplicate constant, out-of-range immediate/branch, `.org` moved
  backwards, image past end of RAM, macro argument-count mismatch.

## Appendix: Complete Examples

### Hello over the UART

This program writes the bytes of a message to the UART at `0xF0000000`
(byte access only). Assembled and run, it prints `Hi`:

```asm
main: la x1, msg
      la x3, 0xF0000000
      li x4, 1
loop: lbu x2, [x1 + 0]
      beq x2, x0, done
      sb [x3], x2
      add x1, x1, x4
      jmp loop
done: halt
msg:  .byte 'H', 'i', 0
```

### A Branch Loop

```asm
      li x1, 3
      li x2, 1
loop: sub x1, x1, x2
      bne x1, x0, loop
done: halt
```

### Exception Vector Table

`int` and CPU exceptions dispatch through a table at the top of memory
(`IVT_BASE = 0x00FFFC00`); each of the 256 entries is a handler address.
This places an interrupt handler at address `0x80` and installs it at
vector 3 (the UART's interrupt vector):

```asm
.org 0
      ei
loop: jmp loop

.org 0x80
      la x1, 0xF0000000
      lb x3, [x1 + 0]
      reti

.org 0xFFFC00
.word 0, 0, 0, 0x80
```
