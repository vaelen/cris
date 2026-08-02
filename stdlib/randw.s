# CRIS random-word routine.
# Copyright 2026 Andrew C. Young <andrew@vaelen.org>
# SPDX-License-Identifier: MIT
#
# randw: read a fresh random word from the emulator's RNG device at
# 0xF0000008. Every read returns a new value.
#   Out: x1 = random word
#   Preserves x2..x13.
randw:
  push x9
  push x2
  push x3
  lui x2, 0xF000
  li x3, 0x0008
  or x2, x2, x3
  lw x1, [x2 + 0]
  pop x3
  pop x2
  pop x9
  ret x9
