// Copyright 2026 Andrew C. Young <andrew@vaelen.org>
// SPDX-License-Identifier: MIT

#[derive(Clone, Debug)]
pub struct Line {
    pub number: usize,
    pub text: String,
}

pub fn lex(source: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    for (i, raw) in source.lines().enumerate() {
        let mut text = String::new();
        let mut quote = None;
        let mut chars = raw.chars();
        while let Some(c) = chars.next() {
            match quote {
                Some(q) => {
                    text.push(c);
                    if c == q {
                        quote = None;
                    } else if c == '\\' {
                        if let Some(e) = chars.next() {
                            text.push(e);
                        }
                    }
                }
                None => {
                    if c == '#' {
                        break;
                    }
                    text.push(c);
                    if c == '\'' || c == '"' {
                        quote = Some(c);
                    }
                }
            }
        }
        let text = text.trim().to_string();
        if !text.is_empty() {
            lines.push(Line { number: i + 1, text });
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexer_strips_comments_and_blanks() {
        let lines = lex("add x1, x2, x3  # comment\n\n# full comment\nhalt\n");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].number, 1);
        assert_eq!(lines[0].text, "add x1, x2, x3");
        assert_eq!(lines[1].number, 4);
        assert_eq!(lines[1].text, "halt");
    }

    #[test]
    fn lexer_keeps_hash_inside_strings() {
        let lines = lex(".ascii \"a#b\", '#', x  # comment\n");
        assert_eq!(lines[0].text, ".ascii \"a#b\", '#', x");
    }

    #[test]
    fn lexer_escaped_quote_keeps_hash() {
        let lines = lex(".ascii \"a\\\"#b\"\n");
        assert_eq!(lines[0].text, ".ascii \"a\\\"#b\"");
    }
}
