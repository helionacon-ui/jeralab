//! Tokens of the script language. Inside `[ ]` a space between two values separates them
//! (`[1 -2]` has two elements, `[1 - 2]` one) and a line break starts a new row.

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Num(f64),
    Str(String),
    Ident(String),
    Op(&'static str),
    LParen,
    RParen,
    LBracket,
    RBracket,
    Comma,
    Semi,
    Newline,
    Assign,
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub line: usize,
}

const OPS: [&str; 22] = [".*", ".^", "./", ".'", "==", "~=", "!=", "<=", ">=", "&&", "||", "+", "-", "*", "/", "^", "<", ">", "&", "|", "~", ":"];

fn ends_value(t: Option<&Tok>) -> bool {
    matches!(t, Some(Tok::Num(_) | Tok::Str(_) | Tok::Ident(_) | Tok::RParen | Tok::RBracket | Tok::Op("'" | ".'")))
}

pub fn lex(src: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = src.chars().collect();
    let mut out: Vec<Token> = Vec::new();
    // Open brackets: true for `[` (whitespace and newlines matter), false for `(`.
    let mut stack: Vec<bool> = Vec::new();
    let mut i = 0;
    let mut line = 1;
    let in_matrix = |stack: &Vec<bool>| stack.last().copied().unwrap_or(false);
    while i < chars.len() {
        let c = chars[i];
        // Comments: `%` or `#` to the end of the line.
        if c == '%' || c == '#' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '.' && chars.get(i + 1) == Some(&'.') && chars.get(i + 2) == Some(&'.') {
            // Continuation: skip to the next line.
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            i += 1;
            line += 1;
            continue;
        }
        if c == ' ' || c == '\t' || c == '\r' {
            let start = i;
            while i < chars.len() && matches!(chars[i], ' ' | '\t' | '\r') {
                i += 1;
            }
            if in_matrix(&stack) && ends_value(out.last().map(|t| &t.tok)) {
                // A space separates values unless an operator follows it as a binary one.
                let next = chars.get(i).copied();
                let next2 = chars.get(i + 1).copied();
                let separates = match next {
                    None | Some(']' | ',' | ';' | '\n' | '%' | '#') => false,
                    Some('+' | '-') => !matches!(next2, Some(' ' | '\t')),
                    Some('\'') => true,
                    Some(ch) if "*/^<>=&|:~!.".contains(ch) => {
                        // `~` before a value is a "not"; `.5` is a number.
                        (ch == '~' && next2 != Some('=')) || (ch == '.' && next2.is_some_and(|d| d.is_ascii_digit()))
                    }
                    Some(_) => true,
                };
                if separates && start < i {
                    out.push(Token { tok: Tok::Comma, line });
                }
            }
            continue;
        }
        if c == '\n' {
            line += 1;
            i += 1;
            if in_matrix(&stack) {
                if !matches!(out.last().map(|t| &t.tok), Some(Tok::Semi | Tok::LBracket | Tok::Comma)) {
                    out.push(Token { tok: Tok::Semi, line });
                }
            } else if stack.is_empty() {
                out.push(Token { tok: Tok::Newline, line });
            }
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                // `1.*2` and `1./2`: the dot belongs to the operator.
                if chars[i] == '.' && matches!(chars.get(i + 1), Some('*' | '/' | '^' | '\'')) {
                    break;
                }
                i += 1;
            }
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                let save = i;
                i += 1;
                if i < chars.len() && (chars[i] == '+' || chars[i] == '-') {
                    i += 1;
                }
                if i < chars.len() && chars[i].is_ascii_digit() {
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                } else {
                    i = save;
                }
            }
            let text: String = chars[start..i].iter().collect();
            let v: f64 = text.parse().map_err(|_| format!("line {line}: bad number '{text}'"))?;
            out.push(Token { tok: Tok::Num(v), line });
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            out.push(Token { tok: Tok::Ident(chars[start..i].iter().collect()), line });
            continue;
        }
        if c == '"' || (c == '\'' && !ends_value(out.last().map(|t| &t.tok))) || (c == '\'' && in_matrix(&stack) && i > 0 && chars[i - 1] == ' ') {
            let quote = c;
            i += 1;
            let mut s = String::new();
            loop {
                match chars.get(i) {
                    None | Some('\n') => return Err(format!("line {line}: unterminated string")),
                    Some(&ch) if ch == quote => {
                        if chars.get(i + 1) == Some(&quote) {
                            s.push(quote);
                            i += 2;
                        } else {
                            i += 1;
                            break;
                        }
                    }
                    Some(&ch) => {
                        s.push(ch);
                        i += 1;
                    }
                }
            }
            out.push(Token { tok: Tok::Str(s), line });
            continue;
        }
        if c == '\'' {
            out.push(Token { tok: Tok::Op("'"), line });
            i += 1;
            continue;
        }
        match c {
            '(' => {
                stack.push(false);
                out.push(Token { tok: Tok::LParen, line });
                i += 1;
                continue;
            }
            ')' => {
                stack.pop();
                out.push(Token { tok: Tok::RParen, line });
                i += 1;
                continue;
            }
            '[' => {
                stack.push(true);
                out.push(Token { tok: Tok::LBracket, line });
                i += 1;
                continue;
            }
            ']' => {
                stack.pop();
                while matches!(out.last().map(|t| &t.tok), Some(Tok::Comma)) {
                    out.pop();
                }
                out.push(Token { tok: Tok::RBracket, line });
                i += 1;
                continue;
            }
            ',' => {
                out.push(Token { tok: Tok::Comma, line });
                i += 1;
                continue;
            }
            ';' => {
                out.push(Token { tok: Tok::Semi, line });
                i += 1;
                continue;
            }
            '=' if chars.get(i + 1) != Some(&'=') => {
                out.push(Token { tok: Tok::Assign, line });
                i += 1;
                continue;
            }
            _ => {}
        }
        let rest: String = chars[i..chars.len().min(i + 2)].iter().collect();
        if let Some(op) = OPS.iter().find(|op| rest.starts_with(**op)) {
            i += op.len();
            let op: &'static str = if *op == "!=" { "~=" } else { op };
            out.push(Token { tok: Tok::Op(op), line });
            continue;
        }
        if c == '!' {
            out.push(Token { tok: Tok::Op("~"), line });
            i += 1;
            continue;
        }
        return Err(format!("line {line}: unexpected character '{c}'"));
    }
    out.push(Token { tok: Tok::Eof, line });
    Ok(out)
}
