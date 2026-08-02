# CRIS signed decimal conversion.
# Copyright 2026 Andrew C. Young <andrew@vaelen.org>
# SPDX-License-Identifier: MIT
#
# itoa: render x1 as a NUL-terminated signed decimal string at [x2].
#   In:  x1 = value (full signed 32-bit range, incl. -2147483648)
#        x2 = destination address (must hold at least 12 bytes)
#   Out: nothing. Preserves x1..x13.
itoa:
  push x9
  push x1
  push x2
  push x3
  push x4
  push x5
  push x6
  push x7
  push x8
  push x10
  push x11
  push x13
  add x5, x2, x0              # dest
  add x6, x1, x0              # value
  li x10, 0                   # negative flag
  li x8, 1                    # constant 1
  lui x7, 0x8000
  beq x6, x7, itoa_min        # INT_MIN: can't negate, copy the literal
  srl x7, x6, 31
  beq x7, x0, itoa_digits
  li x10, 1
  sub x6, x0, x6              # value = -value
itoa_digits:
  li x11, 10
  li x7, 0                    # digit count
  li x13, 48                  # '0'
itoa_loop:
  rem x4, x6, x11
  div x6, x6, x11
  add x4, x4, x13
  push x4
  add x7, x7, x8
  bne x6, x0, itoa_loop
  beq x10, x0, itoa_emit
  li x4, '-'
  sb [x5], x4
  add x5, x5, x8
itoa_emit:
  beq x7, x0, itoa_done
  pop x4
  sb [x5], x4
  add x5, x5, x8
  sub x7, x7, x8
  jmp itoa_emit
itoa_done:
  sb [x5], x0                 # NUL terminator
  pop x13
  pop x11
  pop x10
  pop x8
  pop x7
  pop x6
  pop x5
  pop x4
  pop x3
  pop x2
  pop x1
  pop x9
  ret x9
itoa_min:
  la x4, itoa_intmin
itoa_copy:
  lbu x3, [x4 + 0]
  beq x3, x0, itoa_done
  sb [x5], x3
  add x4, x4, x8
  add x5, x5, x8
  jmp itoa_copy
itoa_intmin: .asciiz "-2147483648"
