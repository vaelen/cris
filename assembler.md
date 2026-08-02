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
- There are no line continuations and no include files.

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
