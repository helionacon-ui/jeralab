//! Statements and expressions, by precedence climbing (lowest first):
//! `||`, `&&`, `|`, `&`, comparisons, `:`, `+ -`, `* / \ .* ./ .\`, unary `- + ~`, `^ .^`,
//! postfix `'` `.'`, then indexing `()`, `{}` and fields `.name`.

use super::lexer::{Tok, Token};

#[derive(Clone, Debug)]
pub enum Expr {
    Num(f64),
    Imag(f64),
    Str(String),
    Ident(String),
    /// A bare `:` inside an index (`A(:, 1)`).
    All,
    /// `end` inside an index.
    End,
    Unary(&'static str, Box<Expr>),
    Binary(&'static str, Box<Expr>, Box<Expr>),
    /// `'` (conjugate) or `.'` (plain) transpose.
    Transpose(Box<Expr>, bool),
    Range(Box<Expr>, Option<Box<Expr>>, Box<Expr>),
    /// `name(args)`: indexing a variable or calling a function, decided when it runs.
    Call(String, Vec<Expr>),
    /// `expr(args)` after a field or another index.
    Index(Box<Expr>, Vec<Expr>),
    /// `expr{args}`: the contents of cells.
    CellIndex(Box<Expr>, Vec<Expr>),
    Field(Box<Expr>, String),
    Matrix(Vec<Vec<Expr>>),
    CellLit(Vec<Vec<Expr>>),
    /// `@(params) body`, with its source text for display.
    Anon(Vec<String>, Box<Expr>, String),
    /// `@name`.
    FuncRef(String),
}

#[derive(Clone, Debug)]
pub enum Access {
    Paren(Vec<Expr>),
    Brace(Vec<Expr>),
    Field(String),
}

#[derive(Clone, Debug)]
pub struct LValue {
    pub name: String,
    pub path: Vec<Access>,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    Expr { e: Expr, print: bool, line: usize },
    Assign { targets: Vec<LValue>, e: Expr, print: bool, line: usize },
    If { arms: Vec<(Expr, Vec<Stmt>)>, otherwise: Vec<Stmt> },
    For { var: String, e: Expr, body: Vec<Stmt> },
    While { cond: Expr, body: Vec<Stmt> },
    Switch { subject: Expr, cases: Vec<(Expr, Vec<Stmt>)>, otherwise: Vec<Stmt> },
    Try { body: Vec<Stmt>, var: Option<String>, handler: Vec<Stmt> },
    Break,
    Continue,
    Return,
}

/// A function written in a script: `function [a, b] = name(x, y) … end`.
#[derive(Clone, Debug)]
pub struct FuncDef {
    pub name: String,
    pub params: Vec<String>,
    pub outs: Vec<String>,
    pub body: Vec<Stmt>,
    /// Functions defined inside this one, before its `end`. They share this function's
    /// variables (all but their own parameters and outputs).
    pub nested: Vec<FuncDef>,
}

pub struct Program {
    pub body: Vec<Stmt>,
    pub functions: Vec<FuncDef>,
}

pub struct Parser {
    toks: Vec<Token>,
    pos: usize,
    /// Depth of indexing parentheses, where `end` and a bare `:` mean something.
    index_depth: usize,
    functions: Vec<FuncDef>,
}

type R<T> = Result<T, String>;

const COMMANDS: [&str; 17] = [
    "hold",
    "grid",
    "clear",
    "close",
    "format",
    "clc",
    "figure",
    "clf",
    "who",
    "whos",
    "syms",
    "pkg",
    "more",
    "warning",
    "axis",
    "clearvars",
    "echo",
];

impl Parser {
    pub fn new(toks: Vec<Token>) -> Self {
        Self { toks, pos: 0, index_depth: 0, functions: Vec::new() }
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

    pub fn program(&mut self) -> R<Program> {
        let body = self.block(&[], true)?;
        if *self.peek() != Tok::Eof {
            return self.err(&format!("unexpected {}", describe(self.peek())));
        }
        Ok(Program { body, functions: std::mem::take(&mut self.functions) })
    }

    /// Statements until one of the keywords `stops` (left unread) or, if allowed, the end.
    fn block(&mut self, stops: &[&str], eof_ok: bool) -> R<Vec<Stmt>> {
        let mut out = Vec::new();
        loop {
            while matches!(self.peek(), Tok::Newline | Tok::Semi | Tok::Comma) {
                self.next();
            }
            if *self.peek() == Tok::Eof {
                if eof_ok || stops.is_empty() {
                    return Ok(out);
                }
                return self.err("missing 'end'");
            }
            if stops.iter().any(|s| self.is_kw(s)) {
                return Ok(out);
            }
            if self.is_kw("function") {
                self.function()?;
                continue;
            }
            out.push(self.statement()?);
        }
    }

    fn ident(&mut self, what: &str) -> R<String> {
        match self.next() {
            Tok::Ident(n) => Ok(n),
            t => self.err(&format!("expected {what}, found {}", describe(&t))),
        }
    }

    fn function(&mut self) -> R<()> {
        let def = self.parse_function()?;
        self.functions.push(def);
        Ok(())
    }

    fn parse_function(&mut self) -> R<FuncDef> {
        self.next(); // function
        // [a, b] = name(...) | a = name(...) | name(...)
        let mut outs = Vec::new();
        let name;
        if *self.peek() == Tok::LBracket {
            self.next();
            loop {
                match self.next() {
                    Tok::Ident(n) => outs.push(n),
                    Tok::Comma => {}
                    Tok::RBracket => break,
                    t => return self.err(&format!("unexpected {} in the output list", describe(&t))),
                }
            }
            self.expect(Tok::Assign, "'='")?;
            name = self.ident("the function's name")?;
        } else {
            let first = self.ident("the function's name")?;
            if *self.peek() == Tok::Assign {
                self.next();
                outs.push(first);
                name = self.ident("the function's name")?;
            } else {
                name = first;
            }
        }
        let mut params = Vec::new();
        if *self.peek() == Tok::LParen {
            self.next();
            loop {
                match self.next() {
                    Tok::Ident(n) => params.push(n),
                    Tok::Op("~") => params.push("~".into()),
                    Tok::Comma => {}
                    Tok::RParen => break,
                    t => return self.err(&format!("unexpected {} in the parameter list", describe(&t))),
                }
            }
        }
        // The body, with any functions defined inside it (before this one's `end`) as nested
        // functions. The first `function` reached before an `end` begins the nested ones.
        let mut body = self.block(&["end", "function"], true)?;
        let mut nested = Vec::new();
        while self.is_kw("function") {
            nested.push(self.parse_function()?);
            let more = self.block(&["end", "function"], true)?;
            body.extend(more);
        }
        if self.is_kw("end") {
            self.next();
        }
        Ok(FuncDef { name, params, outs, body, nested })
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
                    let body = self.block(&["elseif", "else", "end"], false)?;
                    arms.push((cond, body));
                    let mut otherwise = Vec::new();
                    loop {
                        if self.is_kw("elseif") {
                            self.next();
                            let c = self.expr()?;
                            let b = self.block(&["elseif", "else", "end"], false)?;
                            arms.push((c, b));
                        } else if self.is_kw("else") {
                            self.next();
                            otherwise = self.block(&["end"], false)?;
                        } else {
                            self.next(); // end
                            break;
                        }
                    }
                    return Ok(Stmt::If { arms, otherwise });
                }
                "for" | "parfor" => {
                    self.next();
                    let paren = *self.peek() == Tok::LParen;
                    if paren {
                        self.next();
                    }
                    let var = self.ident("a loop variable")?;
                    self.expect(Tok::Assign, "'='")?;
                    let e = self.expr()?;
                    if paren {
                        self.expect(Tok::RParen, "')'")?;
                    }
                    let body = self.block(&["end"], false)?;
                    self.next();
                    return Ok(Stmt::For { var, e, body });
                }
                "while" => {
                    self.next();
                    let cond = self.expr()?;
                    let body = self.block(&["end"], false)?;
                    self.next();
                    return Ok(Stmt::While { cond, body });
                }
                "switch" => {
                    self.next();
                    let subject = self.expr()?;
                    let mut cases = Vec::new();
                    let mut otherwise = Vec::new();
                    while matches!(self.peek(), Tok::Newline | Tok::Semi | Tok::Comma) {
                        self.next();
                    }
                    loop {
                        if self.is_kw("case") {
                            self.next();
                            let v = self.expr()?;
                            let body = self.block(&["case", "otherwise", "end"], false)?;
                            cases.push((v, body));
                        } else if self.is_kw("otherwise") {
                            self.next();
                            otherwise = self.block(&["case", "otherwise", "end"], false)?;
                        } else if self.is_kw("end") {
                            self.next();
                            break;
                        } else {
                            return self.err("expected 'case', 'otherwise' or 'end' in the switch");
                        }
                    }
                    return Ok(Stmt::Switch { subject, cases, otherwise });
                }
                "try" => {
                    self.next();
                    let body = self.block(&["catch", "end"], false)?;
                    let mut var = None;
                    let mut handler = Vec::new();
                    if self.is_kw("catch") {
                        self.next();
                        if let Tok::Ident(v) = self.peek().clone()
                            && matches!(self.peek_at(1), Tok::Newline | Tok::Semi | Tok::Comma)
                        {
                            self.next();
                            var = Some(v);
                        }
                        handler = self.block(&["end"], false)?;
                    }
                    self.next(); // end
                    return Ok(Stmt::Try { body, var, handler });
                }
                "break" => {
                    self.next();
                    return Ok(Stmt::Break);
                }
                "continue" => {
                    self.next();
                    return Ok(Stmt::Continue);
                }
                "return" => {
                    self.next();
                    return Ok(Stmt::Return);
                }
                _ => {}
            }
        }
        // Command syntax: `hold on`, `syms s t`, `pkg load control`, `clc`.
        if let Tok::Ident(name) = self.peek().clone()
            && COMMANDS.contains(&name.as_str())
            && matches!(self.peek_at(1), Tok::Ident(_) | Tok::Num(_) | Tok::Newline | Tok::Semi | Tok::Comma | Tok::Eof)
        {
            self.next();
            let mut args = Vec::new();
            loop {
                match self.peek().clone() {
                    Tok::Ident(word) => {
                        self.next();
                        args.push(Expr::Str(word));
                    }
                    Tok::Num(v) => {
                        self.next();
                        args.push(Expr::Str(fmt_num(v)));
                    }
                    _ => break,
                }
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
                    Tok::Ident(n) => targets.push(LValue { name: n, path: Vec::new() }),
                    Tok::Op("~") => targets.push(LValue { name: "~".into(), path: Vec::new() }),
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
        // `x = …`, `x(i) = …`, `s.a{2}(3) = …`
        if let Tok::Ident(name) = self.peek().clone() {
            let save = self.pos;
            self.next();
            let mut path = Vec::new();
            let mut ok = true;
            loop {
                let access = match self.peek() {
                    Tok::LParen => {
                        self.next();
                        self.args(Tok::RParen).map(Access::Paren)
                    }
                    Tok::LBrace => {
                        self.next();
                        self.args(Tok::RBrace).map(Access::Brace)
                    }
                    Tok::Dot => {
                        self.next();
                        self.ident("a field name").map(Access::Field)
                    }
                    _ => break,
                };
                match access {
                    Ok(a) => path.push(a),
                    Err(_) => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok && *self.peek() == Tok::Assign {
                self.next();
                let e = self.expr()?;
                let print = self.end_of_statement()?;
                return Ok(Stmt::Assign { targets: vec![LValue { name, path }], e, print, line });
            }
            // `x += 2`, `x *= 3`, `k++`, `k--`
            if ok
                && path.is_empty()
                && let Tok::Op(op) = *self.peek()
                && matches!(op, "+" | "-" | "*" | "/" | "^")
            {
                if *self.peek_at(1) == Tok::Assign {
                    self.next();
                    self.next();
                    let rhs = self.expr()?;
                    let print = self.end_of_statement()?;
                    let e = Expr::Binary(op, Box::new(Expr::Ident(name.clone())), Box::new(rhs));
                    return Ok(Stmt::Assign { targets: vec![LValue { name, path }], e, print, line });
                }
                if matches!(op, "+" | "-")
                    && *self.peek_at(1) == Tok::Op(op)
                    && matches!(self.peek_at(2), Tok::Semi | Tok::Comma | Tok::Newline | Tok::Eof)
                {
                    self.next();
                    self.next();
                    self.end_of_statement()?;
                    let e = Expr::Binary(op, Box::new(Expr::Ident(name.clone())), Box::new(Expr::Num(1.0)));
                    return Ok(Stmt::Assign { targets: vec![LValue { name, path }], e, print: false, line });
                }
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
                Tok::Ident(_) | Tok::Comma | Tok::Op("~") => k += 1,
                Tok::RBracket => return *self.peek_at(k + 1) == Tok::Assign,
                _ => return false,
            }
        }
    }

    /// Arguments after `(` or `{`, up to and including the closing token.
    fn args(&mut self, close: Tok) -> R<Vec<Expr>> {
        self.index_depth += 1;
        let result = self.args_inner(&close);
        self.index_depth = self.index_depth.saturating_sub(1);
        result
    }

    fn args_inner(&mut self, close: &Tok) -> R<Vec<Expr>> {
        let mut out = Vec::new();
        if self.peek() == close {
            self.next();
            return Ok(out);
        }
        loop {
            if *self.peek() == Tok::Op(":") && (matches!(self.peek_at(1), Tok::Comma) || self.peek_at(1) == close) {
                self.next();
                out.push(Expr::All);
            } else {
                out.push(self.expr()?);
            }
            let t = self.next();
            if t == Tok::Comma {
                continue;
            }
            if t == *close {
                break;
            }
            return self.err(&format!("expected ',' or {}, found {}", describe(close), describe(&t)));
        }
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
        while let Tok::Op(op @ ("*" | "/" | ".*" | "./" | "\\" | ".\\")) = self.peek().clone() {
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
            let exp = if let Tok::Op(u @ ("-" | "+" | "~")) = self.peek().clone() {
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
        loop {
            match self.peek() {
                Tok::Op("'") => {
                    self.next();
                    e = Expr::Transpose(Box::new(e), true);
                }
                Tok::Op(".'") => {
                    self.next();
                    e = Expr::Transpose(Box::new(e), false);
                }
                Tok::Dot => {
                    self.next();
                    let f = self.ident("a field name after '.'")?;
                    e = Expr::Field(Box::new(e), f);
                }
                Tok::LParen if matches!(e, Expr::Field(..) | Expr::CellIndex(..) | Expr::Index(..)) => {
                    self.next();
                    let args = self.args(Tok::RParen)?;
                    e = Expr::Index(Box::new(e), args);
                }
                Tok::LBrace if matches!(e, Expr::Ident(_) | Expr::Call(..) | Expr::Field(..) | Expr::CellIndex(..) | Expr::Index(..)) => {
                    self.next();
                    let args = self.args(Tok::RBrace)?;
                    e = Expr::CellIndex(Box::new(e), args);
                }
                _ => break,
            }
        }
        Ok(e)
    }

    fn primary(&mut self) -> R<Expr> {
        let start = self.pos;
        match self.next() {
            Tok::Num(v) => Ok(Expr::Num(v)),
            Tok::Imag(v) => Ok(Expr::Imag(v)),
            Tok::Str(s) => Ok(Expr::Str(s)),
            Tok::At => {
                if *self.peek() == Tok::LParen {
                    self.next();
                    let mut params = Vec::new();
                    loop {
                        match self.next() {
                            Tok::Ident(n) => params.push(n),
                            Tok::Op("~") => params.push("~".into()),
                            Tok::Comma => {}
                            Tok::RParen => break,
                            t => return self.err(&format!("unexpected {} in @(…)", describe(&t))),
                        }
                    }
                    let saved = self.index_depth;
                    self.index_depth = 0;
                    let body = self.expr()?;
                    self.index_depth = saved;
                    let text = self.text(start, self.pos);
                    Ok(Expr::Anon(params, Box::new(body), text))
                } else {
                    let n = self.ident("a function name after '@'")?;
                    Ok(Expr::FuncRef(n))
                }
            }
            Tok::Ident(name) => {
                if name == "end" && self.index_depth > 0 {
                    return Ok(Expr::End);
                }
                if is_block_kw(&name) {
                    return self.err(&format!("unexpected '{name}'"));
                }
                if *self.peek() == Tok::LParen {
                    self.next();
                    let args = self.args(Tok::RParen)?;
                    return Ok(Expr::Call(name, args));
                }
                Ok(Expr::Ident(name))
            }
            Tok::LParen => {
                let e = self.expr()?;
                self.expect(Tok::RParen, "')'")?;
                Ok(e)
            }
            Tok::LBracket => Ok(Expr::Matrix(self.rows(Tok::RBracket)?)),
            Tok::LBrace => Ok(Expr::CellLit(self.rows(Tok::RBrace)?)),
            t => self.err(&format!("unexpected {}", describe(&t))),
        }
    }

    /// The rows of `[…]` or `{…}` after the opening token.
    fn rows(&mut self, close: Tok) -> R<Vec<Vec<Expr>>> {
        let mut rows: Vec<Vec<Expr>> = vec![Vec::new()];
        loop {
            match self.peek() {
                t if *t == close => {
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
                Tok::Eof => {
                    return self.err(&format!("missing {}", describe(&close)));
                }
                _ => {
                    let e = self.expr()?;
                    if let Some(r) = rows.last_mut() {
                        r.push(e);
                    }
                }
            }
        }
        rows.retain(|r| !r.is_empty());
        Ok(rows)
    }

    /// The source of tokens `from..to`, roughly as written (for showing an anonymous function).
    fn text(&self, from: usize, to: usize) -> String {
        let mut s = String::new();
        let mut prev: Option<&Tok> = None;
        for t in &self.toks[from..to.min(self.toks.len())] {
            let piece = match &t.tok {
                Tok::Num(v) => fmt_num(*v),
                Tok::Imag(v) => format!("{}i", fmt_num(*v)),
                Tok::Str(x) => format!("'{x}'"),
                Tok::Ident(x) => x.clone(),
                Tok::Op(o) => (*o).to_string(),
                Tok::LParen => "(".into(),
                Tok::RParen => ")".into(),
                Tok::LBracket => "[".into(),
                Tok::RBracket => "]".into(),
                Tok::LBrace => "{".into(),
                Tok::RBrace => "}".into(),
                Tok::Comma => ", ".into(),
                Tok::Semi => "; ".into(),
                Tok::At => "@".into(),
                Tok::Dot => ".".into(),
                Tok::Assign => " = ".into(),
                Tok::Newline | Tok::Eof => String::new(),
            };
            let word = |t: Option<&Tok>| matches!(t, Some(Tok::Num(_) | Tok::Ident(_) | Tok::Imag(_) | Tok::Str(_)));
            if word(prev) && matches!(t.tok, Tok::Num(_) | Tok::Ident(_) | Tok::Imag(_)) {
                s.push(' ');
            }
            s.push_str(&piece);
            prev = Some(&t.tok);
        }
        // `@(x)body` reads better as `@(x) body`.
        if s.starts_with("@(")
            && let Some(i) = s.find(')')
            && !s[i + 1..].starts_with(' ')
        {
            s.insert(i + 1, ' ');
        }
        s
    }
}

fn fmt_num(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e15 { format!("{}", v as i64) } else { format!("{v}") }
}

fn is_block_kw(s: &str) -> bool {
    matches!(s, "end" | "else" | "elseif" | "case" | "otherwise" | "catch" | "function")
}

fn describe(t: &Tok) -> String {
    match t {
        Tok::Num(v) => format!("number {v}"),
        Tok::Imag(v) => format!("number {v}i"),
        Tok::Str(_) => "string".into(),
        Tok::Ident(s) => format!("'{s}'"),
        Tok::Op(o) => format!("'{o}'"),
        Tok::LParen => "'('".into(),
        Tok::RParen => "')'".into(),
        Tok::LBracket => "'['".into(),
        Tok::RBracket => "']'".into(),
        Tok::LBrace => "'{'".into(),
        Tok::RBrace => "'}'".into(),
        Tok::At => "'@'".into(),
        Tok::Dot => "'.'".into(),
        Tok::Comma => "','".into(),
        Tok::Semi => "';'".into(),
        Tok::Newline => "end of line".into(),
        Tok::Assign => "'='".into(),
        Tok::Eof => "end of input".into(),
    }
}
