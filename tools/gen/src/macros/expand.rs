//! Expands the macros of a generated program in its text, for the form written out by hand. Knows what the generator writes,
//! not all of Rust: names of macros are unique in the program, an `expr` ends at the next `,`, `;` or `=>`, a `ty` also at `=`,
//! `{` and `|`, and a local of a macro is renamed if an argument mentions its name or if it stays visible at the call.
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// A token with the white space and comments in front of it, or an argument that stays one operand.
#[derive(Clone, Debug)]
enum Tok {
    T(String, String),
    G(String, Vec<Tok>),
}
use Tok::*;
impl Tok {
    fn s(&self) -> &str {
        match self {
            T(_, s) => s,
            G(_, v) => v.first().map_or("", |t| t.s()),
        }
    }
    fn is(&self, x: &str) -> bool {
        matches!(self, T(_, s) if s == x)
    }
    fn ws(&self) -> &String {
        match self { T(w, _) | G(w, _) => w }
    }
    fn ws_mut(&mut self) -> &mut String {
        match self { T(w, _) | G(w, _) => w }
    }
}

const PUNCT: [&str; 25] = ["<<=", ">>=", "..=", "&&", "||", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "^=", "&=", "|=", "<<", ">>", "->", "=>", "::", "..", "'", "\""];

fn tokens(s: &str) -> Vec<Tok> {
    let b = s.as_bytes();
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let (mut v, mut i) = (vec![], 0);
    loop {
        let w = i;
        while i < b.len() {
            if b[i].is_ascii_whitespace() {
                i += 1;
            } else if b[i..].starts_with(b"//") && !b[i..].starts_with(b"///") {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            } else {
                break;
            }
        }
        let from = i;
        if i == b.len() {
            v.push(T(s[w..].into(), String::new()));
            return v;
        }
        let quote = if b[i] == b'"' || b[i] == b'b' && b.get(i + 1) == Some(&b'"') { b'"' } else if b[i] == b'\'' && (b[i + 1] == b'\\' || !b[i + 1].is_ascii() || b[i + 2] == b'\'') || b[i] == b'b' && b.get(i + 1) == Some(&b'\'') { b'\'' } else { 0 };
        if b[i..].starts_with(b"///") {
            // A doc comment is an attribute.
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if quote != 0 {
            i += 1 + (b[i] == b'b') as usize;
            while b[i] != quote {
                i += 1 + (b[i] == b'\\') as usize;
            }
            i += 1;
        } else if word(b[i]) || b[i] == b'\'' {
            i += 1;
            while i < b.len() && word(b[i]) {
                i += 1;
            }
        } else {
            i += PUNCT.iter().find(|p| s[i..].starts_with(**p)).map_or(1, |p| p.len());
        }
        v.push(T(s[w..from].into(), s[from..i].into()));
    }
}
fn open(t: &Tok) -> bool {
    matches!(t, T(_, s) if matches!(s.as_str(), "(" | "[" | "{"))
}
fn close(t: &Tok) -> bool {
    matches!(t, T(_, s) if matches!(s.as_str(), ")" | "]" | "}"))
}
/// The index of the partner of the bracket at `i`.
fn partner(v: &[Tok], i: usize) -> usize {
    let mut d = 0;
    for j in i..v.len() {
        d += open(&v[j]) as i32 - close(&v[j]) as i32;
        if d == 0 {
            return j;
        }
    }
    panic!("no partner of {:?}", v[i])
}

#[derive(Debug)]
enum P {
    Tok(String),
    Var(String, String),
    Group(String, Vec<P>),
    Rep(Vec<P>, Option<String>, char),
}
#[derive(Debug)]
enum Q {
    Tok(Tok),
    Var(String, String),
    Rep(String, Vec<Q>, Option<String>),
}
#[derive(Clone, Debug)]
enum B {
    One(Vec<Tok>, bool),
    Many(Vec<B>),
}
type Binds = HashMap<String, B>;
struct Arm {
    pat: Vec<P>,
    body: Vec<Q>,
    indent: usize,
    vars: Vec<String>,
    /// Locals of the body, and whether one is declared outside of any braces.
    locals: HashSet<String>,
    leaks: bool,
}

fn name(t: &Tok) -> bool {
    matches!(t, T(_, s) if s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_'))
}
/// What follows `$( .. )`: a separator and the operator. Returns the number of tokens too.
fn repeat(v: &[Tok]) -> (Option<String>, char, usize) {
    match v[0].s() {
        s @ ("*" | "+" | "?") => (None, s.chars().next().unwrap(), 1),
        s => (Some(s.into()), v[1].s().chars().next().unwrap(), 2),
    }
}
fn matcher(v: &[Tok], vars: &mut Vec<String>) -> Vec<P> {
    let (mut r, mut i) = (vec![], 0);
    while i < v.len() {
        if v[i].is("$") && v[i + 1].is("(") {
            let j = partner(v, i + 1);
            let p = matcher(&v[i + 2..j], vars);
            let (sep, op, n) = repeat(&v[j + 1..]);
            r.push(P::Rep(p, sep, op));
            i = j + 1 + n;
        } else if v[i].is("$") {
            vars.push(v[i + 1].s().into());
            r.push(P::Var(v[i + 1].s().into(), v[i + 3].s().into()));
            i += 4;
        } else if open(&v[i]) {
            let j = partner(v, i);
            r.push(P::Group(v[i].s().into(), matcher(&v[i + 1..j], vars)));
            i = j + 1;
        } else {
            r.push(P::Tok(v[i].s().into()));
            i += 1;
        }
    }
    r
}
fn body(v: &[Tok], vars: &[String]) -> Vec<Q> {
    let (mut r, mut i) = (vec![], 0);
    while i < v.len() {
        if v[i].is("$") && v[i + 1].is("(") {
            let j = partner(v, i + 1);
            let (sep, _, n) = repeat(&v[j + 1..]);
            r.push(Q::Rep(v[i].ws().clone(), body(&v[i + 2..j], vars), sep));
            i = j + 1 + n;
        } else if v[i].is("$") && v[i + 1].is("crate") {
            r.push(Q::Tok(T(v[i].ws().clone(), "crate".into())));
            i += 2;
        } else if v[i].is("$") && vars.iter().any(|x| x == v[i + 1].s()) {
            r.push(Q::Var(v[i].ws().clone(), v[i + 1].s().into()));
            i += 2;
        } else {
            r.push(Q::Tok(v[i].clone()));
            i += 1;
        }
    }
    r
}
/// Names bound by `let`, `for`, closures and the patterns of arms.
fn locals(v: &[Tok]) -> (HashSet<String>, bool) {
    let mut r = HashSet::new();
    let (mut leaks, mut d) = (false, 0);
    let mut take = |v: &[Tok]| for (i, t) in v.iter().enumerate() {
        if name(t) && t.s().starts_with(|c: char| c.is_ascii_lowercase()) && !["mut", "ref", "if"].contains(&t.s()) && !(i > 0 && v[i - 1].is("$")) {
            r.insert(t.s().to_string());
        }
    };
    for i in 0..v.len() {
        d += (v[i].is("{")) as i32 - (v[i].is("}")) as i32;
        let end = |s: &[&str]| (i + 1..v.len()).find(|&j| s.contains(&v[j].s())).unwrap_or(i + 1);
        match v[i].s() {
            "let" => { take(&v[i + 1..end(&["=", ":", ";"])]); leaks |= d == 0 }
            "for" if i > 0 && v[i + 2..].first().is_some_and(|t| t.is("in")) => take(&v[i + 1..i + 2]),
            "|" if i > 0 && matches!(v[i - 1].s(), "(" | "," | "=" | "move") => take(&v[i + 1..end(&["|", ":"])]),
            "=>" if i > 0 && v[i - 1].is(")") => {
                let j = (0..i - 1).rev().find(|&j| v[j].is("(")).unwrap();
                take(&v[j + 1..i - 1]);
            }
            "=>" if i > 1 && name(&v[i - 1]) && matches!(v[i - 2].s(), "," | "{" | "}") => take(&v[i - 1..i]),
            _ => {}
        }
    }
    (r, leaks)
}
fn indent_of(ws: &str) -> Option<usize> {
    ws.rfind('\n').map(|i| ws.len() - i - 1)
}
fn arms(v: &[Tok]) -> Vec<Arm> {
    let (mut r, mut i) = (vec![], 0);
    while i < v.len() {
        let j = partner(v, i);
        let k = partner(v, j + 2);
        let mut vars = vec![];
        let pat = matcher(&v[i + 1..j], &mut vars);
        let b = &v[j + 3..k];
        let (l, leaks) = locals(b);
        r.push(Arm { pat, body: body(b, &vars), indent: b.first().and_then(|t| indent_of(t.ws())).or(indent_of(v[i].ws())).unwrap_or(0), vars, locals: l, leaks });
        i = k + 1;
        if i < v.len() && v[i].is(";") {
            i += 1;
        }
    }
    r
}

/// The index after the token, group or list of type arguments at `i` of an expression.
fn skip(v: &[Tok], i: usize) -> usize {
    if open(&v[i]) {
        return partner(v, i) + 1;
    }
    let operand = i == 0 || matches!(v[i - 1].s(), "::" | "," | "(" | "=" | "+" | "-" | "*" | "/" | "%" | "^" | "&" | "|" | "&&" | "||" | "!");
    let (mut j, mut d) = (i, 0);
    while operand && v[i].is("<") && j < v.len() {
        d += v[j].is("<") as i32 - v[j].is(">") as i32 - 2 * v[j].is(">>") as i32;
        j = if open(&v[j]) { partner(v, j) + 1 } else { j + 1 };
        if d <= 0 {
            return j;
        }
    }
    i + 1
}
/// End of a fragment that starts at `i`.
fn fragment(v: &[Tok], i: usize, kind: &str) -> Option<usize> {
    let t = v.get(i)?;
    let until = |stop: &[&str], angles: bool| {
        let (mut j, mut d) = (i, 0);
        while j < v.len() && (d > 0 || !stop.contains(&v[j].s())) {
            if angles {
                d += v[j].is("<") as i32 - v[j].is(">") as i32 - 2 * v[j].is(">>") as i32;
            }
            j = if angles && !open(&v[j]) { j + 1 } else { skip(v, j) };
        }
        (j > i).then_some(j)
    };
    match kind {
        "expr" => until(&[",", ";", "=>"], false),
        "ty" => until(&[",", ";", "=>", "=", "{", "|", ":"], true),
        "pat" => until(&[",", "=>", "=", "if"], false),
        "meta" => Some(v.len()),
        "block" => t.is("{").then(|| partner(v, i) + 1),
        "ident" => name(t).then_some(i + 1),
        "lifetime" => (t.s().starts_with('\'') && !t.s().ends_with('\'')).then_some(i + 1),
        "literal" => {
            let j = i + t.is("-") as usize;
            v.get(j).filter(|t| t.s().starts_with(|c: char| c.is_ascii_digit() || c == '"' || c == '\'') || t.s().starts_with("b'") || t.s().starts_with("b\"") || t.is("true") || t.is("false")).map(|_| j + 1)
        }
        "vis" => Some(if !t.is("pub") { i } else if v.get(i + 1).is_some_and(|t| t.is("(")) { partner(v, i + 1) + 1 } else { i + 1 }),
        "tt" => Some(if open(t) { partner(v, i) + 1 } else { i + 1 }),
        _ => panic!("fragment {kind}"),
    }
}
fn doc(t: &Tok) -> bool {
    t.s().starts_with("///")
}
fn try_match(p: &[P], v: &[Tok], mut i: usize, b: &mut Binds) -> Option<usize> {
    let mut p = p.iter();
    while let Some(q) = p.next() {
        match q {
            P::Tok(s) if s == "#" && v.get(i).is_some_and(doc) => {
                let Some(P::Group(_, m)) = p.next() else { return None };
                let P::Var(n, _) = &m[0] else { return None };
                b.insert(n.clone(), B::One(vec![v[i].clone()], false));
                i += 1;
            }
            P::Tok(s) => {
                if !v.get(i)?.is(s) {
                    return None;
                }
                i += 1;
            }
            P::Var(n, k) => {
                if k == "vis" && i == v.len() {
                    b.insert(n.clone(), B::One(vec![], false));
                    continue;
                }
                let j = fragment(v, i, k)?;
                b.insert(n.clone(), B::One(v[i..j].to_vec(), matches!(k.as_str(), "expr" | "ty" | "pat")));
                i = j;
            }
            P::Group(o, p) => {
                if !v.get(i)?.is(o) {
                    return None;
                }
                let j = partner(v, i);
                if try_match(p, &v[i + 1..j], 0, b)? != j - i - 1 {
                    return None;
                }
                i = j + 1;
            }
            P::Rep(p, sep, op) => {
                let mut rounds: Vec<Binds> = vec![];
                loop {
                    let mut j = i;
                    if let (Some(s), false) = (sep, rounds.is_empty()) {
                        if !v.get(j).is_some_and(|t| t.is(s)) {
                            break;
                        }
                        j += 1;
                    }
                    let mut c = Binds::new();
                    match try_match(p, v, j, &mut c) {
                        Some(k) if k > j => i = k,
                        _ => break,
                    }
                    rounds.push(c);
                    if *op == '?' {
                        break;
                    }
                }
                if *op == '+' && rounds.is_empty() {
                    return None;
                }
                let mut names = vec![];
                bound(p, &mut names);
                for n in names {
                    b.insert(n.clone(), B::Many(rounds.iter().map(|r| r[&n].clone()).collect()));
                }
            }
        }
    }
    Some(i)
}
fn bound(p: &[P], out: &mut Vec<String>) {
    for p in p {
        match p {
            P::Var(n, _) => out.push(n.clone()),
            P::Group(_, p) | P::Rep(p, ..) => bound(p, out),
            P::Tok(_) => {}
        }
    }
}

fn shift(ws: &str, by: isize) -> String {
    match by {
        0 => ws.into(),
        1.. => ws.replace('\n', &format!("\n{:1$}", "", by as usize)),
        _ => {
            let mut r = String::new();
            for (i, l) in ws.split('\n').enumerate() {
                if i > 0 {
                    r.push('\n');
                    r.push_str(&l[l.len().min((-by) as usize).min(l.len() - l.trim_start().len())..]);
                } else {
                    r.push_str(l);
                }
            }
            r
        }
    }
}
struct Tr<'a> {
    rename: &'a dyn Fn(&str) -> Option<String>,
}
impl Tr<'_> {
    fn body(&self, q: &[Q], b: &Binds, by: isize, out: &mut Vec<Tok>) {
        let mut q = q.iter();
        while let Some(x) = q.next() {
            match x {
                Q::Tok(T(w, s)) => {
                    // A field or a method is no local.
                    let field = out.last().is_some_and(|t| t.is("."));
                    out.push(T(shift(w, by), (self.rename)(s).filter(|_| !field).unwrap_or(s.clone())));
                }
                Q::Tok(_) => unreachable!(),
                Q::Var(w, n) => {
                    let B::One(v, opaque) = &b[n] else { panic!("{n} repeats") };
                    let mut v = v.clone();
                    if v.first().is_some_and(doc) {
                        // Without the `#[` and `]` around it.
                        out.pop();
                        *v[0].ws_mut() = out.pop().unwrap().ws().clone();
                        out.append(&mut v);
                        q.next();
                        continue;
                    }
                    let Some(f) = v.first_mut() else { continue };
                    let own = std::mem::take(f.ws_mut());
                    let w = if own.contains("//") { own } else { shift(w, by) };
                    if *opaque {
                        // One that is passed on stays what it was.
                        out.push(match &v[..] { [G(_, v)] => G(w, v.clone()), _ => G(w, v) });
                    } else {
                        *v[0].ws_mut() = w;
                        out.extend(v);
                    }
                }
                Q::Rep(w, q, sep) => {
                    let mut names = vec![];
                    used(q, &mut names);
                    let n = names.iter().find_map(|n| if let Some(B::Many(v)) = b.get(*n) { Some(v.len()) } else { None }).expect("nothing repeats");
                    let inner = q.first().map_or(false, |q| match q { Q::Tok(t) => t.ws().contains('\n'), Q::Var(w, _) | Q::Rep(w, ..) => w.contains('\n') });
                    for i in 0..n {
                        let mut c = b.clone();
                        for n in &names {
                            if let Some(B::Many(v)) = b.get(*n) {
                                c.insert(n.to_string(), v[i].clone());
                            }
                        }
                        if let (Some(s), true) = (sep, i > 0) {
                            out.push(T(String::new(), s.clone()));
                        }
                        let at = out.len();
                        self.body(q, &c, if inner { by - 4 } else { by }, out);
                        if !inner && out.len() > at {
                            let w = shift(w, by);
                            let w = if i > 0 && w.is_empty() { " ".into() } else { w };
                            let f = out[at].ws_mut();
                            if !f.contains("//") { *f = w; }
                        }
                    }
                }
            }
        }
    }
}
fn used<'a>(q: &'a [Q], out: &mut Vec<&'a str>) {
    for q in q {
        match q {
            Q::Var(_, n) => out.push(n),
            Q::Rep(_, q, _) => used(q, out),
            Q::Tok(_) => {}
        }
    }
}

/// Whether `v` has to stand in parentheses between these two tokens.
fn parens(v: &[Tok], prev: &str, next: &str) -> bool {
    let mut i = 0;
    // Statements and items are no operand.
    while i < v.len() && !v[i].is(";") {
        i = if open(&v[i]) { partner(v, i) + 1 } else { i + 1 };
    }
    if v.len() < 2 || i < v.len() || doc(&v[0]) || matches!(v[0].s(), "pub" | "impl" | "struct" | "enum" | "trait" | "fn" | "const" | "#" | "let") {
        return false;
    }
    let before = matches!(prev, "" | "(" | "[" | "{" | "}" | "," | ";" | "=" | "=>" | "return" | "+=" | "-=" | "*=" | "^=" | "|=" | "&=" | "in" | "if" | "while" | "match");
    let after = matches!(next, "" | ")" | "]" | "}" | "," | ";" | "{" | "=>");
    if matches!(v[0].s(), "{" | "if" | "match" | "unsafe") && v[v.len() - 1].is("}") {
        return !after;
    }
    let (mut op, mut i) = (matches!(v[0].s(), "-" | "!" | "*" | "&" | "|" | "||" | "move" | "return"), 0);
    while i < v.len() && !op {
        if open(&v[i]) {
            i = partner(v, i);
        } else if i > 0 && !v[i - 1].is("::") && matches!(v[i].s(), "+" | "-" | "*" | "/" | "%" | "^" | "&" | "|" | "<<" | ">>" | "&&" | "||" | "==" | "!=" | "<" | ">" | "<=" | ">=" | "as" | "=" | ".." | "..=") {
            op = true;
        }
        i += 1;
    }
    op && !(before && after)
}

#[derive(Default)]
struct Ex {
    defs: HashMap<String, Rc<Vec<Arm>>>,
    count: usize,
    depth: usize,
}
impl Ex {
    fn quoted(v: &[Tok]) -> String {
        let s = v.iter().enumerate().map(|(i, t)| format!("{}{}", if i > 0 && !t.ws().is_empty() { " " } else { "" }, t.s())).collect::<String>();
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
    }
    fn builtin(&mut self, n: &str, a: &[Tok], ind: usize) -> Option<Vec<Tok>> {
        let split = || {
            let (mut v, mut from, mut i) = (vec![], 0, 0);
            while i < a.len() {
                if a[i].is(",") {
                    v.push(a[from..i].to_vec());
                    from = i + 1;
                }
                i = skip(a, i);
            }
            if from < a.len() { v.push(a[from..].to_vec()) }
            v
        };
        let group = |v: Vec<Tok>| -> Tok { let mut v = v; if v.len() == 1 { if let G(_, w) = &v[0] { v = w.clone() } } *v[0].ws_mut() = String::new(); G(" ".into(), v) };
        let t = |s: &str| tokens(s).into_iter().filter(|t| !t.s().is_empty()).collect::<Vec<_>>();
        let fail = format!(" {{\n{0:1$}crate::stop();\n{0:2$}}}", "", ind + 4, ind);
        Some(match n {
            "assert" | "debug_assert" => {
                let mut r = t("if !");
                let mut c = group(split().swap_remove(0));
                *c.ws_mut() = String::new();
                r.push(c);
                r.extend(t(&fail));
                r
            }
            "assert_eq" | "assert_ne" | "debug_assert_eq" | "debug_assert_ne" => {
                let v = split();
                let mut r = t("if");
                r.push(group(v[0].clone()));
                r.extend(t(if n.ends_with("eq") { " !=" } else { " ==" }));
                r.push(group(v[1].clone()));
                r.extend(t(&fail));
                r
            }
            "panic" | "unreachable" | "todo" | "unimplemented" => t("crate::stop()"),
            "matches" => {
                let v = split();
                let mut r = t("match");
                r.push(group(v[0].clone()));
                r.extend(t(" {"));
                let mut p = a[v[0].len() + 1..].to_vec();
                *p[0].ws_mut() = format!("\n{:1$}", "", ind + 4);
                r.extend(p);
                r.extend(t(&format!(" => true,\n{0:1$}_ => false,\n{0:2$}}}", "", ind + 4, ind)));
                r
            }
            "stringify" => vec![T(String::new(), Ex::quoted(a))],
            "concat" => {
                let mut s = String::new();
                for p in split() {
                    let p = self.run(p, ind);
                    let x = p[0].s();
                    s += x.strip_prefix('"').and_then(|x| x.strip_suffix('"')).unwrap_or(x);
                }
                vec![T(String::new(), format!("\"{s}\""))]
            }
            "cfg" if a[0].is("debug_assertions") => t("true"),
            _ => return None,
        })
    }
    fn call(&mut self, n: &str, a: &[Tok], ind: usize, statement: bool) -> Vec<Tok> {
        let Some(arms) = self.defs.get(n).cloned() else {
            return self.builtin(n, a, ind).unwrap_or_else(|| panic!("no macro {n}"));
        };
        for arm in arms.iter() {
            let mut b = Binds::new();
            if try_match(&arm.pat, a, 0, &mut b) != Some(a.len()) {
                continue;
            }
            debug_assert!(arm.vars.iter().all(|v| b.contains_key(v)));
            fn idents<'a>(v: &'a [Tok], s: &mut HashSet<&'a str>) {
                for t in v { match t { T(_, x) => { s.insert(x); } G(_, v) => idents(v, s) } }
            }
            let mut s = HashSet::new();
            idents(a, &mut s);
            self.count += 1;
            let k = self.count;
            let all = statement && arm.leaks;
            let rename = |x: &str| (arm.locals.contains(x) && (all || s.contains(x))).then(|| format!("{x}_m{k}"));
            let mut out = vec![];
            let by = ind as isize - arm.indent as isize;
            Tr { rename: &rename }.body(&arm.body, &b, by, &mut out);
            return out;
        }
        panic!("no arm of {n} fits {}", a.iter().map(|t| format!(" {}", t.s())).collect::<String>())
    }
    /// Expands everything in `v`, whose first line is indented by `ind`.
    fn run(&mut self, v: Vec<Tok>, mut ind: usize) -> Vec<Tok> {
        let mut out: Vec<Tok> = Vec::with_capacity(v.len());
        let mut i = 0;
        let put = |out: &mut Vec<Tok>, r: Vec<Tok>, ws: String, next: &str| {
            let p = parens(&r, out.last().map_or("", |t| t.s()), next);
            if p {
                out.push(T(ws.clone(), "(".into()));
            }
            for (i, mut t) in r.into_iter().enumerate() {
                if i == 0 {
                    *t.ws_mut() = if p { String::new() } else { ws.clone() };
                }
                out.push(t);
            }
            if p {
                out.push(T(String::new(), ")".into()));
            }
        };
        while i < v.len() {
            if let Some(n) = indent_of(v[i].ws()) {
                ind = n;
            }
            if let G(w, x) = &v[i] {
                let mut x = x.clone();
                if let Some(f) = x.first_mut() { *f.ws_mut() = String::new() }
                let r = self.run(x, ind);
                put(&mut out, r, w.clone(), v.get(i + 1).map_or("", |t| t.s()));
                i += 1;
                continue;
            }
            let call = name(&v[i]) && v.get(i + 1).is_some_and(|t| t.is("!") && t.ws().is_empty());
            if call && v[i].is("macro_rules") {
                let j = partner(&v, i + 3);
                self.defs.insert(v[i + 2].s().into(), Rc::new(arms(&v[i + 4..j])));
                // The attribute in front, if there is one, goes too.
                while out.last().is_some_and(|t| t.is("]")) {
                    let k = (0..out.len()).rev().find(|&k| out[k].is("#")).unwrap();
                    out.truncate(k);
                }
                i = j + 1;
                if i < v.len() && v[i].is(";") { i += 1 }
                continue;
            }
            if call && v.get(i + 2).is_some_and(open) {
                let j = partner(&v, i + 2);
                let mut ws = v[i].ws().clone();
                if out.last().is_some_and(|t| t.is("::")) {
                    out.pop();
                    ws = out.pop().unwrap().ws().clone();
                }
                let prev = out.last().map_or("", |t| t.s()).to_string();
                let next = v.get(j + 1).map_or("", |t| t.s()).to_string();
                let start = matches!(prev.as_str(), "" | "{" | "}" | ";");
                let statement = start && (next == ";" || v[j].is("}"));
                let r = self.call(v[i].s(), &v[i + 3..j], ind, statement);
                self.depth += 1;
                assert!(self.depth <= 128, "endless recursion in {}", v[i].s());
                let r = self.run(r, ind);
                self.depth -= 1;
                i = j + 1;
                let drop = next == ";" && start && r.last().map_or(true, |t| t.is(";") || t.is("}") && matches!(r[0].s(), "if" | "for" | "while"));
                let items = start && r.last().is_some_and(|t| t.is("}")) && (doc(&r[0]) || matches!(r[0].s(), "pub" | "impl" | "struct" | "enum" | "fn" | "const" | "#"));
                put(&mut out, r, ws, &next);
                if drop || items && next == ";" {
                    i += 1;
                }
                continue;
            }
            out.push(v[i].clone());
            i += 1;
        }
        out
    }
}

pub fn expand(text: &str) -> String {
    let v = Ex::default().run(tokens(text), 0);
    let mut s = String::with_capacity(text.len() * 5 / 4);
    for t in v {
        let T(w, x) = t else { unreachable!() };
        s += &w;
        s += &x;
    }
    // Definitions leave empty lines behind.
    let mut r = String::with_capacity(s.len());
    let mut blank = 0;
    for l in s.lines() {
        blank = if l.trim().is_empty() { blank + 1 } else { 0 };
        if blank < 2 {
            r += l.trim_end();
            r.push('\n');
        }
    }
    r
}
