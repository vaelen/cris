// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

pub mod expr;
pub mod lexer;

use std::collections::HashMap;

use crate::expr::eval;
use crate::lexer::Line;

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

#[allow(dead_code)]
pub(crate) fn split_first_word(text: &str) -> (&str, &str) {
    match text.find(char::is_whitespace) {
        Some(i) => (&text[..i], text[i..].trim()),
        None => (text, ""),
    }
}

#[allow(dead_code)]
pub(crate) fn split_csv(text: &str) -> Vec<&str> {
    text.split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect()
}

#[allow(dead_code)]
fn split_label(text: &str) -> (Option<String>, &str) {
    if let Some(idx) = text.find(':') {
        let prefix = &text[..idx];
        if !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return (Some(prefix.to_string()), text[idx + 1..].trim());
        }
    }
    (None, text)
}

#[allow(dead_code)]
fn is_instruction(m: &str) -> bool {
    matches!(
        m,
        "halt" | "reti" | "ei" | "di" | "add" | "sub" | "mul" | "div" | "and" | "or" | "xor"
            | "rem" | "adc" | "sbc" | "ret" | "sll" | "srl" | "sra" | "li" | "lui" | "lb" | "lh"
            | "lw" | "lbu" | "lhu" | "push" | "pop" | "call" | "int" | "sb" | "sh" | "sw" | "beq"
            | "bne" | "bgt" | "blt" | "jmp"
    )
}

#[allow(dead_code)]
fn instr_size(mnemonic: &str) -> Option<u32> {
    if mnemonic == "la" {
        Some(12)
    } else if is_instruction(mnemonic) {
        Some(4)
    } else {
        None
    }
}

#[allow(dead_code)]
#[derive(Debug)]
pub(crate) struct AssembledLine {
    #[allow(dead_code)]
    pub src: usize,
    pub addr: u32,
    pub text: String,
}

#[allow(dead_code)]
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

#[allow(dead_code)]
fn split_once(text: &str, c: char) -> Option<(&str, &str)> {
    let i = text.find(c)?;
    Some((&text[..i], &text[i + 1..]))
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
}
