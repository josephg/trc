//! Prints a `World` as source with traits, or with every trait and type parameter resolved.
use super::model::*;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fmt::Write;

/// An instance, for the hand-written form. The substitutions are complete and normalised.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Key {
    /// Method of an impl.
    Impl(usize, usize, Subst),
    /// Provided method of a trait.
    Provided(usize, usize, Subst),
    Func(usize, Subst),
    /// Associated const: (impl or none, trait, index).
    Const(Option<usize>, usize, usize, Subst),
    /// What `derive(Clone)` makes for a type that is not `Copy`.
    Clone(Ty),
}

#[derive(Default)]
struct Hand {
    names: HashMap<Key, String>,
    used: HashSet<(Option<Ty>, String)>,
    adts: HashMap<Ty, (String, usize)>,
    queue: VecDeque<Result<Key, Ty>>,
    documented: HashSet<(u8, usize, usize)>,
    instances: usize,
}

pub struct Printer<'w> {
    w: &'w World,
    hand: Option<RefCell<Hand>>,
    /// Per module: names from other modules, and whether each is written out rather than only needed in scope.
    need: RefCell<Vec<BTreeMap<(usize, String), bool>>>,
}

struct Cx<'a> {
    sub: &'a Subst,
    module: usize,
    /// Name of the receiver.
    this: &'a str,
    /// Written `Self`.
    me: Option<Ty>,
}

/// Module numbers. Everything in the root is in scope everywhere.
pub const ROOT: usize = 0;

fn indent(s: &str, out: &mut String) {
    for l in s.lines() {
        if !l.is_empty() {
            out.push_str("    ");
            out.push_str(l);
        }
        out.push('\n');
    }
}
fn list(v: &[String]) -> String {
    if v.is_empty() { String::new() } else { format!("<{}>", v.join(", ")) }
}

impl<'w> Printer<'w> {
    pub fn new(w: &'w World, hand: bool) -> Printer<'w> {
        let mut h = Hand::default();
        // Plain fns share a namespace with those of the program.
        for f in &w.funcs {
            if f.adt.is_none() && f.sig.gens.params.is_empty() {
                h.used.insert((None, f.sig.name.clone()));
            }
        }
        Printer { w, hand: hand.then(|| RefCell::new(h)), need: RefCell::new(vec![BTreeMap::new(); w.mods.len()]) }
    }
    fn name(&self, module: usize, name: &str, cx: &Cx, written: bool) -> String {
        if module != cx.module && module != ROOT {
            *self.need.borrow_mut()[cx.module].entry((module, name.to_string())).or_insert(false) |= written;
        }
        name.to_string()
    }
    fn conc(&self, t: &Ty, cx: &Cx) -> Ty {
        let t = t.subst(cx.sub);
        if self.hand.is_some() { self.w.norm(&[], &t) } else { t }
    }
    fn trait_ref(&self, tr: usize, args: &[Ty], cx: &Cx) -> String {
        let t = &self.w.traits[tr];
        let args: Vec<String> = args.iter().map(|a| self.ty(a, cx)).collect();
        format!("{}{}", if tr <= COPY { t.name.clone() } else { self.name(t.module, &t.name, cx, true) }, list(&args))
    }

    // ---- types

    fn ty(&self, t: &Ty, cx: &Cx) -> String {
        self.ty_(&self.conc(t, cx), cx, "")
    }
    fn ty_(&self, t: &Ty, cx: &Cx, life: &str) -> String {
        if t.is_adt() && cx.me.as_ref() == Some(t) {
            return "Self".into();
        }
        match t {
            Ty::Unit => "()".into(),
            Ty::Prim(p) => p.to_string(),
            Ty::Param(p) => PARAMS[*p as usize].into(),
            Ty::Adt(a, v) => {
                let m = self.w.adts[*a].module;
                if self.hand.is_some() {
                    let n = self.adt(t);
                    return self.name(m, &n, cx, true);
                }
                let args: Vec<String> = v.iter().map(|t| self.ty_(t, cx, "")).collect();
                self.name(m, &self.w.adts[*a].name, cx, true) + &list(&args)
            }
            Ty::Tup(v) => format!("({})", v.iter().map(|t| self.ty_(t, cx, "")).collect::<Vec<_>>().join(", ")),
            Ty::Arr(t, n) => format!("[{}; {n}]", self.ty_(t, cx, "")),
            Ty::Ref(t, true) => format!("&'static {}", self.ty_(t, cx, "")),
            Ty::Ref(t, false) => format!("&{life}{}", self.ty_(t, cx, "")),
            Ty::Mut(t) => format!("&{life}mut {}", self.ty_(t, cx, "")),
            Ty::Ptr(t) => format!("*mut {}", self.ty_(t, cx, "")),
            Ty::Proj(me, tr, a) => {
                let name = &self.w.traits[*tr].assoc[*a].0;
                match &**me {
                    Ty::Param(p) => format!("{}::{name}", PARAMS[*p as usize]),
                    me => format!("<{} as {}>::{name}", self.ty_(me, cx, ""), self.trait_ref(*tr, &[], cx)),
                }
            }
        }
    }
    /// Part of the name of an instance.
    fn tag(&self, t: &Ty) -> String {
        match t {
            Ty::Unit => "unit".into(),
            Ty::Prim(p) => p.to_string(),
            Ty::Adt(..) => self.adt(t),
            Ty::Tup(v) => format!("tup_{}", v.iter().map(|t| self.tag(t)).collect::<Vec<_>>().join("_")),
            Ty::Arr(t, n) => format!("arr{n}_{}", self.tag(t)),
            Ty::Ref(t, _) => format!("ref_{}", self.tag(t)),
            Ty::Mut(t) => format!("mut_{}", self.tag(t)),
            Ty::Ptr(t) => format!("ptr_{}", self.tag(t)),
            Ty::Param(_) | Ty::Proj(..) => panic!("{t:?} left in the hand-written form"),
        }
    }
    /// Name of a type in the hand-written form.
    fn adt(&self, t: &Ty) -> String {
        let Ty::Adt(a, args) = t else { unreachable!() };
        let h = self.hand.as_ref().unwrap();
        if let Some((n, _)) = h.borrow().adts.get(t) {
            return n.clone();
        }
        let mut n = self.w.adts[*a].name.clone();
        for t in args {
            n = format!("{n}_{}", self.tag(t));
        }
        let mut h = h.borrow_mut();
        let k = h.adts.len() + 1;
        h.adts.insert(t.clone(), (n.clone(), k));
        h.queue.push_back(Err(t.clone()));
        n
    }

    // ---- instances

    fn owner(&self, k: &Key) -> Option<Ty> {
        let t = match k {
            Key::Impl(i, _, s) | Key::Const(Some(i), _, _, s) => self.w.norm(&[], &self.w.impls[*i].me.subst(s)),
            Key::Provided(_, _, s) | Key::Const(None, _, _, s) => s[SELF as usize].clone().unwrap(),
            Key::Func(f, s) => {
                let a = self.w.funcs[*f].adt?;
                Ty::Adt(a, (0..self.w.adts[a].arity).map(|p| s[p].clone().unwrap()).collect())
            }
            Key::Clone(t) => t.clone(),
        };
        t.is_adt().then_some(t)
    }
    fn home(&self, k: &Key) -> usize {
        match k {
            Key::Impl(i, ..) | Key::Const(Some(i), ..) => self.w.impls[*i].module,
            Key::Provided(t, ..) | Key::Const(None, t, ..) => self.w.traits[*t].module,
            Key::Func(f, _) => self.w.funcs[*f].module,
            Key::Clone(Ty::Adt(a, _)) => self.w.adts[*a].module,
            Key::Clone(_) => unreachable!(),
        }
    }
    fn instance(&self, k: Key) -> String {
        let h = self.hand.as_ref().unwrap();
        if let Some(n) = h.borrow().names.get(&k) {
            return n.clone();
        }
        let owner = self.owner(&k);
        let (base, mut tags, alt) = match &k {
            Key::Impl(i, m, s) => {
                let im = &self.w.impls[*i];
                let mut tags: Vec<Ty> = vec![];
                if owner.is_none() { tags.push(im.me.subst(s)); }
                tags.extend(im.args.iter().map(|t| t.subst(s)));
                tags.extend(s[V as usize].clone());
                (self.w.traits[im.tr].methods[*m].sig.name.clone(), tags, &self.w.traits[im.tr].name)
            }
            Key::Provided(tr, m, s) => {
                let mut tags: Vec<Ty> = vec![];
                if owner.is_none() { tags.extend(s[SELF as usize].clone()); }
                tags.extend(s[X as usize].clone());
                tags.extend(s[V as usize].clone());
                (self.w.traits[*tr].methods[*m].sig.name.clone(), tags, &self.w.traits[*tr].name)
            }
            Key::Func(f, s) => {
                let f = &self.w.funcs[*f];
                (f.sig.name.clone(), f.sig.gens.params.iter().map(|p| s[*p as usize].clone().unwrap()).collect(), &f.sig.name)
            }
            Key::Const(i, tr, c, s) => {
                let me = match i { Some(i) => self.w.impls[*i].me.subst(s), None => s[SELF as usize].clone().unwrap() };
                (self.w.traits[*tr].consts[*c].0.clone(), if owner.is_none() { vec![me] } else { vec![] }, &self.w.traits[*tr].name)
            }
            Key::Clone(_) => ("clone".to_string(), vec![], &self.w.traits[CLONE].name),
        };
        let mut n = base.clone();
        for t in tags.drain(..) {
            n = format!("{n}_{}", self.tag(&self.w.norm(&[], &t)));
        }
        let mut h = h.borrow_mut();
        if !h.used.insert((owner.clone(), n.clone())) {
            n = format!("{n}_{}", alt.to_lowercase());
            let base = n.clone();
            let mut i = 2;
            while !h.used.insert((owner.clone(), n.clone())) {
                n = format!("{base}_{i}");
                i += 1;
            }
        }
        h.names.insert(k.clone(), n.clone());
        h.queue.push_back(Ok(k));
        n
    }
    /// Selects the code for a trait method.
    fn select(&self, tr: usize, args: &[Ty], me: &Ty, m: usize, v: Option<Ty>) -> Key {
        let Some(How::Impl(i, mut s)) = self.w.prove(&[], me, tr, args) else {
            panic!("no impl of {} for {me:?}", self.w.traits[tr].name)
        };
        if self.w.impls[i].bodies[m].is_some() {
            s[V as usize] = v;
            return Key::Impl(i, m, s);
        }
        let mut s = NONE;
        s[SELF as usize] = Some(me.clone());
        s[X as usize] = args.first().cloned();
        s[V as usize] = v;
        Key::Provided(tr, m, s)
    }
    /// Path or bare name of an instance, for a call without receiver.
    fn path(&self, k: &Key, cx: &Cx) -> String {
        let n = self.instance(k.clone());
        match self.owner(k) {
            Some(t) => format!("{}::{n}", self.ty_(&t, cx, "")),
            None => self.name(self.home(k), &n, cx, true),
        }
    }

    // ---- bodies

    fn rope(&self, r: &R, cx: &Cx, out: &mut String) {
        for p in r {
            match p {
                P::Str(s) => out.push_str(s),
                P::Ty(t) => out.push_str(&self.ty(t, cx)),
                P::This => out.push_str(cx.this),
                P::Call(c) => self.call(c, cx, out),
                P::Const(t, tr, c) => {
                    let t = self.conc(t, cx);
                    let name = &self.w.traits[*tr].consts[*c].0;
                    if self.hand.is_some() {
                        let Some(How::Impl(i, s)) = self.w.prove(&[], &t, *tr, &[]) else { panic!("no impl for a const of {t:?}") };
                        let k = if self.w.impls[i].consts[*c].is_some() { Key::Const(Some(i), *tr, *c, s) } else { Key::Const(None, *tr, *c, sub(&[(SELF, t)])) };
                        out.push_str(&self.path(&k, cx));
                    } else if matches!(t, Ty::Param(_)) {
                        let _ = write!(out, "{}::{name}", self.ty_(&t, cx, ""));
                    } else {
                        let _ = write!(out, "<{} as {}>::{name}", self.ty_(&t, cx, ""), self.trait_ref(*tr, &[], cx));
                    }
                }
                P::Ctor(t, v, infer) => {
                    let t = self.conc(t, cx);
                    let Ty::Adt(a, args) = &t else { unreachable!() };
                    let mut s = self.ty_(&t, cx, "");
                    if self.hand.is_none() && s != "Self" && !args.is_empty() {
                        s = self.name(self.w.adts[*a].module, &self.w.adts[*a].name, cx, true);
                        if !infer {
                            s = s + "::" + &list(&args.iter().map(|t| self.ty_(t, cx, "")).collect::<Vec<_>>());
                        }
                    }
                    out.push_str(&s);
                    if let Some(v) = v {
                        let _ = write!(out, "::{v}");
                    }
                }
            }
        }
    }
    fn args(&self, first: Option<String>, args: &[R], cx: &Cx, out: &mut String) {
        out.push('(');
        let mut sep = "";
        if let Some(f) = first {
            out.push_str(&f);
            sep = ", ";
        }
        for a in args {
            out.push_str(sep);
            self.rope(a, cx, out);
            sep = ", ";
        }
        out.push(')');
    }
    fn call(&self, c: &Call, cx: &Cx, out: &mut String) {
        let hand = self.hand.is_some();
        let recv = c.recv.as_ref().map(|(r, pk)| {
            let mut s = String::new();
            self.rope(r, cx, &mut s);
            (s, *pk)
        });
        // The receiver as an ordinary argument.
        let explicit = |k: Recv| recv.as_ref().map(|(s, pk)| match (k, pk) {
            (Recv::Ref, Pk::Value) => format!("&{s}"),
            (Recv::Ref, Pk::Mut) => format!("&*{s}"),
            (Recv::Mut, Pk::Value) => format!("&mut {s}"),
            _ => s.clone(),
        });
        match &c.f {
            Callee::Clone(t) => {
                let t = self.conc(t, cx);
                let (s, pk) = recv.as_ref().unwrap();
                if hand {
                    let s = if *pk == Pk::Value { s.clone() } else { format!("*{s}") };
                    out.push_str(&self.clone_of(&t, &s));
                } else if c.style == Style::Dot {
                    let _ = write!(out, "{s}.clone()");
                } else {
                    let _ = write!(out, "Clone::clone({})", explicit(Recv::Ref).unwrap());
                }
            }
            Callee::Func(f, s) => {
                let func = &self.w.funcs[*f];
                let mut full = NONE;
                for (i, t) in s.iter().enumerate() {
                    full[i] = t.as_ref().map(|t| self.conc(t, cx));
                }
                let own = &func.sig.gens.params;
                if hand {
                    let k = Key::Func(*f, full);
                    match recv {
                        Some((r, _)) => {
                            let _ = write!(out, "{r}.{}", self.instance(k));
                        }
                        None => out.push_str(&self.path(&k, cx)),
                    }
                } else {
                    let fish = if own.is_empty() || (c.infer && own.iter().all(|p| func.sig.params.iter().any(|(_, t)| t.fixes(*p)))) {
                        String::new()
                    } else {
                        format!("::{}", list(&own.iter().map(|p| self.ty_(full[*p as usize].as_ref().unwrap(), cx, "")).collect::<Vec<_>>()))
                    };
                    match (&recv, func.adt) {
                        (Some((r, _)), _) => {
                            let _ = write!(out, "{r}.{}{fish}", func.sig.name);
                        }
                        (None, Some(a)) => {
                            let t = Ty::Adt(a, (0..self.w.adts[a].arity).map(|p| s[p].clone().unwrap()).collect());
                            self.rope(&vec![P::Ctor(t, Some(func.sig.name.clone()), c.infer && c.style == Style::Trait)], cx, out);
                            out.push_str(&fish);
                        }
                        (None, None) => {
                            out.push_str(&self.name(func.module, &func.sig.name, cx, true));
                            out.push_str(&fish);
                        }
                    }
                }
                self.args(None, &c.args, cx, out);
            }
            Callee::Method { tr, args, me, m, v } => {
                let me = self.conc(me, cx);
                let t = &self.w.traits[*tr];
                let sig = &t.methods[*m].sig;
                let v = v.as_ref().map(|v| self.conc(v, cx));
                if hand {
                    let args: Vec<Ty> = args.iter().map(|t| self.conc(t, cx)).collect();
                    let k = self.select(*tr, &args, &me, *m, v);
                    match (&recv, self.owner(&k)) {
                        (Some((r, _)), Some(_)) => {
                            let _ = write!(out, "{r}.{}", self.instance(k));
                            self.args(None, &c.args, cx, out);
                        }
                        _ => {
                            out.push_str(&self.path(&k, cx));
                            self.args(explicit(sig.recv), &c.args, cx, out);
                        }
                    }
                    return;
                }
                let mut style = c.style;
                if matches!(style, Style::Dot | Style::Path) && self.w.clash.contains(&sig.name) {
                    style = Style::Qual;
                }
                if style == Style::Path && !matches!(me, Ty::Param(_) | Ty::Adt(..) | Ty::Prim(_)) {
                    style = Style::Qual;
                }
                let fish = match &v {
                    Some(v) if !c.infer => format!("::<{}>", self.ty_(v, cx, "")),
                    _ => String::new(),
                };
                // Bounds supply their methods wherever the trait is defined.
                if matches!(style, Style::Dot | Style::Path) && (t.blanket || !matches!(me, Ty::Param(_))) {
                    self.name(t.module, &t.name, cx, false);
                }
                match style {
                    Style::Dot => {
                        let _ = write!(out, "{}.{}{fish}", recv.as_ref().unwrap().0, sig.name);
                        return self.args(None, &c.args, cx, out);
                    }
                    Style::Path => match &me {
                        Ty::Adt(_, a) if !a.is_empty() => self.rope(&vec![P::Ctor(me.clone(), Some(sig.name.clone()), false)], &Cx { sub: &NONE, module: cx.module, this: cx.this, me: cx.me.clone() }, out),
                        me => {
                            let _ = write!(out, "{}::{}", self.ty_(me, cx, ""), sig.name);
                        }
                    },
                    Style::Trait => {
                        let _ = write!(out, "{}::{}", self.name(t.module, &t.name, cx, true), sig.name);
                    }
                    Style::Qual => {
                        let _ = write!(out, "<{} as {}>::{}", self.ty_(&me, cx, ""), self.trait_ref(*tr, args, cx), sig.name);
                    }
                }
                out.push_str(&fish);
                self.args(explicit(sig.recv), &c.args, cx, out);
            }
        }
    }
    /// `place.clone()` without traits; the place may start with a `*`.
    fn clone_of(&self, t: &Ty, place: &str) -> String {
        if self.w.prove(&[], t, COPY, &[]).is_some() {
            return place.to_string();
        }
        match t {
            Ty::Adt(..) => format!("{}.{}()", place.trim_start_matches('*'), self.instance(Key::Clone(t.clone()))),
            Ty::Tup(v) => format!("({})", v.iter().enumerate().map(|(i, t)| self.clone_of(t, &format!("{}.{i}", place.trim_start_matches('*')))).collect::<Vec<_>>().join(", ")),
            Ty::Arr(t, n) => format!("[{}]", (0..*n).map(|i| self.clone_of(t, &format!("{}[{i}]", place.trim_start_matches('*')))).collect::<Vec<_>>().join(", ")),
            _ => unreachable!(),
        }
    }

    // ---- items

    /// (`<..>`, where-clause)
    fn gens(&self, g: &Gens, life: bool, cx: &Cx) -> (String, String) {
        if self.hand.is_some() {
            return (if life { "<'a>".into() } else { String::new() }, String::new());
        }
        let mut v: Vec<String> = if life { vec!["'a".into()] } else { vec![] };
        let mut by: Vec<(Ty, Vec<String>)> = g.params.iter().map(|p| (Ty::Param(*p), vec![])).collect();
        for p in &g.preds {
            let b = self.trait_ref(p.tr, &p.args, cx);
            match by.iter_mut().find(|(t, _)| *t == p.ty) {
                Some((_, l)) => l.push(b),
                None => by.push((p.ty.clone(), vec![b])),
            }
        }
        let mut wh = String::new();
        for (i, (t, bs)) in by.iter().enumerate() {
            let t = self.ty_(t, cx, "");
            let own = i < g.params.len();
            if own && (g.wher || bs.is_empty()) {
                v.push(t.clone());
            } else if own {
                v.push(format!("{t}: {}", bs.join(" + ")));
            }
            if !bs.is_empty() && (g.wher || !own) {
                let _ = write!(wh, "\n    {t}: {},", bs.join(" + "));
            }
        }
        (list(&v), if wh.is_empty() { wh } else { format!("\nwhere{wh}") })
    }
    /// A fn; `body` is none for a required method.
    fn func(&self, sig: &Sig, name: &str, vis: &str, body: Option<&R>, plain_me: Option<&Ty>, cx: &Cx) -> String {
        let life = if sig.life { "'a " } else { "" };
        let (g, wh) = self.gens(&sig.gens, sig.life, cx);
        let ty = |t: &Ty| self.ty_(&self.conc(t, cx), cx, life);
        let mut ps: Vec<String> = match (sig.recv, plain_me) {
            (Recv::None, _) => vec![],
            (Recv::Ref, None) => vec![format!("&{life}self")],
            (Recv::Mut, None) => vec![format!("&{life}mut self")],
            (Recv::Val, None) => vec!["self".into()],
            (Recv::Ref, Some(t)) => vec![format!("this: {}", ty(&rf(t)))],
            (Recv::Mut, Some(t)) => vec![format!("this: {}", ty(&mt(t)))],
            (Recv::Val, Some(t)) => vec![format!("this: {}", ty(t))],
        };
        ps.extend(sig.params.iter().map(|(n, t)| format!("{n}: {}", ty(t))));
        let mut s = format!("{vis}fn {name}{g}({})", ps.join(", "));
        if sig.ret != Ty::Unit {
            let _ = write!(s, " -> {}", ty(&sig.ret));
        }
        s += &wh;
        match body {
            None => s += ";\n",
            Some(b) => {
                s += if wh.is_empty() { " {\n" } else { "\n{\n" };
                let mut t = String::new();
                self.rope(b, cx, &mut t);
                indent(&t, &mut s);
                s += "}\n";
            }
        }
        s
    }
    fn adt_text(&self, a: usize, head: &str, derive: &str, sub: &Subst) -> String {
        let d = &self.w.adts[a];
        let cx = Cx { sub, module: d.module, this: "self", me: None };
        let mut s = format!("{derive}pub {} {head}", if d.kind == Kind::Enum { "enum" } else { "struct" });
        let fields = |v: &Variant, vis: &str| v.fields.iter().map(|(n, t)| match v.shape {
            Shape::Tuple => format!("{vis}{}", self.ty(t, &cx)),
            _ => format!("{vis}{n}: {}", self.ty(t, &cx)),
        }).collect::<Vec<_>>();
        if d.kind != Kind::Enum {
            let v = &d.variants[0];
            return s + &match v.shape {
                Shape::Unit => ";\n".into(),
                Shape::Tuple => format!("({});\n", fields(v, "pub ").join(", ")),
                Shape::Named => format!(" {{\n{}}}\n", fields(v, "    pub ").iter().map(|f| format!("{f},\n")).collect::<String>()),
            };
        }
        s += " {\n";
        for v in &d.variants {
            s += &match v.shape {
                Shape::Unit => format!("    {},\n", v.name),
                Shape::Tuple => format!("    {}({}),\n", v.name, fields(v, "").join(", ")),
                Shape::Named => format!("    {} {{ {} }},\n", v.name, fields(v, "").join(", ")),
            };
        }
        s + "}\n"
    }

    fn trait_item(&self, it: Item) -> String {
        let w = self.w;
        match it {
            Item::Adt(a) => {
                let d = &w.adts[a];
                let ps: Vec<String> = (0..d.arity).map(|p| PARAMS[p].to_string()).collect();
                let derive = match (d.clone, d.copy) { (true, true) => "#[derive(Clone, Copy)]\n", (true, false) => "#[derive(Clone)]\n", _ => "" };
                d.doc.clone() + &self.adt_text(a, &format!("{}{}", d.name, list(&ps)), derive, &NONE)
            }
            Item::Trait(t) => {
                let d = &w.traits[t];
                let cx = Cx { sub: &NONE, module: d.module, this: "self", me: None };
                let (g, wh) = self.gens(&d.gens, false, &cx);
                let sup: Vec<String> = d.supers.iter().map(|s| self.trait_ref(*s, &[], &cx)).collect();
                let mut s = format!("{}pub trait {}{g}{}{}{wh} {{\n", d.doc, d.name, if sup.is_empty() { "" } else { ": " }, sup.join(" + "));
                for (n, b) in &d.assoc {
                    let b: Vec<String> = b.iter().map(|b| self.trait_ref(*b, &[], &cx)).collect();
                    let _ = writeln!(s, "    type {n}{}{};", if b.is_empty() { "" } else { ": " }, b.join(" + "));
                }
                for (n, t, v) in &d.consts {
                    let mut e = String::new();
                    if let Some(v) = v { e += " = "; self.rope(v, &cx, &mut e); }
                    let _ = writeln!(s, "    const {n}: {}{e};", self.ty(t, &cx));
                }
                for m in &d.methods {
                    indent(&(m.doc.clone() + &self.func(&m.sig, &m.sig.name, "", m.body.as_ref(), None, &cx)), &mut s);
                }
                s + "}\n"
            }
            Item::Impl(i) => {
                let d = &w.impls[i];
                let t = &w.traits[d.tr];
                let head = Cx { sub: &NONE, module: d.module, this: "self", me: None };
                let cx = Cx { sub: &NONE, module: d.module, this: "self", me: Some(d.me.clone()) };
                let (g, wh) = self.gens(&d.gens, false, &head);
                let mut s = format!("impl{g} {} for {}{wh}{}", self.trait_ref(d.tr, &d.args, &head), self.ty(&d.me, &head), if wh.is_empty() { " " } else { "\n" });
                let mut b = String::new();
                for (k, a) in d.assoc.iter().enumerate() { let _ = writeln!(b, "type {} = {};", t.assoc[k].0, self.ty(a, &head)); }
                for (k, c) in d.consts.iter().enumerate() {
                    if let Some(c) = c {
                        let mut e = String::new();
                        self.rope(c, &cx, &mut e);
                        let _ = writeln!(b, "const {}: {} = {e};", t.consts[k].0, self.ty(&t.consts[k].1, &cx));
                    }
                }
                for (m, body) in d.bodies.iter().enumerate() {
                    let Some(body) = body else { continue };
                    if !b.is_empty() { b.push('\n'); }
                    b += &self.func(&impl_sig(w, d, m, d.projs), &t.methods[m].sig.name, "", Some(body), None, &cx);
                }
                if b.is_empty() { return s + "{}\n"; }
                s += "{\n";
                indent(&b, &mut s);
                s + "}\n"
            }
            Item::Inherent(a) => {
                let d = &w.adts[a];
                let me = Ty::Adt(a, (0..d.arity).map(|p| Ty::Param(p as u8)).collect());
                let head = Cx { sub: &NONE, module: d.module, this: "self", me: None };
                let cx = Cx { sub: &NONE, module: d.module, this: "self", me: Some(me.clone()) };
                let (g, wh) = self.gens(&d.inh, false, &head);
                let fs: Vec<String> = w.funcs.iter().filter(|f| f.adt == Some(a)).map(|f| f.doc.clone() + &self.func(&f.sig, &f.sig.name, "pub ", Some(&f.body), None, &cx)).collect();
                if fs.is_empty() { return String::new(); }
                let mut s = format!("impl{g} {}{wh}{}{{\n", self.ty(&me, &head), if wh.is_empty() { " " } else { "\n" });
                indent(&fs.join("\n"), &mut s);
                s + "}\n"
            }
            Item::Fn(f) => {
                let d = &w.funcs[f];
                let cx = Cx { sub: &NONE, module: d.module, this: "self", me: None };
                d.doc.clone() + &self.func(&d.sig, &d.sig.name, "pub ", Some(&d.body), None, &cx)
            }
        }
    }
    /// Text of one instance.
    fn instance_text(&self, k: &Key) -> String {
        let w = self.w;
        let name = self.instance(k.clone());
        let owner = self.owner(k);
        let first = |kind: u8, a: usize, b: usize| self.hand.as_ref().unwrap().borrow_mut().documented.insert((kind, a, b));
        let module = self.home(k);
        let this = if owner.is_some() { "self" } else { "this" };
        match k {
            Key::Impl(i, m, s) => {
                let im = &w.impls[*i];
                let cx = Cx { sub: s, module, this, me: owner.clone() };
                self.func(&impl_sig(w, im, *m, false), &name, "pub ", im.bodies[*m].as_ref(), owner.is_none().then_some(&im.me), &cx)
            }
            Key::Provided(t, m, s) => {
                let d = &w.traits[*t].methods[*m];
                let cx = Cx { sub: s, module, this, me: owner.clone() };
                let doc = if first(0, *t, *m) { d.doc.clone() } else { String::new() };
                doc + &self.func(&d.sig, &name, "pub ", Some(d.body.as_ref().expect("provided")), owner.is_none().then_some(&Ty::Param(SELF)), &cx)
            }
            Key::Func(f, s) => {
                let d = &w.funcs[*f];
                let cx = Cx { sub: s, module, this, me: owner.clone() };
                let doc = if first(1, *f, 0) { d.doc.clone() } else { String::new() };
                doc + &self.func(&d.sig, &name, "pub ", Some(&d.body), None, &cx)
            }
            Key::Const(i, t, c, s) => {
                let d = &w.traits[*t].consts[*c];
                let v = i.map_or(d.2.as_ref(), |i| w.impls[i].consts[*c].as_ref()).unwrap();
                // `Self` in the value is the type itself.
                let mut full = s.clone();
                if let Some(i) = i { full[SELF as usize] = Some(w.impls[*i].me.subst(s)); }
                let cx = Cx { sub: &full, module, this, me: owner.clone() };
                let mut e = String::new();
                self.rope(v, &cx, &mut e);
                format!("pub const {name}: {} = {e};\n", self.ty(&d.1, &cx))
            }
            Key::Clone(t) => {
                let Ty::Adt(a, args) = t else { unreachable!() };
                let d = &w.adts[*a];
                let mut s = NONE;
                for (i, t) in args.iter().enumerate() { s[i] = Some(t.clone()); }
                let field = |place: String, t: &Ty| self.clone_of(&w.norm(&[], &t.subst(&s)), &place);
                let build = |v: &Variant, vs: Vec<String>| match v.shape {
                    Shape::Unit => String::new(),
                    Shape::Tuple => format!("({})", vs.join(", ")),
                    Shape::Named => format!(" {{ {} }}", v.fields.iter().zip(vs).map(|(f, v)| format!("{}: {v}", f.0)).collect::<Vec<_>>().join(", ")),
                };
                let mut b = String::new();
                if d.kind == Kind::Enum {
                    b += "match self {\n";
                    for v in &d.variants {
                        let names: Vec<String> = (0..v.fields.len()).map(|i| format!("v{i}")).collect();
                        let vs = v.fields.iter().enumerate().map(|(i, f)| field(format!("*v{i}"), &f.1)).collect();
                        let _ = writeln!(b, "    Self::{}{} => Self::{}{},", v.name, build(v, names), v.name, build(v, vs));
                    }
                    b += "}\n";
                } else {
                    let v = &d.variants[0];
                    let vs = v.fields.iter().enumerate().map(|(i, f)| field(format!("self.{}", if v.shape == Shape::Tuple { i.to_string() } else { f.0.clone() }), &f.1)).collect();
                    let _ = writeln!(b, "Self{}", build(v, vs));
                }
                let mut s = format!("pub fn {name}(&self) -> Self {{\n");
                indent(&b, &mut s);
                s + "}\n"
            }
        }
    }

    /// Imports of a module. In the trait form some traits come in `as _`, and some modules by a glob.
    fn imports(&self, m: usize, seed: u64) -> String {
        let need = &self.need.borrow()[m];
        let mut by: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        for ((from, name), written) in need {
            let h = crate::rng::Rng::stream(seed ^ 0x5eed, (m * 1000 + name.len() * 31 + *from) as u64).below(100);
            by.entry(*from).or_default().push(if *written || h < 65 { name.clone() } else { format!("{name} as _") });
        }
        // All of `kinds` (module 2), needed or not: the drivers name type arguments, and nothing else may depend on
        // `--instances`.
        if self.hand.is_none() && m > 2 { by.entry(2).or_default(); }
        let mut s = String::new();
        for (from, names) in by {
            let path = &self.w.mods[from].name;
            if (self.hand.is_none() && from == 2) || names.len() > 2 && crate::rng::Rng::stream(seed ^ 0x9106, (m * 1000 + from) as u64).pct(25) {
                let _ = writeln!(s, "use crate::{path}::*;");
            } else if names.len() == 1 {
                let _ = writeln!(s, "use crate::{path}::{};", names[0]);
            } else {
                let mut line = format!("use crate::{path}::{{");
                let mut width = line.len();
                for (i, n) in names.iter().enumerate() {
                    if i > 0 { line += ","; }
                    if width + n.len() > 110 { line += "\n    "; width = 4; } else if i > 0 { line += " "; }
                    line += n;
                    width += n.len() + 2;
                }
                let _ = writeln!(s, "{line}}};");
            }
        }
        s
    }

    /// Texts of all modules: imports and items, without the enclosing braces. `drivers` are (module, name, body,
    /// arguments of `T` and `U`); second result: number of instances in the hand-written form.
    pub fn modules(&self, drivers: &[(usize, String, R, Subst)], seed: u64) -> (Vec<String>, usize) {
        let w = self.w;
        let mut drive = vec![String::new(); w.mods.len()];
        for (m, name, body, s) in drivers {
            let cx = Cx { sub: s, module: *m, this: "self", me: None };
            let mut t = String::new();
            self.rope(body, &cx, &mut t);
            let _ = write!(drive[*m], "\nfn {name}(s: u64) -> u64 {{\n    let mut acc = s;\n");
            indent(&t, &mut drive[*m]);
            drive[*m] += "    acc\n}\n";
        }
        let mut texts = vec![String::new(); w.mods.len()];
        if self.hand.is_none() {
            for (m, md) in w.mods.iter().enumerate() {
                for it in &md.items {
                    let t = self.trait_item(*it);
                    if !t.is_empty() {
                        texts[m] += "\n";
                        texts[m] += &t;
                    }
                }
            }
        } else {
            self.by_hand(&mut texts);
        }
        let n = self.hand.as_ref().map_or(0, |h| h.borrow().instances);
        let out = (0..w.mods.len()).map(|m| format!("{}{}{}", self.imports(m, seed), texts[m], drive[m])).collect();
        (out, n)
    }
    fn by_hand(&self, texts: &mut [String]) {
        let w = self.w;
        // Position of each item in its module.
        let (mut pa, mut pt, mut pi, mut ph, mut pf) = (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new());
        for md in &w.mods {
            for (p, it) in md.items.iter().enumerate() {
                match *it {
                    Item::Adt(a) => { pa.insert(a, p); }
                    Item::Trait(t) => { pt.insert(t, p); }
                    Item::Impl(i) => { pi.insert(i, p); }
                    Item::Inherent(a) => { ph.insert(a, p); }
                    Item::Fn(f) => { pf.insert(f, p); }
                }
            }
        }
        // Items without parameters are there whether used or not.
        for md in &w.mods {
            for it in &md.items {
                match *it {
                    Item::Adt(a) if w.adts[a].arity == 0 => { self.adt(&Ty::Adt(a, vec![])); }
                    Item::Fn(f) if w.funcs[f].sig.gens.params.is_empty() => { self.instance(Key::Func(f, NONE)); }
                    Item::Inherent(a) if w.adts[a].arity == 0 => {
                        for (f, d) in w.funcs.iter().enumerate() {
                            if d.adt == Some(a) && d.sig.gens.params.is_empty() { self.instance(Key::Func(f, NONE)); }
                        }
                    }
                    Item::Impl(i) if w.impls[i].gens.params.is_empty() => {
                        for (m, b) in w.impls[i].bodies.iter().enumerate() {
                            if b.is_some() && w.traits[w.impls[i].tr].methods[m].sig.gens.params.is_empty() { self.instance(Key::Impl(i, m, NONE)); }
                        }
                    }
                    _ => {}
                }
            }
        }
        // (module, position, type) -> name of the type, its declaration, fns
        let mut out: BTreeMap<(usize, usize, usize), (String, String, Vec<String>)> = BTreeMap::new();
        loop {
            let Some(k) = self.hand.as_ref().unwrap().borrow_mut().queue.pop_front() else { break };
            match k {
                Err(t) => {
                    let Ty::Adt(a, args) = &t else { unreachable!() };
                    let mut s = NONE;
                    for (i, t) in args.iter().enumerate() { s[i] = Some(t.clone()); }
                    let derive = if w.prove(&[], &t, COPY, &[]).is_some() { "#[derive(Clone, Copy)]\n" } else { "" };
                    let (name, n) = self.hand.as_ref().unwrap().borrow().adts[&t].clone();
                    let mut text = self.adt_text(*a, &name, derive, &s);
                    if self.hand.as_ref().unwrap().borrow_mut().documented.insert((2, *a, 0)) { text = w.adts[*a].doc.clone() + &text; }
                    out.entry((w.adts[*a].module, pa[a], n)).or_default().1 = text;
                }
                Ok(k) => {
                    let pos = match &k {
                        Key::Impl(i, ..) | Key::Const(Some(i), ..) => pi[i],
                        Key::Provided(t, ..) | Key::Const(None, t, ..) => pt[t],
                        Key::Func(f, _) => match w.funcs[*f].adt { Some(a) => ph[&a], None => pf[f] },
                        Key::Clone(Ty::Adt(a, _)) => pa[a],
                        Key::Clone(_) => unreachable!(),
                    };
                    let text = self.instance_text(&k);
                    let module = self.home(&k);
                    let (head, n) = match self.owner(&k) {
                        Some(t) => (self.ty_(&t, &Cx { sub: &NONE, module, this: "", me: None }, ""), self.hand.as_ref().unwrap().borrow().adts[&t].1),
                        None => (String::new(), 0),
                    };
                    self.hand.as_ref().unwrap().borrow_mut().instances += 1;
                    let e = out.entry((module, pos, n)).or_default();
                    e.0 = head;
                    e.2.push(text);
                }
            }
        }
        for ((m, ..), (head, decl, v)) in out {
            let t = &mut texts[m];
            if !decl.is_empty() {
                t.push('\n');
                t.push_str(&decl);
            }
            if v.is_empty() { continue; }
            t.push('\n');
            if head.is_empty() {
                t.push_str(&v.join("\n"));
            } else {
                let _ = writeln!(t, "impl {head} {{");
                indent(&v.join("\n"), t);
                t.push_str("}\n");
            }
        }
    }
}

/// Signature of a trait's method as an impl writes it.
fn impl_sig(w: &World, i: &Impl, m: usize, projs: bool) -> Sig {
    let mut sig = w.traits[i.tr].methods[m].sig.clone();
    let mut s = NONE;
    s[SELF as usize] = Some(i.me.clone());
    s[X as usize] = i.args.first().cloned();
    let f = |t: &Ty| {
        t.map(&mut |t| match t {
            Ty::Proj(me, tr, a) if **me == Ty::Param(SELF) && *tr == i.tr => Some(if projs { t.clone() } else { i.assoc[*a].clone() }),
            Ty::Param(p) => s[*p as usize].clone(),
            _ => None,
        })
    };
    sig.params = sig.params.iter().map(|(n, t)| (n.clone(), f(t))).collect();
    sig.ret = f(&sig.ret);
    sig
}
