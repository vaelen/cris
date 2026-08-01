# Custom 32-bit RISC ISA Specification

## Overview
This document describes a custom 32-bit RISC Instruction Set Architecture (ISA) designed for educational purposes and simplicity of implementation. It is intended to be used in a software-based virtual machine.

## Architecture Basics
- **Word Size**: 32 bits.
- **Registers**: 32 general-purpose 32-bit registers (`x0` - `x31`).
    - `x0`: Hardwired to zero (optional, but common in RISC).
- **Special Registers**:
    - Stack Pointer (`SP`)
    - Instruction Pointer (`IP`)
    - Status Register (`SR`) - Contains flags (Zero, Negative, Carry, Overflow, Interrupt Enable, etc.).
- **Memory Architecture**: 16MB flat memory space. Memory is byte-addressable.
- **I/O**: Memory-mapped I/O devices.
- **Execution Start**: `0x00000000`.

## ISA Design Principles
- Load/Store architecture: Only load and store instructions access memory.
- Simple encoding: Instructions are byte-aligned.
- Fixed length (mostly): Primary instructions will be 32 bits wide, but allow for variable lengths where appropriate (e.g., immediates) while keeping alignment simple.

## Requirements
- Integer multiplication and division.
- Bit shifting operations (Logical, Arithmetic).
- Support for Byte, Word, and Longword access types.
- Vectored Interrupt Requests (IRQs).
- Relocatable stack.

... (Further details to be added as the ISA evolves)
