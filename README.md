# CRIS - Custom RISC Instruction Set

A minimal 32-bit RISC architecture with a Rust instruction encoder/decoder and
a cycle-accurate* emulator. Designed for teaching and hobby CPU work, with a
small instruction set, 16 general-purpose registers, and a hardware-style
interrupt/exception model.

*Not cycle-accurate; "emulator" here means functional correctness only.

## Workspace

| Crate   | Purpose |
|---------|---------|
| `cris_isa` | Instruction encoding/decoding and the instruction enum |
| `cris_emu` | Emulator library + `cris_emu` command-line binary |

## Documentation

- [instruction_set.md](instruction_set.md) - the full ISA reference as implemented

## Build and Test

```sh
cargo build
cargo test
cargo clippy --all-targets
```

## Run the Emulator

```sh
cargo run -p cris_emu -- <program.bin> [--steps N]
```

Loads `program.bin` (raw 32-bit little-endian words) at address 0, runs up to
`N` steps (default 10,000,000), then prints `program halted`, all 16
registers, and the final `IP`.

## License

MIT - see [LICENSE](LICENSE).
