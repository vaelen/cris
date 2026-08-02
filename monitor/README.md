# CRIS Network Monitor

A line-based debugger that runs as the NetUART interrupt handler (vector 4)
on the CRIS emulator. Commands arrive over a TCP connection; results are
printed back over the same socket.

## Build

```
cargo build
cris_as -f hex monitor/monitor.s -o monitor/monitor.hex
cris_as -f bin monitor/demo.s -o monitor/demo.bin
```

## Run

```
cris_emu monitor/demo.bin monitor/monitor.hex --net-port 1234
```

Connect from another terminal:

```
nc 127.0.0.1 1234
```

The monitored program must call `ei` (or the machine would never deliver
interrupts) and keep running for the monitor to respond. The monitor occupies
memory at `MON_BASE` (0x00020000) and upward; keep user programs below it.

## Commands

```
?                      this help
d ADDR [COUNT]         hex dump COUNT bytes (decimal, default 256) from ADDR (hex)
r                      print registers
j ADDR                 resume execution at ADDR
ADDR: HEX              write bytes to memory
s ADDR HEX             write bytes to memory
```

Examples:

```
d 100 16
r
j 200
100: DE AD BE EF
s 104 11 22 33
```

The register listing shows the values from before the interrupt handler was
invoked; all registers are restored when the handler returns. `j` takes effect
only after the handler exits, so it safely resumes the program at `ADDR`.
