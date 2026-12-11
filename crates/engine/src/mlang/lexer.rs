//! Tokens of the script language. Inside `[ ]` a space between two values separates them
//! (`[1 -2]` has two elements, `[1 - 2]` one) and a line break starts a new row.

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Num(f64),
    /// An imaginary literal: `2i`, `0.5j`.
    Imag(f64),
    LBrace,
    RBrace,
    /// `@` of a function handle.
    At,
    /// `.` before a field name.
    Dot,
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

const OPS: [&str; 24] =
    [".*", ".^", "./", ".\\", ".'", "==", "~=", "!=", "<=", ">=", "&&", "||", "+", "-", "*", "/", "\\", "^", "<", ">", "&", "|", "~", ":"];

const RAW_COMMANDS: [&str; 13] = ["syms", "help", "doc", "which", "lookfor", "load", "save", "print", "type", "cd", "diary", "edit", "open"];

fn ends_value(t: Option<&Tok>) -> bool {
    matches!(t, Some(Tok::Num(_) | Tok::Imag(_) | Tok::Str(_) | Tok::Ident(_) | Tok::RParen | Tok::RBracket | Tok::RBrace | Tok::Op("'" | ".'")))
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
        // Block comments: `%{` … `%}` (or `#{` … `#}`) on lines of their own.
        if (c == '%' || c == '#') && chars.get(i + 1) == Some(&'{') && {
            let rest: String = chars[i + 2..].iter().take_while(|ch| **ch != '\n').collect();
            rest.trim().is_empty()
        } {
            let mut depth = 0;
            loop {
                // At the start of a line (after spaces): `%{` opens, `%}` closes.
                let line_start = i;
                let mut j = i;
                while j < chars.len() && chars[j] != '\n' {
                    j += 1;
                }
                let text: String = chars[line_start..j].iter().collect();
                let t = text.trim();
                if t == "%{" || t == "#{" {
                    depth += 1;
                } else if t == "%}" || t == "#}" {
                    depth -= 1;
                }
                i = j;
                if i < chars.len() {
                    i += 1;
                    line += 1;
                }
                if depth == 0 || i >= chars.len() {
                    break;
                }
                // Skip leading spaces of the next line.
                while i < chars.len() && (chars[i] == ' ' || chars[i] == '\t') {
                    i += 1;
                }
            }
            continue;
        }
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
                    Some(ch) if "*/\\^<>=&|:~!.".contains(ch) => {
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
            if matches!(chars.get(i), Some('i' | 'j' | 'I' | 'J')) && !chars.get(i + 1).is_some_and(|ch| ch.is_alphanumeric() || *ch == '_') {
                i += 1;
                out.push(Token { tok: Tok::Imag(v), line });
            } else {
                out.push(Token { tok: Tok::Num(v), line });
            }
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let word = match word.as_str() {
                "endif" | "endfor" | "endwhile" | "endfunction" | "endswitch" | "end_try_catch" | "endparfor" => "end".to_string(),
                _ => word,
            };
            // Command syntax with free text: `help step`, `load datos.mat`, `print -dpng a.png`.
            let starts = matches!(out.last().map(|t| &t.tok), None | Some(Tok::Newline | Tok::Semi | Tok::Comma));
            if starts && stack.is_empty() && RAW_COMMANDS.contains(&word.as_str()) && chars.get(i) == Some(&' ') {
                let mut j = i;
                while chars.get(j) == Some(&' ') {
                    j += 1;
                }
                if chars.get(j).is_some_and(|ch| !matches!(ch, '=' | '(' | '\n' | ';' | ',')) {
                    // To the end of the line, but a comment (% or #) outside quotes ends it.
                    let mut end = j;
                    let mut quote: Option<char> = None;
                    while end < chars.len() && chars[end] != '\n' {
                        match chars[end] {
                            q @ ('\'' | '"') if quote.is_none() => quote = Some(q),
                            q if quote == Some(q) => quote = None,
                            ';' if quote.is_none() => break,
                            '%' | '#' if quote.is_none() => break,
                            _ => {}
                        }
                        end += 1;
                    }
                    let text: String = chars[j..end].iter().collect();
                    out.push(Token { tok: Tok::Ident(word), line });
                    out.push(Token { tok: Tok::LParen, line });
                    for (k, w) in text.split_whitespace().enumerate() {
                        if k > 0 {
                            out.push(Token { tok: Tok::Comma, line });
                        }
                        out.push(Token { tok: Tok::Str(w.trim_matches('\'').to_string()), line });
                    }
                    out.push(Token { tok: Tok::RParen, line });
                    i = end;
                    continue;
                }
            }
            out.push(Token { tok: Tok::Ident(word), line });
            continue;
        }
        let after_keyword = matches!(out.last().map(|t| &t.tok), Some(Tok::Ident(w)) if matches!(w.as_str(), "case" | "switch" | "if" | "elseif" | "while" | "return" | "disp" | "error" | "warning"))
            && i > 0
            && chars[i - 1] == ' ';
        if c == '"'
            || (c == '\'' && (!ends_value(out.last().map(|t| &t.tok)) || after_keyword))
            || (c == '\'' && in_matrix(&stack) && i > 0 && chars[i - 1] == ' ')
        {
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
            '{' => {
                stack.push(true);
                out.push(Token { tok: Tok::LBrace, line });
                i += 1;
                continue;
            }
            '}' => {
                stack.pop();
                while matches!(out.last().map(|t| &t.tok), Some(Tok::Comma)) {
                    out.pop();
                }
                out.push(Token { tok: Tok::RBrace, line });
                i += 1;
                continue;
            }
            '@' => {
                out.push(Token { tok: Tok::At, line });
                i += 1;
                continue;
            }
            '.' if chars.get(i + 1).is_some_and(|ch| ch.is_alphabetic() || *ch == '(') && ends_value(out.last().map(|t| &t.tok)) => {
                out.push(Token { tok: Tok::Dot, line });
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
