// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

use std::path::Path;
use std::process::ExitCode;

use cris_as::{assemble_with_base, to_flat_image};

fn usage() {
    eprintln!("usage: cris_as [-f bin|hex] [-o out] input.s");
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut format = "bin".to_string();
    let mut out: Option<String> = None;
    let mut input: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-f" => {
                i += 1;
                format = args.get(i).cloned().unwrap_or_default();
            }
            "-o" => {
                i += 1;
                out = args.get(i).cloned();
            }
            a if a.starts_with('-') => {
                usage();
                return ExitCode::from(2);
            }
            a => {
                if input.is_some() {
                    usage();
                    return ExitCode::from(2);
                }
                input = Some(a.to_string());
            }
        }
        i += 1;
    }
    let Some(input) = input else {
        usage();
        return ExitCode::from(2);
    };
    if format != "bin" && format != "hex" {
        eprintln!("unknown format `{format}`");
        return ExitCode::from(2);
    }

    let source = match std::fs::read_to_string(&input) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("cannot read {input}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let base = Path::new(&input).parent().unwrap_or_else(|| Path::new(""));
    let segments = match assemble_with_base(&source, base) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{input}:{}: {}", e.line, e.message);
            return ExitCode::FAILURE;
        }
    };
    let stem = input.strip_suffix(".s").unwrap_or(&input);
    let out_path = out.unwrap_or_else(|| format!("{stem}.{format}"));

    let written = if format == "hex" {
        match cris_ihex::emit(&segments) {
            Ok(h) => std::fs::write(&out_path, h),
            Err(e) => {
                eprintln!("{input}:{}: {}", e.line, e.message);
                return ExitCode::FAILURE;
            }
        }
    } else {
        std::fs::write(&out_path, to_flat_image(&segments))
    };
    match written {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("cannot write {out_path}: {e}");
            ExitCode::FAILURE
        }
    }
}
