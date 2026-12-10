//! Statements and expressions, by precedence climbing (lowest first):
//! `||`, `&&`, `|`, `&`, comparisons, `:`, `+ -`, `* / .* ./`, unary `- + ~`, `^ .^`, postfix `'`.

use super::lexer::{Tok, Token};

#[derive(Clone, Debug)]
pub enum Expr {
    Num(f64),
    Str(String),
    Ident(String),
    /// A bare `:` inside an index (`A(:, 1)`).
    All,
    /// `end` inside an index.
    End,
    Unary(&'static str, Box<Expr>),
    Binary(&'static str, Box<Expr>, Box<Expr>),
    Transpose(Box<Expr>),
    Range(Box<Expr>, Option<Box<Expr>>, Box<Expr>),
    /// `name(args)`: indexing a variable or calling a function, decided when it runs.
    Call(String, Vec<Expr>),
    Matrix(Vec<Vec<Expr>>),
}

#[derive(Clone, Debug)]
pub struct LValue {
    pub name: String,
    pub index: Option<Vec<Expr>>,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    Expr { e: Expr, print: bool, line: usize },
    Assign { targets: Vec<LValue>, e: Expr, print: bool, line: usize },
    If { arms: Vec<(Expr, Vec<Stmt>)>, otherwise: Vec<Stmt> },
    For { var: String, e: Expr, body: Vec<Stmt> },
    While { cond: Expr, body: Vec<Stmt> },
    Break,
    Continue,
}

pub struct Parser {
    toks: Vec<Token>,
    pos: usize,
    /// Depth of indexing parentheses, where `end` and a bare `:` mean something.
    index_depth: usize,
}

type R<T> = Result<T, String>;

impl Parser {
    pub fn new(toks: Vec<Token>) -> Self {
        Self { toks, pos: 0, index_depth: 0 }
    }

    fn peek(&self) -> &Tok {
        &self.toks[self.pos.min(self.toks.len() - 1)].tok
    }
    fn peek_at(&self, k: usize) -> &Tok {
        &self.toks[(self.pos + k).min(self.toks.len() - 1)].tok
    }
    fn line(&self) -> usize {
        self.toks[self.pos.min(self.toks.len() - 1)].line
    }
    fn next(&mut self) -> Tok {
        let t = self.peek().clone();
        if self.pos < self.toks.len() - 1 {
            self.pos += 1;
        }
        t
    }
    fn err<T>(&self, msg: &str) -> R<T> {
        Err(format!("line {}: {msg}", self.line()))
    }
    fn expect(&mut self, t: Tok, what: &str) -> R<()> {
        if *self.peek() == t {
            self.next();
            Ok(())
        } else {
            self.err(&format!("expected {what}, found {}", describe(self.peek())))
        }
    }
    fn is_kw(&self, kw: &str) -> bool {
        matches!(self.peek(), Tok::Ident(s) if s == kw)
    }

    pub fn program(&mut self) -> R<Vec<Stmt>> {
        let body = self.block(&[])?;
        if *self.peek() != Tok::Eof {
            return self.err(&format!("unexpected {}", describe(self.peek())));
        }
        Ok(body)
    }

    /// Statements until one of the keywords `stops` (left unread) or the end.
    fn block(&mut self, stops: &[&str]) -> R<Vec<Stmt>> {
        let mut out = Vec::new();
        loop {
            while matches!(self.peek(), Tok::Newline | Tok::Semi | Tok::Comma) {
                self.next();
            }
            if *self.peek() == Tok::Eof {
                if stops.is_empty() {
                    return Ok(out);
                }
                return self.err("missing 'end'");
            }
            if stops.iter().any(|s| self.is_kw(s)) {
                return Ok(out);
            }
            out.push(self.statement()?);
        }
    }

    fn end_of_statement(&mut self) -> R<bool> {
        match self.peek() {
            Tok::Semi => {
                self.next();
                Ok(false)
            }
            Tok::Comma | Tok::Newline => {
                self.next();
                Ok(true)
            }
            Tok::Eof => Ok(true),
            Tok::Ident(s) if is_block_kw(s) => Ok(true),
            t => self.err(&format!("unexpected {}", describe(t))),
        }
    }

    fn statement(&mut self) -> R<Stmt> {
        let line = self.line();
        if let Tok::Ident(kw) = self.peek().clone() {
            match kw.as_str() {
                "if" => {
                    self.next();
                    let mut arms = Vec::new();
                    let cond = self.expr()?;
                    let body = self.block(&["elseif", "else", "end"])?;
                    arms.push((cond, body));
                    let mut otherwise = Vec::new();
                    loop {
                        if self.is_kw("elseif") {
                            self.next();
                            let c = self.expr()?;
                            let b = self.block(&["elseif", "else", "end"])?;
                            arms.push((c, b));
                        } else if self.is_kw("else") {
                            self.next();
                            otherwise = self.block(&["end"])?;
                        } else {
                            self.next(); // end
                            break;
                        }
                    }
                    return Ok(Stmt::If { arms, otherwise });
                }
                "for" => {
                    self.next();
                    let paren = *self.peek() == Tok::LParen;
                    if paren {
                        self.next();
                    }
                    let var = match self.next() {
                        Tok::Ident(v) => v,
                        _ => return self.err("expected a loop variable"),
                    };
                    self.expect(Tok::Assign, "'='")?;
                    let e = self.expr()?;
                    if paren {
                        self.expect(Tok::RParen, "')'")?;
                    }
                    let body = self.block(&["end"])?;
                    self.next();
                    return Ok(Stmt::For { var, e, body });
                }
                "while" => {
                    self.next();
                    let cond = self.expr()?;
                    let body = self.block(&["end"])?;
                    self.next();
                    return Ok(Stmt::While { cond, body });
                }
                "break" => {
                    self.next();
                    return Ok(Stmt::Break);
                }
                "continue" => {
                    self.next();
                    return Ok(Stmt::Continue);
                }
                "function" => return self.err("defining functions is not supported yet"),
                _ => {}
            }
        }
        // Command syntax: `hold on`, `grid off`, `clear all`, `close all`, `format long`, `clc`.
        if let Tok::Ident(name) = self.peek().clone()
            && COMMANDS.contains(&name.as_str())
            && matches!(self.peek_at(1), Tok::Ident(_) | Tok::Newline | Tok::Semi | Tok::Comma | Tok::Eof)
        {
            self.next();
            let mut args = Vec::new();
            while let Tok::Ident(word) = self.peek().clone() {
                self.next();
                args.push(Expr::Str(word));
            }
            let print = self.end_of_statement()?;
            return Ok(Stmt::Expr { e: Expr::Call(name, args), print, line });
        }
        // `[a, b] = f(...)`
        if *self.peek() == Tok::LBracket && self.is_multi_assign() {
            self.next();
            let mut targets = Vec::new();
            loop {
                match self.next() {
                    Tok::Ident(n) => targets.push(LValue { name: n, index: None }),
                    Tok::RBracket => break,
                    Tok::Comma => {}
                    _ => return self.err("expected a variable name"),
                }
            }
            self.expect(Tok::Assign, "'='")?;
            let e = self.expr()?;
            let print = self.end_of_statement()?;
            return Ok(Stmt::Assign { targets, e, print, line });
        }
        // `x = ...` or `x(i) = ...`
        if let Tok::Ident(name) = self.peek().clone() {
            let save = self.pos;
            self.next();
            let mut index = None;
            if *self.peek() == Tok::LParen {
                self.next();
                index = Some(self.args()?);
            }
            if *self.peek() == Tok::Assign {
                self.next();
                let e = self.expr()?;
                let print = self.end_of_statement()?;
                return Ok(Stmt::Assign { targets: vec![LValue { name, index }], e, print, line });
            }
            self.pos = save;
        }
        let e = self.expr()?;
        let print = self.end_of_statement()?;
        Ok(Stmt::Expr { e, print, line })
    }

    fn is_multi_assign(&self) -> bool {
        let mut k = 1;
        loop {
            match self.peek_at(k) {
                Tok::Ident(_) | Tok::Comma => k += 1,
                Tok::RBracket => return *self.peek_at(k + 1) == Tok::Assign,
                _ => return false,
            }
        }
    }

    /// Arguments after `(`, up to and including `)`.
    fn args(&mut self) -> R<Vec<Expr>> {
        self.index_depth += 1;
        let mut out = Vec::new();
        if *self.peek() == Tok::RParen {
            self.next();
            self.index_depth -= 1;
            return Ok(out);
        }
        loop {
            if *self.peek() == Tok::Op(":") && matches!(self.peek_at(1), Tok::Comma | Tok::RParen) {
                self.next();
                out.push(Expr::All);
            } else {
                out.push(self.expr()?);
            }
            match self.next() {
                Tok::Comma => {}
                Tok::RParen => break,
                t => {
                    self.index_depth -= 1;
                    return self.err(&format!("expected ',' or ')', found {}", describe(&t)));
                }
            }
        }
        self.index_depth -= 1;
        Ok(out)
    }

    pub fn expr(&mut self) -> R<Expr> {
        self.binary(0)
    }

    /// One expression and nothing after it (a block parameter).
    pub fn whole_expr(&mut self) -> R<Expr> {
        let e = self.expr()?;
        while matches!(self.peek(), Tok::Newline | Tok::Semi) {
            self.next();
        }
        if *self.peek() != Tok::Eof {
            return self.err(&format!("unexpected {} after the expression", describe(self.peek())));
        }
        Ok(e)
    }

    fn binary(&mut self, level: usize) -> R<Expr> {
        const LEVELS: [&[&str]; 6] = [&["||"], &["&&"], &["|"], &["&"], &["==", "~=", "<", "<=", ">", ">="], &[":"]];
        if level == LEVELS.len() {
            return self.additive();
        }
        let mut lhs = self.binary(level + 1)?;
        if level == 5 {
            // Ranges: a:b or a:step:b.
            if *self.peek() == Tok::Op(":") {
                self.next();
                let mid = self.binary(level + 1)?;
                if *self.peek() == Tok::Op(":") {
                    self.next();
                    let end = self.binary(level + 1)?;
                    return Ok(Expr::Range(Box::new(lhs), Some(Box::new(mid)), Box::new(end)));
                }
                return Ok(Expr::Range(Box::new(lhs), None, Box::new(mid)));
            }
            return Ok(lhs);
        }
        while let Tok::Op(op) = self.peek().clone() {
            if !LEVELS[level].contains(&op) {
                break;
            }
            self.next();
            let rhs = self.binary(level + 1)?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn additive(&mut self) -> R<Expr> {
        let mut lhs = self.multiplicative()?;
        while let Tok::Op(op @ ("+" | "-")) = self.peek().clone() {
            self.next();
            let rhs = self.multiplicative()?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn multiplicative(&mut self) -> R<Expr> {
        let mut lhs = self.unary()?;
        while let Tok::Op(op @ ("*" | "/" | ".*" | "./")) = self.peek().clone() {
            self.next();
            let rhs = self.unary()?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn unary(&mut self) -> R<Expr> {
        if let Tok::Op(op @ ("-" | "+" | "~")) = self.peek().clone() {
            self.next();
            let e = self.unary()?;
            return Ok(Expr::Unary(op, Box::new(e)));
        }
        self.power()
    }

    fn power(&mut self) -> R<Expr> {
        let base = self.postfix()?;
        if let Tok::Op(op @ ("^" | ".^")) = self.peek().clone() {
            self.next();
            // Left-associative as in the language: 2^3^2 is (2^3)^2. Unary minus binds the exponent.
            let exp = if let Tok::Op(u @ ("-" | "+")) = self.peek().clone() {
                self.next();
                Expr::Unary(u, Box::new(self.postfix()?))
            } else {
                self.postfix()?
            };
            let mut e = Expr::Binary(op, Box::new(base), Box::new(exp));
            while let Tok::Op(op @ ("^" | ".^")) = self.peek().clone() {
                self.next();
                let exp = self.postfix()?;
                e = Expr::Binary(op, Box::new(e), Box::new(exp));
            }
            return Ok(e);
        }
        Ok(base)
    }

    fn postfix(&mut self) -> R<Expr> {
        let mut e = self.primary()?;
        while let Tok::Op("'" | ".'") = self.peek() {
            self.next();
            e = Expr::Transpose(Box::new(e));
        }
        Ok(e)
    }

    fn primary(&mut self) -> R<Expr> {
        match self.next() {
            Tok::Num(v) => Ok(Expr::Num(v)),
            Tok::Str(s) => Ok(Expr::Str(s)),
            Tok::Ident(name) => {
                if name == "end" && self.index_depth > 0 {
                    return Ok(Expr::End);
                }
                if is_block_kw(&name) {
                    return self.err(&format!("unexpected '{name}'"));
                }
                if *self.peek() == Tok::LParen {
                    self.next();
                    let args = self.args()?;
                    return Ok(Expr::Call(name, args));
                }
                Ok(Expr::Ident(name))
            }
            Tok::LParen => {
                let saved = self.index_depth;
                self.index_depth = 0;
                let e = self.expr()?;
                self.index_depth = saved;
                self.expect(Tok::RParen, "')'")?;
                Ok(e)
            }
            Tok::LBracket => {
                let saved = self.index_depth;
                self.index_depth = 0;
                let mut rows: Vec<Vec<Expr>> = vec![Vec::new()];
                loop {
                    match self.peek() {
                        Tok::RBracket => {
                            self.next();
                            break;
                        }
                        Tok::Semi | Tok::Newline => {
                            self.next();
                            rows.push(Vec::new());
                        }
                        Tok::Comma => {
                            self.next();
                        }
                        Tok::Eof => return self.err("missing ']'"),
                        _ => {
                            let e = self.expr()?;
                            if let Some(r) = rows.last_mut() {
                                r.push(e);
                            }
                        }
                    }
                }
                self.index_depth = saved;
                rows.retain(|r| !r.is_empty());
                Ok(Expr::Matrix(rows))
            }
            t => self.err(&format!("unexpected {}", describe(&t))),
        }
    }
}

const COMMANDS: [&str; 10] = ["hold", "grid", "clear", "close", "format", "clc", "figure", "clf", "who", "whos"];

fn is_block_kw(s: &str) -> bool {
    matches!(s, "end" | "else" | "elseif")
}

fn describe(t: &Tok) -> String {
    match t {
        Tok::Num(v) => format!("number {v}"),
        Tok::Str(_) => "string".into(),
        Tok::Ident(s) => format!("'{s}'"),
        Tok::Op(o) => format!("'{o}'"),
        Tok::LParen => "'('".into(),
        Tok::RParen => "')'".into(),
        Tok::LBracket => "'['".into(),
        Tok::RBracket => "']'".into(),
        Tok::Comma => "','".into(),
        Tok::Semi => "';'".into(),
        Tok::Newline => "end of line".into(),
        Tok::Assign => "'='".into(),
        Tok::Eof => "end of input".into(),
    }
}
