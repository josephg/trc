//! Prints a `World` with closures and generics, or with capture structs and every instance written out.
use super::model::{Ty::*, *};
use crate::names;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::rc::Rc;

/// What can be needed as an instance of its own in the hand-written form.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Key {
    Func(usize, Vec<Ty>),
    /// Capture struct, or fn if it becomes a pointer.
    Clo(Rc<Closure>, Vec<Ty>),
    Opt(Ty),
    Holder(usize, Ty),
}
struct Place {
    name: String,
    module: usize,
}
#[derive(Default)]
struct Text {
    uses: BTreeSet<(usize, String)>,
    items: Vec<String>,
    /// Methods, by the header of their impl.
    impls: Vec<(String, Vec<String>)>,
}
pub struct Printer<'w> {
    w: &'w World,
    hand: bool,
    text: Vec<Text>,
    known: HashMap<Key, Place>,
    queue: VecDeque<Key>,
    count: usize,
}
struct Cx {
    /// Of the hand-written form; otherwise empty.
    sub: Vec<Ty>,
    tnames: Vec<&'static str>,
    module: usize,
    /// Base for names of capture structs.
    owner: String,
    /// Captured variables: the field, and whether it is a reference to the variable.
    caps: HashMap<String, (String, bool)>,
}

pub const ROOT: usize = 0;

fn letters(from: usize, n: usize) -> Vec<String> {
    (from..from + n).map(|i| if i < 26 { format!("'{}", (b'a' + i as u8) as char) } else { format!("'l{i}") }).collect()
}
fn angle(v: &[String]) -> String {
    if v.is_empty() { String::new() } else { format!("<{}>", v.join(", ")) }
}

impl<'w> Printer<'w> {
    pub fn new(w: &'w World, hand: bool) -> Self {
        Printer { w, hand, text: w.mods.iter().map(|_| Text::default()).collect(), known: HashMap::new(), queue: VecDeque::new(), count: 0 }
    }
    fn import(&mut self, cx: &Cx, module: usize, name: &str) -> String {
        if module != cx.module && module != ROOT { self.text[cx.module].uses.insert((module, name.into())); }
        name.into()
    }
    /// The name of an instance, usable in the module of `cx`.
    fn instance(&mut self, k: Key, cx: &Cx) -> String {
        if !self.known.contains_key(&k) {
            self.count += 1;
            let n = self.count;
            let (name, module) = match &k {
                // Instances of the vocabulary live where they are first needed: only there their closures are known.
                Key::Func(f, _) => {
                    let f = &self.w.funcs[*f];
                    (format!("{}_{n}", f.name), if f.module == 1 || f.owner != Owner::None { cx.module } else { f.module })
                }
                Key::Clo(c, _) if c.pointer => (format!("{}_fn{n}", cx.owner), cx.module),
                Key::Clo(..) => (format!("{}Env{n}", names::camel(&cx.owner)), cx.module),
                Key::Opt(_) => (format!("Opt{n}"), 1),
                Key::Holder(h, _) => (format!("{}{n}", self.w.holders[*h].name), cx.module),
            };
            self.known.insert(k.clone(), Place { name, module });
            self.queue.push_back(k.clone());
        }
        let (name, module) = { let p = &self.known[&k]; (p.name.clone(), p.module) };
        if let Key::Func(f, _) = k {
            if self.w.funcs[f].owner != Owner::None { return name; }
        }
        self.import(cx, module, &name)
    }

    // ---- types

    /// The type of the field for a captured variable, for concrete types; none for fn items.
    fn field(c: &Closure, t: &Ty, u: Use, sub: &[Ty]) -> Option<Ty> {
        Some(match t.subst(sub) {
            Item(_) => return None,
            t if c.by_move || u == Use::Move => t,
            Ref(t, m) => Ref(t, m && u == Use::Mut),
            Slice(t, m) => Slice(t, m && u == Use::Mut),
            t => Ref(Box::new(t), u == Use::Mut),
        })
    }
    /// Number of lifetimes in the hand-written form of a concrete type.
    fn lives(t: &Ty) -> usize {
        match t {
            Ref(t, _) | Slice(t, _) => 1 + Self::lives(t),
            Opt(t) | Arr(t, _) | Holder(_, t) => Self::lives(t),
            Clo(c, s) => c.captures().values().filter_map(|(t, u)| Self::field(c, t, *u, s)).map(|t| Self::lives(&t)).sum(),
            _ => 0,
        }
    }
    fn ty(&mut self, t: &Ty, cx: &Cx) -> String {
        self.ty_(t, cx, &mut None)
    }
    /// With names for the lifetimes, if given.
    fn ty_(&mut self, t: &Ty, cx: &Cx, life: &mut Option<VecDeque<String>>) -> String {
        let t = &if self.hand { t.subst(&cx.sub) } else { t.clone() };
        let mut amp = |m: bool| {
            let l = life.as_mut().map_or(String::new(), |l| l.pop_front().unwrap() + " ");
            format!("&{l}{}", if m { "mut " } else { "" })
        };
        match t {
            Unit => "()".into(),
            I64 => "i64".into(),
            U32 => "u32".into(),
            U8 => "u8".into(),
            Usize => "usize".into(),
            Bool => "bool".into(),
            Adt(a) => self.import(cx, self.w.adts[*a].module, &self.w.adts[*a].name),
            Opt(t) if self.hand => self.instance(Key::Opt((**t).clone()), cx),
            Opt(t) => format!("{}<{}>", self.import(cx, 1, "Opt"), self.ty_(t, cx, life)),
            Arr(t, n) => format!("[{}; {n}]", self.ty_(t, cx, life)),
            Ref(t, m) => amp(*m) + &self.ty_(t, cx, life),
            Slice(t, m) => format!("{}[{}]", amp(*m), self.ty_(t, cx, life)),
            FnPtr(a, r) => {
                let a: Vec<String> = a.iter().map(|t| self.ty(t, cx)).collect();
                format!("fn({}){}", a.join(", "), self.arrow(r, cx))
            }
            Param(i) => cx.tnames[*i].into(),
            Clo(c, s) => {
                assert!(self.hand);
                self.named(Key::Clo(c.clone(), s.clone()), t, cx, life)
            }
            Holder(h, f) if self.hand => self.named(Key::Holder(*h, (**f).clone()), t, cx, life),
            Holder(h, f) => format!("{}<{}>", self.w.holders[*h].name, self.ty(f, cx)),
            Item(_) => unreachable!(),
        }
    }
    fn named(&mut self, k: Key, t: &Ty, cx: &Cx, life: &mut Option<VecDeque<String>>) -> String {
        let n = self.instance(k, cx);
        match life {
            Some(l) => { let l: Vec<String> = l.drain(..Self::lives(t)).collect(); n + &angle(&l) }
            None => n,
        }
    }
    fn arrow(&mut self, t: &Ty, cx: &Cx) -> String {
        if *t == Unit { String::new() } else { format!(" -> {}", self.ty(t, cx)) }
    }

    // ---- bodies

    /// `dot`: a `.` or `[` follows, which dereferences by itself.
    fn rope(&mut self, r: &R, cx: &Cx, dot: bool) -> String {
        let mut o = String::new();
        for (i, p) in r.iter().enumerate() {
            let dot = match r.get(i + 1) { None => dot, Some(P::S(s)) => s.starts_with(['.', '[']), _ => false };
            match p {
                P::S(s) => o += s,
                P::Bind(n) => o += n,
                P::V(n, ..) => match cx.caps.get(n) {
                    Some((f, true)) if !dot => o += &format!("*self.{f}"),
                    Some((f, _)) => o += &format!("self.{f}"),
                    None => o += n,
                },
                P::Opt(some, t) => {
                    o += &if self.hand { self.ty(&opt(t.clone()), cx) } else { self.import(cx, 1, "Opt") };
                    o += if *some { "::Some" } else { "::None" };
                }
                P::Adt(a) => o += &self.ty(&Adt(*a), cx),
                P::Name(f) => o += &self.path(*f, cx),
                P::Clo(c) => o += &self.closure(c, cx),
                P::Call(f, targs, args) => {
                    let s: Vec<Ty> = if self.hand { targs.iter().map(|t| t.subst(&cx.sub)).collect() } else { vec![] };
                    let fun = &self.w.funcs[*f];
                    let name = if self.hand && !targs.is_empty() { self.instance(Key::Func(*f, s.clone()), cx) } else { fun.name.clone() };
                    let mut args = &args[..];
                    let method = fun.params.first().is_some_and(|p| p.0 == "self");
                    if method {
                        o += &self.rope(&args[0], cx, true);
                        args = &args[1..];
                        o += &format!(".{name}(");
                    } else {
                        o += &match fun.owner {
                            Owner::None if self.hand && !targs.is_empty() => name,
                            Owner::None => self.import(cx, fun.module, &name),
                            Owner::Adt(a) => format!("{}::{name}", self.ty(&Adt(a), cx)),
                            Owner::Holder(h) if self.hand => format!("{}::{name}", self.ty(&Holder(h, Box::new(targs[0].clone())), cx)),
                            Owner::Holder(h) => format!("{}::{name}", self.w.holders[h].name),
                            Owner::Opt => unreachable!(),
                        };
                        o.push('(');
                    }
                    let mut sep = "";
                    for (a, p) in args.iter().zip(&fun.params[method as usize..]) {
                        if self.hand && matches!(p.1.subst(&s), Item(_)) { continue; }
                        o += sep;
                        o += &self.rope(a, cx, false);
                        sep = ", ";
                    }
                    o.push(')');
                }
                P::Value(f, t, args) => {
                    let t = if self.hand { t.subst(&cx.sub) } else { t.clone() };
                    o += &match &t {
                        Item(f) => self.path(*f, cx),
                        Clo(..) | Ref(..) if self.hand => self.rope(f, cx, true) + ".call",
                        _ => {
                            let s = self.rope(f, cx, false);
                            if s.contains(['.', '*']) { format!("({s})") } else { s }
                        }
                    };
                    let a: Vec<String> = args.iter().map(|a| self.rope(a, cx, false)).collect();
                    o += &format!("({})", a.join(", "));
                }
            }
        }
        o
    }
    fn path(&mut self, f: usize, cx: &Cx) -> String {
        let f = &self.w.funcs[f];
        match f.owner {
            Owner::Adt(a) => format!("{}::{}", self.ty(&Adt(a), cx), f.name),
            _ => self.import(cx, f.module, &f.name),
        }
    }
    fn closure(&mut self, c: &Rc<Closure>, cx: &Cx) -> String {
        if !self.hand {
            let ps: Vec<String> = c.params.iter().map(|p| {
                let s = self.rope(&p.pat, cx, false);
                if p.annotated { format!("{s}: {}", self.ty(&p.ty, cx)) } else { s }
            }).collect();
            let ret = if c.show_ret { self.arrow(&c.ret, cx) + " " } else { String::new() };
            return format!("{}|{}| {}{}", if c.by_move { "move " } else { "" }, ps.join(", "), ret.trim_start(), self.rope(&c.body, cx, false));
        }
        let name = self.instance(Key::Clo(c.clone(), cx.sub.clone()), cx);
        if c.pointer { return name; }
        let mut v = vec![];
        for (n, (t, u)) in c.captures() {
            let Some(f) = Self::field(c, &t, u, &cx.sub) else { continue };
            let was_ref = t.subst(&cx.sub).is_ref();
            let val = self.rope(&vec![P::V(n.clone(), t, u)], cx, false);
            let val = match &f {
                _ if c.by_move || u == Use::Move => val,
                Ref(_, m) | Slice(_, m) if was_ref => {
                    if *m { format!("&mut *{val}") } else { format!("&*{val}") }
                }
                Ref(_, true) => format!("&mut {val}"),
                _ => format!("&{val}"),
            };
            let n = if n == "self" { "this".to_string() } else { n };
            v.push(if n == val { n } else { format!("{n}: {val}") });
        }
        if v.is_empty() { format!("{name} {{}}") } else { format!("{name} {{ {} }}", v.join(", ")) }
    }

    // ---- items

    fn method(&mut self, module: usize, header: String, text: String) {
        let v = &mut self.text[module].impls;
        match v.iter_mut().find(|i| i.0 == header) {
            Some(i) => i.1.push(text),
            None => v.push((header, vec![text])),
        }
    }
    fn bounds(&mut self, f: &Func, from: usize, cx: &Cx) -> (String, String) {
        let (mut gens, mut wher) = (vec![], vec![]);
        for p in &f.tparams[from..] {
            let b = match &p.bound {
                Bound::None => { gens.push(p.name.to_string()); continue }
                Bound::Copy => { gens.push(format!("{}: Copy", p.name)); continue }
                Bound::Call(k, a, r, copy) => {
                    let a: Vec<String> = a.iter().map(|t| self.ty(t, cx)).collect();
                    let k = match k { Kind::Fn => "Fn", Kind::Mut => "FnMut", Kind::Once => "FnOnce" };
                    format!("{}: {k}({}){}{}", p.name, a.join(", "), self.arrow(r, cx), if *copy { " + Copy" } else { "" })
                }
            };
            if f.wher { wher.push(b); gens.push(p.name.into()) } else { gens.push(b) }
        }
        (angle(&gens), wher.iter().map(|w| format!("\n    {w},")).collect())
    }
    fn func(&mut self, id: usize, sub: Vec<Ty>, name: &str, module: usize) {
        let w = self.w;
        let f = &w.funcs[id];
        let cx = Cx { sub, tnames: f.tparams.iter().map(|p| p.name).collect(), module, owner: f.name.clone(), caps: HashMap::new() };
        let owned = matches!(f.owner, Owner::Opt | Owner::Holder(_)) as usize;
        let lives = match f.owner { Owner::Holder(_) if self.hand => letters(0, Self::lives(&cx.sub[0])), _ => vec![] };
        let mut ps = vec![];
        for (n, t, m) in &f.params {
            let m = if *m { "mut " } else { "" };
            if n == "self" {
                ps.push(match t { Ref(_, true) => "&mut self".into(), Ref(..) => "&self".into(), _ => format!("{m}self") });
                continue;
            }
            if self.hand && matches!(t.subst(&cx.sub), Item(_)) { continue; }
            // The type that a method shares with its struct has the lifetimes of the impl.
            let mut l = (*t == Param(0) && !lives.is_empty()).then(|| lives.clone().into());
            ps.push(format!("{m}{n}: {}", self.ty_(t, &cx, &mut l)));
        }
        let ret = if matches!(f.ret, Holder(..)) { " -> Self".into() } else { self.arrow(&f.ret, &cx) };
        let (gens, wher) = if self.hand { Default::default() } else { self.bounds(f, owned, &cx) };
        let head = format!("{}pub fn {name}{gens}({}){ret}", f.doc, ps.join(", "));
        let open = if wher.is_empty() { " {".to_string() } else { format!("\nwhere{wher}\n{{") };
        let body = self.rope(&f.body, &cx, false);
        let text = format!("{head}{open}\n{}\n}}\n", body.trim_end());
        let header = match f.owner {
            Owner::None => return self.text[module].items.push(text),
            Owner::Adt(a) => format!("impl {}", self.ty(&Adt(a), &cx)),
            Owner::Opt if self.hand => format!("impl {}", self.ty(&opt(Param(0)), &cx)),
            Owner::Opt => "impl<T> Opt<T>".into(),
            Owner::Holder(h) if self.hand => format!("impl{} {}", angle(&lives), self.ty_(&Holder(h, Box::new(Param(0))), &cx, &mut Some(lives.clone().into()))),
            Owner::Holder(h) => {
                let Bound::Call(_, a, r, _) = &f.tparams[0].bound else { unreachable!() };
                let a: Vec<String> = a.iter().map(|t| self.ty(t, &cx)).collect();
                format!("impl<F: Fn({}){}> {}<F>", a.join(", "), self.arrow(r, &cx), w.holders[h].name)
            }
        };
        self.method(module, header, text);
    }
    fn holder(&mut self, h: usize, f: &Ty, name: &str, module: usize) {
        let h = &self.w.holders[h];
        let (gens, ft) = if self.hand {
            let l = letters(0, Self::lives(f));
            let cx = Cx { sub: vec![], tnames: vec![], module, owner: String::new(), caps: HashMap::new() };
            (l.clone(), self.ty_(f, &cx, &mut Some(l.into())))
        } else {
            (vec!["F".into()], "F".into())
        };
        self.text[module].items.push(format!("pub struct {name}{} {{\npub {}: {ft},\npub {}: usize,\npub {}: i64,\n}}\n", angle(&gens), h.field, h.limit, h.bias));
    }
    fn environment(&mut self, c: &Closure, sub: Vec<Ty>, name: &str, module: usize) {
        let owner = name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches("Env").trim_end_matches("_fn").to_string();
        let mut cx = Cx { sub, tnames: vec![], module, owner, caps: HashMap::new() };
        let (mut fields, mut lives, mut copy) = (String::new(), vec![], true);
        for (n, (t, u)) in c.captures() {
            let Some(f) = Self::field(c, &t, u, &cx.sub) else { continue };
            let n2 = if n == "self" { "this".to_string() } else { n.clone() };
            let l = letters(lives.len(), Self::lives(&f));
            lives.extend(l.clone());
            fields += &format!("pub {n2}: {},\n", self.ty_(&f, &cx, &mut Some(l.into())));
            copy &= match &f { Ref(_, m) | Slice(_, m) => !m, Adt(a) => self.w.adts[*a].copy, _ => true };
            cx.caps.insert(n, (n2, f.is_ref() && !t.subst(&cx.sub).is_ref()));
        }
        let ps: Vec<String> = c.params.iter().map(|p| format!("{}: {}", self.rope(&p.pat, &cx, false), self.ty(&p.ty, &cx))).collect();
        let ret = self.arrow(&c.ret, &cx);
        let body = self.rope(&c.body, &cx, false);
        let body = match body.strip_prefix("{\n") { Some(b) => b.strip_suffix("\n}").unwrap().to_string(), None => body };
        let ps = ps.join(", ");
        if c.pointer {
            assert!(fields.is_empty());
            return self.text[module].items.push(format!("fn {name}({ps}){ret} {{\n{body}\n}}\n"));
        }
        let this = match c.kind() { Kind::Fn => "&self", Kind::Mut => "&mut self", Kind::Once => "self" };
        let l = angle(&lives);
        let derive = if copy { "#[derive(Clone, Copy)]\n" } else { "" };
        let body = if fields.is_empty() { format!("{derive}pub struct {name} {{}}\n") } else { format!("{derive}pub struct {name}{l} {{\n{fields}}}\n") }
            + &format!("impl{l} {name}{l} {{\nfn call({this}{}{ps}){ret} {{\n{body}\n}}\n}}\n", if ps.is_empty() { "" } else { ", " });
        self.text[module].items.push(body);
    }
    /// The whole program; `root` is the text of the crate root after the modules.
    pub fn program(mut self, root: &str) -> String {
        let w = self.w;
        for a in &w.adts {
            let cx = Cx { sub: vec![], tnames: vec![], module: a.module, owner: String::new(), caps: HashMap::new() };
            let f: String = a.fields.iter().map(|(n, t)| format!("pub {n}: {},\n", self.ty(t, &cx))).collect();
            let derive = if a.copy { "#[derive(Clone, Copy)]\n" } else { "" };
            self.text[a.module].items.push(format!("{derive}pub struct {} {{\n{f}}}\n", a.name));
        }
        if !self.hand {
            self.text[1].items.push("#[derive(Clone, Copy)]\npub enum Opt<T> {\nNone,\nSome(T),\n}\n".into());
            for (i, h) in w.holders.iter().enumerate() { self.holder(i, &Unit, &h.name, h.module); }
        }
        for (i, f) in w.funcs.iter().enumerate() {
            if !self.hand || f.tparams.is_empty() { self.func(i, vec![], &f.name, f.module); }
        }
        while let Some(k) = self.queue.pop_front() {
            let (name, module) = { let p = &self.known[&k]; (p.name.clone(), p.module) };
            match k {
                Key::Func(f, s) => self.func(f, s, &name, module),
                Key::Clo(c, s) => self.environment(&c, s, &name, module),
                Key::Holder(h, f) => self.holder(h, &f, &name, module),
                Key::Opt(t) => {
                    let cx = Cx { sub: vec![], tnames: vec![], module, owner: String::new(), caps: HashMap::new() };
                    let t = self.ty(&t, &cx);
                    self.text[module].items.push(format!("#[derive(Clone, Copy)]\npub enum {name} {{\nNone,\nSome({t}),\n}}\n"));
                }
            }
        }
        let mut o = String::from("#![allow(warnings)]\n");
        for (i, t) in self.text.iter().enumerate().skip(1) {
            o += &format!("\npub mod {} {{\n", w.mods[i]);
            let mut by: BTreeMap<usize, Vec<&str>> = BTreeMap::new();
            for (m, n) in &t.uses { by.entry(*m).or_default().push(n); }
            for (m, n) in by {
                // Groups of a few names, so that lines stay short.
                for n in n.chunks(4) {
                    let list = if n.len() == 1 { n[0].to_string() } else { format!("{{{}}}", n.join(", ")) };
                    o += &format!("use crate::{}::{list};\n", w.mods[m]);
                }
            }
            for i in &t.items { o.push('\n'); o += i; }
            for (h, v) in &t.impls { o += &format!("\n{h} {{\n{}}}\n", v.join("\n")); }
            o += "}\n";
        }
        o.push('\n');
        o += root;
        layout(&o)
    }
}

/// Indents by the nesting of brackets; several that a line leaves open count once. There are none in literals or
/// comments.
fn layout(s: &str) -> String {
    let mut o = String::with_capacity(s.len() * 5 / 4);
    // The indentation inside of each open bracket.
    let mut open: Vec<usize> = vec![];
    for l in s.lines() {
        let l = l.trim_start();
        let closers = l.chars().take_while(|c| matches!(c, '}' | ')' | ']')).count();
        let depth = match closers {
            0 => open.last().copied().unwrap_or(0),
            // As the line that opened the last bracket closed here.
            _ => open.len().checked_sub(closers).map_or(0, |i| open[i] - 1),
        };
        if !l.is_empty() {
            for _ in 0..depth + l.starts_with("F: Fn(") as usize { o.push_str("    "); }
            o.push_str(l);
        }
        o.push('\n');
        if l.starts_with("//") { continue; }
        for c in l.chars() {
            match c {
                '{' | '(' | '[' => open.push(depth + 1),
                '}' | ')' | ']' => { open.pop(); }
                _ => {}
            }
        }
    }
    o
}
