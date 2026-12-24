//! `type_name`: types with the paths of their items, written like rustc does.
use crate::glob::*;
use crate::lex::k;

impl G {
    /// The object with the name of `t`, and its length.
    #[cold]
    pub fn name_obj(&self, t: Ty) -> (u32, usize) {
        let b = self.long(t, false).into_bytes();
        let n = b.len();
        (*self.paths.lock().unwrap().entry(1 << 40 | t as u64).or_insert_with(|| if let Some(o) = self.made([crate::pre::PATH, 1 << 8, t, 0]) { o } else { self.new_obj(Obj { unset: vec![], bytes: b, relocs: vec![], align: 1, cst: false, own: NONE, var: false, val: false }) }), n)
    }
    /// `bound`: in the signature of a fn pointer or `dyn Fn`, where lifetimes left out show. Our types do not tell `&'static T` there from `&T`.
    fn long(&self, t: Ty, bound: bool) -> String {
        if is_ptr(t) { let (k, i) = self.deref(t); let s = self.long(i, bound); let s = if bound && matches!(k, REF | MUTREF) && self.is_dyn(i) { format!("({s} + '_)") } else { s }; return format!("{}{}", [["", "&", "&mut ", "*const ", "*mut "], ["", "&'_ ", "&'_ mut ", "*const ", "*mut "]][bound as usize][k as usize], s); }
        let list = |l: &[Ty]| l.iter().map(|x| self.long(*x, bound)).collect::<Vec<_>>().join(", ");
        match self.tys[t as usize] {
            Tk::Struct(a) | Tk::Enum(a) => self.adt_path(a, &[], bound),
            Tk::App(a, l, n) => self.adt_path(a, self.tylist.slice(l as usize, n as usize), bound),
            Tk::Tuple(a, n) => format!("({}{})", list(self.tylist.slice(a as usize, n as usize)), if n == 1 { "," } else { "" }),
            Tk::Array(e, n) => format!("[{}; {}]", self.long(e, bound), if n < LEN { n.to_string() } else { self.long(n & !LEN, bound) }),
            Tk::Slice(e) => format!("[{}]", self.long(e, bound)),
            Tk::Ptr(i) => self.long(i, bound),
            Tk::FnPtr(l) => { let (p, r, m) = self.ptr_sig(l); let p: Vec<String> = p.iter().map(|x| self.long(*x, true)).chain((m & 4 != 0).then(|| "...".into())).collect(); format!("{}{}fn({}){}", if m & 2 != 0 { "unsafe " } else { "" }, abi_text(m), p.join(", "), if r == t::UNIT { String::new() } else { format!(" -> {}", self.long(r, p.iter().any(|p| p.contains("'_")))) }) }
            Tk::FnDef(f, l) => self.fn_path(f, &self.tuple_of(l)),
            Tk::Closure(c, l) => {
                let x = &self.clos[c as usize];
                // It has another name if the closure was used up by the call.
                if x.asy { fail(x.tok, "unsupported: the name of the future of an `async` closure"); }
                let (mut p, mut u) = (if x.own == NOWN { String::new() } else { self.fn_path(x.own & !CLOF, &self.tuple_of(l)) }, c);
                while u != NONE { p.push_str("::{{closure}}"); u = self.clos[u as usize].up; }
                p
            }
            Tk::Dyn(d, l) => {
                let (tr, items, autos) = self.shape(d);
                let l = self.tuple_of(l);
                let mut p = vec![];
                if tr != NONE {
                    let x = &self.traits[tr as usize];
                    let (a, v) = l.split_at(l.len() - items.len());
                    let n = self.item_path(x.module, x.tok, x.name);
                    p.push(if matches!(tr, FN | FNMUT | FNONCE) && a.len() == 1 && mods(a[0]) == 0 && (a[0] == t::UNIT || matches!(self.tys[a[0] as usize], Tk::Tuple(..))) {
                        { let p: Vec<String> = self.tuple_of(a[0]).iter().map(|x| self.long(*x, true)).collect(); let bound = p.iter().any(|p| p.contains("'_")); format!("{n}({}){}", p.join(", "), if v.first().is_none_or(|r| *r == t::UNIT) { String::new() } else { format!(" -> {}", self.long(v[0], bound)) }) }
                    } else {
                        let l: Vec<String> = self.lifes_of(x.lt).map(|_| "'_".into()).chain(a.iter().map(|t| self.long(*t, bound))).chain(items.iter().zip(v).map(|(i, t)| format!("{} = {}", self.name(self.atys[*i as usize].name), self.long(*t, bound)))).collect();
                        if l.is_empty() { n } else { format!("{n}<{}>", l.join(", ")) }
                    });
                }
                p.extend(autos.iter().map(|a| { let x = &self.traits[*a as usize]; self.item_path(x.module, x.tok, x.name) }));
                format!("dyn {}", p.join(" + "))
            }
            _ => self.tyname(t),
        }
    }
    /// As many as there are lifetimes in the list at `lt`, or 0.
    fn lifes_of(&self, lt: u32) -> std::ops::Range<u32> { let mut n = 0; let mut q = lt; if lt != 0 { while self.tok(q + 1) & 63 == k::LIFE { n += 1; q += 2; while !matches!(self.tok(q) & 63, k::COMMA | k::GT | k::EOF) && self.tok(q) & 63 != k::SHR { q += 1; } if self.tok(q) & 63 != k::COMMA { break; } } } 0..n }
    fn adt_path(&self, a: u32, l: &[Ty], bound: bool) -> String {
        let x = &self.adts[a as usize];
        let l = &l[..l.len() - self.by_default(a, l)];
        let l: Vec<String> = self.lifes_of(x.lt).map(|_| "'_".into()).chain(l.iter().map(|t| self.long(*t, bound))).collect();
        self.item_path(x.module, x.tok, x.name) + &if l.is_empty() { String::new() } else { format!("<{}>", l.join(", ")) }
    }
    /// How many of the last arguments `l` of type `a` are what its parameters have by default: those do not show.
    pub fn by_default(&self, a: u32, l: &[Ty]) -> usize {
        let x = &self.adts[a as usize];
        if l.is_empty() || !(x.gt & !GC..self.skip_angles(x.gt & !GC)).any(|q| self.tok(q) == k::EQ) { return 0; }
        let mut fx = crate::fx::Fx::new(self);
        (0..l.len()).take_while(|n| { let k = l.len() - 1 - n; let mut v = l[..k].to_vec(); fx.defaults(x.gt, x.module, None, &mut v); v.get(k) == Some(&l[k]) }).count()
    }
    /// Path of an item of module `m` with a token at `tok`. Of core it is the one in the real core, as far as we know it.
    fn item_path(&self, m: u32, tok: u32, name: u32) -> String {
        let (r, n) = (self.real(m), self.name(name));
        let mut p = self.module_path(r);
        if self.in_core(r) {
            p = p.split("::").map(|x| x.trim_end_matches('_')).collect::<Vec<_>>().join("::");
            let sub = match n { "Range" | "RangeFrom" | "RangeTo" | "RangeFull" | "RangeInclusive" | "RangeToInclusive" | "Bound" => "ops::range", "Fn" | "FnMut" | "FnOnce" => "ops::function", "NonZero" => "num::nonzero", "Iter" | "IterMut" if p == "core::slice" => "slice::iter", "Iterator" => "iter::traits::iterator", _ => "" };
            if !sub.is_empty() { p = format!("core::{sub}"); }
        } else if m != r { for f in self.around_item(tok) { p = self.fn_path_in(f, &[], Some(p)); } }
        format!("{p}::{n}")
    }
    /// The fns that have the token in their bodies, from the outside in.
    fn around_item(&self, tok: u32) -> Vec<u32> {
        let mut l: Vec<(u32, u32)> = (0..self.fns.len() as u32).filter(|f| { let f = &self.fns[*f as usize]; f.body != 0 && !f.derived() && f.body < tok && tok < f.body + (self.tok(f.body) >> 6) }).map(|f| (self.fns[f as usize].body, f)).collect();
        l.sort_unstable(); l.into_iter().map(|x| x.1).collect()
    }
    pub fn fn_path(&self, f: u32, l: &[Ty]) -> String { self.fn_path_in(f, l, None) }
    /// `l`: arguments of the impl or trait, then those of the fn.
    fn fn_path_in(&self, f: u32, l: &[Ty], at: Option<String>) -> String {
        let x = &self.fns[f as usize];
        let n = self.name(x.name);
        let show = |l: &[Ty]| if l.is_empty() { String::new() } else { format!("<{}>", l.iter().map(|t| self.long(*t, false)).collect::<Vec<_>>().join(", ")) };
        let nig = (x.nig as usize).min(l.len());
        let (a, b) = l.split_at(nig);
        let of = |t: Ty| if a.is_empty() { self.blank(t) } else { self.long(self.subst(t, a), false) };
        if x.tr != 0 && x.tr & IMPLF == 0 { let t = &self.traits[x.tr as usize - 1]; let p = self.item_path(t.module, t.tok, t.name); return if a.is_empty() { format!("{p}::{n}") } else { format!("<{} as {p}{}>::{n}{}", self.long(a[0], false), show(&a[1..]), show(b)) }; }
        if x.tr != 0 { let i = &self.timpls[(x.tr & !IMPLF) as usize]; let t = &self.traits[i.tr as usize]; return format!("<{} as {}>::{n}{}", of(x.self_ty), self.item_path(t.module, t.tok, t.name), show(b)); }
        if x.self_ty != NONE { return format!("{}::{n}{}", of(x.self_ty), show(b)); }
        format!("{}{}", match at { Some(p) => format!("{p}::{n}"), None => self.item_path(x.module, x.sig, x.name) }, show(b))
    }
    /// `t` with `_` for its parameters.
    fn blank(&self, t: Ty) -> String { let s = self.long(t, false); let b = s.as_bytes(); let mut r = String::new(); let mut i = 0; while i < b.len() { if b[i] == b'T' && (i == 0 || !b[i - 1].is_ascii_alphanumeric() && b[i - 1] != b'_' && b[i - 1] != b':') && b.get(i + 1).is_some_and(|c| c.is_ascii_digit()) { r.push('_'); i += 1; while i < b.len() && b[i].is_ascii_digit() { i += 1; } } else { let c = s[i..].chars().next().unwrap(); r.push(c); i += c.len_utf8(); } } r }
}
