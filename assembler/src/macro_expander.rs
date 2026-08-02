// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

use std::collections::HashMap;

use crate::lexer::Line;
use crate::{split_csv, split_first_word, AsmError};

#[derive(Clone)]
struct Macro {
    params: Vec<String>,
    body: Vec<Line>,
}

pub(crate) fn expand(lines: &[Line]) -> Result<Vec<Line>, AsmError> {
    let mut macros: HashMap<String, Macro> = HashMap::new();
    let mut out: Vec<Line> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let ln = &lines[i];
        let (directive, rest) = split_first_word(&ln.text);
        if directive == ".macro" {
            let (name, param_text) = split_first_word(rest);
            let params: Vec<String> = split_csv(param_text).iter().map(|s| s.to_string()).collect();
            if name.is_empty() {
                return Err(AsmError { line: ln.number, message: ".macro expects a name".into() });
            }
            let mut body = Vec::new();
            i += 1;
            let mut found_endm = false;
            while i < lines.len() {
                let l = &lines[i];
                let (d2, _) = split_first_word(&l.text);
                if d2 == ".endm" {
                    found_endm = true;
                    break;
                }
                body.push(l.clone());
                i += 1;
            }
            if !found_endm {
                return Err(AsmError {
                    line: ln.number,
                    message: format!(".macro `{name}` has no .endm"),
                });
            }
            if macros.insert(name.to_string(), Macro { params, body }).is_some() {
                return Err(AsmError {
                    line: ln.number,
                    message: format!("duplicate macro `{name}`"),
                });
            }
        } else if directive == ".endm" {
            return Err(AsmError {
                line: ln.number,
                message: ".endm without .macro".into(),
            });
        } else if let Some(m) = macros.get(directive) {
            let args: Vec<&str> = split_csv(rest);
            if args.len() != m.params.len() {
                return Err(AsmError {
                    line: ln.number,
                    message: format!(
                        "macro `{directive}` expects {} arguments, got {}",
                        m.params.len(),
                        args.len()
                    ),
                });
            }
            for bl in &m.body {
                let mut text = bl.text.clone();
                let mut params: Vec<(usize, &String)> = m.params.iter().enumerate().collect();
                params.sort_by_key(|(_, p)| std::cmp::Reverse(p.len()));
                for (idx, param) in params {
                    let token = format!("\\{param}");
                    text = text.replace(&token, args[idx]);
                }
                out.push(Line { number: bl.number, text });
            }
        } else {
            out.push(ln.clone());
        }
        i += 1;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;

    #[test]
    fn expands_single_level() {
        let src = "\
.macro store_at r, v
  li x7, \\v
  sw [\\r], x7
.endm
      la x1, 0x100
      store_at x1, 42
      halt
";
        let out = expand(&lex(src)).unwrap();
        let texts: Vec<&str> = out.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(
            texts,
            vec!["la x1, 0x100", "li x7, 42", "sw [x1], x7", "halt"]
        );
    }

    #[test]
    fn macro_repeated_invocation() {
        let src = "\
.macro set r, v
  li \\r, \\v
.endm
      set x1, 1
      set x2, 2
      halt
";
        let out = expand(&lex(src)).unwrap();
        let texts: Vec<&str> = out.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(texts, vec!["li x1, 1", "li x2, 2", "halt"]);
    }

    #[test]
    fn prefix_params_substitute_correctly() {
        let src = "\
.macro m a, a1
  li x1, \\a1
  li x2, \\a
.endm
      m 5, 7
      halt
";
        let out = expand(&lex(src)).unwrap();
        let texts: Vec<&str> = out.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(texts, vec!["li x1, 7", "li x2, 5", "halt"]);
    }

    #[test]
    fn endm_without_macro_errors() {
        let err = expand(&lex(".endm\n")).unwrap_err();
        assert!(err.message.contains(".endm"));
    }

    #[test]
    fn missing_endm_errors() {
        let err = expand(&lex(".macro foo\nhalt\n")).unwrap_err();
        assert!(err.message.contains(".endm"));
    }

    #[test]
    fn wrong_arg_count_errors() {
        let src = ".macro two a, b\nadd \\a, \\b, \\a\n.endm\ntwo x1\n";
        let err = expand(&lex(src)).unwrap_err();
        assert!(err.message.contains("2 arguments"));
    }

    #[test]
    fn duplicate_macro_errors() {
        let src = ".macro m\nhalt\n.endm\n.macro m\nreti\n.endm\n";
        let err = expand(&lex(src)).unwrap_err();
        assert!(err.message.contains("duplicate macro"));
    }
}
