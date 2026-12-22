//! Macros of the kinds that real code defines, with random contents: operands, statements, items, types, patterns. All fns
//! they make and call are pure and wrap around, so any numbers will do as arguments.
use crate::ast::{leak, S};
use crate::names;
use crate::rng::Rng;
use std::collections::HashSet;

/// An argument of a call, in the order of the arms.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum A {
    /// Any integer.
    Num,
    /// A `bool`.
    Cond,
    /// The name of a `u64` variable that may change.
    Acc,
    /// A name for a new `u64` variable.
    New,
    /// An integer literal.
    Lit,
    /// One of the words that choose the arm.
    Key,
}
pub struct Def {
    pub name: S,
    pub text: String,
    /// Arguments that must be there; the last one may be repeated up to `more` times.
    pub args: Vec<A>,
    pub more: usize,
    pub keys: Vec<S>,
    /// Statements only: may leave the fn, whose result is `u64`.
    pub leaves: bool,
}
/// A macro that makes items.
pub struct ItemDef {
    pub name: S,
    pub text: String,
    pub style: usize,
    tr: S,
    /// The fn that calls all the methods.
    all: S,
}
#[derive(Default)]
pub struct Pool {
    pub ops: Vec<Def>,
    pub stmts: Vec<Def>,
    pub items: Vec<ItemDef>,
    /// Type macros, with one argument, that stand for a type with a field `.0` of type `u64`.
    pub types: Vec<Def>,
    /// Pattern macros for integers.
    pub pats: Vec<Def>,
}

pub struct Names<'a> {
    pub rng: &'a mut Rng,
    pub used: &'a mut HashSet<S>,
}
impl Names<'_> {
    fn fresh(&mut self, f: impl Fn(&mut Rng) -> String) -> S {
        for i in 0.. {
            let mut s = f(self.rng);
            if i > 8 {
                s = format!("{s}{}", self.rng.below(10_000));
            }
            if !KEYWORDS.contains(&&s[..]) && !self.used.contains(&s[..]) {
                let s = leak(s);
                self.used.insert(s);
                return s;
            }
        }
        unreachable!()
    }
    pub fn mac(&mut self) -> S {
        self.fresh(names::fn_name)
    }
    pub fn ty(&mut self) -> S {
        self.fresh(names::type_name)
    }
    pub fn f(&mut self) -> S {
        self.fresh(names::fn_name)
    }
    /// Different words, for parameters, locals and fields.
    pub fn words(&mut self, n: usize) -> Vec<S> {
        let mut v: Vec<S> = vec![];
        while v.len() < n {
            let w = self.rng.pick(names::NOUNS);
            if !v.contains(&w) && !KEYWORDS.contains(&w) {
                v.push(w);
            }
        }
        v
    }
}
/// Also names of macros and fns that programs use otherwise.
const KEYWORDS: [&str; 27] = [
    "move", "match", "loop", "type", "macro", "assert", "panic", "matches", "vec", "hide", "mix", "stop", "is", "to", "list", "text", "trace", "warn", "try", "union", "final",
    "add", "size", "slice", "digest", "largest", "seed",
];

fn k(r: &mut Rng) -> String {
    let v = r.range(1, 60);
    match r.below(4) {
        0 => format!("{:#x}", r.range(16, 65535)),
        1 => (v * 2 + 1).to_string(),
        _ => v.to_string(),
    }
}
/// `x` combined with something.
fn step(r: &mut Rng, a: &str, b: &str) -> String {
    match r.below(7) {
        0 => format!("{a}.wrapping_mul({}) ^ {b}", k(r)),
        1 => format!("{a}.wrapping_add({b}) >> {}", r.range(1, 7)),
        2 => format!("({a} ^ {b}).wrapping_mul({})", k(r)),
        3 => format!("{a}.wrapping_sub({b}) & {:#x}", r.range(255, 1 << 30)),
        4 => format!("{a} % {} + {b} % {}", r.range(3, 997), r.range(3, 997)),
        5 => format!("{a} | {b} << {}", r.range(1, 9)),
        _ => format!("$crate::mix({a}, {b})"),
    }
}

/// An operand macro with many arms, chosen by a word in front, as tables of instructions or errors have them.
fn keyed(g: &mut Names) -> Def {
    let name = g.mac();
    let n = 6 + g.rng.zipf(24);
    let mut w = g.words(n + 3);
    let keys = w.split_off(3);
    let (a, b, x) = (w[0], w[1], w[2]);
    let r = &mut *g.rng;
    let (pa, pb) = (format!("(${a} as u64)"), format!("(${b} as u64)"));
    let arms: String = keys.iter().map(|key| match r.below(3) {
        0 => format!("    ({key}, ${a}:expr, ${b}:expr) => {{{{\n        let {x} = {};\n        {}\n    }}}};\n", step(r, &pa, &pb), step(r, x, &pb)),
        1 => format!("    ({key}, ${a}:expr, ${b}:expr) => {{\n        {name}!({}, ${b}, ${a})\n    }};\n", keys[0]).replace(&format!("{name}!({key},"), &format!("{name}!(@{key},")),
        _ => format!("    ({key}, ${a}:expr, ${b}:expr) => {{\n        {}\n    }};\n", step(r, &pa, &pb)),
    }).collect();
    // The first arm is the one the others may use, so it uses none itself.
    let arms = arms.replacen(&format!("{name}!(@{}, ${b}, ${a})", keys[0]), &step(r, &pa, &pb), 1);
    Def { name, text: format!("macro_rules! {name} {{\n{arms}}}\n"), args: vec![A::Key, A::Num, A::Num], more: 0, keys, leaves: false }
}

pub fn op(g: &mut Names, inner: Option<&Def>) -> Def {
    if g.rng.pct(12) {
        return keyed(g);
    }
    let inner = inner.filter(|d| d.keys.is_empty());
    let name = g.mac();
    let w = g.words(6);
    let (a, b, c, x, y, z) = (w[0], w[1], w[2], w[3], w[4], w[5]);
    let r = &mut *g.rng;
    let ua = format!("${a} as u64");
    let ub = format!("${b} as u64");
    let (pa, pb) = (format!("({ua})"), format!("({ub})"));
    let two = vec![A::Num, A::Num];
    let (body, args, more) = match r.below(10) {
        0 | 1 => (format!("    (${a}:expr, ${b}:expr) => {{\n        {}\n    }};\n", step(r, &pa, &pb)), two, 0),
        2 => (
            format!(
                "    (${a}:expr, ${b}:expr) => {{{{\n        let {x} = {ua};\n        let {y} = {ub};\n        if {x} > {y} {{\n            {}\n        }} else {{\n            {}\n        }}\n    }}}};\n",
                step(r, x, y), step(r, y, x)
            ),
            two, 0,
        ),
        3 | 4 => (
            format!(
                "    (${a}:expr $(, ${b}:expr)* $(,)?) => {{{{\n        let mut {x} = {ua};\n        $({x} = {};)*\n        {x}\n    }}}};\n",
                step(r, x, &pb)
            ),
            two, 4,
        ),
        5 => (
            format!(
                "    (${a}:expr) => {{\n        {name}!(${a}, {})\n    }};\n    (${a}:expr, ${b}:expr) => {{\n        {}\n    }};\n",
                k(r), step(r, &pa, &pb)
            ),
            vec![A::Num], 1,
        ),
        6 => (
            format!(
                "    (${a}:expr, ${b}:expr) => {{{{\n        let mut {x} = {ua};\n        let mut {y} = {ub} & 7;\n        while {y} > 0 {{\n            {x} = {};\n            {y} -= 1;\n        }}\n        {x}\n    }}}};\n",
                step(r, x, y)
            ),
            two, 0,
        ),
        7 => {
            let arms: String = (0..r.range(2, 5)).map(|i| format!("            {i} => {},\n", step(r, x, &pb))).collect();
            (format!("    (${a}:expr, ${b}:expr) => {{{{\n        let {x} = {ua};\n        match {x} % 7 {{\n{arms}            {z} => {},\n        }}\n    }}}};\n", step(r, z, x)), two, 0)
        }
        8 if inner.is_some() => {
            let d = inner.unwrap();
            let n = d.args.len();
            let list: Vec<String> = (0..n).map(|i| if i == 0 { format!("${a}") } else if i == 1 { format!("${b}") } else { k(r) }).collect();
            let call = format!("{}!({})", d.name, list.join(", "));
            (format!("    (${a}:expr, ${b}:expr) => {{\n        {}\n    }};\n", step(r, &call, &pb)), two, 0)
        }
        _ => (
            format!(
                "    (${a}:expr, ${b}:expr, ${c}:expr) => {{\n        if ${c} as u64 > {} {{\n            {}\n        }} else {{\n            {ua}\n        }}\n    }};\n",
                k(r), step(r, &pa, &pb)
            ),
            vec![A::Num; 3], 0,
        ),
    };
    Def { name, text: format!("macro_rules! {name} {{\n{body}}}\n"), args, more, keys: vec![], leaves: false }
}

pub fn stmt(g: &mut Names) -> Def {
    let name = g.mac();
    let w = g.words(5);
    let (a, b, c, x, y) = (w[0], w[1], w[2], w[3], w[4]);
    let r = &mut *g.rng;
    let ub = format!("(${b} as u64)");
    let mut leaves = false;
    let (body, args, more) = match r.below(7) {
        0 | 1 => (format!("    (${a}:ident, $(${b}:expr),+) => {{\n        $(${a} = {};)+\n    }};\n", step(r, &format!("${a}"), &ub)), vec![A::Acc, A::Num], 3),
        2 => {
            leaves = true;
            (format!("    (${a}:expr, ${b}:expr) => {{\n        if ${a} {{\n            return ${b} as u64;\n        }}\n    }};\n"), vec![A::Cond, A::Num], 0)
        }
        3 => (
            format!("    (${a}:ident, ${b}:expr, ${c}:literal) => {{\n        let mut ${a} = ${b} as u64;\n        if ${a} > ${c} {{\n            ${a} %= ${c};\n        }}\n    }};\n"),
            vec![A::New, A::Num, A::Lit], 0,
        ),
        4 => (
            format!(
                "    (${a}:ident, ${b}:expr) => {{\n        let {x} = {};\n        if {x} & 1 == 0 {{\n            ${a} = {};\n        }}\n    }};\n",
                &ub[1..ub.len() - 1], step(r, &format!("${a}"), x)
            ),
            vec![A::Acc, A::Num], 0,
        ),
        5 => (
            format!(
                "    (${a}:ident, ${b}:expr, ${c}:literal) => {{\n        let {y} = {};\n        for {x} in 0..${c} {{\n            ${a} = {};\n        }}\n    }};\n",
                &ub[1..ub.len() - 1], step(r, &format!("${a}"), &format!("({y} ^ {x})"))
            ),
            vec![A::Acc, A::Num, A::Lit], 0,
        ),
        _ => (format!("    (${a}:ident if ${c}:expr, ${b}:expr) => {{\n        if ${c} {{\n            ${a} = {};\n        }}\n    }};\n    (${a}:ident, ${b}:expr) => {{\n        {name}!(${a} if ${b} as u64 > 3, ${b});\n    }};\n", step(r, &format!("${a}"), &ub)), vec![A::Acc, A::Num], 0),
    };
    Def { name, text: format!("macro_rules! {name} {{\n{body}}}\n"), args, more, keys: vec![], leaves }
}

pub fn ty(g: &mut Names) -> Def {
    let name = g.mac();
    let a = g.words(1)[0];
    let b = match g.rng.below(3) {
        0 => format!("(u64, ${a})"),
        1 => format!("(u64, [${a}; {}])", g.rng.range(2, 4)),
        _ => format!("(u64, (${a}, u8), bool)"),
    };
    Def { name, text: format!("macro_rules! {name} {{\n    (${a}:ty) => {{\n        {b}\n    }};\n}}\n"), args: vec![], more: 0, keys: vec![], leaves: false }
}
pub fn pat(g: &mut Names) -> Def {
    let name = g.mac();
    let (a, b, c) = (g.rng.range(0, 9), g.rng.range(10, 20), g.rng.range(21, 90));
    Def { name, text: format!("macro_rules! {name} {{\n    () => {{\n        {a} | {b}..={c}\n    }};\n}}\n"), args: vec![], more: 0, keys: vec![], leaves: false }
}

/// A macro that makes getters: called with names of fields.
pub fn getter(g: &mut Names) -> Def {
    let name = g.mac();
    let a = g.words(1)[0];
    let text = format!("macro_rules! {name} {{\n    ($(${a}:ident),* $(,)?) => {{\n        $(\n            pub fn ${a}(&self) -> u64 {{\n                self.${a}.0\n            }}\n        )*\n    }};\n}}\n");
    Def { name, text, args: vec![], more: 0, keys: vec![], leaves: false }
}
/// A struct with `n` fields whose types come from the macro `ty`, `per` getters from each call of `getter`, and the fn that
/// makes one and adds it up.
pub fn record(g: &mut Names, ty: &Def, getter: S, n: usize, per: usize) -> (String, S) {
    let (strukt, make) = (g.ty(), g.f());
    let fields = g.words(n);
    let mut s = format!("pub struct {strukt} {{\n");
    let mut init = String::new();
    for x in &fields {
        let t = g.rng.pick(&["u8", "u16", "u32", "u64", "usize"]);
        s += &format!("    pub {x}: {}!({t}),\n", ty.name);
        let c = ty.text.as_str();
        let k = g.rng.range(1, 99);
        let rest = if c.contains("(u64, [") {
            let n: String = c.split("; ").nth(1).unwrap().chars().take_while(|c| c.is_ascii_digit()).collect();
            format!("[seed as {t}; {n}]")
        } else if c.contains("bool") {
            format!("(seed as {t}, 1), true")
        } else {
            format!("seed as {t}")
        };
        init += &format!("        {x}: (seed ^ {k}, {rest}),\n");
    }
    s += &format!("}}\n\nimpl {strukt} {{\n");
    for c in fields.chunks(per) {
        s += &format!("    {getter}!({});\n", c.join(", "));
    }
    s += &format!("}}\n\npub fn {make}(seed: u64) -> u64 {{\n    let made = {strukt} {{\n{init}    }};\n    let mut sum = seed;\n");
    s += &uses(&fields.iter().map(|f| format!("made.{f}()")).collect::<Vec<_>>());
    s += "    sum\n}\n\n";
    (s, make)
}

pub fn literal(r: &mut Rng) -> String {
    r.range(2, 40).to_string()
}

const TYPES: [S; 9] = ["u8", "u16", "u32", "u64", "usize", "i8", "i16", "i32", "i64"];
fn sentence(r: &mut Rng, ind: &str) -> String {
    let n = r.range(3, 8) as usize;
    format!("{ind}/// {}.\n", names::sentence(r, n))
}

/// The styles: 0 newtypes for numbers, 1 a trait for many types, 2 enums with tables, 3 constants, 4 records, 5 fns.
/// One in `many` percent makes many methods.
pub fn item(g: &mut Names, many: usize) -> ItemDef {
    let style = g.rng.weighted(&[3.0, 3.0, 2.0, 2.0, 2.0, 1.0]);
    let name = g.mac();
    let tr = g.ty();
    let n = 2 + if g.rng.pct(many) { 6 + g.rng.below(24) } else { g.rng.below(4) };
    let methods: Vec<S> = (0..n).map(|_| g.f()).collect();
    let all = g.f();
    let w = g.words(5);
    let (x, y, z, u, v) = (w[0], w[1], w[2], w[3], w[4]);
    let r = &mut *g.rng;
    let mut text = String::new();
    let head = format!("macro_rules! {name} {{\n");
    match style {
        0 => {
            text += &head;
            text += &format!("    ($($(#[${x}:meta])* ${y}:vis struct ${z}:ident(${u}:ident);)*) => {{\n        $(\n            $(#[${x}])*\n            #[derive(Clone, Copy)]\n            ${y} struct ${z}(${u});\n\n            impl ${z} {{\n                pub const MAX: ${z} = ${z}(${u}::MAX);\n\n                #[inline]\n                pub fn new({v}: u64) -> ${z} {{\n                    ${z}({v} as ${u})\n                }}\n\n                pub fn index(self) -> usize {{\n                    self.0 as usize\n                }}\n\n                pub fn raw(self) -> u64 {{\n                    self.0 as u64\n                }}\n\n                pub fn next(self) -> ${z} {{\n                    ${z}(self.0.wrapping_add(1))\n                }}\n");
            text += &format!("\n                pub fn {all}(seed: u64) -> u64 {{\n                    let mut {v} = seed;\n");
            for m in &methods[1..] {
                text += &format!("                    {v} = $crate::mix({v}, ${z}::new({v}).{m}(${z}::MAX));\n");
            }
            text += &format!("                    {v}\n                }}\n");
            for m in &methods[1..] {
                text += &format!("\n                pub fn {m}(&self, other: ${z}) -> u64 {{\n                    let {v} = self.raw();\n                    {}\n                }}\n", step(r, v, "other.raw()"));
            }
            text += "            }\n        )*\n    };\n}\n";
        }
        1 => {
            text += &format!("pub trait {tr} {{\n    const BITS: u32;\n");
            for m in &methods {
                text += &format!("\n    fn {m}(&self, {v}: u64) -> u64;\n");
            }
            text += &format!("\n    fn {all}(&self, {v}: u64) -> u64 {{\n        let mut {u} = {v};\n");
            for m in &methods {
                text += &format!("        {u} = crate::mix({u}, self.{m}({u}));\n");
            }
            text += &format!("        {u}\n    }}\n}}\n\n");
            text += &head;
            text += &format!("    ($(${x}:ident: ${y}:literal),* $(,)?) => {{\n        $(\n            impl $crate::{tr} for ${x} {{\n                const BITS: u32 = ${y};\n");
            for m in &methods {
                let s = step(r, "(*self as u64)", v);
                text += &match r.below(3) {
                    0 => format!("\n                fn {m}(&self, {v}: u64) -> u64 {{\n                    {s}\n                }}\n"),
                    1 => format!("\n                fn {m}(&self, {v}: u64) -> u64 {{\n                    if {v} > {} {{\n                        return {v};\n                    }}\n                    {s}\n                }}\n", k(r)),
                    _ => format!("\n                fn {m}(&self, {v}: u64) -> u64 {{\n                    let mut {u} = {v};\n                    for {z} in 0..${y} {{\n                        {u} = {};\n                    }}\n                    {u} ^ (*self as u64)\n                }}\n", step(r, u, z)),
                };
            }
            text += "            }\n        )*\n    };\n}\n";
        }
        2 => {
            text += &head;
            text += &format!("    (\n        $(#[${x}:meta])*\n        ${y}:vis enum ${z}:ident {{\n            $(${u}:ident = ${v}:literal),* $(,)?\n        }}\n    ) => {{\n        $(#[${x}])*\n        #[derive(Clone, Copy)]\n        ${y} enum ${z} {{\n            $(${u} = ${v}),*\n        }}\n\n        impl ${z} {{\n            pub const ALL: &'static [${z}] = &[$(${z}::${u}),*];\n\n            pub fn code(self) -> u64 {{\n                self as u64\n            }}\n\n            pub fn name(self) -> &'static str {{\n                match self {{\n                    $(${z}::${u} => stringify!(${u}),)*\n                }}\n            }}\n\n            pub fn find(code: u64) -> ${z} {{\n                match code {{\n                    $(${v} => ${z}::${u},)*\n                    _ => ${z}::ALL[0],\n                }}\n            }}\n        }}\n    }};\n}}\n");
        }
        3 => {
            text += &head;
            text += &format!("    ($($(#[${x}:meta])* ${y}:ident: ${z}:ty = ${u}:expr;)*) => {{\n        $(\n            $(#[${x}])*\n            pub const ${y}: ${z} = ${u};\n        )*\n    }};\n}}\n");
        }
        4 => {
            text += &head;
            text += &format!("    ($(#[${x}:meta])* ${y}:vis struct ${z}:ident {{ $(${u}:ident: ${v}:ident = $e:expr),* $(,)? }}) => {{\n        $(#[${x}])*\n        #[derive(Clone, Copy)]\n        ${y} struct ${z} {{\n            $(\n                ${u}: ${v},\n            )*\n        }}\n\n        impl ${z} {{\n            pub fn new() -> ${z} {{\n                ${z} {{\n                    $(\n                        ${u}: $e,\n                    )*\n                }}\n            }}\n\n            $(\n                pub fn ${u}(mut self, value: u64) -> ${z} {{\n                    self.${u} = value as ${v};\n                    self\n                }}\n            )*\n\n            pub fn total(&self) -> u64 {{\n                let mut sum = 0u64;\n                $(\n                    sum = $crate::mix(sum, self.${u} as u64);\n                )*\n                sum\n            }}\n        }}\n    }};\n}}\n");
        }
        _ => {
            text += &head;
            text += &format!("    ($(${y}:vis fn ${z}:ident(${u}:ident, ${v}:ident) = ${x}:expr;)*) => {{\n        $(\n            #[inline]\n            ${y} fn ${z}(${u}: u64, ${v}: u64) -> u64 {{\n                debug_assert!(${u} <= u64::MAX);\n                ${x}\n            }}\n        )*\n    }};\n}}\n");
        }
    }
    ItemDef { name, text, style, tr, all }
}

impl ItemDef {
    pub fn tr(&self) -> S {
        self.tr
    }
    /// Whether a second call could clash with the first.
    pub fn once(&self) -> bool {
        self.style == 1
    }
    /// A call, and `u64` operands that use what it makes, with `seed` in scope.
    /// `long` percent of the calls have more entries than one would write by hand elsewhere.
    pub fn call(&self, g: &mut Names, long: usize) -> (String, Vec<String>) {
        let more = if g.rng.pct(long) { 3 + g.rng.below(12) } else { 0 };
        let name = self.name;
        let mut u = vec![];
        let mut s = format!("{name}! {{\n");
        match self.style {
            0 => {
                for _ in 0..1 + more / 4 + g.rng.below(3) {
                    let t = g.ty();
                    let p = g.rng.pick(&TYPES);
                    s += &sentence(g.rng, "    ");
                    s += &format!("    pub struct {t}({p});\n");
                    u.push(format!("{t}::new(seed).next().raw()"));
                    u.push(format!("{t}::{}(seed)", self.all));
                }
            }
            1 => {
                let from = g.rng.below(4);
                let to = (from + 3 + more + g.rng.below(4)).min(TYPES.len());
                for t in &TYPES[from..to] {
                    let bits = t[1..].parse().unwrap_or(64);
                    s += &format!("    {t}: {bits},\n");
                    u.push(format!("crate::{}::{}(&(seed as {t}), {})", self.tr, self.all, k(g.rng)));
                }
            }
            2 => {
                let t = g.ty();
                s += &sentence(g.rng, "    ");
                s += &format!("    pub enum {t} {{\n");
                let n = 3 + 3 * more + g.rng.below(9);
                let mut code = 0;
                for w in g.words(n) {
                    s += &format!("        {} = {code},\n", names::camel(w));
                    code += g.rng.range(1, 4);
                }
                s += "    }\n";
                u.push(format!("{t}::find(seed).code()"));
                u.push(format!("{t}::ALL[(seed & 1) as usize].name().len() as u64"));
            }
            3 => {
                for _ in 0..2 + 3 * more + g.rng.below(8) {
                    let n = g.fresh(names::const_name);
                    if g.rng.pct(30) {
                        s += &sentence(g.rng, "    ");
                    }
                    let t = g.rng.pick(&["u8", "u16", "u32", "u64", "usize"]);
                    s += &format!("    {n}: {t} = {};\n", match g.rng.below(3) { 0 => format!("1 << {}", g.rng.below(8)), 1 => format!("{} + {}", g.rng.below(99), g.rng.below(99)), _ => g.rng.below(255).to_string() });
                    u.push(format!("{n} as u64"));
                }
            }
            4 => {
                let t = g.ty();
                s += &sentence(g.rng, "    ");
                s += &format!("    pub struct {t} {{\n");
                let n = 2 + more + g.rng.below(5);
                let w = g.words(n + 1);
                let f: Vec<S> = w.into_iter().filter(|w| *w != "total").take(n).collect();
                let mut set = String::new();
                for f in f {
                    s += &format!("        {f}: {} = {},\n", g.rng.pick(&TYPES), g.rng.below(100));
                    set += &format!(".{f}(seed ^ {})", g.rng.below(100));
                }
                s += "    }\n";
                u.push(format!("{t}::new(){set}.total()"));
            }
            _ => {
                for _ in 0..2 + 2 * more + g.rng.below(4) {
                    let f = g.f();
                    let w = g.words(2);
                    let e = step(g.rng, w[0], w[1]).replace("$crate", "crate");
                    s += &format!("    pub fn {f}({}, {}) = {e};\n", w[0], w[1]);
                    u.push(format!("{f}(seed, {})", k(g.rng)));
                }
            }
        }
        s += "}\n";
        (s, u)
    }
}

/// Statements that add the operands to `sum`.
pub fn uses(u: &[String]) -> String {
    u.iter().map(|u| {
        let l = format!("    sum = crate::mix(sum, {u});\n");
        if l.len() <= 101 { l } else { format!("    sum = crate::mix(\n        sum,\n        {u},\n    );\n") }
    }).collect()
}
