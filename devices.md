# CRIS Memory-Mapped I/O (MMIO) Devices

This document describes the devices provided by the `cris_emu` emulator and
how to access them from assembly code. It is written for CRIS programmers:
register maps, IRQ vectors, and worked examples.

The machine-level details of the ISA (load/store instructions, traps, `reti`)
are documented in [instruction_set.md](instruction_set.md); the assembler and
its directives are documented in [assembler.md](assembler.md).

## Memory Layout and Access Rules

The CPU address space is split into two regions:

| Region    | Addresses                   |
| --------- | --------------------------- |
| RAM       | `0x00000000` – `0x00FFFFFF` |
| MMIO      | `0xF0000000` and above      |

- Devices live at `MMIO_BASE = 0xF0000000` and above. Each device occupies a
  window of a fixed size.
- Devices are accessed with the ordinary load and store instructions
  (`lb`/`lbu`/`lh`/`lhu`/`lw` and `sb`/`sh`/`sw`).
- Some registers accept byte access only; those are noted below. An access of
  the wrong size returns 0 or is ignored rather than faulting.
- An access that does not fit entirely inside a device window, or that targets
  an address with no device attached, traps to exception vector 2
  (out-of-bounds). Unaligned accesses within a window are not split: a word
  access must fit entirely inside the window.

## Building Device Addresses

A base address is a full 32-bit constant. Build it with the `la`
pseudo-instruction, which clobbers `x13`:

```
la x1, 0xF0000000     # x1 = console UART base (clobbers x13)
```

Register offsets within a window are small, so a single base register serves
both the data and status registers:

```
lbu x2, [x1 + 0]      # UART_DATA
lw  x3, [x1 + 4]      # UART_STATUS
```

## UART

The console UART and the network UART present the same programming interface:
a byte-oriented transmit/receive channel with one status register. Program
them identically; they differ only in where the bytes come from and go to.

### Registers

| Offset | Register  | Width     | Read                               | Write              |
| ------ | --------- | --------- | ---------------------------------- | ------------------ |
| 0x00   | `DATA`    | byte only | pops a received byte (0 if none)   | transmits a byte   |
| 0x04   | `STATUS`  | any       | status bits (below)                | —                  |

Reading `DATA` consumes the oldest received byte, so it doubles as the
"acknowledge" for a received-byte interrupt. Writing `DATA` queues a byte for
transmission.

`STATUS` bits:

| Bit | Name        | Meaning                                                     |
| --- | ----------- | ----------------------------------------------------------- |
| 0   | TX ready    | the transmitter accepts a byte (always set)                 |
| 1   | RX available| at least one received byte is pending                       |
| 2   | connected   | the link is up (DCD); the console UART always reports this  |

### Instances

| Instance       | Base        | Window | IRQ | Purpose                                  |
| -------------- | ----------- | ------ | --- | ---------------------------------------- |
| Console UART   | `0xF0000000`| 8 bytes| 3   | terminal I/O to the emulator's host      |
| Network UART   | `0xF000000C`| 8 bytes| 4   | byte stream over a TCP socket            |

#### Console UART

The console UART is always present. Transmitted bytes are written to the
emulator process's standard output; received bytes are injected by host-side
code that drives the emulator library (the `cris_emu` command-line binary does
not feed it input).

#### Network UART

The network UART is enabled with `--net-port N`:

```
cris_emu program.bin --net-port 1234
```

It listens on TCP port `N` on the loopback interface and serves one client at
a time; further connection attempts are rejected (closed immediately).
Connect to it with `nc 127.0.0.1 1234`.

Transmitted bytes go out the socket; bytes received from the socket are queued
for reading. A connection opening, a connection closing, and received data all
raise IRQ 4 (each reported once, edge-triggered). Read `STATUS` to tell them
apart: bit 2 (connected) changes on open/close, bit 1 (RX available) on data.

### Polled Transmit

This program prints `Hi` on the console UART:

```asm
main: la x1, msg
      la x3, 0xF0000000          # console UART base
      li x4, 1
      li x5, 1
loop: lbu x2, [x1 + 0]
      beq x2, x0, done
tx_wait:
      lw x6, [x3 + 4]            # STATUS
      and x6, x6, x5             # TX ready?
      beq x6, x0, tx_wait
      sb [x3], x2                # transmit one byte
      add x1, x1, x4
      jmp loop
done: halt
msg:  .asciiz "Hi"
```

The `tx_wait` loop polls bit 0 of `STATUS` before each byte. Both provided
UARTs always have TX ready, so the poll is optional in practice; it is shown
because it is the correct pattern for any UART.

### Interrupt-Driven Echo

This program echoes every received byte back out the same UART. It installs a
handler for vector 3 (the console UART's IRQ), enables interrupts, and lets
the handler do the work:

```asm
.org 0
      lui x1, 0x00FF
      li  x2, 0xFC0C             # &IVT[3] = 0x00FFFC00 + 12
      or  x1, x1, x2
      la  x2, handler
      sw  [x1], x2               # install handler at vector 3
      ei
idle: jmp idle

handler:
      push x1                    # IRQ vector 3: console UART received a byte
      push x2
      lui x1, 0xF000             # console UART base
      lbu x2, [x1 + 0]           # read the byte (also clears RX available)
      sb  [x1], x2               # echo it back
      pop x2
      pop x1
      reti
```

Note that the handler builds the base address with `lui` rather than `la`, so
it does not clobber `x13`. `reti` restores `SR` and the return PC from the
stack, which the trap pushed.

## RNG

A pseudo-random number generator: every read returns a fresh 32-bit random
word (an xorshift32 sequence). It has no registers, no IRQ, and no
configuration; any read within the window yields a random value and writes are
ignored.

| Base         | Window | IRQ | Read                                 |
| ------------ | ------ | --- | ------------------------------------ |
| `0xF0000008` | 4 bytes| —   | a fresh random 32-bit word, any width|

```asm
la x1, 0xF0000008                # RNG base
lw x2, [x1]                      # a random word
```

## Interrupts from Assembly

Device IRQs use vectors 3 and up (vectors 0–2 are reserved for CPU
exceptions). To receive a device's interrupts:

1. Write the handler address to the vector table entry at
   `0x00FFFC00 + 4 * vector` (the table has one 4-byte entry per vector).
2. Set the interrupt-enable bit with `ei`.
3. On an IRQ, the CPU pushes the return PC and `SR`, clears `SR.I`, and jumps
   to the handler. The handler services the device and returns with `reti`.

Device IRQs are edge-triggered: each event is reported exactly once, and the
device will not report another until it is serviced. Servicing means
consuming the event — for a UART, reading `DATA` clears the received-byte
condition. `SR.I` is cleared on trap entry, so handlers do not nest unless
they re-enable interrupts with `ei`.

The echo program above is a complete example: install at vector 3, `ei`, and
a handler that reads `DATA` and returns with `reti`.

## See Also

- [instruction_set.md](instruction_set.md) — trap mechanics, `reti`, and
  `Cpu::attach_device` for adding new devices
- [assembler.md](assembler.md) — the assembly language and `cris_as`
- [monitor/README.md](monitor/README.md) — a network debugger implemented as a
  NetUART interrupt handler
