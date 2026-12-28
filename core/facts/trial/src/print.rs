//! What a build came to, as sorted lines without any internal number. Used for the engine and for the yardstick.
use crate::{
    language::{model::*, syntax::*, types::*, units::*},
    project::Project,
};
use derust_facts::FactId;
use std::collections::BTreeSet;

pub trait Answers {
    fn view(&self) -> View<'_>;
    fn syms(&self) -> &Symbols;
    fn types(&self) -> &Types;
    fn out(&self, i: ItemId, k: usize) -> Option<&Out>;
    /// Of an implementation whose header does not say it.
    fn stands(&self, i: ItemId) -> Option<&Out>;
    /// Those that a root reaches.
    fn insts(&self) -> Vec<(FactId, ItemId, Vec<Ty>, &Out)>;
    fn broken(&self) -> Vec<String>;
    /// Is there any result with a message? What a compiler looks at to know whether there is a program.
    fn loud(&self) -> bool;
}
struct Pr<'a> {
    v: View<'a>,
    s: &'a Symbols,
    t: &'a Types,
    paths: Map<ItemId, String>,
}

pub fn answer(a: &impl Answers) -> Vec<String> {
    let b = a.broken();
    if !b.is_empty() {
        return b;
    }
    let v = a.view();
    let mut p = Pr { v, s: a.syms(), t: a.types(), paths: Map::default() };
    for c in v.crates.iter().flatten() {
        let n = p.s.text(c.name).to_string();
        p.paths.insert(c.root, n.clone());
        p.kids(c.root, &n, &mut Map::default())
    }
    let mut out = BTreeSet::new();
    let mut refs: Map<ItemId, &[ItemId]> = Map::default();
    let err = |i: ItemId, tok: u32, m: &str| {
        let (f, l) = v.line(i, tok);
        format!("error {f}:{l} {m}")
    };
    for c in v.crates.iter().flatten() {
        for (ix, it) in c.items.iter().enumerate() {
            let Some(it) = it else { continue };
            let i = ItemId::new(c.id, ix);
            let trouble = it.problem.or(it.place.as_ref().and_then(|p| p.problem));
            if let Some(w) = trouble {
                out.insert(if it.kind == Kind::Exp {
                    err(it.list, v.item(it.list).whole.0, w)
                } else if it.scope == NO_ITEM {
                    format!("error {}:0 {w}", c.root_file)
                } else {
                    err(i, it.whole.0, w)
                });
            }
            if it.kind == Kind::Exp || it.scope == NO_ITEM {
                continue;
            }
            let path = &p.paths[&i];
            let (f, l) = v.line(i, it.whole.0);
            out.insert(format!("item {path} at {f}:{l}"));
            match it.kind {
                Kind::Bad => {
                    out.insert(err(i, it.whole.0, "expected an item"));
                }
                Kind::Call => {
                    if it.kids.len() != 1 {
                        out.insert(err(
                            i,
                            it.whole.0,
                            &format!(
                                "{} macro `{}`",
                                if it.kids.is_empty() { "cannot find" } else { "ambiguous" },
                                p.s.text(it.name)
                            ),
                        ));
                    }
                }
                _ => {}
            }
            if let Some(Out { val: Val::Stands(at), msgs }) = a.stands(i) {
                for m in msgs {
                    out.insert(err(i, it.head.0, &p.msg(m)));
                }
                if let Some(t) = at {
                    out.insert(format!("{path} stands at {}", p.ty(*t)));
                }
            }
            for k in 0..3 {
                let Some(o) = a.out(i, k) else { continue };
                for m in &o.msgs {
                    out.insert(err(
                        i,
                        if it.kind == Kind::Use {
                            it.whole.0
                        } else if m.in_body {
                            it.body.0 + m.tok
                        } else {
                            it.head.0 + m.tok
                        },
                        &p.msg(m),
                    ));
                }
                match &o.val {
                    Val::Sig(s) => {
                        if !s.rings.is_empty() {
                            refs.insert(i, &s.rings);
                        }
                        out.insert(p.sig(path, s, None));
                    }
                    Val::Header(s, t, _) => {
                        out.insert(p.sig(path, s, *t));
                    }
                    Val::Fields(fs, _) => {
                        out.insert(format!(
                            "{path} {{{}}}",
                            fs.iter()
                                .map(|(n, t)| format!("{}: {}", p.s.text(*n), p.ty(*t)))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ));
                    }
                    Val::Const(x, r) => {
                        if !r.is_empty() {
                            refs.insert(i, r);
                        }
                        out.insert(format!("{path} = {}", num(*x)));
                    }
                    Val::Use(ls) => {
                        for (l, each) in ls.iter().enumerate() {
                            out.insert(format!(
                                "{path} {l} is {}",
                                each.iter()
                                    .map(|d| p.defs(d, ","))
                                    .collect::<Vec<_>>()
                                    .join("|")
                                    .trim_end_matches('|')
                            ));
                        }
                    }
                    Val::Body { entries, text, exists, .. } => {
                        let es: BTreeSet<String> = entries
                            .iter()
                            .filter_map(|e| {
                                Some(match e {
                                    Entry::Def(d) => p.def(*d),
                                    Entry::Assoc(t, n, l) => format!("{}::{} {}", p.ty(*t), p.s.text(*n), p.list(l)),
                                    Entry::Method(n, l) => format!(".{} {}", p.s.text(*n), p.list(l)),
                                    Entry::Macro(d) => format!("{}!", p.def(*d)),
                                    Entry::Const(i, x) => format!("{} = {}", p.paths[i], num(*x)),
                                    Entry::Fields(i, h) => format!("{} made of {h:x}", p.paths[i]),
                                    Entry::Text(_) => return None,
                                })
                            })
                            .collect();
                        out.insert(format!(
                            "{path} does {}",
                            if *exists {
                                format!("{text:x} [{}]", es.into_iter().collect::<Vec<_>>().join("; "))
                            } else {
                                String::new()
                            }
                        ));
                    }
                    _ => {}
                }
            }
        }
    }
    let insts = a.insts();
    let names: Map<FactId, String> = insts
        .iter()
        .map(|(n, i, g, _)| {
            (*n, format!("{}<{}>", p.paths[i], g.iter().map(|t| p.ty(*t)).collect::<Vec<_>>().join(", ")))
        })
        .collect();
    for (n, i, _, o) in &insts {
        for m in &o.msgs {
            out.insert(err(*i, v.item(*i).head.0 + m.tok, &p.msg(m)));
        }
        let Val::Inst { code, callees } = &o.val else {
            unreachable!()
        };
        let mut c: Vec<&str> = callees.iter().map(|c| &*names[c]).collect();
        c.sort();
        out.insert(format!("code {} {code:x} calls {}", names[n], c.join(" ")));
    }
    for i in refs.keys() {
        let (mut seen, mut todo): (Set<ItemId>, _) = (Set::default(), refs[i].to_vec());
        while let Some(j) = todo.pop() {
            if seen.insert(j) {
                todo.extend(refs.get(&j).into_iter().flat_map(|r| r.iter()))
            }
        }
        if seen.contains(i) {
            out.insert(err(*i, v.item(*i).whole.0, "cycle"));
        }
    }
    // messages of facts by the engine's own account, the others by the lines
    let mine = insts.iter().any(|x| !x.3.msgs.is_empty())
        || v.crates
            .iter()
            .flatten()
            .flat_map(|c| (0..c.items.len()).map(|i| ItemId::new(c.id, i)))
            .any(|i| {
                v.get(i).is_some()
                    && (0..3)
                        .map(|k| a.out(i, k))
                        .chain([a.stands(i)])
                        .flatten()
                        .any(|o| !o.msgs.is_empty())
            });
    let failed = a.loud() || !mine && out.iter().any(|l| l.starts_with("error"));
    out.insert(format!("exit {}", failed as u8));
    out.into_iter().collect()
}
fn num(c: ConstVal) -> String {
    match c {
        ConstVal::Int(i) => i.to_string(),
        ConstVal::Opaque => "?".into(),
        ConstVal::Bad => "{error}".into(),
    }
}
impl Pr<'_> {
    fn kids(&mut self, list: ItemId, path: &str, seen: &mut Map<(Kind, Sym), u32>) {
        for &k in &self.v.item(list).kids {
            let it = self.v.item(k);
            if it.kind == Kind::Exp {
                self.kids(k, path, seen);
                continue;
            }
            let n = seen.entry((it.kind, it.name)).or_default();
            let mut s = format!("{path}::{} {}", format!("{:?}", it.kind).to_lowercase(), self.s.text(it.name));
            if *n > 0 {
                s += &format!("#{n}")
            }
            *n += 1;
            if it.kind == Kind::Call {
                self.kids(k, path, seen)
            } else {
                self.kids(k, &s, &mut Map::default())
            }
            self.paths.insert(k, s);
        }
    }
    fn msg(&self, m: &Msg) -> String {
        let w = match m.say {
            Say::NoName => "cannot find",
            Say::Ambiguous => "ambiguous name",
            Say::NoType => "expected a type, found",
            Say::NoImport => "unresolved import",
            Say::NoMacro => "cannot find macro",
            Say::AmbiguousMacro => "ambiguous macro",
            Say::NoRule => "no rules expected these tokens in",
            Say::Overflow => "this operation fails",
            Say::TooDeep => "too deep",
            Say::NoEnv => "environment variable not defined",
            Say::NoFile => "couldn't read",
            Say::NoNominal => "no nominal type found for",
            Say::Cycle => "cycle for",
        };
        format!("{w} `{}`", self.s.text(m.name))
    }
    fn def(&self, d: Def) -> String {
        match d.as_ext() {
            Some((s, h)) => format!("ext {}#{h:x}", self.s.text(s)),
            None => self.paths[&d.as_item().unwrap()].clone(),
        }
    }
    fn defs(&self, d: &[Def], sep: &str) -> String {
        let mut v: Vec<String> = d.iter().map(|d| self.def(*d)).collect();
        v.sort();
        v.join(sep)
    }
    fn list(&self, v: &[ItemId]) -> String {
        let mut v: Vec<&str> = v.iter().map(|i| &*self.paths[i]).collect();
        v.sort();
        format!("({})", v.join(", "))
    }
    fn sig(&self, path: &str, s: &Sig, of: Option<Def>) -> String {
        format!(
            "{path} <{}> ({}) -> {} where {}{}",
            s.params.len(),
            self.tys(&s.inputs),
            s.output.map_or("()".into(), |t| self.ty(t)),
            self.defs(&s.bounds, " + "),
            of.map_or(String::new(), |d| format!(" implements {}", self.def(d)))
        )
    }
    fn tys(&self, v: &[Ty]) -> String {
        v.iter().map(|t| self.ty(*t)).collect::<Vec<_>>().join(", ")
    }
    fn ty(&self, t: Ty) -> String {
        match self.t.kind(t) {
            TyKind::Adt(d, a) => format!("{}<{}>", self.def(*d), self.tys(a)),
            TyKind::Prim(s) | TyKind::Lit(s) => self.s.text(*s).into(),
            TyKind::Param(i) => format!("${i}"),
            TyKind::Ref(m, t) => format!("&{}{}", if *m { "mut " } else { "" }, self.ty(*t)),
            TyKind::Ptr(m, t) => format!("*{}{}", if *m { "mut " } else { "" }, self.ty(*t)),
            TyKind::Tuple(v) => format!("({})", self.tys(v)),
            TyKind::Slice(t) => format!("[{}]", self.ty(*t)),
            TyKind::Array(t, n) => format!("[{}; {}]", self.ty(*t), num(*n)),
            TyKind::Fn(v) => format!("fn({})", self.tys(v)),
            TyKind::Dyn(v) => format!("dyn({})", self.defs(v, " + ")),
            TyKind::Impl(v) => format!("impl({})", self.defs(v, " + ")),
            TyKind::Proj(t, s) => format!("<{}>::{}", self.ty(*t), self.s.text(*s)),
            TyKind::Never => "!".into(),
            TyKind::Infer => "_".into(),
            TyKind::Opaque => "?".into(),
            TyKind::Bad => "{error}".into(),
        }
    }
}
impl Answers for Project {
    fn view(&self) -> View<'_> {
        self.world().view()
    }
    fn syms(&self) -> &Symbols {
        &self.world().syms
    }
    fn types(&self) -> &Types {
        &self.world().types
    }
    fn out(&self, i: ItemId, k: usize) -> Option<&Out> {
        self.item_out(i, k)
    }
    fn stands(&self, i: ItemId) -> Option<&Out> {
        self.stands_at(i)
    }
    fn insts(&self) -> Vec<(FactId, ItemId, Vec<Ty>, &Out)> {
        self.instances()
    }
    fn broken(&self) -> Vec<String> {
        self.broken()
            .iter()
            .map(|(f, l)| format!("error {f}:{l} unbalanced brackets"))
            .collect()
    }
    fn loud(&self) -> bool {
        self.facts().with_errors().next().is_some()
    }
}
