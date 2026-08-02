# CRIS example: generate, print, sort, and re-print 255 random numbers.
# Copyright 2026 Andrew C. Young <andrew@vaelen.org>
# SPDX-License-Identifier: MIT
#
# Build:
#   cargo run -q -p cris_as -- -f bin examples/sort.s -o sort.bin
# Run:
#   cargo run -q -p cris_emu -- sort.bin

.equ ARRAY_LEN,  255
.equ WORD_SIZE,  4
.equ RANGE_MASK, 0x3FFF

.org 0
  # Initialize the console UART (base 0xF0000000, IRQ 3).
  la x1, 0xF0000000
  li x2, 3
  call x9, uart_init

  # 1. Fill the array with 255 random numbers in [0, RANGE_MASK].
  la x1, array
  li x2, ARRAY_LEN
  call x9, fill_array

  # 2. Print the unsorted array.
  la x1, s_unsorted
  call x9, puts
  la x1, array
  li x2, ARRAY_LEN
  call x9, print_array

  # 3. Sort it (words).
  la x1, array
  li x2, ARRAY_LEN
  li x3, WORD_SIZE
  call x9, qsort

  # 4. Verify, then print the sorted array.
  la x1, array
  li x2, ARRAY_LEN
  call x9, check_sorted
  la x1, s_sorted_ok
  beq x8, x0, have_result
  la x1, s_sorted_fail
have_result:
  call x9, puts
  la x1, s_sorted
  call x9, puts
  la x1, array
  li x2, ARRAY_LEN
  call x9, print_array

  halt

# fill_array: x1 = base, x2 = count. Fill base[i] = randw & RANGE_MASK.
fill_array:
  push x9
  push x1
  push x2
  push x3
  push x4
  push x5
  push x6
  add x5, x1, x0
  li x3, RANGE_MASK
  li x4, 1
  li x6, WORD_SIZE
fa_loop:
  beq x2, x0, fa_done
  call x9, randw
  and x1, x1, x3
  sw [x5 + 0], x1
  add x5, x5, x6
  sub x2, x2, x4
  jmp fa_loop
fa_done:
  pop x6
  pop x5
  pop x4
  pop x3
  pop x2
  pop x1
  pop x9
  ret x9

# print_array: x1 = base, x2 = count. Print each word as decimal, 16 per row.
print_array:
  push x9
  push x2
  push x3
  push x4
  push x5
  push x6
  push x7
  push x8
  push x10
  push x13
  add x5, x1, x0
  add x3, x2, x0
  la x4, numbuf
  li x6, 1
  li x7, 16
  li x10, WORD_SIZE
  li x8, 0
pa_loop:
  beq x3, x0, pa_done
  lw x1, [x5 + 0]
  add x2, x4, x0
  call x9, itoa
  add x1, x4, x0
  call x9, puts
  li x1, ' '
  call x9, putc
  add x5, x5, x10
  sub x3, x3, x6
  add x8, x8, x6
  blt x8, x7, pa_loop
  li x8, 0
  call x9, crlf
  jmp pa_loop
pa_done:
  beq x8, x0, pa_end
  call x9, crlf
pa_end:
  pop x13
  pop x10
  pop x8
  pop x7
  pop x6
  pop x5
  pop x4
  pop x3
  pop x2
  pop x9
  ret x9

# check_sorted: x1 = base, x2 = count. Out: x8 = 0 if non-decreasing else 1.
# Values are in [0, RANGE_MASK] (non-negative), so signed > equals unsigned.
check_sorted:
  push x9
  push x1
  push x2
  push x3
  push x4
  push x5
  push x6
  push x7
  push x13
  li x3, 1
  li x4, WORD_SIZE
  sub x6, x2, x3
  blt x6, x3, cs_ok
  add x5, x1, x0
cs_loop:
  lw x7, [x5 + 0]
  lw x13, [x5 + 4]
  bgt x7, x13, cs_fail
  add x5, x5, x4
  sub x6, x6, x3
  bne x6, x0, cs_loop
cs_ok:
  li x8, 0
  jmp cs_done
cs_fail:
  li x8, 1
cs_done:
  pop x13
  pop x7
  pop x6
  pop x5
  pop x4
  pop x3
  pop x2
  pop x1
  pop x9
  ret x9

# crlf: print CRLF.
crlf:
  push x9
  push x1
  li x1, 13
  call x9, putc
  li x1, 10
  call x9, putc
  pop x1
  pop x9
  ret x9

.include "../stdlib/uart.s"
.include "../stdlib/randw.s"
.include "../stdlib/itoa.s"
.include "../stdlib/qsort.s"

s_unsorted:   .asciiz "Unsorted:\r\n"
s_sorted:     .asciiz "Sorted:\r\n"
s_sorted_ok:  .asciiz "sorted: OK\r\n"
s_sorted_fail: .asciiz "sorted: FAIL\r\n"
numbuf:       .space 12
array:        .space ARRAY_LEN * WORD_SIZE
