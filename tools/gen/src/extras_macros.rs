// The option `--macros` of profile `real`: calls and definitions of macros, mixed in at the rates below. Nothing here runs,
// and no random number is drawn, without it.
//
// The rates are calls per 1000 code lines in the corpus of SPEC 13.4 (`experiments/measure/src/bin/macros.rs`). Mini has no
// formatting, no `Vec` and no other crates, so stand-ins of about the same size take these places: `digest!`, `text!` and
// `trace!` for `format!`, `write!` and logging, `list!` for `vec!` (with `--drop` only), `largest!` for macros of other crates.
//
// Assumed, because not measured: what the macros of the program do (`macros/defs.rs`), what is done with the result, 30% of the
// assertions with a message, and that 30% of the definitions stand at the root. Measured in the output: SPEC 13.4.

/// Drivers, constructors and helpers have no calls, and some attempts fail: ask for more than the rates.
const MORE: f64 = 1.42;
const KINDS: [f64; 10] = [
    0.0035,  // 0 macro of the program as an operand
    0.0032,  // 1 the same as a statement
    0.0082,  // 2 formatting
    0.0012,  // 3 logging
    0.0044,  // 4 assertions
    0.0020,  // 5 panics as operands: arms of `match`
    0.0004,  // 6 panics as statements
    0.0020,  // 7 `vec!`
    0.0013,  // 8 `matches!`
    0.0012,  // 9 other operands: `stringify!`, `concat!`, macros of other crates
];
const DEFINITIONS: f64 = 0.0011;
/// Definitions at the root of the program, for all modules.
const SHARED: f64 = 0.3;
const ITEM_CALLS: f64 = 0.0024;
/// Structs with field types and getters made by macros: 3 calls in types and 5 in the impl.
const RECORDS: f64 = 0.000115;
/// Of 100 calls of local macros, those with another one as an argument.
const NESTED: usize = 14;

pub const MACRO_PRELUDE: &str = include_str!("extras_macros.txt");
pub const MACRO_DROP_PRELUDE: &str = include_str!("extras_macros_drop.txt");

/// The macros of a module, or of all.
#[derive(Default)]
struct Macros {
    shared: Pool,
    own: Pool,
    /// With a fraction at the start, so that small modules do not get one of each.
    count: [f64; 10],
    /// Definitions, for the top of the module.
    text: String,
    /// Fns that use what macros made.
    runs: Vec<S>,
}

/// Macros at the root: the same for every module.
fn shared_macros(w: &World) -> (Pool, Def, String) {
    let mut rng = Rng::stream(w.cfg.seed, 78);
    let mut used = std::collections::HashSet::new();
    let mut g = Names { rng: &mut rng, used: &mut used };
    let mut p = Pool::default();
    let n = ((w.cfg.lines as f64 * DEFINITIONS * SHARED) as usize).max(5);
    for i in 0..n {
        match i % 10 {
            0 | 5 | 7 => {
                let d = defs::op(&mut g, p.ops.last());
                p.ops.push(d);
            }
            1 | 6 => {
                let d = defs::stmt(&mut g);
                p.stmts.push(d);
            }
            2 => {
                let d = defs::ty(&mut g);
                p.types.push(d);
            }
            4 => {
                let d = defs::pat(&mut g);
                p.pats.push(d);
            }
            _ => {
                let mut d = defs::item(&mut g, 100);
                while d.once() {
                    d = defs::item(&mut g, 100);
                }
                p.items.push(d);
            }
        }
    }
    let getter = defs::getter(&mut g);
    let all = p.ops.iter().chain(&p.stmts).chain(&p.types).chain(&p.pats).chain([&getter]).map(|d| &d.text);
    let text = all.chain(p.items.iter().map(|d| &d.text)).map(|t| format!("\n{t}")).collect();
    (p, getter, text)
}
pub fn macro_root(w: &World) -> String {
    shared_macros(w).2
}

impl<'w> Gen<'w> {
    fn macro_items(&mut self) {
        let (shared, getter, _) = shared_macros(self.w);
        self.extra_names();
        for d in shared.ops.iter().chain(&shared.stmts).chain(&shared.types).chain(&shared.pats).chain([&getter]) {
            self.taken.insert(d.name);
        }
        self.taken.extend(shared.items.iter().map(|d| d.name));
        let path = self.w.mods[self.m as usize].path;
        let n = self.quota(DEFINITIONS * (1.0 - SHARED));
        let calls = self.quota(ITEM_CALLS);
        let records = self.quota(RECORDS);
        let mut own = Pool::default();
        let mut made = String::new();
        let mut g = Names { rng: &mut self.rng, used: &mut self.taken };
        for _ in 0..n {
            match g.rng.weighted(&[30.0, 24.0, 42.0, 2.0, 2.0]) {
                0 => {
                    let d = defs::op(&mut g, own.ops.last());
                    own.ops.push(d);
                }
                1 => {
                    let d = defs::stmt(&mut g);
                    own.stmts.push(d);
                }
                2 => {
                    let mut d = defs::item(&mut g, 45);
                    d.text = d.text.replace(&format!("$crate::{}", d.tr()), &format!("${path}::{}", d.tr()));
                    own.items.push(d);
                }
                3 => {
                    let d = defs::ty(&mut g);
                    own.types.push(d);
                }
                _ => {
                    let d = defs::pat(&mut g);
                    own.pats.push(d);
                }
            }
        }
        let mut runs = vec![];
        for i in 0..calls.max(own.items.len()) {
            // First each of the module's own, then any.
            let d = match own.items.get(i) {
                Some(d) => d,
                None => {
                    let v: Vec<&ItemDef> = own.items.iter().chain(&shared.items).filter(|d| !d.once()).collect();
                    let k = g.rng.below(v.len());
                    v[k]
                }
            };
            let (s, u) = d.call(&mut g, 40);
            let u: Vec<String> = u.iter().map(|u| u.replace(&format!("crate::{}", d.tr()), &format!("{path}::{}", d.tr()))).collect();
            let f = g.f();
            made += &format!("{s}\npub fn {f}(seed: u64) -> u64 {{\n    let mut sum = seed;\n{}    sum\n}}\n\n", defs::uses(&u));
            runs.push(f);
        }
        for _ in 0..records {
            let ty = if own.types.is_empty() { &shared.types[g.rng.below(shared.types.len())] } else { &own.types[g.rng.below(own.types.len())] };
            let (mut s, f) = defs::record(&mut g, ty, getter.name, 5, 1);
            // Two of the five types are written out.
            for _ in 0..2 {
                let (i, t) = (s.rfind(&format!("{}!(", ty.name)).unwrap(), ["u8", "u16", "u32", "u64", "usize"]);
                let j = i + s[i..].find(')').unwrap();
                let inner = s[i + ty.name.len() + 2..j].to_string();
                assert!(t.contains(&&inner[..]));
                let from = ty.text.rfind("        (").unwrap();
                let full = ty.text[from..].lines().next().unwrap().trim();
                let k = full.find('$').unwrap();
                let word = full[k..].find(|c: char| !c.is_ascii_alphanumeric() && c != '$' && c != '_').unwrap();
                s = format!("{}{}{inner}{}{}", &s[..i], &full[..k], &full[k + word..], &s[j + 1..]);
            }
            made += &s;
            runs.push(f);
        }
        let all = own.ops.iter().chain(&own.stmts).chain(&own.types).chain(&own.pats).map(|d| &d.text);
        let text: String = all.chain(own.items.iter().map(|d| &d.text)).map(|t| format!("{t}\n")).collect();
        let code = |s: &str| s.lines().filter(|l| !l.trim().is_empty() && !l.trim().starts_with("//")).count();
        self.code_lines += code(&text) + code(&made);
        self.comments += made.matches("///").count();
        self.x.text += &made;
        let count = std::array::from_fn(|_| self.rng.below(100) as f64 / 100.0);
        self.x.macros = Macros { shared, own, count, text, runs };
    }
    /// The definitions of the module.
    pub fn macro_text(&mut self) -> String {
        std::mem::take(&mut self.x.macros.text)
    }

    /// An unsigned number whose type does not depend on the context. It may be evaluated any number of times.
    fn mac_num(&mut self, d: i32) -> E {
        let p = self.rng.pick(&ELEMS);
        self.mac_gen(p, d, false).e
    }
    fn mac_gen(&mut self, p: P, d: i32, known: bool) -> X {
        self.mult *= 8;
        let x = self.quiet(|g| g.gen(Ty::P(p), d, known));
        self.mult /= 8;
        x
    }
    fn mac_cond(&mut self) -> E {
        self.mult *= 8;
        let x = self.quiet(|g| g.cond(1));
        self.mult /= 8;
        x
    }
    /// A `u64` variable that may get any value.
    fn mac_acc(&mut self, out: &mut Vec<St>) -> usize {
        let full = P::U64.full();
        let v: Vec<usize> = (0..self.locals.len()).filter(|&i| {
            let l = &self.locals[i];
            self.usable(i) && l.ty == Ty::P(P::U64) && l.is_mut && !l.param && l.ro == 0 && l.iv == full && l.top == full && l.head == 0 && l.idx_of.is_none()
        }).collect();
        if !v.is_empty() {
            return v[v.len() - 1 - self.rng.zipf(v.len())];
        }
        let e = self.mac_gen(P::U64, 1, true).e;
        let name = self.fresh_name();
        out.append(&mut self.pre);
        out.push(St::Let(leak(format!("mut {name}")), Some("u64"), Some(e)));
        self.push(name, Ty::P(P::U64), true)
    }
    fn mac_pick<'a>(rng: &mut Rng, own: &'a [Def], shared: &'a [Def], ok: impl Fn(&Def) -> bool) -> Option<&'a Def> {
        let o: Vec<&Def> = own.iter().filter(|d| ok(d)).collect();
        let s: Vec<&Def> = shared.iter().filter(|d| ok(d)).collect();
        let v = if !o.is_empty() && (s.is_empty() || rng.pct(75)) { o } else { s };
        (!v.is_empty()).then(|| v[rng.zipf(v.len())])
    }
    fn mac_name(name: S, open: &str) -> S {
        leak(format!("{name}!{open}"))
    }
    fn mac_op(&mut self, d: i32) -> R<E> {
        self.afford(8, 60)?;
        let m = &self.x.macros;
        let f = Self::mac_pick(&mut self.rng, &m.own.ops, &m.shared.ops, |_| true)?;
        let (name, n, more, keys) = (f.name, f.args.len(), f.more, f.keys.clone());
        self.spent += self.mult * 60;
        let n = n + if more > 0 { self.rng.below(more + 1) } else { 0 };
        let mut a = vec![];
        a.extend((!keys.is_empty()).then(|| E::A(self.rng.pick(&keys))));
        while a.len() < n {
            a.push(if d > 0 && self.rng.pct(NESTED) {
                self.x.macros.count[0] += 1.0;
                self.mac_op(0).unwrap_or(E::A("1"))
            } else {
                self.mac_num(1)
            });
        }
        Some(E::Call(Self::mac_name(name, ""), a))
    }
    fn mac_args(&mut self, text: usize, max: usize) -> Vec<E> {
        let s = names::sentence(&mut self.rng, text);
        let mut a = vec![E::A(leak(format!("\"{s}\"")))];
        for _ in 0..self.rng.below(max + 1) {
            a.push(self.mac_num(1));
        }
        a
    }
    fn mac_use(&mut self, e: E, out: &mut Vec<St>) {
        // What a macro of the program or a stand-in returns is a `u64`.
        match self.rng.below(10) {
            0..=2 => {
                let n = self.rng.range(8, 64) as i128;
                let e = E::B("%", e.bx(), E::A(leak(n.to_string())).bx());
                let p = self.rng.pick(&[P::Usize, P::U32, P::U8]);
                self.declare(Ty::P(p), int(E::C(e.bx(), p.name()), Iv(0, n - 1)), out, false);
            }
            3..=5 => {
                let i = self.mac_acc(out);
                let name = self.locals[i].name;
                let op = self.rng.pick(&["=", "^=", "|=", "="]);
                self.write(i);
                self.hit(K::Assign);
                out.push(St::Ex(E::Asg(op, E::A(name).bx(), e.bx()), true));
            }
            _ => self.declare(Ty::P(P::U64), int(e, P::U64.full()), out, false),
        }
    }
    fn macro_stmt(&mut self, kind: usize, budget: i32, out: &mut Vec<St>) -> R<()> {
        self.afford(8, 60)?;
        self.spent += self.mult * 30;
        match kind {
            0 => {
                let e = self.mac_op(1)?;
                self.mac_use(e, out);
            }
            1 => {
                let ret = self.ret == Ty::P(P::U64) && self.can_return();
                let m = &self.x.macros;
                let f = Self::mac_pick(&mut self.rng, &m.own.stmts, &m.shared.stmts, |d| ret || !d.leaves)?;
                let (name, args, more) = (f.name, f.args.clone(), f.more);
                let n = args.len() + if more > 0 { self.rng.below(more + 1) } else { 0 };
                let mut a = vec![];
                let (mut acc, mut new) = (None, None);
                for i in 0..n {
                    let e = match args[i.min(args.len() - 1)] {
                        A::Num => self.mac_num(1),
                        A::Cond => self.mac_cond(),
                        A::Key => unreachable!(),
                        A::Lit => E::A(leak(defs::literal(&mut self.rng))),
                        A::Acc => {
                            let i = self.mac_acc(out);
                            acc = Some(i);
                            E::A(self.locals[i].name)
                        }
                        A::New => {
                            let s = self.fresh_name();
                            new = Some(s);
                            E::A(s)
                        }
                    };
                    a.push(e);
                }
                if let Some(i) = acc {
                    self.write(i);
                }
                self.spent += self.mult * 300;
                out.append(&mut self.pre);
                out.push(St::Ex(E::Call(Self::mac_name(name, ""), a), true));
                if let Some(s) = new {
                    self.push(s, Ty::P(P::U64), true);
                }
            }
            2 => {
                let n = 1 + self.rng.below(5);
                let a = self.mac_args(n, 3);
                if self.w.cfg.drops && self.rng.pct(30) {
                    let e = E::Call("text!", a);
                    self.own_let(O::Text, e, out);
                } else {
                    self.mac_use(E::Call("digest!", a), out);
                }
            }
            3 => {
                let n = 2 + self.rng.below(5);
                let a = self.mac_args(n, 2);
                out.push(St::Ex(E::Call("trace!", a), true));
            }
            4 => {
                let p = self.rng.pick(&ELEMS);
                let x = self.mac_gen(p, 1, false);
                let lit = |n: i128| E::A(leak(n.to_string())).bx();
                let below = x.iv.1 < p.full().1;
                let k = self.rng.weighted(&[1.63, 1.32, 0.73, 0.53, 0.10, 0.05]);
                let name = ["debug_assert!", "assert!", "debug_assert_eq!", "assert_eq!", "debug_assert_ne!", "assert_ne!"][k];
                let mut a = match k {
                    0 | 1 if below => vec![E::B("<=", x.e.bx(), lit(x.iv.1))],
                    0 | 1 if x.iv.0 > 0 => vec![E::B(">=", x.e.bx(), lit(x.iv.0))],
                    0 | 1 => vec![E::B("!=", E::B("|", x.e.bx(), lit(1)).bx(), lit(0))],
                    4 | 5 if below => vec![x.e, *lit(x.iv.1 + 1)],
                    4 | 5 => vec![E::B("|", x.e.bx(), lit(1)), *lit(0)],
                    _ if below => vec![E::B("/", x.e.bx(), lit(x.iv.1 + 1)), *lit(0)],
                    _ => vec![E::B("&", E::B("|", x.e.bx(), lit(1)).bx(), lit(1)), *lit(1)],
                };
                if self.rng.pct(30) {
                    let n = 2 + self.rng.below(4);
                    a.push(E::A(leak(format!("\"{}\"", names::sentence(&mut self.rng, n)))));
                }
                out.push(St::Ex(E::Call(name, a), true));
            }
            5 => {
                let (p, q) = (self.rng.pick(&ELEMS), self.prim());
                let n = 2 + self.rng.below(3) as i128;
                let x = self.mac_gen(p, 1, false).e;
                let mut arms = vec![];
                let mut iv: Option<Iv> = None;
                self.hit(K::Match);
                for i in 0..n {
                    let x = self.quiet(|g| {
                        let x = if q.is_int() { g.num(q, 1, false) } else { X { iv: Iv(0, 1), ..g.gen(Ty::P(q), 1, false) } };
                        if q.is_int() { g.fit(q, x, q.inv()) } else { x }
                    });
                    iv = Some(iv.map_or(x.iv, |v| v.join(x.iv)));
                    arms.push(Arm { pat: leak(i.to_string()), guard: None, body: x.e });
                }
                let e = self.mac_panic(false);
                arms.push(Arm { pat: "_", guard: None, body: e });
                let e = E::Match(E::B("%", x.bx(), E::A(leak(n.to_string())).bx()).bx(), arms);
                self.declare(Ty::P(q), int(e, iv?), out, false);
            }
            6 => {
                let p = self.rng.pick(&ELEMS);
                let x = self.mac_gen(p, 1, false);
                let lit = |n: i128| E::A(leak(n.to_string())).bx();
                let c = if x.iv.1 < p.full().1 { E::B(">", x.e.bx(), lit(x.iv.1)) } else { E::B("==", E::B("|", x.e.bx(), lit(1)).bx(), lit(0)) };
                self.hit(K::If);
                let e = self.mac_panic(true);
                out.push(St::Ex(E::If(c.bx(), Block { stmts: vec![St::Ex(e, true)], tail: None }, None), false));
            }
            7 => {
                if !self.w.cfg.drops {
                    return None;
                }
                let p = self.rng.pick(&ELEMS);
                let name = Self::mac_name("list", "[");
                let first = self.mac_gen(p, 0, false).e;
                let e = match first {
                    E::A(s) if self.rng.pct(40) => E::A(leak(format!("list![{s}; {}]", self.rng.range(2, 9)))),
                    first => {
                        let mut a = vec![first];
                        for _ in 0..self.rng.below(6) {
                            a.push(self.mac_gen(p, 0, false).e);
                        }
                        E::Call(name, a)
                    }
                };
                self.own_let(O::List(p), e, out);
            }
            8 => {
                let w = self.w;
                let q = self.find(20, |g, q| match q.ty {
                    Ty::P(p) => p != P::Bool,
                    Ty::Adt(a) => w.adt(a).is_enum && !g.locals[q.l as usize].excl,
                    _ => false,
                })?;
                let x = self.copy_of(&q).e;
                let pat = match q.ty {
                    Ty::Adt(a) => {
                        let n = w.adt(a).variants.len();
                        let from = self.rng.below(n);
                        let k = 1 + self.rng.below(3.min(n));
                        let v: Vec<String> = (0..k).map(|i| {
                            let i = (from + i) % n;
                            let s = self.path(Item::Variant(a, i as u16));
                            match w.adt(a).variants[i].shape {
                                Shape::Unit => s.to_string(),
                                Shape::Tuple => format!("{s}(..)"),
                                Shape::Named => format!("{s} {{ .. }}"),
                            }
                        }).collect();
                        v.join(" | ")
                    }
                    Ty::P(p) => {
                        let m = &self.x.macros;
                        if p.is_int() && self.rng.pct(4) {
                            let v = if m.own.pats.is_empty() { &m.shared.pats } else { &m.own.pats };
                            format!("{}!()", v[self.rng.below(v.len())].name)
                        } else {
                            self.lit_pat(p)
                        }
                    }
                    _ => unreachable!(),
                };
                let e = E::Call("matches!", vec![x, E::A(leak(pat))]);
                if budget >= 4 && self.rng.pct(60) {
                    self.hit(K::If);
                    out.append(&mut self.pre);
                    let b = self.block(budget.min(8) - 2, None);
                    out.push(St::Ex(E::If(e.bx(), b, None), false));
                } else {
                    self.declare(Ty::P(P::Bool), int(e, Iv(0, 1)), out, false);
                }
            }
            _ => match self.rng.below(10) {
                0..=1 => {
                    let s = self.fresh_name();
                    let e = E::M(E::Call("stringify!", vec![E::A(s)]).bx(), "len", vec![]);
                    self.declare(Ty::P(P::Usize), int(e, Iv(0, 100)), out, false);
                }
                2..=3 => {
                    let v = (0..2).map(|_| E::A(leak(format!("\"{}\"", names::sentence(&mut self.rng, 2))))).collect();
                    let e = E::M(E::Call("concat!", v).bx(), "len", vec![]);
                    self.declare(Ty::P(P::Usize), int(e, Iv(0, 100)), out, false);
                }
                _ => {
                    let a = (0..2 + self.rng.below(3)).map(|_| self.mac_num(1)).collect();
                    self.mac_use(E::Call("crate::largest!", a), out);
                }
            },
        }
        Some(())
    }
    fn mac_panic(&mut self, always_text: bool) -> E {
        let k = self.rng.weighted(&[if always_text { 0.3 } else { 1.28 }, 0.96, 0.15, 0.03]);
        let name = ["unreachable!", "panic!", "unimplemented!", "todo!"][k];
        let a = if always_text || k == 1 || self.rng.pct(20) {
            let n = 2 + self.rng.below(4);
            vec![E::A(leak(format!("\"{}\"", names::sentence(&mut self.rng, n))))]
        } else {
            vec![]
        };
        E::Call(name, a)
    }
    /// The kind of call that is most behind, if one is due.
    fn macro_due(&mut self, lines: f64) -> R<usize> {
        let behind: Vec<f64> = (0..KINDS.len()).map(|k| (KINDS[k] * MORE * lines - self.x.macros.count[k]).max(0.0)).collect();
        (behind.iter().sum::<f64>() > 0.0 && self.rng.pct(60)).then(|| self.rng.weighted(&behind))
    }
}
