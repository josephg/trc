use super::defs::{self, Def, ItemDef, Names, Pool, A};
use super::Cfg;
use crate::ast::S;
use crate::rng::Rng;
use std::collections::HashSet;
use std::rc::Rc;

const T64: S = "u64";
const T32: S = "u32";
const TS: S = "usize";
const MAX_COST: u64 = 4000;

#[derive(Clone)]
struct Var {
    name: String,
    ty: S,
    /// A `u64` that may be changed.
    acc: bool,
}
struct Func {
    path: String,
    params: Vec<S>,
    cost: u64,
}
/// What a module still has to call.
enum Todo {
    Op(usize),
    Stmt(usize),
    /// Text of a call that is a `u64` operand; `#` stands for a variable or literal.
    Text(Rc<str>),
}
struct Gen {
    rng: Rng,
    used: HashSet<S>,
    vars: Vec<Var>,
    funcs: Vec<Func>,
    out: String,
    cost: u64,
    mult: u64,
    pool: Pool,
    /// Bounds the nesting of calls in arguments.
    nest: usize,
}

fn code(s: &str) -> usize {
    s.lines().filter(|l| !l.trim().is_empty() && !l.trim().starts_with("//")).count()
}

impl Gen {
    fn names(&mut self) -> Names<'_> {
        Names { rng: &mut self.rng, used: &mut self.used }
    }
    fn var(&mut self, ty: S) -> Option<String> {
        let v: Vec<&Var> = self.vars.iter().filter(|v| v.ty == ty).collect();
        (!v.is_empty()).then(|| v[v.len() - 1 - self.rng.zipf(v.len())].name.clone())
    }
    fn local(&mut self) -> String {
        for i in 0.. {
            let mut s = self.names().words(1)[0].to_string();
            if i > 6 {
                s = format!("{s}{}", self.rng.range(2, 99));
            }
            if self.vars.iter().all(|v| v.name != s) {
                return s;
            }
        }
        unreachable!()
    }
    /// An operand of an integer type: any text that may stand between commas.
    fn num(&mut self, ty: S, d: usize) -> String {
        let Some(a) = self.var(ty) else { return format!("{}{ty}", self.rng.range(1, 99)) };
        if d == 0 || self.rng.pct(35) {
            return if self.rng.pct(75) { a } else { format!("{}{ty}", self.rng.range(1, 99)) };
        }
        let b = self.num(ty, 0);
        match self.rng.below(9) {
            0 => format!("{a}.wrapping_add({b})"),
            1 => format!("{a}.wrapping_mul({b})"),
            2 => format!("{a} ^ {b}"),
            3 => format!("({a} | {b}) >> {}", self.rng.range(1, 9)),
            4 => format!("{a} % {}", self.rng.range(3, 999)),
            5 if ty == T64 => {
                let i = self.num(TS, 0);
                format!("crate::TABLE[({i}) & 15]")
            }
            6 if ty == T64 => self.call().unwrap_or(a),
            7 if ty == T64 && self.nest < 2 => {
                let i = self.rng.below(self.pool.ops.len());
                self.op(i)
            }
            _ => format!("{a} & {}", self.rng.range(15, 4095)),
        }
    }
    fn any(&mut self, d: usize) -> String {
        let t = self.rng.pick(&[T64, T64, T32, TS]);
        self.num(t, d)
    }
    fn call(&mut self) -> Option<String> {
        if self.funcs.is_empty() {
            return None;
        }
        let i = self.funcs.len() - 1 - self.rng.zipf(self.funcs.len());
        let c = self.funcs[i].cost * self.mult;
        if self.cost + c > MAX_COST {
            return None;
        }
        self.cost += c;
        let p = self.funcs[i].params.clone();
        let a: Vec<String> = p.iter().map(|t| self.num(t, 0)).collect();
        Some(format!("{}({})", self.funcs[i].path, a.join(", ")))
    }
    fn cond(&mut self) -> String {
        let t = self.rng.pick(&[T64, T32, TS]);
        let a = self.num(t, 1);
        match self.rng.below(5) {
            0 => format!("({a}) & 1 == {}", self.rng.below(2)),
            1 => format!("matches!(({a}) % 32, 1..=9 | {})", self.rng.range(10, 31)),
            2 if !self.pool.pats.is_empty() => format!("matches!(({a}) % 100, {}!())", self.pool.pats[self.rng.below(self.pool.pats.len())].name),
            3 => format!("({a}) % 64 != {}", self.rng.range(0, 63)),
            _ => format!("({a}) % 1000 > {}", self.rng.range(0, 999)),
        }
    }
    fn arguments(&mut self, args: &[A], more: usize) -> (Vec<String>, Option<String>) {
        self.nest += 1;
        let mut new = None;
        let mut v = vec![];
        let n = args.len() + if more > 0 { self.rng.below(more + 1) } else { 0 };
        for i in 0..n {
            let s = match args[i.min(args.len() - 1)] {
                A::Num => self.any(1),
                A::Cond => self.cond(),
                A::Acc => self.vars.iter().rev().find(|v| v.acc).unwrap().name.clone(),
                A::New => {
                    let n = self.local();
                    new = Some(n.clone());
                    n
                }
                A::Lit => defs::literal(&mut self.rng),
            };
            v.push(s);
        }
        self.nest -= 1;
        (v, new)
    }
    fn op(&mut self, i: usize) -> String {
        self.cost += 20 * self.mult;
        let (args, more, name) = (self.pool.ops[i].args.clone(), self.pool.ops[i].more, self.pool.ops[i].name);
        let (a, _) = self.arguments(&args, more);
        format!("{name}!({})", a.join(", "))
    }
    fn line(&mut self, ind: usize, s: &str) {
        let w = format!("{:1$}", "", ind);
        // Long calls are broken like rustfmt does, one argument per line.
        if s.len() + ind > 100 {
            if let Some((head, args, tail)) = split(s) {
                self.out += &format!("{w}{head}\n");
                // Macros may not take a last comma, and rustfmt adds none.
                let last = if head.ends_with("!(") { args.len() - 1 } else { args.len() };
                for (i, a) in args.iter().enumerate() {
                    self.out += &format!("{w}    {a}{}\n", if i < last { "," } else { "" });
                }
                self.out += &format!("{w}{tail}\n");
                return;
            }
        }
        self.out += &w;
        self.out += s;
        self.out.push('\n');
    }
    /// A plain statement, to have some of the usual code around the calls.
    fn plain(&mut self, ind: usize) {
        match self.rng.below(9) {
            0..=3 => {
                let t = self.rng.pick(&[T64, T32, TS]);
                let e = self.num(t, 1);
                let n = self.local();
                self.line(ind, &format!("let {n} = {e};"));
                self.vars.push(Var { name: n, ty: t, acc: false });
            }
            4 => {
                let acc = self.vars.iter().rev().find(|v| v.acc).unwrap().name.clone();
                let e = self.any(1);
                self.line(ind, &format!("{acc} ^= ({e}) as u64;"));
            }
            5 => {
                let c = self.cond();
                let acc = self.vars.iter().rev().find(|v| v.acc).unwrap().name.clone();
                let e = self.num(T64, 1);
                self.line(ind, &format!("if {c} {{"));
                self.line(ind + 4, &format!("{acc} = {e};"));
                self.line(ind, "}");
            }
            6 => {
                let e = self.num(T64, 1);
                let n = self.rng.range(3, 200);
                let kind = self.rng.pick(&["assert!", "debug_assert!"]);
                self.line(ind, &format!("{kind}(({e}) % {n} < {n}, \"out of range\");"));
            }
            7 => {
                let e = self.num(T32, 1);
                let kind = self.rng.pick(&["assert_eq!", "debug_assert_eq!"]);
                self.line(ind, &format!("{kind}(({e}) & 1 | 1, 1);"));
            }
            _ => {
                let acc = self.vars.iter().rev().find(|v| v.acc).unwrap().name.clone();
                let (e, x, y) = (self.num(T64, 1), self.num(T64, 1), self.num(T64, 1));
                let m = self.rng.pick(&["unreachable!()", "unreachable!(\"two bits\")", "panic!(\"no such case\")", "todo!()"]);
                self.line(ind, &format!("{acc} = match ({e}) & 1 {{"));
                self.line(ind + 4, &format!("0 => {x},"));
                self.line(ind + 4, &format!("1 => {y},"));
                self.line(ind + 4, &format!("_ => {m},"));
                self.line(ind, "};");
            }
        }
    }
    /// A fn that makes some of the calls.
    fn func(&mut self, todo: &mut Vec<Todo>, module: S) {
        let name = self.names().f();
        self.vars.clear();
        self.cost = 5;
        self.mult = 1;
        let params: Vec<S> = (0..1 + self.rng.below(3)).map(|_| self.rng.pick(&[T64, T32, TS])).collect();
        let mut ps = vec![];
        for &ty in &params {
            let n = self.local();
            ps.push(format!("{n}: {ty}"));
            self.vars.push(Var { name: n, ty, acc: false });
        }
        self.line(0, &format!("pub fn {name}({}) -> u64 {{", ps.join(", ")));
        let e = self.num(T64, 1);
        let acc = self.local();
        self.line(4, &format!("let mut {acc} = {e};"));
        self.vars.push(Var { name: acc.clone(), ty: T64, acc: true });
        let mut block = None;
        for _ in 0..2 + self.rng.below(5) {
            if self.rng.pct(60) {
                self.plain(4 + 4 * block.is_some() as usize);
            }
            if block.is_none() && self.rng.pct(20) {
                block = Some(self.vars.len());
                if self.rng.pct(50) {
                    let c = self.cond();
                    self.line(4, &format!("if {c} {{"));
                } else {
                    let i = self.local();
                    let n = self.rng.range(2, 5);
                    self.line(4, &format!("for {i} in 0..{n}usize {{"));
                    self.vars.push(Var { name: i, ty: TS, acc: false });
                    self.mult = n as u64;
                }
            }
            let ind = 4 + 4 * block.is_some() as usize;
            match todo.pop() {
                None => {
                    self.plain(ind);
                }
                Some(Todo::Stmt(i)) => {
                    let (args, more, name) = (self.pool.stmts[i].args.clone(), self.pool.stmts[i].more, self.pool.stmts[i].name);
                    self.cost += 60 * self.mult;
                    let (a, new) = self.arguments(&args, more);
                    self.line(ind, &format!("{name}!({});", a.join(", ")));
                    self.vars.extend(new.map(|name| Var { name, ty: T64, acc: true }));
                }
                Some(t) => {
                    let e = match t {
                        Todo::Op(i) => self.op(i),
                        Todo::Text(s) => {
                            self.cost += 20 * self.mult;
                            let mut r = String::new();
                            for (i, p) in s.split('#').enumerate() {
                                if i > 0 {
                                    let v = self.var(T64).unwrap();
                                    r += &if self.rng.pct(60) { v } else { self.rng.range(1, 99).to_string() };
                                }
                                r += p;
                            }
                            r
                        }
                        Todo::Stmt(_) => unreachable!(),
                    };
                    let a = self.vars.iter().rev().find(|v| v.acc).unwrap().name.clone();
                    match self.rng.below(5) {
                        0 | 1 => {
                            let n = self.local();
                            self.line(ind, &format!("let {n}: u64 = {e};"));
                            self.vars.push(Var { name: n, ty: T64, acc: false });
                        }
                        2 => self.line(ind, &format!("{a} = crate::mix({a}, {e});")),
                        3 => self.line(ind, &format!("{a} ^= {e} >> 1;")),
                        _ => self.line(ind, &format!("{a} = {e};")),
                    }
                }
            }
            if let (Some(n), true) = (block, self.rng.pct(50)) {
                self.line(4, "}");
                self.vars.truncate(n);
                self.mult = 1;
                block = None;
            }
        }
        if let Some(n) = block {
            self.line(4, "}");
            self.vars.truncate(n);
            self.mult = 1;
        }
        let e = self.num(T64, 0);
        self.line(4, &format!("{acc} ^ {e}"));
        self.out += "}\n\n";
        self.funcs.push(Func { path: format!("crate::{module}::{name}"), params, cost: self.cost });
    }
    fn macros(&mut self, uses: usize, todo: &mut Vec<Todo>) -> (Vec<ItemDef>, Def) {
        self.pool = Pool::default();
        for i in 0..4 {
            let d = {
                let inner = (i > 0).then(|| self.pool.ops.pop().unwrap());
                let d = defs::op(&mut Names { rng: &mut self.rng, used: &mut self.used }, inner.as_ref());
                self.pool.ops.extend(inner);
                d
            };
            self.pool.ops.push(d);
        }
        for _ in 0..3 {
            let d = defs::stmt(&mut self.names());
            self.pool.stmts.push(d);
        }
        let d = defs::pat(&mut self.names());
        self.pool.pats.push(d);
        let ty = defs::ty(&mut self.names());
        let items = vec![defs::item(&mut self.names()), defs::item(&mut self.names())];
        let mut texts: Vec<String> = self.pool.ops.iter().chain(&self.pool.stmts).chain(&self.pool.pats).chain([&ty]).map(|d| d.text.clone()).collect();
        for d in &items {
            texts.push(d.text.clone());
        }
        for i in 0..uses {
            for k in 0..self.pool.ops.len() {
                todo.push(Todo::Op(k));
            }
            for k in 0..self.pool.stmts.len() {
                todo.push(Todo::Stmt(k));
            }
            let _ = i;
        }
        // A token muncher.
        let (n, w) = { let mut g = self.names(); (g.mac(), g.words(3)) };
        let (acc, x, rest) = (w[0], w[1], w[2]);
        let k = self.rng.range(3, 99);
        texts.push(format!(
            "macro_rules! {n} {{\n    (@step ${acc}:expr;) => {{\n        ${acc}\n    }};\n    (@step ${acc}:expr; plus ${x}:tt $(${rest}:tt)*) => {{\n        {n}!(@step ${acc}.wrapping_add(${x} as u64); $(${rest})*)\n    }};\n    (@step ${acc}:expr; times ${x}:tt $(${rest}:tt)*) => {{\n        {n}!(@step ${acc}.wrapping_mul(${x} as u64 | {k}); $(${rest})*)\n    }};\n    (@step ${acc}:expr; xor ${x}:tt $(${rest}:tt)*) => {{\n        {n}!(@step ${acc} ^ ${x} as u64; $(${rest})*)\n    }};\n    (${x}:tt $(${rest}:tt)*) => {{\n        {n}!(@step ${x} as u64; $(${rest})*)\n    }};\n}}\n"
        ));
        for _ in 0..uses {
            let s: String = (0..self.rng.range(1, 6)).map(|_| format!(" {} #", self.rng.pick(&["plus", "times", "xor"]))).collect();
            todo.push(Todo::Text(format!("{n}!(#{s})").into()));
        }
        // A macro that makes macros.
        let (n, w) = { let mut g = self.names(); (g.mac(), g.words(3)) };
        texts.push(format!(
            "macro_rules! {n} {{\n    (${0}:ident, ${1}:tt ${2}:literal) => {{\n        macro_rules! ${0} {{\n            ($x:expr) => {{\n                ($x as u64 & 0xffff) ${1} ${2}\n            }};\n        }}\n    }};\n}}\n",
            w[0], w[1], w[2]
        ));
        for _ in 0..uses.div_ceil(4) {
            let made = self.names().mac();
            texts.push(format!("{n}!({made}, {} {});\n", self.rng.pick(&["+", "*", "^", "|"]), self.rng.range(2, 99)));
            for _ in 0..4 {
                todo.push(Todo::Text(format!("{made}!(#)").into()));
            }
        }
        // A list with callbacks.
        let (list, sum, find) = { let mut g = self.names(); (g.mac(), g.mac(), g.mac()) };
        let entries: Vec<String> = (0..self.rng.range(4, 12)).map(|i| format!("            {} => {}", i * 3, self.rng.range(1, 999))).collect();
        let w = self.names().words(3);
        texts.push(format!("macro_rules! {list} {{\n    ($each:ident $(, $extra:expr)?) => {{\n        $each! {{\n            $($extra;)?\n{},\n        }}\n    }};\n}}\n", entries.join(",\n")));
        texts.push(format!("macro_rules! {sum} {{\n    ($(${0}:literal => ${1}:literal,)*) => {{\n        0u64 $(+ ${1})*\n    }};\n}}\n", w[0], w[1]));
        texts.push(format!("macro_rules! {find} {{\n    (${2}:expr; $(${0}:literal => ${1}:literal,)*) => {{\n        match ${2} as u64 {{\n            $(${0} => ${1}u64,)*\n            _ => 0,\n        }}\n    }};\n}}\n", w[0], w[1], w[2]).replace(&format!("${}u64", w[1]), &format!("${}", w[1])));
        for i in 0..uses {
            todo.push(Todo::Text(if i % 4 == 0 { format!("{list}!({sum})") } else { format!("{list}!({find}, #)") }.into()));
        }
        self.out += &texts.join("\n");
        self.out.push('\n');
        for i in (1..todo.len()).rev() {
            todo.swap(i, self.rng.below(i + 1));
        }
        (items, ty)
    }
    fn module(&mut self, name: S, uses: usize) -> String {
        self.out.clear();
        let mut todo = vec![];
        let (items, ty) = self.macros(uses, &mut todo);
        let mut runs = vec![];
        // Types from the type macro, in a struct whose accessors come from another.
        let (getter, strukt, make) = { let mut g = self.names(); (g.mac(), g.ty(), g.f()) };
        let f = self.names().words(uses.min(12) + 3);
        let (fields, w) = f.split_at(uses.min(12));
        self.out += &format!("macro_rules! {getter} {{\n    ($(${0}:ident),* $(,)?) => {{\n        $(\n            pub fn ${0}(&self) -> u64 {{\n                self.${0}.0\n            }}\n        )*\n    }};\n}}\n\npub struct {strukt} {{\n", w[0]);
        let mut init = String::new();
        for x in fields {
            let t = self.rng.pick(&["u8", "u16", "u32", "u64", "usize"]);
            self.out += &format!("    pub {x}: {}!({t}),\n", ty.name);
            let c = ty.text.as_str();
            let v = if c.contains("(u64, [") {
                let n: String = c.split("; ").nth(1).unwrap().chars().take_while(|c| c.is_ascii_digit()).collect();
                format!("(seed ^ {}, [seed as {t}; {n}])", self.rng.range(1, 99))
            } else if c.contains("bool") {
                format!("(seed ^ {}, (seed as {t}, 1), true)", self.rng.range(1, 99))
            } else {
                format!("(seed ^ {}, seed as {t})", self.rng.range(1, 99))
            };
            init += &format!("        {x}: {v},\n");
        }
        self.out += &format!("}}\n\nimpl {strukt} {{\n");
        for c in fields.chunks(3) {
            self.out += &format!("    {getter}!({});\n", c.join(", "));
        }
        self.out += &format!("}}\n\npub fn {make}(seed: u64) -> u64 {{\n    let made = {strukt} {{\n{init}    }};\n    let mut sum = seed;\n");
        self.out += &defs::uses(&fields.iter().map(|f| format!("made.{f}()")).collect::<Vec<_>>());
        self.out += "    sum\n}\n\n";
        runs.push(make);
        for d in &items {
            let mut u = vec![];
            for _ in 0..if d.once() { 1 } else { uses } {
                let (s, x) = d.call(&mut Names { rng: &mut self.rng, used: &mut self.used });
                self.out += &s;
                self.out.push('\n');
                u.extend(x);
            }
            let f = self.names().f();
            self.out += &format!("pub fn {f}(seed: u64) -> u64 {{\n    let mut sum = seed;\n{}    sum\n}}\n\n", defs::uses(&u).replace("crate::mix", "crate::mix"));
            runs.push(f);
        }
        let from = self.funcs.len();
        while !todo.is_empty() {
            self.func(&mut todo, name);
        }
        self.out += "pub fn run_all(seed: u64) {\n    let mut sum = seed;\n";
        let mut u: Vec<String> = runs.iter().map(|f| format!("{f}(seed)")).collect();
        for i in from..self.funcs.len() {
            let a: Vec<String> = self.funcs[i].params.iter().map(|t| format!("{} as {t}", ["seed", "(seed >> 3)", "(seed % 97)"][self.rng.below(3)])).collect();
            u.push(format!("{}({})", self.funcs[i].path.rsplit("::").next().unwrap(), a.join(", ")));
        }
        self.out += &defs::uses(&u);
        self.out += "    crate::print_hex(sum);\n}\n";
        // Traits of macros are named by their path from the root.
        let mut s = std::mem::take(&mut self.out);
        for d in items.iter().filter(|d| d.once()) {
            s = s.replace(&format!("crate::{}", d.tr()), &format!("crate::{name}::{}", d.tr()));
        }
        s
    }
}

/// `f(a, b);` as its parts, if the statement is a call with several arguments.
fn split(s: &str) -> Option<(&str, Vec<&str>, &str)> {
    let i = s.find('(')?;
    let (mut d, mut from, mut v) = (0, i + 1, vec![]);
    for (j, c) in s.char_indices().skip(i) {
        match c {
            '(' | '[' | '{' => d += 1,
            ')' | ']' | '}' => {
                d -= 1;
                if d == 0 {
                    v.push(s[from..j].trim());
                    let muncher = s[..i].ends_with('!') && s[i..j].contains(" plus ") | s[i..j].contains(" xor ") | s[i..j].contains(" times ");
                    return (j + 3 > s.len() && !muncher && v.len() > 1).then_some((&s[..=i], v, &s[j..]));
                }
            }
            ',' if d == 1 => {
                v.push(s[from..j].trim());
                from = j + 1;
            }
            _ => {}
        }
    }
    None
}

pub fn program(cfg: &Cfg) -> String {
    let mut g = Gen {
        rng: Rng::stream(cfg.seed, 77), used: HashSet::new(), vars: vec![], funcs: vec![], out: String::new(), cost: 0, mult: 1, pool: Pool::default(), nest: 0,
    };
    // Names of the frame.
    g.used.extend(["run_all", "main", "hide", "mix", "stop", "print_hex", "print_byte", "sum", "made", "seed"]);
    let mut out = format!("// Generated by minigen: seed {}, {} code lines, profile macros, {} uses.\n", cfg.seed, cfg.lines, cfg.uses);
    out += crate::emit::SUPPORT;
    out += "\npub static TABLE: [u64; 16] = [3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 8, 9, 7, 9, 3];\n";
    let (mut lines, mut mods) = (0, vec![]);
    while lines < cfg.lines {
        let name = g.names().f();
        let s = g.module(name, cfg.uses);
        lines += code(&s);
        out += &format!("\npub mod {name} {{\n{s}}}\n");
        mods.push(name);
    }
    out += "\nfn main() {\n    let seed = hide(1);\n";
    for m in mods {
        out += &format!("    {m}::run_all(seed);\n");
    }
    out += "}\n";
    out
}
