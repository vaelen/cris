// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

use std::path::{Path, PathBuf};

use crate::lexer::{lex, Line};
use crate::{parse_strings, split_first_word, AsmError};

pub(crate) fn expand(source: &str, base: &Path) -> Result<Vec<Line>, AsmError> {
    let mut stack: Vec<PathBuf> = Vec::new();
    let mut out = Vec::new();
    let mut included = false;
    expand_into(&lex(source), base, &mut stack, &mut out, &mut included)?;
    if included {
        for (i, l) in out.iter_mut().enumerate() {
            l.number = i + 1;
        }
    }
    Ok(out)
}

fn expand_into(
    lines: &[Line],
    base: &Path,
    stack: &mut Vec<PathBuf>,
    out: &mut Vec<Line>,
    included: &mut bool,
) -> Result<(), AsmError> {
    for ln in lines {
        let (directive, rest) = split_first_word(&ln.text);
        if directive != ".include" {
            out.push(ln.clone());
            continue;
        }
        *included = true;
        let paths = parse_strings(rest, ln.number)?;
        if paths.len() != 1 {
            return Err(AsmError {
                line: ln.number,
                message: ".include expects exactly one file".into(),
            });
        }
        let rel = String::from_utf8(paths[0].clone()).map_err(|_| AsmError {
            line: ln.number,
            message: "include path is not valid UTF-8".into(),
        })?;
        let full = base.join(&rel).canonicalize().map_err(|e| AsmError {
            line: ln.number,
            message: format!("cannot include {rel}: {e}"),
        })?;
        if stack.contains(&full) {
            return Err(AsmError {
                line: ln.number,
                message: format!("circular include of {}", full.display()),
            });
        }
        let text = std::fs::read_to_string(&full).map_err(|e| AsmError {
            line: ln.number,
            message: format!("cannot read {}: {e}", full.display()),
        })?;
        stack.push(full.clone());
        let parent = full.parent().unwrap_or_else(|| Path::new(""));
        let r = expand_into(&lex(&text), parent, stack, out, included);
        stack.pop();
        r?;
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
    fn no_include_preserves_physical_line_numbers() {
        let src = "# comment\n\nbad\n";
        let out = expand(src, Path::new(".")).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].number, 3);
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
        assert_eq!(err.line, 1);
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
        assert_eq!(err.line, 1);
        assert!(err.message.contains("exactly one"));
    }
}
