# CRIS network monitor.
# Copyright 2026 Andrew C. Young <andrew@vaelen.org>
# SPDX-License-Identifier: MIT
#
# Runs as the NetUART IRQ handler (vector 4) and serves line-oriented
# commands over the network socket. On trap entry the hardware has pushed the
# return IP at M[E+8] and SR at M[E+4], where E is the SP at entry. This
# handler pushes x1..x13 below that, so saved x_k sits at M[E-4k].

.macro fail msg
  la x1, \msg
  call perror
  pop x9
  ret x9
.endm

.equ MON_BASE,          0x00020000
.equ NET_UART_DATA,     0xF000000C
.equ NET_UART_STATUS,   0xF0000010
.equ LINE_MAX,          255

.org MON_BASE
mon_start:
  push x1
  push x2
  push x3
  push x4
  push x5
  push x6
  push x7
  push x8
  push x9
  push x10
  push x11
  push x12
  push x13
  li x1, 52
  add x1, sp, x1
  la x2, entry_sp
  sw [x2], x1
  la x10, NET_UART_DATA
  la x11, NET_UART_STATUS
  la x5, jumped
  li x6, 0
  sw [x5], x6
  # Clear the line buffer on connect/disconnect (connection-state changes).
  lw x3, [x11]
  li x4, 4
  and x3, x3, x4
  la x5, prev_conn
  lw x6, [x5]
  beq x3, x6, entry_check_rx
  sw [x5], x3
  la x5, line_len
  li x6, 0
  sw [x5], x6
entry_check_rx:
  lw x3, [x11]
  li x4, 2
  and x3, x3, x4
  beq x3, x0, pd_done
pd_loop:
  lw x3, [x11]
  li x4, 2
  and x3, x3, x4
  beq x3, x0, pd_done
  lbu x3, [x11 + -4]
  li x4, 10
  beq x3, x4, pd_line
  li x4, 13
  beq x3, x4, pd_line
  la x5, line_len
  lw x6, [x5]
  li x4, LINE_MAX
  blt x6, x4, pd_append
  jmp pd_loop
pd_append:
  la x7, linebuf
  add x7, x7, x6
  sb [x7], x3
  li x4, 1
  add x6, x6, x4
  sw [x5], x6
  jmp pd_loop
pd_line:
  la x5, line_len
  lw x6, [x5]
  la x7, linebuf
  add x7, x7, x6
  sb [x7], x0
  li x6, 0
  sw [x5], x6
  la x1, linebuf
  call x9, parse_line
  la x5, jumped
  lw x6, [x5]
  bne x6, x0, pd_done
  jmp pd_loop
pd_done:
  pop x13
  pop x12
  pop x11
  pop x10
  pop x9
  pop x8
  pop x7
  pop x6
  pop x5
  pop x4
  pop x3
  pop x2
  pop x1
  reti

# parse_line: x1 = NUL-terminated line. Empty lines are ignored. A command
# letter (? r d j s) is recognized only when followed by space/tab/EOL;
# anything else is the bare "ADDR: HEX" set form.
parse_line:
  push x9
  lbu x2, [x1 + 0]
  beq x2, x0, pl_done
  lbu x4, [x1 + 1]
  li x5, ' '
  beq x4, x5, pl_cmd
  li x5, 9
  beq x4, x5, pl_cmd
  beq x4, x0, pl_cmd
  jmp pl_usage_hint
pl_cmd:
  li x5, '?'
  beq x2, x5, pl_help
pl_usage_hint:
  la x1, msg_usage_hint
  call x9, puts
  pop x9
  ret x9
pl_help:
  la x1, msg_help
  call x9, puts
  pop x9
  ret x9
pl_done:
  pop x9
  ret x9

# putc: write the low byte of x1 to the UART. Preserves x2..x13.
putc:
  sb [x10], x1
  ret x9

# newline: print CRLF. Preserves x2..x13.
newline:
  li x1, 13
  call x9, putc
  li x1, 10
  call x9, putc
  ret x9

# puts: print the NUL-terminated string at x1. Preserves x2..x13.
puts:
  push x9
  push x2
  push x3
  li x3, 1
puts_loop:
  lbu x2, [x1 + 0]
  beq x2, x0, puts_done
  sb [x10], x2
  add x1, x1, x3
  jmp puts_loop
puts_done:
  pop x3
  pop x2
  pop x9
  ret x9

s_err:       .asciiz "error: "
msg_help:
  .asciiz "CRIS monitor\r\n"
  .asciiz "  d ADDR [COUNT]    dump memory (hex address; decimal count, default 256)\r\n"
  .asciiz "  r                 print registers\r\n"
  .asciiz "  j ADDR            resume execution at ADDR\r\n"
  .asciiz "  ADDR: HEX         write bytes to memory\r\n"
  .asciiz "  s ADDR HEX        write bytes to memory\r\n"
  .asciiz "  ?                 this help\r\n"
msg_usage_hint:
  .asciiz "type ? for help\r\n"

entry_sp:   .space 4
prev_conn:  .space 4
linebuf:    .space 256
line_len:   .space 4
jumped:     .space 4

.org 0xFFFC10
.word mon_start
