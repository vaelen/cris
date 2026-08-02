// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

use std::collections::HashMap;

use crate::AsmError;

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(u32),
    Sym(String),
    Op(char),
    Shift(bool), // true = <<, false = >>
}

fn tokenize(text: &str, line: usize) -> Result<Vec<Tok>, AsmError> {
    let chars: Vec<char> = text.chars().collect();
    let mut toks = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_whitespace() {
            i += 1;
        } else if "()+-*/&|".contains(c) {
            toks.push(Tok::Op(c));
            i += 1;
        } else if c == '<' && chars.get(i + 1) == Some(&'<') {
            toks.push(Tok::Shift(true));
            i += 2;
        } else if c == '>' && chars.get(i + 1) == Some(&'>') {
            toks.push(Tok::Shift(false));
            i += 2;
        } else if c == '\'' {
            let v = *chars.get(i + 1).ok_or_else(|| AsmError {
                line,
                message: "unterminated character literal".into(),
            })?;
            if chars.get(i + 2) != Some(&'\'') {
                return Err(AsmError {
                    line,
                    message: "character literal must be a single character".into(),
                });
            }
            toks.push(Tok::Num(v as u32));
            i += 3;
        } else if c.is_ascii_alphanumeric() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            let tok = if s.starts_with("0x") || s.starts_with("0X") {
                Tok::Num(u32::from_str_radix(&s[2..], 16).map_err(|_| AsmError {
                    line,
                    message: format!("invalid hex literal `{s}`"),
                })?)
            } else if s.starts_with("0b") || s.starts_with("0B") {
                Tok::Num(u32::from_str_radix(&s[2..], 2).map_err(|_| AsmError {
                    line,
                    message: format!("invalid binary literal `{s}`"),
                })?)
            } else if s.chars().all(|c| c.is_ascii_digit()) {
                Tok::Num(s.parse().map_err(|_| AsmError {
                    line,
                    message: format!("invalid number `{s}`"),
                })?)
            } else {
                Tok::Sym(s)
            };
            toks.push(tok);
        } else {
            return Err(AsmError {
                line,
                message: format!("unexpected character `{c}`"),
            });
        }
    }
    Ok(toks)
}

fn peek(t: &[Tok], i: usize) -> Option<&Tok> {
    t.get(i)
}

fn expect_op(t: &[Tok], i: &mut usize, c: char, line: usize) -> Result<(), AsmError> {
    match t.get(*i) {
        Some(Tok::Op(x)) if *x == c => {
            *i += 1;
            Ok(())
        }
        _ => Err(AsmError {
            line,
            message: format!("expected `{c}`"),
        }),
    }
}

fn or(t: &[Tok], i: &mut usize, s: &HashMap<String, u32>, line: usize) -> Result<u32, AsmError> {
    let mut v = and(t, i, s, line)?;
    while let Some(Tok::Op('|')) = peek(t, *i) {
        *i += 1;
        v |= and(t, i, s, line)?;
    }
    Ok(v)
}

fn and(t: &[Tok], i: &mut usize, s: &HashMap<String, u32>, line: usize) -> Result<u32, AsmError> {
    let mut v = shift(t, i, s, line)?;
    while let Some(Tok::Op('&')) = peek(t, *i) {
        *i += 1;
        v &= shift(t, i, s, line)?;
    }
    Ok(v)
}

fn shift(t: &[Tok], i: &mut usize, s: &HashMap<String, u32>, line: usize) -> Result<u32, AsmError> {
    let mut v = sum(t, i, s, line)?;
    while let Some(Tok::Shift(left)) = peek(t, *i) {
        let l = *left;
        *i += 1;
        let r = sum(t, i, s, line)?;
        v = if l { v << (r & 31) } else { v >> (r & 31) };
    }
    Ok(v)
}

fn sum(t: &[Tok], i: &mut usize, s: &HashMap<String, u32>, line: usize) -> Result<u32, AsmError> {
    let mut v = prod(t, i, s, line)?;
    loop {
        match peek(t, *i) {
            Some(Tok::Op('+')) => {
                *i += 1;
                v = v.wrapping_add(prod(t, i, s, line)?);
            }
            Some(Tok::Op('-')) => {
                *i += 1;
                v = v.wrapping_sub(prod(t, i, s, line)?);
            }
            _ => return Ok(v),
        }
    }
}

fn prod(t: &[Tok], i: &mut usize, s: &HashMap<String, u32>, line: usize) -> Result<u32, AsmError> {
    let mut v = unary(t, i, s, line)?;
    loop {
        match peek(t, *i) {
            Some(Tok::Op('*')) => {
                *i += 1;
                v = v.wrapping_mul(unary(t, i, s, line)?);
            }
            Some(Tok::Op('/')) => {
                *i += 1;
                let r = unary(t, i, s, line)?;
                if r == 0 {
                    return Err(AsmError {
                        line,
                        message: "division by zero".into(),
                    });
                }
                v = v.wrapping_div(r);
            }
            _ => return Ok(v),
        }
    }
}

fn unary(t: &[Tok], i: &mut usize, s: &HashMap<String, u32>, line: usize) -> Result<u32, AsmError> {
    if let Some(Tok::Op('-')) = peek(t, *i) {
        *i += 1;
        return Ok(0u32.wrapping_sub(unary(t, i, s, line)?));
    }
    primary(t, i, s, line)
}

fn primary(t: &[Tok], i: &mut usize, s: &HashMap<String, u32>, line: usize) -> Result<u32, AsmError> {
    match t.get(*i) {
        Some(Tok::Num(n)) => {
            let n = *n;
            *i += 1;
            Ok(n)
        }
        Some(Tok::Sym(name)) => {
            let name = name.clone();
            *i += 1;
            s.get(&name).copied().ok_or_else(|| AsmError {
                line,
                message: format!("unknown symbol `{name}`"),
            })
        }
        Some(Tok::Op('(')) => {
            *i += 1;
            let v = or(t, i, s, line)?;
            expect_op(t, i, ')', line)?;
            Ok(v)
        }
        _ => Err(AsmError {
            line,
            message: "expected an operand".into(),
        }),
    }
}

pub fn eval(text: &str, symbols: &HashMap<String, u32>, line: usize) -> Result<u32, AsmError> {
    let toks = tokenize(text, line)?;
    let mut i = 0;
    let v = or(&toks, &mut i, symbols, line)?;
    if i != toks.len() {
        return Err(AsmError {
            line,
            message: "trailing tokens in expression".into(),
        });
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eval_basic() {
        let s = HashMap::new();
        assert_eq!(eval("1+2*3", &s, 1).unwrap(), 7);
        assert_eq!(eval("(1+2)*3", &s, 1).unwrap(), 9);
        assert_eq!(eval("-4", &s, 1).unwrap(), 0xFFFF_FFFC);
        assert_eq!(eval("0x10 | 0x0F", &s, 1).unwrap(), 0x1F);
        assert_eq!(eval("1 << 4", &s, 1).unwrap(), 16);
        assert_eq!(eval("64 >> 3", &s, 1).unwrap(), 8);
        assert_eq!(eval("'H'", &s, 1).unwrap(), 0x48);
        assert_eq!(eval("10 & 6", &s, 1).unwrap(), 2);
        assert_eq!(eval("10 / 3", &s, 1).unwrap(), 3);
        assert_eq!(eval("1 + ' ' + 1", &s, 1).unwrap(), 34);
    }

    #[test]
    fn eval_symbols() {
        let mut s = HashMap::new();
        s.insert("MSG".to_string(), 0x80);
        s.insert("N".to_string(), 4);
        assert_eq!(eval("MSG + N", &s, 1).unwrap(), 0x84);
        assert_eq!(eval("-MSG", &s, 1).unwrap(), 0xFFFF_FF80);
    }

    #[test]
    fn eval_errors() {
        let s = HashMap::new();
        let err = eval("UNKNOWN", &s, 7).unwrap_err();
        assert_eq!(err.line, 7);
        assert!(err.message.contains("UNKNOWN"));
        assert!(eval("1/0", &s, 1).is_err());
        assert!(eval("1 2", &s, 1).is_err());
        assert!(eval("(1", &s, 1).is_err());
    }
}
