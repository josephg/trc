//! `type_name`: types with the paths of their items, written like rustc does.
use crate::fx::slots::{Life, RET};
use crate::glob::*;
use crate::lex::k;

impl G {
    /// The object with the name of `t`, and its length.
    #[cold]
    pub fn name_obj(&self, t: Ty) -> (u32, usize) {
        let b = self.long(t, &Life::default()).into_bytes();
        let n = b.len();
        (
            *self.paths.lock().unwrap().entry(1 << 40 | t as u64).or_insert_with(|| {
                if let Some(o) = self.made([crate::pre::PATH, 1 << 8, t, 0]) {
                    o
                } else {
                    self.new_obj(Obj {
                        unset: vec![],
                        bytes: b,
                        relocs: vec![],
                        align: 1,
                        cst: false,
                        own: NONE,
                        var: false,
                        val: false,
                    })
                }
            }),
            n,
        )
    }
    /// `life`: where the lifetimes are that a fn pointer or `dyn` around it binds. Those show.
    fn long(&self, t: Ty, life: &Life) -> String {
        if is_ptr(t) {
            let (k, i) = self.deref(t);
            let bound = k <= MUTREF && life.next();
            let object = mods(i) == 0 && matches!(self.tys[i as usize], Tk::Dyn(..)) && life.bound();
            let s = self.long(i, life);
            let s = if object { format!("({s})") } else { s };
            return format!(
                "{}{}",
                [["", "&", "&mut ", "*const ", "*mut "], ["", "&'_ ", "&'_ mut ", "*const ", "*mut "]][bound as usize]
                    [k as usize],
                s
            );
        }
        let at = life.at();
        let s = self.long1(t, life);
        life.to(at, self.life_slots(t));
        s
    }
    fn long1(&self, t: Ty, life: &Life) -> String {
        let list = |l: &[Ty]| l.iter().map(|x| self.long(*x, life)).collect::<Vec<_>>().join(", ");
        match self.tys[t as usize] {
            Tk::Struct(a) | Tk::Enum(a) => self.adt_path(a, &[], life),
            Tk::App(a, l, n) => self.adt_path(a, self.tylist.slice(l as usize, n as usize), life),
            Tk::Tuple(a, n) => {
                format!("({}{})", list(self.tylist.slice(a as usize, n as usize)), if n == 1 { "," } else { "" })
            }
            Tk::Array(e, n) => format!(
                "[{}; {}]",
                self.long(e, life),
                if n < LEN {
                    n.to_string()
                } else {
                    self.long(n & !LEN, life)
                }
            ),
            Tk::Slice(e) => format!("[{}]", self.long(e, life)),
            Tk::Ptr(i) => self.long(i, life),
            Tk::FnPtr(l, mark) => {
                let own = Life::new(self.mark_of(mark), life);
                let (p, r, m) = self.ptr_sig(l);
                let p: Vec<String> = p
                    .iter()
                    .enumerate()
                    .map(|(i, x)| {
                        own.arg(i as u32);
                        self.long(*x, &own)
                    })
                    .chain((m & 4 != 0).then(|| "...".into()))
                    .collect();
                format!(
                    "{}{}fn({}){}",
                    if m & 2 != 0 { "unsafe " } else { "" },
                    abi_text(m),
                    p.join(", "),
                    if r == t::UNIT {
                        String::new()
                    } else {
                        format!(" -> {}", {
                            own.arg(RET);
                            self.long(r, &own)
                        })
                    }
                )
            }
            Tk::FnDef(f, l) => self.fn_path(f, &self.tuple_of(l)),
            Tk::Closure(c, l) => {
                let x = &self.clos[c as usize];
                // That of the future of an `async` closure ends in `{{call_once}}` in rustc if the closure was used up
                // by the call: it is the same type here.
                let (mut p, mut u) = (
                    if x.own == NOWN {
                        String::new()
                    } else {
                        self.fn_path(x.own & !CLOF, &self.tuple_of(l))
                    },
                    c,
                );
                while u != NONE {
                    p.push_str("::{{closure}}");
                    u = self.clos[u as usize].up;
                }
                p
            }
            Tk::Dyn(d, l, mark) => {
                let own = Life::new(self.mark_of(mark), life);
                let lives = own.own();
                let (tr, items, autos) = self.shape(d);
                let l = self.tuple_of(l);
                let mut p = vec![];
                if tr != NONE {
                    let x = &self.traits[tr as usize];
                    let (a, v) = l.split_at(l.len() - items.len());
                    let n = self.item_path(x.module, x.tok, x.name);
                    p.push(
                        if matches!(tr, FN | FNMUT | FNONCE)
                            && a.len() == 1
                            && mods(a[0]) == 0
                            && (a[0] == t::UNIT || matches!(self.tys[a[0] as usize], Tk::Tuple(..)))
                        {
                            {
                                let p: Vec<String> = self
                                    .tuple_of(a[0])
                                    .iter()
                                    .enumerate()
                                    .map(|(i, x)| {
                                        own.arg(i as u32);
                                        self.long(*x, &own)
                                    })
                                    .collect();
                                own.arg(RET);
                                format!(
                                    "{n}({}){}",
                                    p.join(", "),
                                    if v.first().is_none_or(|r| *r == t::UNIT) {
                                        String::new()
                                    } else {
                                        format!(" -> {}", self.long(v[0], &own))
                                    }
                                )
                            }
                        } else {
                            let l: Vec<String> = self
                                .lifes_of(x.lt)
                                .map(|_| {
                                    own.next();
                                    "'_".into()
                                })
                                .chain(a.iter().map(|t| self.long(*t, &own)))
                                .chain(items.iter().zip(v).map(|(i, t)| {
                                    format!("{} = {}", self.name(self.atys[*i as usize].name), self.long(*t, &own))
                                }))
                                .collect();
                            if l.is_empty() {
                                n
                            } else {
                                format!("{n}<{}>", l.join(", "))
                            }
                        },
                    );
                }
                p.extend(autos.iter().map(|a| {
                    let x = &self.traits[*a as usize];
                    self.item_path(x.module, x.tok, x.name)
                }));
                if lives {
                    p.push("'_".into());
                }
                format!("dyn {}", p.join(" + "))
            }
            _ => self.tyname(t),
        }
    }
    /// As many as there are lifetimes in the list at `lt`, or 0.
    pub fn lifes_of(&self, lt: u32) -> std::ops::Range<u32> {
        let mut n = 0;
        let mut q = lt;
        if lt != 0 {
            while {
                if self.tok(q + 1) == k::HASH {
                    q = self.generic_attrs(q + 1) - 1;
                }
                self.tok(q + 1) & 63 == k::LIFE
            } {
                n += 1;
                q += 2;
                while !matches!(self.tok(q) & 63, k::COMMA | k::GT | k::EOF) && self.tok(q) & 63 != k::SHR {
                    q += 1;
                }
                if self.tok(q) & 63 != k::COMMA {
                    break;
                }
            }
        }
        0..n
    }
    fn adt_path(&self, a: u32, l: &[Ty], life: &Life) -> String {
        let x = &self.adts[a as usize];
        let l = &l[..l.len() - self.by_default(a, l)];
        let l: Vec<String> = self
            .lifes_of(x.lt)
            .map(|_| {
                life.next();
                "'_".into()
            })
            .chain(l.iter().map(|t| self.long(*t, life)))
            .collect();
        self.item_path(x.module, x.tok, x.name)
            + &if l.is_empty() {
                String::new()
            } else {
                format!("<{}>", l.join(", "))
            }
    }
    /// How many of the last arguments `l` of type `a` are what its parameters have by default: those do not show.
    pub fn by_default(&self, a: u32, l: &[Ty]) -> usize {
        let x = &self.adts[a as usize];
        if l.is_empty() || !(x.gt & !GC..self.skip_angles(x.gt & !GC)).any(|q| self.tok(q) == k::EQ) {
            return 0;
        }
        crate::fx::with_kept(self, false, |fx| {
            (0..l.len())
                .take_while(|n| {
                    let k = l.len() - 1 - n;
                    let mut v = l[..k].to_vec();
                    fx.defaults(x.gt, x.module, None, &mut v);
                    v.get(k) == Some(&l[k])
                })
                .count()
        })
    }
    /// Path of an item of module `m` with a token at `tok`.
    fn item_path(&self, m: u32, tok: u32, name: u32) -> String {
        let (r, n) = (self.real(m), self.name(name));
        let mut p = self.path_of(r);
        if m != r {
            for f in self.around_item(m, tok) {
                if f == NONE {
                    p.push_str("::{{closure}}");
                } else {
                    p = self.fn_path_in(f, &[], Some(p));
                }
            }
        }
        format!("{p}::{n}")
    }
    /// Path of a module that is no block, with the fns that it is in, unlike `module_path`.
    fn path_of(&self, m: u32) -> String {
        let x = &self.modules[m as usize];
        if x.parent == 0 {
            self.module_path(m)
        } else if self.modules[x.parent as usize].block {
            self.item_path(x.parent, x.tok, x.name)
        } else {
            format!("{}::{}", self.path_of(x.parent), self.name(x.name))
        }
    }
    /// The fns that have the token, of an item in block `m`, in their bodies, from the outside in, and `NONE` for
    /// closures and async blocks.
    fn around_item(&self, mut m: u32, tok: u32) -> Vec<u32> {
        let r = self.real(m);
        // Where the item is, or the blocks around it, and what made them: a macro writes its tokens elsewhere.
        let mut at = vec![tok];
        while m != r {
            at.push(self.modules[m as usize].tok);
            m = self.modules[m as usize].parent;
        }
        at.push(self.srcpos(tok));
        at.reverse();
        let bodies: std::collections::HashMap<u32, u32> = (0..self.fns.len())
            .map(|i| (&self.fns[i], i as u32))
            .filter(|(f, _)| f.body != 0 && !f.derived() && self.real(f.module) == r)
            .map(|(f, i)| (f.body, i))
            .collect();
        let (mut l, mut seen): (Vec<u32>, Vec<u32>) = (vec![], vec![]);
        for p in at {
            let Some(b) = bodies.keys().copied().filter(|b| *b <= p && p < b + (self.tok(*b) >> 6)).min() else {
                continue;
            };
            let mut q = b;
            while q <= p {
                let t = self.tok(q);
                if !crate::mac::opens(t) {
                    q += 1;
                    continue;
                }
                if p > q + (t >> 6) {
                    q += (t >> 6) + 1;
                    continue;
                }
                if t & 63 == k::LC && !seen.contains(&q) {
                    if let Some(f) = bodies.get(&q) {
                        seen.push(q);
                        l.push(*f);
                        if self.fns[*f as usize].asyn {
                            l.push(NONE);
                        }
                    } else if self.of_closure(q, b) {
                        seen.push(q);
                        l.push(NONE);
                    }
                }
                q += 1;
            }
        }
        l
    }
    /// Is the block at `q` an async one or the body of a closure? It is somewhere behind `b`.
    fn of_closure(&self, q: u32, b: u32) -> bool {
        use crate::lex::{kw, s};
        let t = self.tok(q - 1);
        if matches!(t, k::OR | k::OROR) || t == kw(s::ASYNC) || t == kw(s::MOVE) {
            return true;
        }
        let mut p = q - 1;
        while p > b && !matches!(self.tok(p) & 63, k::ARROW | k::SEMI | k::LC | k::RC | k::EQ | k::OR) {
            p -= 1;
        }
        self.tok(p) == k::ARROW && matches!(self.tok(p - 1), k::OR | k::OROR)
    }
    pub fn fn_path(&self, f: u32, l: &[Ty]) -> String {
        self.fn_path_in(f, l, None)
    }
    /// `l`: arguments of the impl or trait, then those of the fn.
    fn fn_path_in(&self, f: u32, l: &[Ty], at: Option<String>) -> String {
        let x = &self.fns[f as usize];
        let n = self.name(x.name);
        let show = |l: &[Ty]| {
            if l.is_empty() {
                String::new()
            } else {
                format!("<{}>", l.iter().map(|t| self.long(*t, &Life::default())).collect::<Vec<_>>().join(", "))
            }
        };
        let nig = (x.nig as usize).min(l.len());
        let (a, b) = l.split_at(nig);
        let of = |t: Ty| {
            if a.is_empty() {
                self.blank(t)
            } else {
                self.long(self.subst(t, a), &Life::default())
            }
        };
        if x.tr != 0 && x.tr & IMPLF == 0 {
            let t = &self.traits[x.tr as usize - 1];
            let p = self.item_path(t.module, t.tok, t.name);
            return if a.is_empty() {
                format!("{p}::{n}")
            } else {
                format!("<{} as {p}{}>::{n}{}", self.long(a[0], &Life::default()), show(&a[1..]), show(b))
            };
        }
        if x.tr != 0 {
            let i = &self.timpls[(x.tr & !IMPLF) as usize];
            let t = &self.traits[i.tr as usize];
            return format!("<{} as {}>::{n}{}", of(x.self_ty), self.item_path(t.module, t.tok, t.name), show(b));
        }
        if x.self_ty != NONE {
            return format!("{}::{n}{}", of(x.self_ty), show(b));
        }
        format!(
            "{}{}",
            match at {
                Some(p) => format!("{p}::{n}"),
                None => self.item_path(x.module, x.sig, x.name),
            },
            show(b)
        )
    }
    /// `t` with `_` for its parameters.
    fn blank(&self, t: Ty) -> String {
        let s = self.long(t, &Life::default());
        let b = s.as_bytes();
        let mut r = String::new();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'T'
                && (i == 0 || !b[i - 1].is_ascii_alphanumeric() && b[i - 1] != b'_' && b[i - 1] != b':')
                && b.get(i + 1).is_some_and(|c| c.is_ascii_digit())
            {
                r.push('_');
                i += 1;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
            } else {
                let c = s[i..].chars().next().unwrap();
                r.push(c);
                i += c.len_utf8();
            }
        }
        r
    }
}
