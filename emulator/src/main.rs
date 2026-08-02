// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

use std::process::ExitCode;

use cris_devices::{Rng, RNG_BASE, RNG_SIZE, Uart, UART_BASE, UART_IRQ, UART_SIZE};
use cris_emu::{Cpu, Error};

const DEFAULT_STEPS: u64 = 10_000_000;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.iter().find(|a| !a.starts_with("--")) else {
        eprintln!("usage: cris_emu <program.bin> [--steps N]");
        return ExitCode::from(2);
    };
    let steps = match args.iter().position(|a| a == "--steps") {
        Some(i) => match args.get(i + 1).and_then(|s| s.parse::<u64>().ok()) {
            Some(n) => n,
            None => {
                eprintln!("--steps expects a number");
                return ExitCode::from(2);
            }
        },
        None => DEFAULT_STEPS,
    };

    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("cannot read {path}: {e}");
            return ExitCode::FAILURE;
        }
    };

    let mut cpu = Cpu::new();
    cpu.attach_device(UART_BASE, UART_SIZE, Some(UART_IRQ), Uart::new(Box::new(std::io::stdout())));
    cpu.attach_device(RNG_BASE, RNG_SIZE, None, Rng::new());
    if let Err(e) = cpu.load_program(0, &bytes) {
        eprintln!("failed to load {path}: {e}");
        return ExitCode::FAILURE;
    }

    match cpu.run(steps) {
        Ok(()) => {
            println!("program halted");
            for i in 0..16 {
                println!("x{i:02} = 0x{:08x}", cpu.regs[i]);
            }
            println!("ip  = 0x{:08x}", cpu.ip);
            ExitCode::SUCCESS
        }
        Err(Error::StepLimit) => {
            eprintln!("error: {} (try --steps N)", Error::StepLimit);
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
