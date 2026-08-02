# CRIS UART driver routines.
# Copyright 2026 Andrew C. Young <andrew@vaelen.org>
# SPDX-License-Identifier: MIT
#
# Label-based library for the CRIS emulator's UART devices. Paste this file
# into a program (or include it once the assembler supports includes). It has
# no .org; code and data sit wherever the program places them.
# Calling code must be within the assembler's signed 16-bit branch/call range
# of these routines (about ±32 KB) — paste this file near the code that calls it.
# putc/puts busy-wait forever if called before uart_init sets uart_base.
#
# Conventions (matching the monitor):
#   first argument in x1
#   x9 = link register: `call x9, routine`; callee returns with `ret x9`
#   callees preserve x2..x13 (and save x13, since `la` clobbers it).
#   uart_init is the exception: it documents the registers it clobbers.

# uart_init: x1 = UART base address, x2 = IRQ vector. Stores both and
# installs uart_irq_handler at that vector. Does not enable interrupts.
# Clobbers x3, x4, and x5 — the one routine that does not preserve
# x2..x13 (x13 is saved and restored); call it before your program has
# live state to keep.
uart_init:
  push x9
  push x13
  la x3, uart_base
  sw [x3], x1
  la x3, uart_irq
  sw [x3], x2
  lui x3, 0x00FF
  li x4, 0xFC00
  or x3, x3, x4
  sll x4, x2, 2
  add x3, x3, x4
  la x5, uart_irq_handler
  sw [x3], x5
  pop x13
  pop x9
  ret x9

# putc: write the low byte of x1 to the UART, waiting for TX ready.
# Preserves x2..x13.
putc:
  push x9
  push x2
  push x3
  push x4
  push x13
  la x3, uart_base
  lw x3, [x3]
  li x4, 1
putc_tx:
  lw x2, [x3 + 4]
  and x2, x2, x4
  beq x2, x0, putc_tx
  sb [x3], x1
  pop x13
  pop x4
  pop x3
  pop x2
  pop x9
  ret x9

# puts: print the NUL-terminated string at x1 by calling putc for each byte.
# Preserves x2..x13.
puts:
  push x9
  push x1
  push x2
  push x3
  push x13
  li x2, 1
  add x3, x1, x0
puts_loop:
  lbu x1, [x3 + 0]
  beq x1, x0, puts_done
  call x9, putc
  add x3, x3, x2
  jmp puts_loop
puts_done:
  pop x13
  pop x3
  pop x2
  pop x1
  pop x9
  ret x9

# uart_irq_handler: installed by uart_init at the configured IRQ vector.
# Placeholder; services nothing yet. reti restores SR and the return PC
# that the trap pushed.
# Future servicing must read DATA ([base + 0]) to acknowledge received bytes.
uart_irq_handler:
  reti

uart_base: .space 4
uart_irq:  .space 4
