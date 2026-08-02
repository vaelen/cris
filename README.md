# CRIS - Custom RISC Instruction Set

A minimal 32-bit RISC architecture with a Rust instruction encoder/decoder, a
macro assembler, and an emulator. Designed for teaching and hobby CPU work,
with a small instruction set, 16 general-purpose registers, a
hardware-style interrupt/exception model, and memory-mapped devices.

## Workspace

| Crate           | Purpose                                       |
| --------------- | --------------------------------------------- |
| `cris_isa`      | Instruction encoding/decoding and the instruction enum |
| `cris_ihex`     | Intel HEX parser/emitter                      |
| `cris_devices`  | MMIO devices (UART, RNG, NetUART)             |
| `cris_emu`      | Emulator library + `cris_emu` command-line binary |
| `cris_as`       | The `cris_as` macro assembler                 |

## Documentation

- [instruction_set.md](instruction_set.md) - the full ISA reference as implemented
- [assembler.md](assembler.md) - the assembly language and the `cris_as` assembler
- [devices.md](devices.md) - the memory-mapped I/O devices and how to use them
- [monitor/README.md](monitor/README.md) - the network monitor (a debugger that runs as a NetUART interrupt handler)

## Build and Test

```sh
cargo build
cargo test
cargo clippy --all-targets
```

## Assemble a Program

```sh
cargo run -p cris_as -- [-f bin|hex] [-o out] program.s
```

## Run the Emulator

```sh
cargo run -p cris_emu -- <program.bin|program.hex>... [--steps N] [--net-port N]
```

A `.bin` file is loaded at address 0 (raw 32-bit little-endian words); a
`.hex` file is loaded at the addresses in its records. Runs up to `N` steps
(default 10,000,000), then prints `program halted`, all 16 registers, and the
final `IP`. `--net-port N` enables the network UART on port `N`, which the
monitor attaches to.

## License

MIT - see [LICENSE](LICENSE).
