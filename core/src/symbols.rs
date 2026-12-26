//! The names of the fns in a program, for its symbol table: what `RUST_BACKTRACE=1`, debuggers and profilers show.
//! Written as rustc's (v0) are when they are read, since nothing else needs them: `<alloc::vec::Vec<u8>>::push`,
//! `main::{closure}`.
use crate::{
    glob::*,
    lex::{k, kw, s},
    link::{Batch, FnPlace, Img},
    load::X0,
    mac::CTX,
    par::par,
    util::*,
    HashMap,
};
use std::sync::{
    atomic::{AtomicUsize, Ordering::*},
    Mutex,
};

/// A fn: from where to where its code goes, and where its name starts in the text of its share.
#[derive(Clone, Copy)]
pub struct Symbol {
    pub at: u32,
    pub end: u32,
    pub name: u32,
}
/// What one thread did at a time: fns, and their names, each with a 0 behind it.
#[derive(Default)]
pub struct Share {
    pub all: Vec<Symbol>,
    pub text: Vec<u8>,
}
/// `text`: bytes of all names, with the 0 that the table of them begins with.
pub struct Symbols {
    pub shares: Vec<Share>,
    pub n: usize,
    pub text: usize,
}

/// A longer name is cut: types of iterators in iterators grow without end. The second is for `-g`.
const LONG: [usize; 2] = [200, 4000];
/// So many batches or instances are named at a time by one thread.
const UNITS: usize = 128;

/// `more`: names of what is no fn of the program, with their places, in order; the last has none, and ends what comes
/// before it.
#[cold]
#[inline(never)]
pub fn symbols(
    g: &G,
    batches: &[Batch],
    bases: &[usize],
    batch_of: &[u32],
    fnpos: &VArr<FnPlace>,
    more: &[(usize, &str)],
    threads: usize,
) -> Symbols {
    // Which instance a batch is the code of.
    let mut whose = vec![NONE; batches.len()];
    for (i, k) in batch_of.iter().enumerate() {
        if *k != u32::MAX {
            whose[*k as usize] = i as u32;
        }
    }
    let n = batches.len().div_ceil(UNITS);
    let next = AtomicUsize::new(0);
    let shares: Vec<Mutex<Share>> = (0..n).map(|_| Mutex::default()).collect();
    par(if n < 2 { 1 } else { threads.min(n) }, |_| {
        let mut w = Writer::new(g);
        let mut fns = vec![];
        loop {
            let i = next.fetch_add(1, Relaxed);
            if i >= n {
                break;
            }
            let mut all = Vec::with_capacity(UNITS);
            w.clear();
            for k in i * UNITS..((i + 1) * UNITS).min(batches.len()) {
                let (b, base) = (&batches[k], bases[k] as u32);
                let end = base + b.end - b.start;
                if whose[k] != NONE {
                    all.push(Symbol { at: base, end, name: w.out.len() as u32 });
                    w.code(CodeRef::of_instance(whose[k]));
                    w.out.push(0);
                    continue;
                }
                let own = |f: u32| {
                    let x = &g.fns[f as usize];
                    let (batch, at) = fnpos[f as usize].batch()?;
                    (x.body != 0 && x.np == 0 && batch as usize == k).then(|| (base + at - b.start, f))
                };
                fns.clear();
                fns.extend((b.first_fn..b.end_fn).filter_map(own));
                if !fns.is_sorted() {
                    fns.sort_unstable();
                }
                for (j, (at, f)) in fns.iter().enumerate() {
                    all.push(Symbol { at: *at, end: fns.get(j + 1).map_or(end, |x| x.0), name: w.out.len() as u32 });
                    w.code(CodeRef::of_fn(*f));
                    w.out.push(0);
                }
            }
            *shares[i].lock().unwrap() = Share { all, text: std::mem::take(&mut w.out) };
        }
    });
    let mut shares: Vec<Share> = shares.into_iter().map(|x| x.into_inner().unwrap()).collect();
    let mut last = Share::default();
    for x in more.windows(2) {
        last.all
            .push(Symbol { at: x[0].0 as u32, end: x[1].0 as u32, name: last.text.len() as u32 });
        last.text.extend(x[0].1.as_bytes());
        last.text.push(0);
    }
    shares.push(last);
    let (n, text) = shares.iter().fold((0, 1), |a, x| (a.0 + x.all.len(), a.1 + x.text.len()));
    Symbols { shares, n, text }
}
impl Symbols {
    /// Place and name of each.
    pub fn each(&self, mut f: impl FnMut(u32, &[u8])) {
        for x in &self.shares {
            for s in &x.all {
                let n = &x.text[s.name as usize..];
                f(s.at, &n[..n.iter().position(|b| *b == 0).unwrap()]);
            }
        }
    }
    /// Writes the table to `table` of the image and the names to `text`. `entry` makes the entry of a symbol whose name
    /// is at that place of the text.
    pub fn write<const N: usize>(
        &self,
        img: &Img,
        table: usize,
        text: usize,
        threads: usize,
        entry: impl Fn(&Symbol, u32) -> [u8; N] + Sync,
    ) {
        let mut at = (table, text + 1);
        let places: Vec<(usize, usize)> = self
            .shares
            .iter()
            .map(|x| {
                let p = at;
                at = (p.0 + x.all.len() * N, p.1 + x.text.len());
                p
            })
            .collect();
        let next = AtomicUsize::new(0);
        let put = |at: usize, b: &[u8]| unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), img.0.add(at), b.len()) };
        put(text, &[0]);
        par(threads.min(self.shares.len()), |_| loop {
            let i = next.fetch_add(1, Relaxed);
            let Some(x) = self.shares.get(i) else { break };
            let (table, names) = places[i];
            for (j, s) in x.all.iter().enumerate() {
                put(table + j * N, &entry(s, (names - text) as u32 + s.name));
            }
            put(names, &x.text);
        });
    }
}

/// What the parameters in a type stand for, and those in that.
struct Env<'a> {
    args: &'a [Ty],
    up: Option<&'a Env<'a>>,
}
const NOTHING: Env = Env { args: &[], up: None };

pub struct Writer<'a> {
    g: &'a G,
    pub out: Vec<u8>,
    /// The paths of modules that were asked for.
    paths: HashMap<u32, String, Bh>,
    /// Where in `out` a type stands that has been written whole.
    types: HashMap<Ty, (u32, u32), Bh>,
    /// Where the name that is written has to end.
    end: usize,
    /// Within a type, where arguments stand without `::`.
    inner: bool,
    /// Parameters are written `_`.
    blank: bool,
    /// Of types: how many of their parameters have a default.
    defaults: HashMap<u32, usize, Bh>,
}
impl<'a> Writer<'a> {
    pub fn new(g: &'a G) -> Self {
        Writer {
            g,
            out: vec![],
            paths: HashMap::default(),
            types: HashMap::default(),
            end: 0,
            inner: false,
            blank: false,
            defaults: HashMap::default(),
        }
    }
    /// Before `out` is another.
    pub fn clear(&mut self) {
        self.types.clear();
    }
    fn put(&mut self, s: &str) {
        self.out.extend(s.as_bytes());
    }
    fn module(&mut self, m: u32) {
        let g = self.g;
        let out = &mut self.out;
        out.extend(
            self.paths
                .entry(m)
                .or_insert_with(|| g.module_path(m).replace("r#", ""))
                .as_bytes(),
        );
        out.extend(b"::");
    }
    fn item(&mut self, module: u32, name: u32) {
        if self.g.lines && self.g.modules[module as usize].block {
            self.around(module);
        } else {
            self.module(module);
        }
        self.put(self.g.name(name));
    }
    /// What is in the block `m`, which is the body of a fn, or in it.
    #[cold]
    fn around(&mut self, m: u32) {
        let g = self.g;
        let mut at = g.modules[m as usize].tok;
        if g.modules[m as usize].veiled {
            at = g.tok(at);
        }
        let mut f = g.fn_with(at);
        while f.is_none() && at >= X0 && at != NONE {
            let w = g.sidew(at);
            at = if w & CTX == 0 { w } else { g.tok(w & !CTX) };
            f = g.fn_with(at);
        }
        let Some(f) = f else { return self.module(m) };
        let x = &g.fns[f as usize];
        if x.tr == 0 && x.self_ty == NONE {
            self.item(x.module, x.name);
        } else if let Some(tr) = x.of_trait() {
            let t = &g.traits[tr as usize];
            self.item(t.module, t.name);
            self.put("::");
            self.put(g.name(x.name));
        } else {
            let old = std::mem::replace(&mut self.blank, true);
            self.put("<");
            self.ty(x.self_ty, &NOTHING);
            if x.tr != 0 {
                let im = &g.timpls[(x.tr & !IMPLF) as usize];
                let t = &g.traits[im.tr as usize];
                self.put(" as ");
                self.item(t.module, t.name);
                let l = g.trargs(im.tr, &im.args);
                if l.len() > 1 {
                    self.put("<");
                    self.args(&l[1..], &NOTHING);
                    self.put(">");
                }
            }
            self.put(">::");
            self.put(g.name(x.name));
            self.blank = old;
        }
        self.put("::");
    }
    /// The code `t`, a fn or an instance.
    fn code(&mut self, t: CodeRef) {
        self.end = self.out.len() + LONG[self.g.lines as usize];
        // What the system calls, if the program's `main` is not that itself.
        if t.as_fn() == Some(*self.g.start) {
            return self.put("main");
        }
        if let Some(f) = t.as_fn() {
            return self.of(f, t::UNIT);
        }
        let i = t.as_instance().unwrap() as usize;
        let x = self.g.insts[i];
        if self.g.lines && i < self.g.pbatch.len() {
            if let Some(n) = self.g.ready_name(x.f, x.args) {
                return self.out.extend(n);
            }
        }
        self.of(x.f, x.args);
    }
    /// Fn `f` with these arguments.
    pub fn of(&mut self, f: u32, args: Ty) {
        self.end = self.out.len() + LONG[self.g.lines as usize];
        let x = Instance { f, args, depth: 0 };
        if x.f & CLOF != 0 {
            return self.closure(x.f & !CLOF, self.g.tuple_of(x.args), &NOTHING);
        }
        // What rustc has under other names.
        if x.f >= NBF && self.g.fns[f as usize].np == 0 {
            match self.g.name(self.g.fns[f as usize].name) {
                "panic_handler" => return self.put("__rustc::rust_begin_unwind"),
                "__unwind_start" => return self.put("core::panicking::panic_fmt"),
                _ => {}
            }
        }
        if x.f >= NBF {
            return self.func(x.f, self.g.tuple_of(x.args), &NOTHING);
        }
        // Some have a type in place of the arguments.
        let l = match x.f {
            FCLONE | FDROP | FMOVED | FADDR => &[x.args][..],
            f if f < FRT => self.g.tuple_of(x.args),
            _ => &[],
        };
        match x.f {
            FCLONE => {
                self.put("<");
                self.ty(l[0], &NOTHING);
                self.put(" as core::clone::Clone>::clone");
            }
            FDROP | FMOVED | FDROPM | FCORO => {
                self.put("core::ptr::drop_glue::<");
                self.ty(l[0], &NOTHING);
                self.put(">");
            }
            FCALL | FCALLM | FPTR | FSHIM | FONCE | FSPREAD => {
                let k = l.get(2).and_then(|k| FKIND.iter().position(|x| x == k)).unwrap_or(0);
                self.put("<");
                self.ty(l[0], &NOTHING);
                self.put(" as core::ops::function::");
                self.put(["FnOnce", "FnMut", "Fn"][k]);
                if let Some(a) = l.get(1).copied().or_else(|| self.g.callable(l[0]).map(|c| c.1)) {
                    self.put("<");
                    self.ty(a, &NOTHING);
                    self.put(">");
                }
                self.put(">::");
                self.put(crate::lines::METHODS[k]);
                if x.f == FONCE {
                    self.put("::{shim:vtable#0}");
                }
            }
            FADDR => self.put("core::marker::FnPtr::addr"),
            FSIZE | FALIGN => {
                self.put("core::mem::size_of_val_raw::<");
                self.ty(l[0], &NOTHING);
                self.put(">");
            }
            FBEGIN | FEND => {
                self.put("<");
                self.ty(l[0], &NOTHING);
                self.put(" as core::future::Future>::poll");
            }
            _ => self.put("compiler_builtins"),
        }
    }
    fn args(&mut self, l: &[Ty], env: &Env) {
        for (i, t) in l.iter().enumerate() {
            if i != 0 {
                self.put(", ");
            }
            self.ty(*t, env);
        }
    }
    /// `l`: arguments of the impl or trait, then those of the fn; `env`: of what they name in turn.
    fn func(&mut self, f: u32, l: &[Ty], env: &Env) {
        let g = self.g;
        let x = &g.fns[f as usize];
        let (a, b) = l.split_at((x.nig as usize).min(l.len()));
        let own_env = Env { args: a, up: Some(env) };
        if x.tr != 0 {
            let own = x.tr & IMPLF == 0;
            let tr = if own {
                x.tr - 1
            } else {
                g.timpls[(x.tr & !IMPLF) as usize].tr
            };
            let t = &g.traits[tr as usize];
            self.put("<");
            if own {
                if let Some(s) = a.first() {
                    self.ty(*s, env);
                }
            } else {
                self.ty(x.self_ty, &own_env);
            }
            self.put(" as ");
            self.item(t.module, t.name);
            let (l, env) = if own {
                (a, env)
            } else {
                (g.trargs(tr, &g.timpls[(x.tr & !IMPLF) as usize].args), &own_env)
            };
            if l.len() > 1 && !(l[l.len() - 1] == l[0] && self.by_self(t.gt)) {
                self.put("<");
                self.args(&l[1..], env);
                self.put(">");
            }
            self.put(">::");
            self.put(g.name(x.name));
        } else if x.self_ty != NONE {
            self.put("<");
            self.ty(x.self_ty, &own_env);
            self.put(">::");
            self.put(g.name(x.name));
        } else {
            self.item(x.module, x.name);
        }
        if !b.is_empty() {
            self.put(if self.inner { "<" } else { "::<" });
            self.args(b, env);
            self.put(">");
        }
    }
    fn closure(&mut self, c: u32, l: &[Ty], env: &Env) {
        let g = self.g;
        let own = g.clos[c as usize].own;
        if own != NOWN {
            self.func(own & !CLOF, l, env);
        }
        let mut c = c;
        let mut way = vec![];
        while c != NONE {
            way.push(c);
            c = g.clos[c as usize].up;
        }
        for c in way.into_iter().rev() {
            let n = self.number(c);
            self.put("::{closure#");
            self.put(&n.to_string());
            self.put("}");
        }
    }
    /// How many closures come before closure `c` in what is around it.
    fn number(&self, c: u32) -> usize {
        let g = self.g;
        let x = &g.clos[c as usize];
        if x.nth == 0 || x.own == NOWN {
            return 0;
        }
        // Those of one fn are close to each other.
        let before = (0..c)
            .rev()
            .take(1 << 12)
            .map(|i| &g.clos[i as usize])
            .filter(|y| y.own == x.own && y.nth < x.nth);
        before.take(x.nth as usize).filter(|y| y.up == x.up).count()
    }
    /// Has the last of the parameters at `gt`, which belong to a trait, the default `Self`?
    fn by_self(&self, gt: u32) -> bool {
        let g = self.g;
        let end = g.skip_angles(gt & !GC);
        gt != 0 && (end - 3..end - 1).any(|q| g.tok(q) == k::EQ && g.tok(q + 1) == kw(s::SELFTY))
    }
    fn ty(&mut self, t: Ty, env: &Env) {
        if self.out.len() > self.end {
            return self.put("..");
        }
        let g = self.g;
        if is_ptr(t) {
            let (k, i) = g.deref(t);
            self.put(["", "&", "&mut ", "*const ", "*mut "][k as usize]);
            return self.ty(i, env);
        }
        if t < t::NPRIM || g.hasp(t) || self.blank {
            return self.ty1(t, env);
        }
        if let Some(&(a, b)) = self.types.get(&t) {
            return self.out.extend_from_within(a as usize..b as usize);
        }
        let start = self.out.len();
        self.ty1(t, env);
        if self.out.len() <= self.end {
            self.types.insert(t, (start as u32, self.out.len() as u32));
        }
    }
    /// How many of the last arguments of this type are what they are if nobody says so. `global`: the last is, as the
    /// allocator that all have.
    fn usual(&mut self, d: u32, l: &[Ty], env: &Env, global: bool) -> usize {
        let g = self.g;
        let n = *self.defaults.entry(d).or_insert_with(|| {
            let gt = g.adts[d as usize].gt & !GC;
            if gt == 0 {
                0
            } else {
                (gt..g.skip_angles(gt)).filter(|q| g.tok(*q) == k::EQ).count()
            }
        });
        if n < 2 && global || n == 0 {
            return global as usize;
        }
        let l: Vec<Ty> = l
            .iter()
            .map(|t| match g.tys[(t & BASE) as usize] {
                Tk::Param(i) if mods(*t) == 0 => env.args.get(i as usize).copied().unwrap_or(*t),
                _ => *t,
            })
            .collect();
        if l.iter().any(|t| g.hasp(*t)) {
            global as usize
        } else {
            g.by_default(d, &l)
        }
    }
    fn ty1(&mut self, t: Ty, env: &Env) {
        let old = std::mem::replace(&mut self.inner, true);
        self.ty2(t, env);
        self.inner = old;
    }
    fn ty2(&mut self, t: Ty, env: &Env) {
        let g = self.g;
        match g.tys[t as usize] {
            Tk::Param(i) if (i as usize) < env.args.len() => self.ty(env.args[i as usize], env.up.unwrap_or(&NOTHING)),
            Tk::Struct(a) | Tk::Enum(a) => {
                let a = &g.adts[a as usize];
                self.item(a.module, a.name);
            }
            Tk::App(d, l, n) => {
                let l = g.tylist.slice(l as usize, n as usize);
                let a = &g.adts[d as usize];
                self.item(a.module, a.name);
                self.put("<");
                // The allocator that all have says nothing.
                let last = |t: Ty| match g.tys[(t & BASE) as usize] {
                    Tk::Param(i) => env.args.get(i as usize).copied().unwrap_or(t),
                    _ => t,
                };
                let usual = l.len() > 1
                    && matches!(g.tys[(last(l[l.len() - 1]) & BASE) as usize], Tk::Struct(x)
                        if x == g.lang[La::GLOBAL as usize]);
                let usual = if self.blank { 0 } else { self.usual(d, l, env, usual) };
                self.args(&l[..l.len() - usual], env);
                self.put(">");
            }
            Tk::Tuple(l, n) => {
                self.put("(");
                self.args(g.tylist.slice(l as usize, n as usize), env);
                self.put(if n == 1 { ",)" } else { ")" });
            }
            Tk::Array(e, n) => {
                self.put("[");
                self.ty(e, env);
                self.put("; ");
                if n < LEN {
                    self.put(&n.to_string());
                } else {
                    self.ty(n & !LEN, env);
                }
                self.put("]");
            }
            Tk::Slice(e) => {
                self.put("[");
                self.ty(e, env);
                self.put("]");
            }
            Tk::Ptr(i) => self.ty(i, env),
            Tk::FnPtr(l, _) => {
                let (p, r, _) = g.ptr_sig(l);
                self.put("fn(");
                self.args(p, env);
                self.put(")");
                if r != t::UNIT {
                    self.put(" -> ");
                    self.ty(r, env);
                }
            }
            Tk::FnDef(f, l) => self.func(f, g.tuple_of(l), env),
            Tk::Closure(c, l) => self.closure(c, g.tuple_of(l), env),
            Tk::Dyn(d, l, _) => {
                self.put("dyn ");
                let (tr, items, autos) = g.shape(d);
                if tr != NONE {
                    let x = &g.traits[tr as usize];
                    self.item(x.module, x.name);
                    let l = g.tuple_of(l);
                    let (a, v) = l.split_at(l.len() - items.len());
                    if !l.is_empty() {
                        self.put("<");
                    }
                    self.args(a, env);
                    for (i, (n, t)) in items.iter().zip(v).enumerate() {
                        if i + a.len() != 0 {
                            self.put(", ");
                        }
                        self.put(g.name(g.atys[*n as usize].name));
                        self.put(" = ");
                        self.ty(*t, env);
                    }
                    if !l.is_empty() {
                        self.put(">");
                    }
                }
                for (i, a) in autos.iter().enumerate() {
                    if i != 0 || tr != NONE {
                        self.put(" + ");
                    }
                    let x = &g.traits[*a as usize];
                    self.item(x.module, x.name);
                }
            }
            Tk::Param(_) if self.blank => self.put("_"),
            _ => self.put(&g.tyname(t)),
        }
    }
}
