# CRIS network monitor.
# Copyright 2026 Andrew C. Young <andrew@vaelen.org>
# SPDX-License-Identifier: MIT
#
# Runs as the NetUART IRQ handler (vector 4) and serves line-oriented
# commands over the network socket. On trap entry the hardware has pushed the
# return IP at M[E+8] and SR at M[E+4], where E is the SP at entry. This
# handler pushes x1..x13 below that, so saved x_k sits at M[E-4(k-1)].

.macro fail msg
  la x1, \msg
  call x9, perror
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
  jmp pl_set_bare
pl_cmd:
  li x5, '?'
  beq x2, x5, pl_help
  li x5, 'r'
  beq x2, x5, pl_regs
  li x5, 'd'
  beq x2, x5, pl_dump
  li x5, 'j'
  beq x2, x5, pl_jump
  li x5, 's'
  beq x2, x5, pl_set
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
  push x9
  li x1, 13
  call x9, putc
  li x1, 10
  call x9, putc
  pop x9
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

# hex_nibble: print the low nibble of x1 as one hex digit. Preserves x2..x13.
hex_nibble:
  push x2
  li x2, 0xF
  and x1, x1, x2
  li x2, 10
  blt x1, x2, hn_digit
  li x2, 55
  add x1, x1, x2
  pop x2
  jmp putc
hn_digit:
  li x2, 48
  add x1, x1, x2
  pop x2
  jmp putc

# hex8: print x1 as two hex digits. Preserves x2..x13.
hex8:
  push x9
  push x1
  srl x1, x1, 4
  call x9, hex_nibble
  pop x1
  call x9, hex_nibble
  pop x9
  ret x9

# hex32: print x1 as eight hex digits. Preserves x2..x13.
hex32:
  push x9
  push x1
  srl x1, x1, 24
  call x9, hex8
  pop x1
  push x1
  srl x1, x1, 16
  call x9, hex8
  pop x1
  push x1
  srl x1, x1, 8
  call x9, hex8
  pop x1
  call x9, hex8
  pop x9
  ret x9

# parse_hex32: parse up to 8 hex digits at x1.
#   In:  x1 = pointer
#   Out: x2 = value, x1 = pointer just past the digits, x8 = 0 if ok else 1.
parse_hex32:
  push x9
  li x2, 0
  li x3, 0
ph32_skip:
  lbu x4, [x1 + 0]
  li x5, ' '
  beq x4, x5, ph32_adv
  li x5, 9
  beq x4, x5, ph32_adv
  li x5, 13
  beq x4, x5, ph32_adv
  li x5, 10
  beq x4, x5, ph32_adv
  jmp ph32_digit
ph32_adv:
  li x5, 1
  add x1, x1, x5
  jmp ph32_skip
ph32_digit:
  lbu x4, [x1 + 0]
  li x5, '0'
  blt x4, x5, ph32_done
  li x5, '9'
  blt x5, x4, ph32_upper
  li x5, '0'
  sub x4, x4, x5
  jmp ph32_accum
ph32_upper:
  li x5, 'A'
  blt x4, x5, ph32_lower
  li x5, 'F'
  blt x5, x4, ph32_lower
  li x5, 55
  sub x4, x4, x5
  jmp ph32_accum
ph32_lower:
  li x5, 'a'
  blt x4, x5, ph32_done
  li x5, 'f'
  blt x5, x4, ph32_done
  li x5, 87
  sub x4, x4, x5
ph32_accum:
  li x5, 8
  blt x3, x5, ph32_ok
  jmp ph32_done_fail
ph32_ok:
  sll x2, x2, 4
  or x2, x2, x4
  li x5, 1
  add x3, x3, x5
  add x1, x1, x5
  jmp ph32_digit
ph32_done:
  beq x3, x0, ph32_done_fail
  li x8, 0
  pop x9
  ret x9
ph32_done_fail:
  li x8, 1
  pop x9
  ret x9

# parse_decimal: parse decimal digits at x1. Same calling convention as
# parse_hex32 (out: x2 = value, x8 = 0 if ok else 1).
parse_decimal:
  push x9
  li x2, 0
  li x3, 0
pdc_skip:
  lbu x4, [x1 + 0]
  li x5, ' '
  beq x4, x5, pdc_adv
  li x5, 9
  beq x4, x5, pdc_adv
  jmp pdc_loop
pdc_adv:
  li x5, 1
  add x1, x1, x5
  jmp pdc_skip
pdc_loop:
  lbu x4, [x1 + 0]
  li x5, '0'
  blt x4, x5, pdc_done
  li x5, '9'
  blt x5, x4, pdc_done
  li x5, '0'
  sub x4, x4, x5
  sll x6, x2, 1
  sll x7, x2, 3
  add x2, x6, x7
  add x2, x2, x4
  li x5, 1
  add x3, x3, x5
  add x1, x1, x5
  jmp pdc_loop
pdc_done:
  beq x3, x0, pdc_none
  li x8, 0
  pop x9
  ret x9
pdc_none:
  li x8, 1
  pop x9
  ret x9

# perror: print "error: " + msg at x1 + CRLF. Preserves x2..x13.
perror:
  push x9
  push x1
  la x1, s_err
  call x9, puts
  pop x1
  call x9, puts
  call x9, newline
  pop x9
  ret x9

# pl_dump: "d ADDR [COUNT]" - dump COUNT bytes (hex addr, decimal count,
# default 256) from ADDR. RAM addresses only.
pl_dump:
  li x2, 2
  add x1, x1, x2
  call x9, parse_hex32
  beq x8, x0, pd1_ok
  fail s_badaddr
pd1_ok:
  la x5, dump_addr
  sw [x5], x2
  lbu x4, [x1 + 0]
  li x5, ' '
  beq x4, x5, pd1_count
  li x5, 9
  beq x4, x5, pd1_count
  beq x4, x0, pd1_default
  fail s_badcount
pd1_default:
  li x3, 256
  jmp pd1_validate
pd1_count:
  call x9, parse_decimal
  beq x8, x0, pd1_ok2
  fail s_badcount
pd1_ok2:
  add x3, x2, x0
pd1_validate:
  la x5, dump_addr
  lw x2, [x5]
  lui x1, 0x0100
  srl x5, x2, 31
  bne x5, x0, pd1_oob
  bgt x2, x1, pd1_oob
  sub x4, x1, x2
  srl x5, x3, 31
  bne x5, x0, pd1_oob
  bgt x3, x4, pd1_oob
  la x1, hdr
  call x9, puts
pd1_row:
  beq x3, x0, pd1_done
  add x1, x2, x0
  call x9, hex32
  li x1, ':'
  call x9, putc
  li x1, ' '
  call x9, putc
  li x5, 16
  blt x3, x5, pd1_short
  li x4, 16
  jmp pd1_cols
pd1_short:
  add x4, x3, x0
pd1_cols:
  li x6, 0
pd1_col:
  beq x6, x4, pd1_row_end
  add x7, x2, x6
  lbu x1, [x7 + 0]
  call x9, hex8
  li x5, 1
  add x8, x6, x5
  beq x8, x4, pd1_nosp
  li x1, ' '
  call x9, putc
pd1_nosp:
  li x5, 1
  add x6, x6, x5
  jmp pd1_col
pd1_row_end:
  call x9, newline
  li x5, 16
  add x2, x2, x5
  sub x3, x3, x4
  jmp pd1_row
pd1_done:
  pop x9
  ret x9
pd1_oob:
  fail s_oob

# pl_regs: "r" - print pre-interrupt register values.
pl_regs:
  li x3, 0
plr_loop:
  beq x3, x0, plr_v0
  la x1, entry_sp
  lw x2, [x1]
  sll x4, x3, 2
  li x5, 13
  bgt x3, x5, plr_trap
  sub x4, x2, x4
  lw x5, [x4 + 4]
  jmp plr_have
plr_trap:
  li x5, 15
  beq x3, x5, plr_sp
  li x5, 4
  add x4, x2, x5
  lw x5, [x4 + 0]
  jmp plr_have
plr_sp:
  li x5, 8
  add x5, x2, x5
  jmp plr_have
plr_v0:
  li x5, 0
plr_have:
  li x1, 14
  beq x3, x1, plr_sr
  li x1, 15
  beq x3, x1, plr_sp_name
  li x1, 'x'
  call x9, putc
  li x1, 10
  blt x3, x1, plr_t0
  li x1, '1'
  call x9, putc
  li x1, 10
  sub x1, x3, x1
  jmp plr_ones
plr_t0:
  li x1, '0'
  call x9, putc
  add x1, x3, x0
plr_ones:
  li x2, 48
  add x1, x1, x2
  call x9, putc
  jmp plr_sep
plr_sr:
  li x1, 'S'
  call x9, putc
  li x1, 'R'
  call x9, putc
  li x1, ' '
  call x9, putc
  jmp plr_sep
plr_sp_name:
  li x1, 'S'
  call x9, putc
  li x1, 'P'
  call x9, putc
  li x1, ' '
  call x9, putc
plr_sep:
  li x1, ' '
  call x9, putc
  li x1, '='
  call x9, putc
  li x1, ' '
  call x9, putc
  li x1, '0'
  call x9, putc
  li x1, 'x'
  call x9, putc
  add x1, x5, x0
  call x9, hex32
  call x9, newline
  li x1, 1
  add x3, x3, x1
  li x1, 16
  blt x3, x1, plr_loop
  # ip line
  la x1, entry_sp
  lw x2, [x1]
  li x1, 8
  add x1, x2, x1
  lw x5, [x1 + 0]
  li x1, 'i'
  call x9, putc
  li x1, 'p'
  call x9, putc
  li x1, ' '
  call x9, putc
  li x1, ' '
  call x9, putc
  li x1, '='
  call x9, putc
  li x1, ' '
  call x9, putc
  li x1, '0'
  call x9, putc
  li x1, 'x'
  call x9, putc
  add x1, x5, x0
  call x9, hex32
  call x9, newline
  pop x9
  ret x9

# parse_hex_digit_at: parse one hex digit at x1.
#   In:  x1 = pointer
#   Out: x4 = nibble, x1 advanced past the digit if one was parsed,
#        x8 = 0 if a digit was parsed else 1. Preserves x2 and x3.
# Leading spaces/tabs are skipped so byte lists like "DE AD" parse.
parse_hex_digit_at:
  push x5
phd_skip:
  lbu x4, [x1 + 0]
  li x5, ' '
  beq x4, x5, phd_adv
  li x5, 9
  beq x4, x5, phd_adv
  jmp phd_check
phd_adv:
  li x5, 1
  add x1, x1, x5
  jmp phd_skip
phd_check:
  li x5, '0'
  blt x4, x5, phd_fail
  li x5, '9'
  blt x5, x4, phd_upper
  li x5, '0'
  sub x4, x4, x5
  jmp phd_ok
phd_upper:
  li x5, 'A'
  blt x4, x5, phd_lower
  li x5, 'F'
  blt x5, x4, phd_lower
  li x5, 55
  sub x4, x4, x5
  jmp phd_ok
phd_lower:
  li x5, 'a'
  blt x4, x5, phd_fail
  li x5, 'f'
  blt x5, x4, phd_fail
  li x5, 87
  sub x4, x4, x5
phd_ok:
  li x5, 1
  add x1, x1, x5
  li x8, 0
  pop x5
  ret x9
phd_fail:
  li x8, 1
  pop x5
  ret x9

# pl_set: "s ADDR HEX" - write hex bytes to memory starting at ADDR.
# NOTE: pl_* handlers are BRANCHED to from parse_line (which already pushed
# the return address on x9); they must NOT push x9 themselves. End with
# `pop x9; ret x9` to pop parse_line's saved link.
pl_set:
  li x2, 2
  add x1, x1, x2
  call x9, parse_hex32
  beq x8, x0, ps_ok
  fail s_badaddr
ps_ok:
  add x3, x2, x0
  jmp ps_validate

# pl_set_bare: "ADDR: HEX" - write hex bytes to memory starting at ADDR.
pl_set_bare:
  call x9, parse_hex32
  beq x8, x0, psb_ok
  fail s_badaddr
psb_ok:
  add x3, x2, x0
  lbu x4, [x1 + 0]
  li x5, ':'
  bne x4, x5, psb_nocolon
  li x5, 1
  add x1, x1, x5
  jmp ps_validate
psb_nocolon:
  fail s_usage

ps_validate:
  lui x7, 0x0100
  srl x5, x3, 31
  bne x5, x0, ps_oob
  bgt x3, x7, ps_oob
  beq x3, x7, ps_oob
ps_loop:
  call x9, parse_hex_digit_at
  beq x8, x0, ps_first
  pop x9
  ret x9
ps_first:
  la x5, set_nibble
  sw [x5], x4
  call x9, parse_hex_digit_at
  beq x8, x0, ps_second
  fail s_odd
ps_second:
  la x5, set_nibble
  lw x6, [x5]
  sll x6, x6, 4
  or x6, x6, x4
  lui x7, 0x0100
  srl x5, x3, 31
  bne x5, x0, ps_oob
  bgt x3, x7, ps_oob
  beq x3, x7, ps_oob
  sb [x3 + 0], x6
  li x5, 1
  add x3, x3, x5
  jmp ps_loop
ps_oob:
  fail s_oob

# pl_jump: "j ADDR" - resume execution at ADDR after the handler returns, by
# rewriting the saved return IP (M[E+8]). The handler never jumps directly.
pl_jump:
  li x2, 2
  add x1, x1, x2
  call x9, parse_hex32
  beq x8, x0, pj_ok
  fail s_badaddr
pj_ok:
  lui x1, 0x0100
  srl x5, x2, 31
  bne x5, x0, pj_oob
  bgt x2, x1, pj_oob
  beq x2, x1, pj_oob
  la x1, entry_sp
  lw x3, [x1]
  li x1, 8
  add x1, x3, x1
  sw [x1], x2
  la x1, jumped
  li x2, 1
  sw [x1], x2
  pop x9
  ret x9
pj_oob:
  fail s_oob

s_err:       .asciiz "error: "
s_badaddr:  .asciiz "bad address"
s_badcount: .asciiz "bad count"
s_oob:      .asciiz "address out of range"
s_odd:      .asciiz "odd number of hex digits"
s_usage:    .asciiz "expected ADDR: HEX or s ADDR HEX"
hdr:        .asciiz "            0  1  2  3  4  5  6  7  8  9  A  B  C  D  E  F\r\n"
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
dump_addr:  .space 4
set_nibble: .space 4

.org 0xFFFC10
.word mon_start
