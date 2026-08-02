# CRIS demo program for the network monitor.
# Copyright 2026 Andrew C. Young <andrew@vaelen.org>
# SPDX-License-Identifier: MIT
#
# Sets distinctive register values, enables interrupts, then loops forever
# re-storing the registers to 0x1000 so the monitor's register preservation
# is observable.

.org 0
  li x1, 0x1111
  lui x1, 0x1111
  li x2, 0x2222
  lui x2, 0x2222
  li x3, 0x3333
  lui x3, 0x3333
  li x4, 0x4444
  lui x4, 0x4444
  li x5, 0x5555
  lui x5, 0x5555
  li x6, 0x6666
  lui x6, 0x6666
  li x7, 0x7777
  lui x7, 0x7777
  li x8, 0x8888
  lui x8, 0x8888
  li x9, 0x9999
  lui x9, 0x9999
  li x10, 0x0a0a
  lui x10, 0x0a0a
  li x11, 0x0b0b
  lui x11, 0x0b0b
  li x12, 0x0c0c
  lui x12, 0x0c0c
  li x13, 0x0d0d
  lui x13, 0x0d0d
  ei
loop:
  sw [x0 + 0x1000], x1
  sw [x0 + 0x1004], x2
  sw [x0 + 0x1008], x3
  sw [x0 + 0x100c], x4
  sw [x0 + 0x1010], x5
  sw [x0 + 0x1014], x6
  sw [x0 + 0x1018], x7
  sw [x0 + 0x101c], x8
  sw [x0 + 0x1020], x9
  sw [x0 + 0x1024], x10
  sw [x0 + 0x1028], x11
  sw [x0 + 0x102c], x12
  sw [x0 + 0x1030], x13
  jmp loop
