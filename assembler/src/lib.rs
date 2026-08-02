// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

pub mod expr;
pub mod lexer;
pub mod macro_expander;
mod include;

use std::collections::HashMap;
use std::path::Path;

use crate::expr::eval;
use crate::lexer::Line;
use cris_isa::Instruction;

#[derive(Debug)]
pub struct AsmError {
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for AsmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.line, self.message)
    }
}

pub(crate) fn split_first_word(text: &str) -> (&str, &str) {
    match text.find(char::is_whitespace) {
        Some(i) => (&text[..i], text[i..].trim()),
        None => (text, ""),
    }
}

pub(crate) fn split_csv(text: &str) -> Vec<&str> {
    text.split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect()
}

pub(crate) fn parse_strings(text: &str, line: usize) -> Result<Vec<Vec<u8>>, AsmError> {
    let b = text.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    while i < b.len() {
        while i < b.len() && (b[i] == b' ' || b[i] == b'\t' || b[i] == b',') {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        if b[i] != b'"' {
            return Err(AsmError {
                line,
                message: format!("expected a quoted string but got `{}`", &text[i..]),
            });
        }
        i += 1;
        let mut s = Vec::new();
        while i < b.len() && b[i] != b'"' {
            if b[i] == b'\\' {
                i += 1;
                let e = b.get(i).copied().ok_or_else(|| AsmError {
                    line,
                    message: "unterminated string".into(),
                })?;
                i += 1;
                match e {
                    b'a' => s.push(0x07),
                    b'b' => s.push(0x08),
                    b'f' => s.push(0x0C),
                    b'n' => s.push(b'\n'),
                    b'r' => s.push(b'\r'),
                    b't' => s.push(b'\t'),
                    b'v' => s.push(0x0B),
                    b'\\' => s.push(b'\\'),
                    b'\'' => s.push(b'\''),
                    b'"' => s.push(b'"'),
                    b'?' => s.push(b'?'),
                    b'0' => s.push(0),
                    b'x' => {
                        let mut v: u32 = 0;
                        let mut n = 0;
                        while n < 2 {
                            let Some(&h) = b.get(i) else { break };
                            let Some(d) = (h as char).to_digit(16) else { break };
                            v = v * 16 + d;
                            i += 1;
                            n += 1;
                        }
                        if n == 0 {
                            return Err(AsmError {
                                line,
                                message: "expected hex digits after \\x".into(),
                            });
                        }
                        s.push(v as u8);
                    }
                    _ => {
                        return Err(AsmError {
                            line,
                            message: format!("unknown escape `\\{}`", e as char),
                        })
                    }
                }
            } else {
                s.push(b[i]);
                i += 1;
            }
        }
        if i >= b.len() || b[i] != b'"' {
            return Err(AsmError {
                line,
                message: "unterminated string".into(),
            });
        }
        i += 1;
        out.push(s);
    }
    if out.is_empty() {
        return Err(AsmError {
            line,
            message: "expected a quoted string".into(),
        });
    }
    Ok(out)
}

fn split_label(text: &str) -> (Option<String>, &str) {
    if let Some(idx) = text.find(':') {
        let prefix = &text[..idx];
        if !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return (Some(prefix.to_string()), text[idx + 1..].trim());
        }
    }
    (None, text)
}

fn is_instruction(m: &str) -> bool {
    matches!(
        m,
        "halt" | "reti" | "ei" | "di" | "add" | "sub" | "mul" | "div" | "and" | "or" | "xor"
            | "rem" | "adc" | "sbc" | "ret" | "sll" | "srl" | "sra" | "li" | "lui" | "lb" | "lh"
            | "lw" | "lbu" | "lhu" | "push" | "pop" | "call" | "int" | "sb" | "sh" | "sw" | "beq"
            | "bne" | "bgt" | "blt" | "jmp"
    )
}

fn instr_size(mnemonic: &str) -> Option<u32> {
    if mnemonic == "la" {
        Some(12)
    } else if is_instruction(mnemonic) {
        Some(4)
    } else {
        None
    }
}

#[derive(Debug)]
pub(crate) struct AssembledLine {
    pub src: usize,
    pub addr: u32,
    pub text: String,
}

pub(crate) fn pass1(lines: &[Line]) -> Result<(Vec<AssembledLine>, HashMap<String, u32>), AsmError> {
    let mut symbols: HashMap<String, u32> = HashMap::new();
    let mut out = Vec::new();
    let mut addr: u32 = 0;
    for ln in lines {
        let (label, stmt) = split_label(&ln.text);
        if let Some(name) = label
            && symbols.insert(name.clone(), addr).is_some()
        {
            return Err(AsmError {
                line: ln.number,
                message: format!("duplicate label `{name}`"),
            });
        }
        if stmt.is_empty() {
            continue;
        }
        let (directive, rest) = split_first_word(stmt);
        match directive {
            ".equ" => {
                let (name, val_text) = split_once(rest, ',').ok_or_else(|| AsmError {
                    line: ln.number,
                    message: ".equ expects NAME, expr".into(),
                })?;
                let name = name.trim();
                let v = eval(val_text, &symbols, ln.number)?;
                if symbols.insert(name.to_string(), v).is_some() {
                    return Err(AsmError {
                        line: ln.number,
                        message: format!("duplicate constant `{name}`"),
                    });
                }
            }
            ".byte" | ".word" => {
                let items = split_csv(rest);
                let n = items.len() as u32 * if directive == ".byte" { 1 } else { 4 };
                let (next, ok) = addr.overflowing_add(n);
                if ok || next > 0x0100_0000 {
                    return Err(AsmError {
                        line: ln.number,
                        message: "image extends past the end of RAM".into(),
                    });
                }
                out.push(AssembledLine { src: ln.number, addr, text: stmt.to_string() });
                addr = next;
            }
            ".ascii" | ".asciiz" => {
                let items = parse_strings(rest, ln.number)?;
                let n: u32 = items
                    .iter()
                    .map(|s| s.len() as u32 + if directive == ".asciiz" { 1 } else { 0 })
                    .sum();
                let (next, ok) = addr.overflowing_add(n);
                if ok || next > 0x0100_0000 {
                    return Err(AsmError {
                        line: ln.number,
                        message: "image extends past the end of RAM".into(),
                    });
                }
                out.push(AssembledLine { src: ln.number, addr, text: stmt.to_string() });
                addr = next;
            }
            ".space" => {
                let n = eval(rest, &symbols, ln.number)?;
                let (next, ok) = addr.overflowing_add(n);
                if ok || next > 0x0100_0000 {
                    return Err(AsmError {
                        line: ln.number,
                        message: "image extends past the end of RAM".into(),
                    });
                }
                out.push(AssembledLine { src: ln.number, addr, text: stmt.to_string() });
                addr = next;
            }
            ".org" => {
                let new = eval(rest, &symbols, ln.number)?;
                if new < addr {
                    return Err(AsmError {
                        line: ln.number,
                        message: format!(".org moved backwards from {addr:#x} to {new:#x}"),
                    });
                }
                if new > 0x0100_0000 {
                    return Err(AsmError {
                        line: ln.number,
                        message: format!(".org past the end of RAM: {new:#x}"),
                    });
                }
                addr = new;
            }
            ".macro" | ".endm" => {
                return Err(AsmError {
                    line: ln.number,
                    message: "macro directives must be expanded before assembly".into(),
                })
            }
            _ => {
                let Some(size) = instr_size(directive) else {
                    return Err(AsmError {
                        line: ln.number,
                        message: format!("unknown instruction or directive `{directive}`"),
                    });
                };
                let (next, ok) = addr.overflowing_add(size);
                if ok || next > 0x0100_0000 {
                    return Err(AsmError {
                        line: ln.number,
                        message: "image extends past the end of RAM".into(),
                    });
                }
                out.push(AssembledLine { src: ln.number, addr, text: stmt.to_string() });
                addr = next;
            }
        }
    }
    Ok((out, symbols))
}

fn split_once(text: &str, c: char) -> Option<(&str, &str)> {
    let i = text.find(c)?;
    Some((&text[..i], &text[i + 1..]))
}

pub fn assemble(source: &str) -> Result<Vec<(u32, Vec<u8>)>, AsmError> {
    assemble_with_base(source, Path::new(""))
}

pub fn assemble_with_base(source: &str, base: &Path) -> Result<Vec<(u32, Vec<u8>)>, AsmError> {
    let lines = include::expand(source, base)?;
    let lines = macro_expander::expand(&lines)?;
    let (assembled, symbols) = pass1(&lines)?;
    pass2(&assembled, &symbols)
}

pub fn to_flat_image(segments: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let end = segments
        .iter()
        .map(|(a, d)| *a as usize + d.len())
        .max()
        .unwrap_or(0);
    let mut img = vec![0u8; end];
    for (a, d) in segments {
        img[*a as usize..*a as usize + d.len()].copy_from_slice(d);
    }
    img
}

fn parse_reg(s: &str) -> Option<u8> {
    match s {
        "sp" => return Some(15),
        "sr" => return Some(14),
        _ => {}
    }
    let n = s.strip_prefix('x')?.parse::<u8>().ok()?;
    (n <= 15).then_some(n)
}

fn parse_mem(
    text: &str,
    symbols: &HashMap<String, u32>,
    line: usize,
) -> Result<(u8, i32), AsmError> {
    let t = text.trim();
    if !(t.starts_with('[') && t.ends_with(']')) {
        return Err(AsmError {
            line,
            message: format!("expected [rs1 + imm] but got `{text}`"),
        });
    }
    let inner = &t[1..t.len() - 1];
    let mut split = None;
    for (i, c) in inner.char_indices() {
        if c == '+' || c == '-' {
            split = Some(i);
            break;
        }
    }
    let (reg_text, off_text) = match split {
        Some(i) => {
            let after = if inner.as_bytes()[i] == b'+' { i + 1 } else { i };
            (&inner[..i], &inner[after..])
        }
        None => (inner, ""),
    };
    let rs1 = parse_reg(reg_text.trim()).ok_or_else(|| AsmError {
        line,
        message: format!("invalid register `{}`", reg_text.trim()),
    })?;
    let off = if off_text.is_empty() {
        0
    } else {
        eval(off_text, symbols, line)? as i32
    };
    if !(-32768..=32767).contains(&off) {
        return Err(AsmError {
            line,
            message: format!("memory offset {off} out of range for 16-bit field"),
        });
    }
    Ok((rs1, off))
}

fn append(segments: &mut Vec<(u32, Vec<u8>)>, addr: u32, bytes: &[u8]) {
    if let Some((a, v)) = segments.last_mut()
        && *a as u64 + v.len() as u64 == addr as u64
    {
        v.extend_from_slice(bytes);
        return;
    }
    segments.push((addr, bytes.to_vec()));
}

fn arg<'a>(args: &'a [&str], i: usize, line: usize) -> Result<&'a str, AsmError> {
    args.get(i).copied().ok_or_else(|| AsmError {
        line,
        message: format!("expected {} operands, got {}", i + 1, args.len()),
    })
}

fn check_count(args: &[&str], n: usize, line: usize) -> Result<(), AsmError> {
    if args.len() != n {
        return Err(AsmError {
            line,
            message: format!("expected {n} operands, got {}", args.len()),
        });
    }
    Ok(())
}

fn encode_instruction(
    mnemonic: &str,
    operands: &str,
    addr: u32,
    symbols: &HashMap<String, u32>,
    line: usize,
) -> Result<Vec<u8>, AsmError> {
    let args: Vec<&str> = split_csv(operands);
    let reg = |s: &str| -> Result<u8, AsmError> {
        parse_reg(s).ok_or_else(|| AsmError {
            line,
            message: format!("invalid register `{s}`"),
        })
    };
    let imm = |s: &str| -> Result<i32, AsmError> {
        let v = eval(s, symbols, line)? as i32;
        if !(-32768..=32767).contains(&v) {
            return Err(AsmError {
                line,
                message: format!("immediate {v} out of range for 16-bit field"),
            });
        }
        Ok(v)
    };
    let target = |s: &str| -> Result<i32, AsmError> {
        let t = eval(s, symbols, line)? as i32;
        let off = t as i64 - addr as i64;
        if !(-32768..=32767).contains(&off) {
            return Err(AsmError {
                line,
                message: format!("branch/call target {t:#x} out of range for 16-bit field from 0x{addr:x}"),
            });
        }
        Ok(off as i32)
    };
    let mem = |s: &str| -> Result<(u8, i32), AsmError> { parse_mem(s, symbols, line) };
    let reg3 = |i: usize| -> Result<(u8, u8, u8), AsmError> {
        check_count(&args, 3, line)?;
        Ok((reg(arg(&args, i, line)?)?, reg(arg(&args, i + 1, line)?)?, reg(arg(&args, i + 2, line)?)?))
    };

    let encoded = match mnemonic {
        "halt" => {
            check_count(&args, 0, line)?;
            Instruction::Halt.encode()
        }
        "reti" => {
            check_count(&args, 0, line)?;
            Instruction::Reti.encode()
        }
        "ei" => {
            check_count(&args, 0, line)?;
            Instruction::Ei.encode()
        }
        "di" => {
            check_count(&args, 0, line)?;
            Instruction::Di.encode()
        }
        "ret" => {
            check_count(&args, 1, line)?;
            Instruction::Ret { rs1: reg(args[0])? }.encode()
        }
        "add" => {
            let (rd, rs1, rs2) = reg3(0)?;
            Instruction::Add { rd, rs1, rs2 }.encode()
        }
        "sub" => {
            let (rd, rs1, rs2) = reg3(0)?;
            Instruction::Sub { rd, rs1, rs2 }.encode()
        }
        "mul" => {
            let (rd, rs1, rs2) = reg3(0)?;
            Instruction::Mul { rd, rs1, rs2 }.encode()
        }
        "div" => {
            let (rd, rs1, rs2) = reg3(0)?;
            Instruction::Div { rd, rs1, rs2 }.encode()
        }
        "and" => {
            let (rd, rs1, rs2) = reg3(0)?;
            Instruction::And { rd, rs1, rs2 }.encode()
        }
        "or" => {
            let (rd, rs1, rs2) = reg3(0)?;
            Instruction::Or { rd, rs1, rs2 }.encode()
        }
        "xor" => {
            let (rd, rs1, rs2) = reg3(0)?;
            Instruction::Xor { rd, rs1, rs2 }.encode()
        }
        "rem" => {
            let (rd, rs1, rs2) = reg3(0)?;
            Instruction::Rem { rd, rs1, rs2 }.encode()
        }
        "adc" => {
            let (rd, rs1, rs2) = reg3(0)?;
            Instruction::Adc { rd, rs1, rs2 }.encode()
        }
        "sbc" => {
            let (rd, rs1, rs2) = reg3(0)?;
            Instruction::Sbc { rd, rs1, rs2 }.encode()
        }
        "sll" => {
            check_count(&args, 3, line)?;
            Instruction::Sll { rd: reg(args[0])?, rs1: reg(args[1])?, imm: imm(args[2])? }.encode()
        }
        "srl" => {
            check_count(&args, 3, line)?;
            Instruction::Srl { rd: reg(args[0])?, rs1: reg(args[1])?, imm: imm(args[2])? }.encode()
        }
        "sra" => {
            check_count(&args, 3, line)?;
            Instruction::Sra { rd: reg(args[0])?, rs1: reg(args[1])?, imm: imm(args[2])? }.encode()
        }
        "li" => {
            check_count(&args, 2, line)?;
            let v = eval(args[1], symbols, line)?;
            Instruction::Li { rd: reg(args[0])?, imm: (v & 0xFFFF) as i32 }.encode()
        }
        "lui" => {
            check_count(&args, 2, line)?;
            let v = eval(args[1], symbols, line)?;
            Instruction::Lui { rd: reg(args[0])?, imm: (v & 0xFFFF) as i32 }.encode()
        }
        "lb" => {
            check_count(&args, 2, line)?;
            let (r1, o) = mem(args[1])?;
            Instruction::Lb { rd: reg(args[0])?, rs1: r1, imm: o }.encode()
        }
        "lh" => {
            check_count(&args, 2, line)?;
            let (r1, o) = mem(args[1])?;
            Instruction::Lh { rd: reg(args[0])?, rs1: r1, imm: o }.encode()
        }
        "lw" => {
            check_count(&args, 2, line)?;
            let (r1, o) = mem(args[1])?;
            Instruction::Lw { rd: reg(args[0])?, rs1: r1, imm: o }.encode()
        }
        "lbu" => {
            check_count(&args, 2, line)?;
            let (r1, o) = mem(args[1])?;
            Instruction::Lbu { rd: reg(args[0])?, rs1: r1, imm: o }.encode()
        }
        "lhu" => {
            check_count(&args, 2, line)?;
            let (r1, o) = mem(args[1])?;
            Instruction::Lhu { rd: reg(args[0])?, rs1: r1, imm: o }.encode()
        }
        "push" => {
            check_count(&args, 1, line)?;
            Instruction::Push { rd: reg(args[0])? }.encode()
        }
        "pop" => {
            check_count(&args, 1, line)?;
            Instruction::Pop { rd: reg(args[0])? }.encode()
        }
        "call" => {
            check_count(&args, 2, line)?;
            Instruction::Call { rd: reg(args[0])?, imm: target(args[1])? }.encode()
        }
        "int" => {
            check_count(&args, 1, line)?;
            Instruction::Int { imm: imm(args[0])? }.encode()
        }
        "sb" => {
            check_count(&args, 2, line)?;
            let (r1, o) = mem(args[0])?;
            Instruction::Sb { rs1: r1, rs2: reg(args[1])?, imm: o }.encode()
        }
        "sh" => {
            check_count(&args, 2, line)?;
            let (r1, o) = mem(args[0])?;
            Instruction::Sh { rs1: r1, rs2: reg(args[1])?, imm: o }.encode()
        }
        "sw" => {
            check_count(&args, 2, line)?;
            let (r1, o) = mem(args[0])?;
            Instruction::Sw { rs1: r1, rs2: reg(args[1])?, imm: o }.encode()
        }
        "beq" => {
            check_count(&args, 3, line)?;
            Instruction::Beq { rs1: reg(args[0])?, rs2: reg(args[1])?, imm: target(args[2])? }.encode()
        }
        "bne" => {
            check_count(&args, 3, line)?;
            Instruction::Bne { rs1: reg(args[0])?, rs2: reg(args[1])?, imm: target(args[2])? }.encode()
        }
        "bgt" => {
            check_count(&args, 3, line)?;
            Instruction::Bgt { rs1: reg(args[0])?, rs2: reg(args[1])?, imm: target(args[2])? }.encode()
        }
        "blt" => {
            check_count(&args, 3, line)?;
            Instruction::Blt { rs1: reg(args[0])?, rs2: reg(args[1])?, imm: target(args[2])? }.encode()
        }
        "jmp" => {
            check_count(&args, 1, line)?;
            Instruction::Jmp { imm: target(args[0])? }.encode()
        }
        "la" => {
            check_count(&args, 2, line)?;
            let rd = reg(args[0])?;
            let v = eval(args[1], symbols, line)?;
            let mut bytes = Vec::new();
            bytes.extend(Instruction::Lui { rd, imm: ((v >> 16) & 0xFFFF) as i32 }.encode().to_le_bytes());
            bytes.extend(Instruction::Li { rd: 13, imm: (v & 0xFFFF) as i32 }.encode().to_le_bytes());
            bytes.extend(Instruction::Or { rd, rs1: rd, rs2: 13 }.encode().to_le_bytes());
            return Ok(bytes);
        }
        _ => {
            return Err(AsmError {
                line,
                message: format!("unknown instruction `{mnemonic}`"),
            })
        }
    };
    Ok(encoded.to_le_bytes().to_vec())
}

fn emit_data(
    directive: &str,
    rest: &str,
    al: &AssembledLine,
    symbols: &HashMap<String, u32>,
    segments: &mut Vec<(u32, Vec<u8>)>,
) -> Result<(), AsmError> {
    match directive {
        ".byte" => {
            let mut bytes = Vec::new();
            for it in split_csv(rest) {
                bytes.push((eval(it, symbols, al.src)? & 0xFF) as u8);
            }
            append(segments, al.addr, &bytes);
        }
        ".word" => {
            let mut bytes = Vec::new();
            for it in split_csv(rest) {
                bytes.extend_from_slice(&eval(it, symbols, al.src)?.to_le_bytes());
            }
            append(segments, al.addr, &bytes);
        }
        ".space" => {
            let n = eval(rest, symbols, al.src)? as usize;
            let zeros = vec![0u8; n];
            append(segments, al.addr, &zeros);
        }
        ".ascii" | ".asciiz" => {
            let mut bytes = Vec::new();
            for s in parse_strings(rest, al.src)? {
                bytes.extend_from_slice(&s);
                if directive == ".asciiz" {
                    bytes.push(0);
                }
            }
            append(segments, al.addr, &bytes);
        }
        _ => {}
    }
    Ok(())
}

fn pass2(
    lines: &[AssembledLine],
    symbols: &HashMap<String, u32>,
) -> Result<Vec<(u32, Vec<u8>)>, AsmError> {
    let mut segments: Vec<(u32, Vec<u8>)> = Vec::new();
    for al in lines {
        let (directive, rest) = split_first_word(&al.text);
        match directive {
            ".byte" | ".word" | ".space" | ".ascii" | ".asciiz" => {
                emit_data(directive, rest, al, symbols, &mut segments)?
            }
            _ => {
                let bytes = encode_instruction(directive, rest, al.addr, symbols, al.src)?;
                append(&mut segments, al.addr, &bytes);
            }
        }
    }
    Ok(segments)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;

    #[test]
    fn pass1_layout_and_symbols() {
        let src = "\
main: la x1, msg
      li x2, 4
      .byte 1, 2, 3
      .word 0xDEADBEEF
      .space 2
msg:  halt
      .org 0x80
      reti
      .equ LIMIT, 10
";
        let (assembled, symbols) = pass1(&lex(src)).unwrap();
        assert_eq!(symbols["main"], 0);
        assert_eq!(symbols["msg"], 0x19);
        assert_eq!(symbols["LIMIT"], 10);
        let addrs: Vec<u32> = assembled.iter().map(|l| l.addr).collect();
        assert_eq!(addrs, vec![0x00, 0x0c, 0x10, 0x13, 0x17, 0x19, 0x80]);
        assert_eq!(assembled[5].text, "halt");
    }

    #[test]
    fn pass1_duplicate_label() {
        let src = "loop: halt\nloop: reti\n";
        let err = pass1(&lex(src)).unwrap_err();
        assert_eq!(err.line, 2);
        assert!(err.message.contains("duplicate label"));
    }

    #[test]
    fn pass1_unknown_instruction() {
        let src = "frobnicate x1\n";
        let err = pass1(&lex(src)).unwrap_err();
        assert_eq!(err.line, 1);
        assert!(err.message.contains("frobnicate"));
    }

    #[test]
    fn pass1_org_backwards() {
        let src = "halt\n.org 0\n";
        let err = pass1(&lex(src)).unwrap_err();
        assert!(err.message.contains("backwards"));
    }

    #[test]
    fn pass1_equ_forward_ref_is_error() {
        let src = ".equ X, later\nlater: halt\n";
        let err = pass1(&lex(src)).unwrap_err();
        assert!(err.message.contains("later"));
    }

    #[test]
    fn assemble_hello() {
        let src = "\
main: la x1, msg
      li x2, 'H'
      sb [x1], x2
      halt
msg:  .byte 'H', 0, 0, 0, 0
";
        let segs = assemble(src).unwrap();
        assert_eq!(segs.len(), 1);
        let words: Vec<u32> = segs[0]
            .1
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
            .collect();
        // la x1, msg (msg = 0x18): LUI x1, 0; LI x13, 0x18; OR x1, x1, x13
        assert_eq!(Instruction::decode(words[0]), Some(Instruction::Lui { rd: 1, imm: 0 }));
        assert_eq!(Instruction::decode(words[1]), Some(Instruction::Li { rd: 13, imm: 0x18 }));
        assert_eq!(Instruction::decode(words[2]), Some(Instruction::Or { rd: 1, rs1: 1, rs2: 13 }));
        assert_eq!(Instruction::decode(words[3]), Some(Instruction::Li { rd: 2, imm: 0x48 }));
        assert_eq!(Instruction::decode(words[4]), Some(Instruction::Sb { rs1: 1, rs2: 2, imm: 0 }));
        assert_eq!(Instruction::decode(words[5]), Some(Instruction::Halt));
        assert_eq!(&segs[0].1[24..29], b"H\0\0\0\0");
    }

    #[test]
    fn assemble_branch_offsets() {
        let src = "\
loop: add x1, x1, x2
      beq x1, x0, loop
      bne x1, x2, done
      jmp loop
done: halt
";
        let segs = assemble(src).unwrap();
        let words: Vec<u32> = segs[0]
            .1
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
            .collect();
        // add@0, beq@4 (loop), bne@8 (done@0x10), jmp@0xc (loop)
        assert_eq!(Instruction::decode(words[1]), Some(Instruction::Beq { rs1: 1, rs2: 0, imm: -4 }));
        assert_eq!(Instruction::decode(words[2]), Some(Instruction::Bne { rs1: 1, rs2: 2, imm: 8 }));
        assert_eq!(Instruction::decode(words[3]), Some(Instruction::Jmp { imm: -12 }));
    }

    #[test]
    fn assemble_range_checks() {
        let err = assemble("beq x1, x2, 0x20000\n").unwrap_err();
        assert_eq!(err.line, 1);
        assert!(err.message.contains("out of range"));

        let err = assemble("lw x1, [x2 + 40000]\n").unwrap_err();
        assert!(err.message.contains("out of range"));

        let err = assemble("add x1, x2\n").unwrap_err();
        assert!(err.message.contains("operands"));

        let err = assemble("sb [x99], x1\n").unwrap_err();
        assert!(err.message.contains("register"));
    }

    #[test]
    fn assemble_la_expands() {
        let src = "la x5, 0x12345678\n";
        let segs = assemble(src).unwrap();
        assert_eq!(segs[0].1.len(), 12);
        let words: Vec<u32> = segs[0]
            .1
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
            .collect();
        assert_eq!(Instruction::decode(words[0]), Some(Instruction::Lui { rd: 5, imm: 0x1234 }));
        assert_eq!(Instruction::decode(words[1]), Some(Instruction::Li { rd: 13, imm: 0x5678 }));
        assert_eq!(Instruction::decode(words[2]), Some(Instruction::Or { rd: 5, rs1: 5, rs2: 13 }));
    }

    #[test]
    fn assemble_segments_split_on_gaps() {
        let src = "halt\n.org 0x80\nreti\n";
        let segs = assemble(src).unwrap();
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0], (0x00, Instruction::Halt.encode().to_le_bytes().to_vec()));
        assert_eq!(segs[1], (0x80, Instruction::Reti.encode().to_le_bytes().to_vec()));
    }

    #[test]
    fn assemble_with_macro() {
        let src = "\
.macro store_at r, v
  li x7, \\v
  sw [\\r], x7
.endm
      la x1, 0x100
      store_at x1, 42
      halt
";
        let segs = assemble(src).unwrap();
        assert_eq!(segs[0].1.len(), 6 * 4);
        let words: Vec<u32> = segs[0]
            .1
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
            .collect();
        assert_eq!(Instruction::decode(words[3]), Some(Instruction::Li { rd: 7, imm: 42 }));
        assert_eq!(Instruction::decode(words[4]), Some(Instruction::Sw { rs1: 1, rs2: 7, imm: 0 }));
    }

    #[test]
    fn assemble_li_masks() {
        let segs = assemble("li x1, 0x1FFFF\n").unwrap();
        let word = u32::from_le_bytes(segs[0].1[0..4].try_into().unwrap());
        assert_eq!(word, (0x09 << 27) | (1 << 20) | 0xFFFF);
    }

    #[test]
    fn flat_image_zero_fills() {
        let segs = vec![(0u32, vec![1, 2, 3, 4]), (0x10, vec![9])];
        let img = to_flat_image(&segs);
        assert_eq!(img.len(), 0x11);
        assert_eq!(&img[0..4], &[1, 2, 3, 4]);
        assert_eq!(&img[4..0x10], &[0; 12]);
        assert_eq!(img[0x10], 9);
    }

    #[test]
    fn parse_strings_decodes_escapes_and_commas() {
        let s = parse_strings(r#""a\tb\x41\n""#, 1).unwrap();
        assert_eq!(s, vec![b"a\tbA\n".to_vec()]);
        let s = parse_strings(r#""x,y", "z""#, 1).unwrap();
        assert_eq!(s, vec![b"x,y".to_vec(), b"z".to_vec()]);
    }

    #[test]
    fn parse_strings_errors() {
        assert!(parse_strings(r#""abc"#, 1).unwrap_err().message.contains("unterminated"));
        assert!(parse_strings("", 1).unwrap_err().message.contains("quoted string"));
        assert!(parse_strings(r#""a\q""#, 1).unwrap_err().message.contains("unknown escape"));
        assert!(parse_strings(r#""a\x""#, 1).unwrap_err().message.contains("hex"));
    }

    #[test]
    fn assemble_ascii_and_asciiz() {
        let src = "\
msg:  .ascii \"Hi\", \" there\"
z:    .asciiz \"Yo\", \"!\"
end:  halt
";
        let segs = assemble(src).unwrap();
        assert_eq!(segs.len(), 1);
        assert_eq!(&segs[0].1[0..8], b"Hi there");
        assert_eq!(&segs[0].1[8..13], b"Yo\0!\0");
    }

    #[test]
    fn pass1_ascii_layout() {
        let src = ".asciiz \"ab\", \"c\"\nhalt\n";
        let (assembled, _) = pass1(&lex(src)).unwrap();
        assert_eq!(assembled[0].addr, 0);
        assert_eq!(assembled[1].addr, 5);
    }
}
