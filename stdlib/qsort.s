# CRIS generic in-place quicksort.
# Copyright 2026 Andrew C. Young <andrew@vaelen.org>
# SPDX-License-Identifier: MIT
#
# qsort: sort an array in place, ascending (unsigned comparison).
#   In:  x1 = array base
#        x2 = length (number of elements)
#        x3 = element size: 1 (byte), 2 (halfword), or 4 (word)
#   Out: nothing. Preserves x2..x13.
#
# Recursive Hoare partition with the middle element as pivot. The worker
# (qsort_range) pushes all 13 registers per frame, so nested calls preserve
# the caller's state; recursion depth is bounded by the array length.
# Comparison is unsigned: byte/halfword loads zero-extend (so unsigned ==
# signed for them); words compare correctly across the full 32-bit range.

qsort:
  push x9
  push x1
  push x2
  push x3
  push x7
  push x13
  li x13, 1
  blt x2, x13, qsort_done     # length < 1
  add x7, x3, x0              # size -> x7
  sub x3, x2, x13             # hi = length - 1
  add x2, x0, x0              # lo = 0
  call x9, qsort_range
qsort_done:
  pop x13
  pop x7
  pop x3
  pop x2
  pop x1
  pop x9
  ret x9

# qsort_range: recursive worker. x1=base, x2=lo, x3=hi, x7=size.
qsort_range:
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
  li x10, 1
  beq x2, x3, qr_done
  blt x3, x2, qr_done
  # pivot = a[(lo+hi)/2]
  add x13, x2, x3
  srl x13, x13, 1
  add x12, x13, x0
  call x9, load_elem          # x8 = a[mid]
  add x6, x8, x0              # pivot
  add x4, x2, x0              # i = lo
  add x5, x3, x0              # j = hi
part_loop:
part_left:
  add x12, x4, x0
  call x9, load_elem          # x8 = a[i]
  call x9, cmp_ult            # x13 = (a[i] < pivot)
  beq x13, x0, part_right
  add x4, x4, x10
  jmp part_left
part_right:
  add x12, x5, x0
  call x9, load_elem          # x8 = a[j]
  call x9, cmp_ugt            # x13 = (a[j] > pivot)
  beq x13, x0, part_cross
  sub x5, x5, x10
  jmp part_right
part_cross:
  blt x5, x4, part_done       # i > j: partition done
  call x9, swap_elem
  add x4, x4, x10
  sub x5, x5, x10
  jmp part_loop
part_done:
  add x11, x3, x0             # save hi
  add x3, x5, x0              # recurse (lo, j)
  call x9, qsort_range
  add x2, x4, x0              # recurse (i, hi)
  add x3, x11, x0
  call x9, qsort_range
qr_done:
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
  ret x9

# load_elem: x8 = a[x12] (base x1, size x7). Preserves x1..x7, x9..x13.
load_elem:
  push x9
  push x11
  push x13
  mul x11, x12, x7
  add x11, x1, x11
  li x13, 1
  beq x7, x13, le_byte
  li x13, 2
  beq x7, x13, le_half
  lw x8, [x11 + 0]
  jmp le_done
le_byte:
  lbu x8, [x11 + 0]
  jmp le_done
le_half:
  lhu x8, [x11 + 0]
le_done:
  pop x13
  pop x11
  pop x9
  ret x9

# swap_elem: swap a[x4] and a[x5] (base x1, size x7). Preserves x1..x13.
swap_elem:
  push x9
  push x6
  push x8
  push x11
  push x12
  push x13
  mul x11, x4, x7
  add x11, x1, x11
  mul x12, x5, x7
  add x12, x1, x12
  li x13, 1
  beq x7, x13, sw_byte
  li x13, 2
  beq x7, x13, sw_half
  lw x6, [x11 + 0]
  lw x8, [x12 + 0]
  sw [x11], x8
  sw [x12], x6
  jmp sw_done
sw_byte:
  lbu x6, [x11 + 0]
  lbu x8, [x12 + 0]
  sb [x11], x8
  sb [x12], x6
  jmp sw_done
sw_half:
  lhu x6, [x11 + 0]
  lhu x8, [x12 + 0]
  sh [x11], x8
  sh [x12], x6
sw_done:
  pop x13
  pop x12
  pop x11
  pop x8
  pop x6
  pop x9
  ret x9

# cmp_ult: x13 = (x8 < x6) unsigned. Preserves x6, x8.
cmp_ult:
  push x9
  xor x9, x8, x6
  srl x9, x9, 31
  bne x9, x0, cu_diff
  blt x8, x6, cu_true
  li x13, 0
  pop x9
  ret x9
cu_diff:
  srl x9, x8, 31
  beq x9, x0, cu_true
  li x13, 0
  pop x9
  ret x9
cu_true:
  li x13, 1
  pop x9
  ret x9

# cmp_ugt: x13 = (x8 > x6) unsigned. Preserves x6, x8.
cmp_ugt:
  push x9
  xor x9, x8, x6
  srl x9, x9, 31
  bne x9, x0, cg_diff
  bgt x8, x6, cg_true
  li x13, 0
  pop x9
  ret x9
cg_diff:
  srl x9, x8, 31
  bne x9, x0, cg_true
  li x13, 0
  pop x9
  ret x9
cg_true:
  li x13, 1
  pop x9
  ret x9
