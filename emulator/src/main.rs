// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

use std::process::ExitCode;

use cris_devices::{
    NetUart, NET_UART_BASE, NET_UART_IRQ, NET_UART_SIZE, Rng, RNG_BASE, RNG_SIZE, Uart, UART_BASE,
    UART_IRQ, UART_SIZE,
};
use cris_emu::{Cpu, Error};

const DEFAULT_STEPS: u64 = 10_000_000;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut files: Vec<&String> = Vec::new();
    let mut net_port: Option<u16> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--steps" => {
                i += 2;
                continue;
            }
            "--net-port" => {
                net_port = match args.get(i + 1).and_then(|s| s.parse().ok()) {
                    Some(p) => Some(p),
                    None => {
                        eprintln!("--net-port expects a port number");
                        return ExitCode::from(2);
                    }
                };
                i += 2;
                continue;
            }
            _ => {}
        }
        if !args[i].starts_with("--") {
            files.push(&args[i]);
        }
        i += 1;
    }
    if files.is_empty() {
        eprintln!("usage: cris_emu <program.bin|program.hex>... [--steps N] [--net-port N]");
        return ExitCode::from(2);
    }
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

    let mut cpu = Cpu::new();
    cpu.attach_device(UART_BASE, UART_SIZE, Some(UART_IRQ), Uart::new(Box::new(std::io::stdout())));
    cpu.attach_device(RNG_BASE, RNG_SIZE, None, Rng::new());
    if let Some(port) = net_port {
        match NetUart::bind(port) {
            Ok(net) => cpu.attach_device(NET_UART_BASE, NET_UART_SIZE, Some(NET_UART_IRQ), net),
            Err(e) => {
                eprintln!("cannot bind net port {port}: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    let mut loaded_bin = false;
    for path in files {
        if path.ends_with(".hex") {
            let text = match std::fs::read_to_string(path) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("cannot read {path}: {e}");
                    return ExitCode::FAILURE;
                }
            };
            if let Err(e) = cpu.load_hex(&text) {
                eprintln!("failed to load {path}: {e}");
                return ExitCode::FAILURE;
            }
        } else {
            if loaded_bin {
                eprintln!("{path}: only one non-hex file may be loaded (it is placed at address 0)");
                return ExitCode::FAILURE;
            }
            let bytes = match std::fs::read(path) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("cannot read {path}: {e}");
                    return ExitCode::FAILURE;
                }
            };
            if let Err(e) = cpu.load_program(0, &bytes) {
                eprintln!("failed to load {path}: {e}");
                return ExitCode::FAILURE;
            }
            loaded_bin = true;
        }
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
