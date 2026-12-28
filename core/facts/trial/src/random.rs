//! Small projects in which nearly everything touches everything, and edits without mercy.
use crate::{language::plan::PLAN, steps::*};
use std::{collections::BTreeMap, sync::Arc};

pub struct Rng(pub u64);
impl Rng {
    pub fn n(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
    pub fn of<'a>(&mut self, v: &[&'a str]) -> &'a str {
        v[self.n(v.len())]
    }
}
const MODS: &[&str] = &["x", "y", "z"];
const FNS: &[&str] = &["a", "b", "c", "new"];
const TYPES: &[&str] = &["A", "B", "C", "Tr", "Tq"];
const NUMS: &[&str] = &["K", "L", "M"];
const MACROS: &[&str] = &["m", "n", "o", "a"];
const VIS: &[&str] = &["", "pub ", "pub ", "pub(crate) ", "pub(super) "];

fn prefix(r: &mut Rng) -> String {
    match r.n(9) {
        0 => "crate::".into(),
        1 => "self::".into(),
        2 => "super::".into(),
        3 => format!("{}::", r.of(MODS)),
        4 => format!("crate::{}::", r.of(MODS)),
        5 => format!("super::{}::", r.of(MODS)),
        6 => "other::".into(),
        7 => format!("{}::{}::", r.of(MODS), r.of(MODS)),
        _ => String::new(),
    }
}
fn any(r: &mut Rng) -> &'static str {
    match r.n(6) {
        0 => r.of(FNS),
        1 | 2 => r.of(TYPES),
        3 => r.of(NUMS),
        4 => r.of(MACROS),
        _ => r.of(MODS),
    }
}
fn ty(r: &mut Rng, deep: usize) -> String {
    match r.n(if deep > 1 { 4 } else { 9 }) {
        0 => "u8".into(),
        1 => "T".into(),
        2 | 3 => format!("{}{}", prefix(r), r.of(TYPES)),
        4 => format!("[{}; {}]", ty(r, deep + 1), num(r)),
        5 => format!("&{}", ty(r, deep + 1)),
        6 => format!("{}<{}>", r.of(TYPES), ty(r, deep + 1)),
        7 => format!("Vec<{}>", ty(r, deep + 1)),
        _ => format!("impl {}", r.of(TYPES)),
    }
}
fn num(r: &mut Rng) -> String {
    match r.n(5) {
        0 => format!("{}", r.n(4)),
        1 => format!("{} + {}", r.of(NUMS), r.n(3)),
        2 => format!("{} - {}", r.of(NUMS), r.of(NUMS)),
        _ => format!("{}{}", prefix(r), r.of(NUMS)),
    }
}
fn generics(r: &mut Rng) -> String {
    match r.n(4) {
        0 => "<T>".into(),
        1 => format!("<T: {}>", r.of(TYPES)),
        _ => String::new(),
    }
}
fn body(r: &mut Rng, deep: usize) -> String {
    let mut s = String::new();
    for _ in 0..r.n(4) {
        s += &match r.n(19) {
            0 | 1 => format!("{}{}();", prefix(r), r.of(FNS)),
            2 => format!("{}{}::<{}>();", prefix(r), r.of(FNS), ty(r, 1)),
            3 => format!("{}{}::{}();", prefix(r), r.of(TYPES), r.of(FNS)),
            4 => format!("{}::<{}>::{}();", r.of(TYPES), ty(r, 1), r.of(FNS)),
            5 => format!("v.{}();", r.of(FNS)),
            6 => format!("T::{}();", r.of(FNS)),
            7 => format!("let q = {};", num(r)),
            8 => format!("let q = {} {{ f: 1 }};", r.of(TYPES)),
            9 => format!("{}!({});", r.of(MACROS), if r.n(2) == 0 { any(r) } else { "" }),
            10 => format!("{}{}!();", prefix(r), r.of(MACROS)),
            11 => "let l = line!();".into(),
            12 => format!("env!(\"E{}\");", r.n(2)),
            13 => format!("include_str!(\"t{}.txt\");", r.n(2)),
            14 | 15 if deep < 2 => format!("{{ {} {} {} }}", item(r, deep + 2), body(r, deep + 1), item(r, deep + 2)),
            16 => format!("<{} as {}{}>::{}();", ty(r, 1), prefix(r), r.of(TYPES), r.of(FNS)),
            17 => format!("println!(\"{{}}\", {}{}());", prefix(r), r.of(FNS)),
            _ => format!("let q = \"{}\";", r.n(9)),
        };
        s += if r.n(3) == 0 { "\n" } else { " " };
    }
    s
}
fn func(r: &mut Rng, deep: usize) -> String {
    let ret = if r.n(3) == 0 {
        format!(" -> {}", ty(r, 0))
    } else {
        String::new()
    };
    let arg = if r.n(3) == 0 {
        format!("p: {}", ty(r, 0))
    } else {
        String::new()
    };
    format!("{}fn {}{}({arg}){ret} {{ {} }}", r.of(VIS), r.of(FNS), generics(r), body(r, deep))
}
pub fn item(r: &mut Rng, deep: usize) -> String {
    let attr = match r.n(12) {
        0 => "#[cfg(feature = \"f\")] ",
        1 => "#[cfg(not(feature = \"g\"))] ",
        _ => "",
    };
    let s = match r.n(24) {
        0..=3 => func(r, deep),
        4 | 5 => format!("{}use {}{};", r.of(VIS), prefix(r), any(r)),
        6 => format!("{}use {}{} as {};", r.of(VIS), prefix(r), any(r), if r.n(5) == 0 { "_" } else { any(r) }),
        7 | 8 => format!("{}use {}*;", r.of(VIS), {
            let p = prefix(r);
            if p.is_empty() {
                "self::".into()
            } else {
                p
            }
        }),
        9 => format!(
            "{}use {}{{{}, {}, {}}};",
            r.of(VIS),
            prefix(r),
            any(r),
            any(r),
            if r.n(2) == 0 {
                format!("{}::*", any(r))
            } else {
                format!("{}::{{self, {}}}", r.of(MODS), any(r))
            }
        ),
        10 | 11 => format!("{}const {}: usize = {};", r.of(VIS), r.of(NUMS), num(r)),
        12 => format!("{}type {} = {};", r.of(VIS), r.of(TYPES), ty(r, 0)),
        13 => {
            let d = if r.n(3) == 0 {
                format!("#[derive({}, {})] ", r.of(&["Clone", "Debug"]), r.of(TYPES))
            } else {
                String::new()
            };
            match r.n(3) {
                0 => format!("{d}{}struct {}<T>({});", r.of(VIS), r.of(TYPES), ty(r, 0)),
                1 => format!("{d}{}struct {} {{ f: {} }}", r.of(VIS), r.of(TYPES), ty(r, 0)),
                _ => format!("{d}{}enum {} {{ A, B({}), K }}", r.of(VIS), r.of(TYPES), ty(r, 0)),
            }
        }
        14 => {
            let mut s = format!("{}trait {} {{ ", r.of(VIS), r.of(TYPES));
            for _ in 0..r.n(3) {
                s += &if r.n(2) == 0 {
                    format!("fn {}(&self);", r.of(FNS))
                } else {
                    format!("fn {}() {{ {} }}", r.of(FNS), body(r, 2))
                }
            }
            s + "}"
        }
        15..=17 => {
            let g = r.of(&["", "<T>"]);
            let of = if r.n(3) > 0 {
                format!("{}{} for ", prefix(r), r.of(TYPES))
            } else {
                String::new()
            };
            let mut s = {
                let at = if r.n(6) == 0 {
                    format!("<{} as {}{}>::C", ty(r, 1), prefix(r), r.of(TYPES))
                } else {
                    ty(r, 0)
                };
                format!("impl{g} {of}{at} {{ ")
            };
            if r.n(4) == 0 {
                s += &format!("type C = {}; ", ty(r, 1))
            }
            for _ in 0..r.n(3) {
                s += &func(r, 2);
                s += " "
            }
            s + "}"
        }
        18 | 19 if deep < 3 => {
            // macros that make all kinds of things
            let export = if r.n(4) == 0 { "#[macro_export] " } else { "" };
            let inner = |r: &mut Rng| {
                if r.n(5) == 0 {
                    let (a, b) = (r.of(MACROS), item(r, 3));
                    format!("macro_rules! {a} {{ () => {{ {b} }}; ($($t:tt)*) => {{ {} }}; }}", item(r, 3))
                } else {
                    item(r, 3).replace("$x", "x")
                }
            };
            let x = r.of(&[
                "pub fn $x() {}",
                "pub const $x: usize = 1;",
                "pub struct $x;",
                "use $x::*;",
                "pub mod $x { pub fn a() {} pub struct B; }",
                "$x!();",
                "pub use $crate::$x;",
            ]);
            format!(
                "{export}macro_rules! {} {{ () => {{ {} {} }}; ($x:ident) => {{ {x} }}; }}",
                r.of(MACROS),
                inner(r),
                if r.n(2) == 0 { inner(r) } else { String::new() }
            )
        }
        20 | 21 => {
            let p = if r.n(3) == 0 { prefix(r) } else { String::new() };
            format!("{p}{}!{{{}}}", r.of(MACROS), if r.n(2) == 0 { any(r) } else { "" })
        }
        22 if deep < 2 => {
            let mut s =
                format!("{}{}mod {} {{\n", if r.n(3) == 0 { "#[macro_use] " } else { "" }, r.of(VIS), r.of(MODS));
            for _ in 0..r.n(4) {
                s += &item(r, deep + 1);
                s += "\n"
            }
            s + "}"
        }
        22 if deep == 3 || deep == 2 => {
            format!("{}extern crate other;", if r.n(2) == 0 { "#[macro_use] " } else { "" })
        }
        23 if deep == 0 && r.n(6) == 0 => "#[macro_use] extern crate other;".into(),
        23 if deep == 0 => format!("{}mod {};", r.of(VIS), r.of(MODS)),
        _ => func(r, 2),
    };
    format!("{attr}{s}")
}

#[derive(Clone)]
struct State {
    files: BTreeMap<String, Vec<String>>,
    features: usize,
    other: usize,
}
impl State {
    fn texts(&self) -> BTreeMap<Arc<str>, Arc<str>> {
        let mut m: BTreeMap<Arc<str>, Arc<str>> = self
            .files
            .iter()
            .map(|(k, v)| (k.as_str().into(), (v.join("\n") + "\n").into()))
            .collect();
        let f = match self.features % 4 {
            0 => "",
            1 => " feature=\"f\"",
            2 => " feature=\"g\"",
            _ => " feature=\"f\" feature=\"g\"",
        };
        // the crate below may be missing or opaque
        let (first, dep) = match self.other {
            0 => ("crate other other/lib.rs\n", "other=other"),
            1 => ("", "other"),
            2 => ("", ""),
            _ => ("crate other other/lib.rs\n", ""),
        };
        m.insert(PLAN.into(), format!("{first}crate main src/lib.rs {dep}\ncfg main{f}\n").into());
        m
    }
}
pub fn project(seed: u64, steps: usize) -> Input {
    let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    for _ in 0..8 {
        r.n(2);
    }
    let mut s = State { files: BTreeMap::new(), features: r.n(4), other: 0 };
    let size = 1 + r.n(7);
    for f in ["src/lib.rs", "other/lib.rs", "src/x.rs", "src/y/mod.rs", "src/x/z.rs"] {
        if f.ends_with("lib.rs") || r.n(4) > 0 {
            let v = (0..1 + r.n(size + 2)).map(|_| item(&mut r, 0)).collect();
            s.files.insert(f.into(), v);
        }
    }
    // something that the rest hangs on
    let root = s.files.get_mut("src/lib.rs").unwrap();
    root.insert(0, "pub mod x;".into());
    if r.n(2) == 0 {
        root.push("mod y;".into())
    }
    if r.n(3) > 0 {
        // more that is really there, so that more is found and called
        for f in ["src/lib.rs", "src/x.rs", "src/y/mod.rs", "other/lib.rs"] {
            let Some(v) = s.files.get_mut(f) else { continue };
            for t in [
                "pub struct A<T>(T);",
                "pub struct B { f: u8 }",
                "pub enum C { A, B(u8), K }",
                "pub trait Tr { fn a() { Self::b(); } fn b(&self) {} }",
                "pub trait Tq { fn new() {} fn c(&self); }",
                "impl<T> Tr for A<T> { fn a() { T::a(); } }",
                "impl B { pub fn new() { B::a(); A::<B>::a(); } fn a() { b::<u8>(); } }",
                "impl Tr for B {}",
                "impl Tr for <B as Tq>::C {}",
                "impl Tq for B { type C = A<B>; }",
                "impl Tq for <B as Tr>::C {}",
                "impl Tr for A<u8> { type C = C; }",
                "pub fn a() { b::<A<B>>(); m!(b); B::new(); }",
                "pub fn b<T: Tr>() { T::a(); c::<T>(); }",
                "pub fn c<T>() { b::<T>(); let q = K; }",
                "pub const K: usize = L + 1;",
                "pub const L: usize = 2;",
                "macro_rules! m { () => { pub const M: usize = K; }; ($x:ident) => { $x(); }; }",
                "m!();",
                "pub use crate::x::*;",
                "pub use crate::*;",
                "use super::*;",
                "pub mod z { pub use super::*; pub fn new() { a(); } }",
            ] {
                if r.n(3) == 0 {
                    let i = r.n(v.len() + 1);
                    v.insert(i, t.into())
                }
            }
        }
    }
    let mut input = Input::default();
    let mut disk = crate::language::front::Disk::default();
    let mut undo: Vec<State> = vec![];
    for k in 0..steps {
        let mut step = Step { label: format!("seed {seed} step {k}"), ..Step::default() };
        if k > 0 {
            let was = s.clone();
            for _ in 0..1 + r.n(2) {
                let names: Vec<String> = s.files.keys().cloned().collect();
                let f = names[r.n(names.len())].clone();
                let v = s.files.get_mut(&f).unwrap();
                match r.n(20) {
                    0..=4 if !v.is_empty() => {
                        let i = r.n(v.len());
                        v[i] = item(&mut r, 0)
                    }
                    5..=7 => {
                        let i = r.n(v.len() + 1);
                        let x = item(&mut r, 0);
                        v.insert(i, x)
                    }
                    8 | 9 if !v.is_empty() => {
                        let i = r.n(v.len());
                        v.remove(i);
                    }
                    10 | 11 if v.len() > 1 => {
                        let (i, j) = (r.n(v.len()), r.n(v.len()));
                        v.swap(i, j)
                    }
                    12 if !v.is_empty() => {
                        let x = v[r.n(v.len())].clone();
                        v.push(x)
                    }
                    13 => {
                        let i = r.n(v.len() + 1);
                        v.insert(i, "// a line\n".into())
                    }
                    14 => {
                        let i = r.n(v.len() + 1);
                        v.insert(i, r.of(&["fn a() { (", "}", "fn fn", "struct", "use ;", "x y z;"]).into())
                    }
                    15 => {
                        let g = r.of(&[
                            "src/x.rs",
                            "src/x/mod.rs",
                            "src/y.rs",
                            "src/y/mod.rs",
                            "src/z.rs",
                            "src/x/z.rs",
                            "src/x/y.rs",
                        ]);
                        if s.files.contains_key(g) {
                            s.files.remove(g);
                        } else {
                            let v = s
                                .files
                                .get(&f)
                                .filter(|_| r.0 % 3 == 0)
                                .cloned()
                                .unwrap_or_else(|| (0..1 + r.n(3)).map(|_| item(&mut r, 0)).collect());
                            s.files.insert(g.into(), v);
                        }
                    }
                    16 => s.features = r.n(4),
                    17 => s.other = r.n(4),
                    18 => {
                        let n = format!("E{}", r.n(2));
                        let v = (r.n(2) == 0).then(|| "1".to_string());
                        step.changes.push(Change::Env(n, v))
                    }
                    19 => {
                        let g = format!("src/t{}.txt", r.n(2));
                        if s.files.remove(&g).is_none() {
                            s.files.insert(g, vec![format!("{}", r.n(3))]);
                        }
                    }
                    _ => {
                        if !undo.is_empty() {
                            s = undo[r.n(undo.len())].clone()
                        }
                    }
                }
            }
            undo.push(was);
            if undo.len() > 6 {
                undo.remove(0);
            }
            if r.n(4) == 0 {
                let after = r.n(12);
                step.stop = Some(if r.n(3) == 0 {
                    Stop::Panic(after)
                } else {
                    Stop::Cancel(after)
                })
            }
        }
        let new = s.texts();
        for f in disk.files.keys().chain(new.keys()) {
            if disk.files.get(f) != new.get(f)
                && !step.changes.iter().any(|c| matches!(c, Change::File(g, _) if g == f))
            {
                step.changes.push(Change::File(f.clone(), new.get(f).cloned()))
            }
        }
        apply(&mut disk, &step);
        input.steps.push(step);
    }
    input
}
