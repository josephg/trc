//! `--stats`: measures a Mini program the way §13.2 measured the corpus, and compares with the targets.

use crate::kinds::*;
use std::collections::HashSet;
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Debug)]
enum T {
    Id,
    Lit,
    Life,
    Pun,
    Eof,
}
#[derive(Clone, Copy, Debug)]
struct Tok<'a> {
    k: T,
    s: &'a str,
    line: u32,
}

const PUNCT: &[&str] = &[
    "<<=", ">>=", "..=", "&&", "||", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "^=", "&=", "|=", "<<", ">>", "->", "=>",
    "::", "..",
];
const KEYWORDS: &[&str] = &[
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop",
    "match", "mod", "mut", "pub", "ref", "return", "Self", "self", "static", "struct", "super", "true", "type", "unsafe", "use", "while",
];

#[derive(Default)]
struct Text {
    code: usize,
    comment: usize,
    blank: usize,
    code_bytes: usize,
    indent: usize,
}

fn lex(src: &str) -> (Vec<Tok<'_>>, Text) {
    let b = src.as_bytes();
    let mut v = vec![];
    let mut has_code = vec![false; b.iter().filter(|&&c| c == b'\n').count() + 2];
    let (mut i, mut line) = (0, 0u32);
    while i < b.len() {
        let c = b[i];
        let st = i;
        let l0 = line;
        let k = match c {
            b'\n' => {
                line += 1;
                i += 1;
                continue;
            }
            b' ' | b'\t' | b'\r' => {
                i += 1;
                continue;
            }
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                let mut d = 0;
                loop {
                    if b[i..].starts_with(b"/*") {
                        d += 1;
                        i += 2;
                    } else if b[i..].starts_with(b"*/") {
                        d -= 1;
                        i += 2;
                        if d == 0 {
                            break;
                        }
                    } else {
                        line += (b[i] == b'\n') as u32;
                        i += 1;
                    }
                }
                continue;
            }
            _ if c == b'"' || c == b'\'' || c == b'b' && matches!(b.get(i + 1), Some(b'"' | b'\'')) => {
                if c == b'b' {
                    i += 1;
                }
                let q = b[i];
                // `'a` without a closing quote is a lifetime.
                let ch = src[i + 1..].chars().next().unwrap_or(' ');
                if q == b'\'' && ch != '\\' && b.get(i + 1 + ch.len_utf8()) != Some(&b'\'') {
                    i += 1;
                    while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                        i += 1;
                    }
                    T::Life
                } else {
                    i += 1;
                    while b[i] != q {
                        line += (b[i] == b'\n') as u32;
                        i += if b[i] == b'\\' { 2 } else { 1 };
                    }
                    i += 1;
                    T::Lit
                }
            }
            _ if c.is_ascii_digit() || c.is_ascii_alphabetic() || c == b'_' => {
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                if c.is_ascii_digit() { T::Lit } else { T::Id }
            }
            _ => {
                i += PUNCT.iter().find(|p| src[i..].starts_with(**p)).map_or(1, |p| p.len());
                T::Pun
            }
        };
        for l in l0..=line {
            has_code[l as usize] = true;
        }
        v.push(Tok { k, s: &src[st..i], line: l0 });
    }
    let mut t = Text::default();
    for (n, l) in src.lines().enumerate() {
        if has_code[n] {
            t.code += 1;
            t.code_bytes += l.len() + 1;
            t.indent += l.len() - l.trim_start().len();
        } else if l.trim().is_empty() {
            t.blank += 1;
        } else {
            t.comment += 1;
        }
    }
    (v, t)
}

#[derive(Default)]
struct Fun {
    lines: usize,
    toks: usize,
    nodes: usize,
    calls: usize,
    stmts: usize,
    binds: usize,
    params: usize,
}

#[derive(Default)]
struct Count {
    k: [usize; NK],
    nodes: usize,
    funs: Vec<Fun>,
    free: usize,
    with_self: usize,
    self_kinds: [usize; 3],
    with_ret: usize,
    structs: Vec<usize>,
    enums: Vec<usize>,
    payload: [usize; 3],
    impls: Vec<usize>,
    uses: [usize; 3],
    mods: usize,
    consts: usize,
    statics: usize,
    aliases: usize,
    arms: Vec<usize>,
    guards: usize,
    lets: usize,
    annotated: usize,
    // Current fn.
    f: Fun,
}

struct Ps<'a> {
    t: Vec<Tok<'a>>,
    i: usize,
    c: Count,
    /// Code line number of each source line.
    code_no: Vec<u32>,
}

impl<'a> Ps<'a> {
    fn peek(&self) -> &'a str {
        self.t[self.i].s
    }
    fn at(&self, n: usize) -> Tok<'a> {
        self.t[(self.i + n).min(self.t.len() - 1)]
    }
    fn is(&self, s: &str) -> bool {
        self.t[self.i].s == s && self.t[self.i].k != T::Lit
    }
    fn eat(&mut self, s: &str) -> bool {
        if self.is(s) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn need(&mut self, s: &str) {
        if !self.eat(s) {
            let t = self.t[self.i];
            eprintln!("minigen --stats: line {}: expected `{s}`, found `{}`", t.line + 1, t.s);
            std::process::exit(1);
        }
    }
    fn node(&mut self, k: K) {
        self.c.k[k as usize] += 1;
        self.c.nodes += 1;
        self.c.f.nodes += 1;
        if matches!(k, K::Call | K::Method | K::Ctor) {
            self.c.f.calls += 1;
        }
    }
    /// Skips tokens up to one of `stop` at nesting depth 0.
    fn skip_to(&mut self, stop: &[&str]) {
        let mut d = 0i32;
        while self.t[self.i].k != T::Eof {
            if d == 0 && self.t[self.i].k != T::Lit && stop.contains(&self.peek()) {
                return;
            }
            if self.t[self.i].k == T::Pun {
                match self.peek() {
                    "(" | "[" | "{" => d += 1,
                    ")" | "]" | "}" => d -= 1,
                    _ => {}
                }
            }
            self.i += 1;
        }
    }

    fn items(&mut self) {
        while self.t[self.i].k != T::Eof && !self.is("}") {
            self.item(false);
        }
    }
    fn item(&mut self, in_impl: bool) {
        while self.eat("#") {
            self.eat("!");
            self.need("[");
            self.skip_to(&["]"]);
            self.need("]");
        }
        if self.eat("pub") && self.is("(") && matches!(self.at(1).s, "crate" | "self" | "super" | "in") {
            self.i += 1;
            self.skip_to(&[")"]);
            self.i += 1;
        }
        let start = self.i;
        match self.peek() {
            "mod" => {
                self.c.mods += 1;
                self.i += 2;
                self.need("{");
                self.items();
                self.need("}");
            }
            "use" => {
                let from = self.i;
                self.skip_to(&[";"]);
                let v = &self.t[from..self.i];
                let k = if v.iter().any(|t| t.s == "{") { 1 } else if v.iter().any(|t| t.s == "*") { 2 } else { 0 };
                self.c.uses[k] += 1;
                self.i += 1;
            }
            "unsafe" if self.at(1).s != "fn" => self.i += 1,
            "extern" => {
                self.skip_to(&["{"]);
                self.i += 1;
                self.skip_to(&["}"]);
                self.i += 1;
            }
            "fn" | "unsafe" => {
                self.eat("unsafe");
                self.i += 1;
                self.func(start, in_impl);
            }
            "struct" => {
                self.skip_to(&["{", "(", ";"]);
                let n = if self.is(";") { 0 } else { self.fields() };
                self.eat(";");
                self.c.structs.push(n);
            }
            "enum" => {
                self.skip_to(&["{"]);
                self.i += 1;
                let mut n = 0;
                while !self.is("}") {
                    n += 1;
                    self.i += 1;
                    let k = if self.is("(") { 1 } else if self.is("{") { 2 } else { 0 };
                    self.c.payload[k] += 1;
                    self.skip_to(&[",", "}"]);
                    self.eat(",");
                }
                self.i += 1;
                self.c.enums.push(n);
            }
            "impl" => {
                self.skip_to(&["{"]);
                self.i += 1;
                let n0 = self.c.funs.len();
                while !self.is("}") {
                    self.item(true);
                }
                self.i += 1;
                let n = self.c.funs.len() - n0;
                self.c.impls.push(n);
            }
            "const" | "static" => {
                if self.is("const") { self.c.consts += 1 } else { self.c.statics += 1 }
                self.skip_to(&["="]);
                self.i += 1;
                self.expr(true);
                self.need(";");
            }
            "type" => {
                self.c.aliases += 1;
                self.skip_to(&[";"]);
                self.i += 1;
            }
            _ => self.need("an item"),
        }
    }
    /// Number of comma-separated entries of the group at the cursor.
    fn fields(&mut self) -> usize {
        self.i += 1;
        let mut n = 0;
        while !matches!(self.peek(), ")" | "}") {
            n += 1;
            self.skip_to(&[",", ")", "}"]);
            self.eat(",");
        }
        self.i += 1;
        n
    }
    fn func(&mut self, start: usize, in_impl: bool) {
        self.c.f = Fun::default();
        self.skip_to(&["("]);
        let p = self.i + 1;
        let n = self.fields();
        let head: Vec<&str> = self.t[p..self.i].iter().take(4).map(|t| t.s).collect();
        if let Some(j) = head.iter().position(|&s| s == "self").filter(|&j| head[..j].iter().all(|s| matches!(*s, "&" | "mut"))) {
            self.c.with_self += 1;
            self.c.self_kinds[if j == 0 || head[0] == "mut" { 2 } else { j - 1 }] += 1;
        }
        self.c.f.params = n;
        if !in_impl {
            self.c.free += 1;
        }
        if self.eat("->") {
            self.c.with_ret += 1;
            self.skip_to(&["{", ";"]);
        }
        self.block();
        let mut f = std::mem::take(&mut self.c.f);
        let (a, b) = (self.t[start].line, self.t[self.i - 1].line);
        f.lines = (self.code_no[b as usize] - self.code_no[a as usize] + 1) as usize;
        f.toks = self.i - start;
        self.c.funs.push(f);
    }
    fn block(&mut self) {
        self.need("{");
        while !self.is("}") {
            if self.eat(";") {
                continue;
            }
            self.c.f.stmts += 1;
            if self.eat("let") {
                self.c.lets += 1;
                self.pattern(&[":", "=", ";"]);
                if self.eat(":") {
                    self.c.annotated += 1;
                    self.skip_to(&["=", ";"]);
                }
                if self.eat("=") {
                    self.expr(true);
                }
                self.need(";");
                continue;
            }
            let blocky = matches!(self.peek(), "if" | "match" | "while" | "for" | "loop" | "{") || self.is("unsafe") || self.t[self.i].k == T::Life;
            if blocky {
                self.primary(true);
                if !self.is(".") {
                    self.eat(";");
                    continue;
                }
                self.postfix(true);
                self.binary(0, true, true);
            } else {
                self.expr(true);
            }
            if !self.eat(";") && !self.is("}") {
                self.need(";");
            }
        }
        self.i += 1;
    }
    /// Skips a pattern, counting bindings.
    fn pattern(&mut self, stop: &[&str]) {
        let from = self.i;
        self.skip_to(stop);
        let v = &self.t[from..self.i];
        for (j, t) in v.iter().enumerate() {
            let next = v.get(j + 1).map_or("", |t| t.s);
            let prev = if j > 0 { v[j - 1].s } else { "" };
            if t.k == T::Id && t.s != "_" && !KEYWORDS.contains(&t.s) && t.s.as_bytes()[0].is_ascii_lowercase() && !matches!(next, "::" | "(" | "{" | ":") && prev != "::" {
                self.c.f.binds += 1;
            }
        }
    }
    fn expr(&mut self, lit: bool) {
        match self.peek() {
            "return" | "break" if self.t[self.i].k == T::Id => {
                let k = if self.is("return") { K::Return } else { K::Other };
                self.i += 1;
                if self.t[self.i].k == T::Life {
                    self.i += 1;
                }
                if !matches!(self.peek(), ";" | "}" | "," | ")" | "]") || self.t[self.i].k == T::Lit {
                    self.expr(lit);
                }
                self.node(k);
                return;
            }
            "continue" => {
                self.i += 1;
                if self.t[self.i].k == T::Life {
                    self.i += 1;
                }
                self.node(K::Other);
                return;
            }
            _ => {}
        }
        self.binary(0, lit, false);
        if self.t[self.i].k == T::Pun {
            match self.peek() {
                "=" => {
                    self.i += 1;
                    self.expr(lit);
                    self.node(K::Assign);
                }
                "+=" | "-=" | "*=" | "/=" | "%=" | "^=" | "&=" | "|=" | "<<=" | ">>=" => {
                    self.i += 1;
                    self.expr(lit);
                    self.node(K::OpAssign);
                }
                _ => {}
            }
        }
    }
    fn binary(&mut self, min: u8, lit: bool, have_lhs: bool) {
        if !have_lhs {
            self.unary(lit);
        }
        loop {
            if self.eat("as") {
                self.node(K::Cast);
                while self.eat("*") || self.eat("const") || self.eat("mut") {}
                self.i += 1;
                while self.eat("::") {
                    self.i += 1;
                }
                continue;
            }
            if self.t[self.i].k != T::Pun {
                return;
            }
            let (p, k) = match self.peek() {
                "*" | "/" | "%" => (9, K::Arith),
                "+" | "-" => (8, K::Arith),
                "<<" | ">>" => (7, K::Bit),
                "&" => (6, K::Bit),
                "^" => (5, K::Bit),
                "|" => (4, K::Bit),
                "==" | "!=" | "<" | ">" | "<=" | ">=" => (3, K::Cmp),
                "&&" => (2, K::Logic),
                "||" => (1, K::Logic),
                _ => return,
            };
            if p <= min {
                return;
            }
            self.i += 1;
            self.binary(p, lit, false);
            self.node(k);
        }
    }
    fn unary(&mut self, lit: bool) {
        if self.t[self.i].k == T::Pun {
            let k = match self.peek() {
                "-" | "!" => K::Other,
                "*" => K::Deref,
                "&" => K::Ref,
                "&&" => {
                    self.node(K::Ref);
                    K::Ref
                }
                _ => {
                    self.primary(lit);
                    return self.postfix(lit);
                }
            };
            self.i += 1;
            self.eat("mut");
            self.unary(lit);
            return self.node(k);
        }
        self.primary(lit);
        self.postfix(lit);
    }
    fn list(&mut self, end: &str) -> usize {
        let mut n = 0;
        while !self.is(end) {
            self.expr(true);
            n += 1;
            if !self.eat(",") {
                break;
            }
        }
        self.need(end);
        n
    }
    fn postfix(&mut self, _lit: bool) {
        loop {
            if self.eat(".") {
                self.i += 1;
                if self.eat("(") {
                    self.list(")");
                    self.node(K::Method);
                } else {
                    // `t.0.1` lexes as separate tokens here.
                    self.node(K::Field);
                }
            } else if self.eat("[") {
                if !self.is("..") && !self.is("..=") {
                    self.expr(true);
                }
                if self.eat("..") || self.eat("..=") {
                    self.node(K::Other);
                    if !self.is("]") {
                        self.expr(true);
                    }
                }
                self.need("]");
                self.node(K::Index);
            } else {
                return;
            }
        }
    }
    fn cond(&mut self) -> bool {
        if self.eat("let") {
            self.pattern(&["="]);
            self.i += 1;
            self.expr(false);
            true
        } else {
            self.expr(false);
            false
        }
    }
    fn primary(&mut self, lit: bool) {
        let t = self.t[self.i];
        self.i += 1;
        match t.k {
            T::Lit => return self.node(K::Lit),
            T::Life => {
                self.need(":");
                return self.primary(lit);
            }
            _ => {}
        }
        match t.s {
            "true" | "false" => self.node(K::Lit),
            "(" => {
                let from = self.i;
                let n = self.list(")");
                let comma = self.t[from..self.i].iter().rev().nth(1).is_some_and(|t| t.s == ",");
                self.node(if n == 1 && !comma { K::Other } else { K::Tuple });
            }
            "[" => {
                while !self.is("]") {
                    self.expr(true);
                    if !self.eat(",") && !self.eat(";") {
                        break;
                    }
                }
                self.need("]");
                self.node(K::Other);
            }
            "{" => {
                self.i -= 1;
                self.block();
                self.node(K::Block);
            }
            "unsafe" => {
                self.block();
                self.node(K::Other);
            }
            "if" => {
                let l = self.cond();
                self.block();
                self.node(if l { K::IfLet } else { K::If });
                if self.eat("else") {
                    self.primary(true);
                }
            }
            "loop" => {
                self.block();
                self.node(K::Loop);
            }
            "while" => {
                self.cond();
                self.block();
                self.node(K::While);
            }
            "for" => {
                self.pattern(&["in"]);
                self.i += 1;
                self.binary(0, false, false);
                if self.eat("..") || self.eat("..=") {
                    self.binary(0, false, false);
                    self.node(K::Other);
                }
                self.block();
                self.node(K::For);
            }
            "match" => {
                self.expr(false);
                self.need("{");
                let mut n = 0;
                while !self.is("}") {
                    n += 1;
                    self.pattern(&["=>", "if"]);
                    if self.eat("if") {
                        self.c.guards += 1;
                        self.expr(true);
                    }
                    self.need("=>");
                    if self.is("{") {
                        self.primary(true);
                        if !self.is(",") && !self.is("}") {
                            continue;
                        }
                    } else {
                        self.expr(true);
                    }
                    self.eat(",");
                }
                self.i += 1;
                self.c.arms.push(n);
                self.node(K::Match);
            }
            _ if t.k == T::Id => {
                let mut last = t.s;
                let mut multi = false;
                while self.eat("::") {
                    multi = true;
                    if self.eat("<") {
                        self.skip_to(&[">"]);
                        self.i += 1;
                    } else {
                        last = self.peek();
                        self.i += 1;
                    }
                }
                if self.is("{") && lit && last.as_bytes()[0].is_ascii_uppercase() {
                    self.i += 1;
                    while !self.is("}") {
                        if self.eat("..") {
                            self.expr(true);
                            break;
                        }
                        self.i += 1;
                        if self.eat(":") {
                            self.expr(true);
                        } else {
                            self.node(K::Path);
                        }
                        self.eat(",");
                    }
                    self.need("}");
                    return self.node(K::SLit);
                }
                self.node(if multi { K::MPath } else { K::Path });
                if self.eat("(") {
                    self.list(")");
                    self.node(if last.as_bytes()[0].is_ascii_uppercase() { K::Ctor } else { K::Call });
                }
            }
            _ => {
                self.i -= 1;
                self.need("an expression");
            }
        }
    }
}

fn dist(mut v: Vec<usize>) -> [f64; 8] {
    v.sort();
    if v.is_empty() {
        return [0.0; 8];
    }
    let q = |p: f64| v[((v.len() as f64 * p) as usize).min(v.len() - 1)] as f64;
    let mean = v.iter().sum::<usize>() as f64 / v.len() as f64;
    [mean, q(0.1), q(0.25), q(0.5), q(0.75), q(0.9), q(0.95), q(0.99)]
}

pub fn report(src: &str) -> String {
    let (mut t, text) = lex(src);
    let ntok = t.len();
    let mut code_no = vec![0u32; src.lines().count() + 2];
    for t in &t {
        code_no[t.line as usize] = 1;
    }
    // Lines inside multi-line tokens do not matter here.
    let mut n = 0;
    for c in &mut code_no {
        n += *c;
        *c = n;
    }
    let idents: Vec<&str> = t.iter().filter(|t| t.k == T::Id && !KEYWORDS.contains(&t.s)).map(|t| t.s).collect();
    let distinct: HashSet<&str> = idents.iter().copied().collect();
    let id_len = idents.iter().map(|s| s.len()).sum::<usize>() as f64 / idents.len().max(1) as f64;
    let nid = distinct.len();
    let last = t.last().map_or(0, |t| t.line);
    t.push(Tok { k: T::Eof, s: "", line: last });
    let mut p = Ps { t, i: 0, c: Count::default(), code_no };
    while p.is("#") {
        p.i += 2;
        p.skip_to(&["]"]);
        p.i += 1;
    }
    p.items();
    if p.t[p.i].k != T::Eof {
        p.need("an item");
    }
    let c = p.c;
    let mut o = String::new();
    let l = text.code as f64;
    let k = l / 1000.0;
    let mut row = |name: &str, m: f64, target: f64| {
        let flag = if target > 0.0 && (m / target - 1.0).abs() > 0.15 { if m > target { "  high" } else { "  low" } } else { "" };
        let _ = writeln!(o, "{name:34} {m:9.2} {target:9.2}{flag}");
    };
    let nf = c.funs.len() as f64;
    let mean = |v: &[usize]| v.iter().sum::<usize>() as f64 / v.len().max(1) as f64;
    row("code lines", l, 0.0);
    row("fns", nf, 0.0);
    row("expression nodes", c.nodes as f64, 0.0);
    row("tokens per code line", ntok as f64 / l, 7.04);
    row("bytes per code line", text.code_bytes as f64 / l, 35.5);
    row("  of which indentation", text.indent as f64 / l, 9.0);
    row("comment lines per code line", text.comment as f64 / l, 0.43);
    row("blank lines per code line", text.blank as f64 / l, 0.17);
    row("expression nodes per code line", c.nodes as f64 / l, 1.47);
    row("identifier length", id_len, 7.2);
    row("distinct identifiers per kLOC", nid as f64 / k, 90.0);
    row("code lines inside fns, %", 100.0 * c.funs.iter().map(|f| f.lines).sum::<usize>() as f64 / l, 78.0);
    row("fns per kLOC", nf / k, 66.0);
    row("free fns, %", 100.0 * c.free as f64 / nf, 10.0);
    row("fns with self, %", 100.0 * c.with_self as f64 / nf, 74.0);
    let s = c.with_self.max(1) as f64 / 100.0;
    row("  &self, %", c.self_kinds[0] as f64 / s, 60.0);
    row("  &mut self, %", c.self_kinds[1] as f64 / s, 30.0);
    row("  self, %", c.self_kinds[2] as f64 / s, 10.0);
    row("fns with result, %", 100.0 * c.with_ret as f64 / nf, 89.0);
    row("impls per kLOC", c.impls.len() as f64 / k, 17.0);
    row("fns per impl", mean(&c.impls), 3.5);
    row("structs per kLOC", c.structs.len() as f64 / k, 7.0);
    row("enums per kLOC", c.enums.len() as f64 / k, 2.0);
    row("fields per struct", mean(&c.structs), 3.0);
    row("variants per enum", mean(&c.enums), 5.2);
    let v = c.payload.iter().sum::<usize>().max(1) as f64 / 100.0;
    row("  unit variants, %", c.payload[0] as f64 / v, 51.0);
    row("  tuple variants, %", c.payload[1] as f64 / v, 35.0);
    row("  struct variants, %", c.payload[2] as f64 / v, 14.0);
    row("consts per kLOC", c.consts as f64 / k, 5.0);
    row("statics per kLOC", c.statics as f64 / k, 1.0);
    row("aliases per kLOC", c.aliases as f64 / k, 1.0);
    row("modules per kLOC", c.mods as f64 / k, 3.4);
    let u = c.uses.iter().sum::<usize>() as f64;
    row("use declarations per kLOC", u / k, 22.0);
    row("  single, %", 100.0 * c.uses[0] as f64 / u.max(1.0), 70.0);
    row("  group, %", 100.0 * c.uses[1] as f64 / u.max(1.0), 25.0);
    row("  glob, %", 100.0 * c.uses[2] as f64 / u.max(1.0), 5.0);
    row("arms per match", mean(&c.arms), 4.3);
    row("arms with guard, %", 100.0 * c.guards as f64 / c.arms.iter().sum::<usize>().max(1) as f64, 3.0);
    row("lets with type annotation, %", 100.0 * c.annotated as f64 / c.lets.max(1) as f64, 4.0);
    let n = c.nodes as f64 / 1000.0;
    let _ = writeln!(o, "\nexpression nodes, per 1000         measured    target");
    let mut row = |name: &str, m: f64, target: f64| {
        let flag = if target > 5.0 && (m / target - 1.0).abs() > 0.15 { if m > target { "  high" } else { "  low" } } else { "" };
        let _ = writeln!(o, "{name:34} {m:9.1} {target:9.1}{flag}");
    };
    for (i, (name, t)) in TARGET.iter().enumerate() {
        row(name, c.k[i] as f64 / n, *t);
    }
    let _ = writeln!(o, "\nper fn (measured / corpus)     mean    p10    p25    p50    p75    p90    p95    p99");
    let mut d = |name: &str, f: fn(&Fun) -> usize, t: [f64; 8]| {
        let m = dist(c.funs.iter().map(f).collect());
        for (n, v) in [(name, m), ("", t)] {
            let _ = write!(o, "{n:27}");
            for (i, x) in v.iter().enumerate() {
                let _ = write!(o, " {x:6.*}", (i == 0) as usize);
            }
            o.push('\n');
        }
    };
    d("code lines", |f| f.lines, [11.8, 3.0, 3.0, 6.0, 11.0, 24.0, 38.0, 88.0]);
    d("tokens", |f| f.toks, [84.0, 18.0, 26.0, 44.0, 84.0, 169.0, 263.0, 621.0]);
    d("expression nodes", |f| f.nodes, [22.3, 3.0, 4.0, 8.0, 21.0, 49.0, 82.0, 202.0]);
    d("calls", |f| f.calls, [5.0, 0.0, 1.0, 2.0, 5.0, 11.0, 18.0, 46.0]);
    d("statements", |f| f.stmts, [4.1, 1.0, 1.0, 1.0, 4.0, 9.0, 15.0, 36.0]);
    d("bindings", |f| f.binds, [3.1, 0.0, 0.0, 1.0, 3.0, 7.0, 11.0, 25.0]);
    d("parameters with self", |f| f.params, [1.7, 1.0, 1.0, 2.0, 2.0, 3.0, 4.0, 5.0]);
    o
}
