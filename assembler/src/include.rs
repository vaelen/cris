// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

use std::path::{Path, PathBuf};

use crate::lexer::{lex, Line};
use crate::{parse_strings, split_first_word, AsmError};

pub(crate) fn expand(source: &str, base: &Path) -> Result<Vec<Line>, AsmError> {
    let mut next = 1;
    let mut stack: Vec<PathBuf> = Vec::new();
    let mut out = Vec::new();
    expand_into(&lex(source), base, &mut stack, &mut next, &mut out)?;
    Ok(out)
}

fn expand_into(
    lines: &[Line],
    base: &Path,
    stack: &mut Vec<PathBuf>,
    next: &mut usize,
    out: &mut Vec<Line>,
) -> Result<(), AsmError> {
    for ln in lines {
        let (directive, rest) = split_first_word(&ln.text);
        if directive != ".include" {
            let number = *next;
            *next += 1;
            out.push(Line { number, text: ln.text.clone() });
            continue;
        }
        let number = *next;
        let paths = parse_strings(rest, number)?;
        if paths.len() != 1 {
            return Err(AsmError {
                line: number,
                message: ".include expects exactly one file".into(),
            });
        }
        let rel = String::from_utf8(paths[0].clone()).map_err(|_| AsmError {
            line: number,
            message: "include path is not valid UTF-8".into(),
        })?;
        let full = base.join(&rel).canonicalize().map_err(|e| AsmError {
            line: number,
            message: format!("cannot include {rel}: {e}"),
        })?;
        if stack.contains(&full) {
            return Err(AsmError {
                line: number,
                message: format!("circular include of {}", full.display()),
            });
        }
        let text = std::fs::read_to_string(&full).map_err(|e| AsmError {
            line: number,
            message: format!("cannot read {}: {e}", full.display()),
        })?;
        stack.push(full.clone());
        let parent = full.parent().unwrap_or_else(|| Path::new(""));
        expand_into(&lex(&text), parent, stack, next, out)?;
        stack.pop();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cris_as_{}_{}", std::process::id(), name));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(dir: &Path, name: &str, text: &str) {
        std::fs::write(dir.join(name), text).unwrap();
    }

    #[test]
    fn simple_include_splices_lines() {
        let dir = tmpdir("simple");
        write(&dir, "lib.s", "li x1, 1\nli x2, 2\n");
        let out = expand(".include \"lib.s\"\nhalt\n", &dir).unwrap();
        let texts: Vec<&str> = out.iter().map(|l| l.text.as_str()).collect();
        let nums: Vec<usize> = out.iter().map(|l| l.number).collect();
        assert_eq!(texts, vec!["li x1, 1", "li x2, 2", "halt"]);
        assert_eq!(nums, vec![1, 2, 3]);
    }

    #[test]
    fn nested_include_resolves_relative() {
        let dir = tmpdir("nested");
        write(&dir, "a.s", ".include \"sub/b.s\"\nhalt\n");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        write(&dir, "sub/b.s", ".include \"c.s\"\nli x1, 5\n");
        write(&dir, "sub/c.s", "reti\n");
        let text = std::fs::read_to_string(dir.join("a.s")).unwrap();
        let out = expand(&text, &dir).unwrap();
        let texts: Vec<&str> = out.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(texts, vec!["reti", "li x1, 5", "halt"]);
    }

    #[test]
    fn missing_file_errors_with_path() {
        let dir = tmpdir("missing");
        let err = expand(".include \"nope.s\"\n", &dir).unwrap_err();
        assert!(err.message.contains("nope.s"));
    }

    #[test]
    fn self_include_errors() {
        let dir = tmpdir("self");
        write(&dir, "self.s", ".include \"self.s\"\n");
        let text = std::fs::read_to_string(dir.join("self.s")).unwrap();
        let err = expand(&text, &dir).unwrap_err();
        assert!(err.message.contains("circular"));
    }

    #[test]
    fn transitive_cycle_errors() {
        let dir = tmpdir("cycle");
        write(&dir, "x.s", ".include \"y.s\"\n");
        write(&dir, "y.s", ".include \"x.s\"\n");
        let text = std::fs::read_to_string(dir.join("x.s")).unwrap();
        let err = expand(&text, &dir).unwrap_err();
        assert!(err.message.contains("circular"));
    }

    #[test]
    fn include_without_file_errors() {
        let dir = tmpdir("noarg");
        let err = expand(".include\n", &dir).unwrap_err();
        assert!(err.message.contains("quoted string"));
    }

    #[test]
    fn include_multiple_files_errors() {
        let dir = tmpdir("multi");
        let err = expand(".include \"a.s\", \"b.s\"\n", &dir).unwrap_err();
        assert!(err.message.contains("exactly one"));
    }
}
