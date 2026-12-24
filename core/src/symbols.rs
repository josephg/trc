//! The names of the fns in a program, for its symbol table: what `RUST_BACKTRACE=1`, debuggers and profilers show. Written as rustc's (v0) are when they are read, since nothing
//! else needs them: `<alloc::vec::Vec<u8>>::push`, `main::{closure}`.
use crate::{glob::*, link::{Batch, LATE}, par::par, util::*, HashMap};
use std::sync::{atomic::{AtomicUsize, Ordering::*}, Mutex};

/// A fn: from where to where its code goes, and where its name starts in `Symbols::text`, which ends with a 0.
#[derive(Clone, Copy)]
pub struct Symbol { pub at: u32, pub end: u32, pub name: u32 }
pub struct Symbols { pub all: Vec<Symbol>, pub text: Vec<u8> }

/// A longer name is cut: types of iterators in iterators grow without end.
const LONG: usize = 200;
/// So many fns are named at a time by one thread.
const SHARE: usize = 256;

/// `more`: names of what is no fn of the program, with their places, in order; the last has none, and ends what comes before it.
#[cold]
#[inline(never)]
pub fn symbols(g: &G, batches: &[Batch], bases: &[usize], ipos: &[u32], fnpos: &VArr<(u32, u32)>, more: &[(usize, &str)], threads: usize) -> Symbols {
    // What is there: its place, and as in `Reloc::target`; behind that the names in `more`.
    let mut l: Vec<(u32, u32)> = vec![];
    for f in 0..g.fns.len() {
        if g.fns[f].body == 0 || g.fns[f].np != 0 { continue; }
        let q = fnpos[f];
        if q.0 != LATE && q.0 as usize >= batches.len() { continue; }
        let at = if q.0 != LATE { let b = &batches[q.0 as usize]; if !(b.f0..b.f1).contains(&(f as u32)) { continue; } bases[q.0 as usize] + (q.1 - b.start) as usize } else if let Some(k) = ipos.get(q.1 as usize).filter(|k| **k != u32::MAX) { bases[*k as usize] } else { continue };
        l.push((at as u32, f as u32));
    }
    // Those that stand for a fn come behind it, and go.
    for (i, k) in ipos.iter().enumerate() { if *k != u32::MAX { l.push((bases[*k as usize] as u32, RINST | i as u32)); } }
    for (i, x) in more.iter().enumerate() { l.push((x.0 as u32, NONE - i as u32)); }
    crate::subt(" symbols: found");
    l.sort_unstable();
    l.dedup_by_key(|x| x.0);
    let n = l.len().div_ceil(SHARE);
    let next = AtomicUsize::new(0);
    let parts: Vec<Mutex<(Vec<u32>, Vec<u8>)>> = (0..n).map(|_| Mutex::default()).collect();
    par(if n < 2 { 1 } else { threads.min(n) }, |_| {
        let mut w = Writer { g, out: vec![], paths: HashMap::default(), types: HashMap::default(), end: 0 };
        loop {
            let i = next.fetch_add(1, Relaxed);
            if i >= n { break; }
            let mut starts = Vec::with_capacity(SHARE);
            w.types.clear();
            for x in &l[i * SHARE..((i + 1) * SHARE).min(l.len())] {
                starts.push(w.out.len() as u32);
                if NONE - x.1 < more.len() as u32 { w.put(more[(NONE - x.1) as usize].1); } else { w.code(x.1); }
                w.out.push(0);
            }
            *parts[i].lock().unwrap() = (starts, std::mem::take(&mut w.out));
        }
    });
    crate::subt(" symbols: names");
    let (mut all, mut text) = (Vec::with_capacity(l.len()), vec![0]);
    for (i, p) in parts.into_iter().enumerate() {
        let (starts, names) = p.into_inner().unwrap();
        for (j, s) in starts.iter().enumerate() {
            let k = i * SHARE + j;
            let at = l[k].0;
            if names[*s as usize] != 0 { all.push(Symbol { at, end: l.get(k + 1).map_or(at, |x| x.0), name: s + text.len() as u32 }); }
        }
        text.extend(names);
    }
    Symbols { all, text }
}

/// What the parameters in a type stand for, and those in that.
struct Env<'a> { args: &'a [Ty], up: Option<&'a Env<'a>> }
const NOTHING: Env = Env { args: &[], up: None };

struct Writer<'a> {
    g: &'a G,
    out: Vec<u8>,
    /// The paths of modules that were asked for.
    paths: HashMap<u32, String, Bh>,
    /// Where in `out` a type stands that has been written whole.
    types: HashMap<Ty, (u32, u32), Bh>,
    /// Where the name that is written has to end.
    end: usize,
}
impl Writer<'_> {
    fn put(&mut self, s: &str) { self.out.extend(s.as_bytes()); }
    fn module(&mut self, m: u32) {
        let g = self.g;
        let out = &mut self.out;
        out.extend(self.paths.entry(m).or_insert_with(|| g.module_path(m)).as_bytes());
        out.extend(b"::");
    }
    fn item(&mut self, module: u32, name: u32) {
        self.module(module);
        self.put(self.g.name(name));
    }
    /// The code `t`: a fn, or `RINST` and an instance.
    fn code(&mut self, t: u32) {
        self.end = self.out.len() + LONG;
        // What the system calls, if the program's `main` is not that itself.
        if t == *self.g.start { return self.put("main"); }
        if t & RINST == 0 { return self.func(t, &[], &NOTHING); }
        let x = self.g.insts[(t & (RINST - 1)) as usize];
        if x.f & CLOF != 0 { return self.closure(x.f & !CLOF, self.g.tuple_of(x.args), &NOTHING); }
        if x.f >= NBF { return self.func(x.f, self.g.tuple_of(x.args), &NOTHING); }
        // Some have a type in place of the arguments.
        let l = match x.f { FCLONE | FDROP | FMOVED | FADDR => &[x.args][..], f if f < FRT => self.g.tuple_of(x.args), _ => &[] };
        match x.f {
            FCLONE => { self.put("<"); self.ty(l[0], &NOTHING); self.put(" as core::clone::Clone>::clone"); }
            FDROP | FMOVED | FDROPM | FCORO => { self.put("core::ptr::drop_glue::<"); self.ty(l[0], &NOTHING); self.put(">"); }
            FCALL | FCALLM | FPTR | FSHIM | FONCE | FSPREAD => { self.put("<"); self.ty(l[0], &NOTHING); self.put(" as core::ops::function::FnOnce>::call_once"); }
            FADDR => self.put("core::marker::FnPtr::addr"),
            FSIZE | FALIGN => { self.put("core::mem::size_of_val_raw::<"); self.ty(l[0], &NOTHING); self.put(">"); }
            FBEGIN | FEND => { self.put("<"); self.ty(l[0], &NOTHING); self.put(" as core::future::Future>::poll"); }
            _ => self.put("compiler_builtins"),
        }
    }
    fn args(&mut self, l: &[Ty], env: &Env) {
        for (i, t) in l.iter().enumerate() {
            if i != 0 { self.put(", "); }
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
            let tr = if own { x.tr - 1 } else { g.timpls[(x.tr & !IMPLF) as usize].tr };
            let t = &g.traits[tr as usize];
            self.put("<");
            if own { if let Some(s) = a.first() { self.ty(*s, env); } } else { self.ty(x.self_ty, &own_env); }
            self.put(" as ");
            self.item(t.module, t.name);
            if own && a.len() > 1 { self.put("<"); self.args(&a[1..], env); self.put(">"); }
            self.put(">::");
            self.put(g.name(x.name));
        } else if x.self_ty != NONE {
            self.put("<");
            self.ty(x.self_ty, &own_env);
            self.put(">::");
            self.put(g.name(x.name));
        } else { self.item(x.module, x.name); }
        if !b.is_empty() { self.put("::<"); self.args(b, env); self.put(">"); }
    }
    fn closure(&mut self, c: u32, l: &[Ty], env: &Env) {
        let g = self.g;
        let own = g.clos[c as usize].own;
        if own != NOWN { self.func(own & !CLOF, l, env); }
        let mut c = c;
        while c != NONE { self.put("::{closure}"); c = g.clos[c as usize].up; }
    }
    fn ty(&mut self, t: Ty, env: &Env) {
        if self.out.len() > self.end { return self.put(".."); }
        let g = self.g;
        if is_ptr(t) {
            let (k, i) = g.deref(t);
            self.put(["", "&", "&mut ", "*const ", "*mut "][k as usize]);
            return self.ty(i, env);
        }
        if t < t::NPRIM || g.hasp(t) { return self.ty1(t, env); }
        if let Some(&(a, b)) = self.types.get(&t) { return self.out.extend_from_within(a as usize..b as usize); }
        let start = self.out.len();
        self.ty1(t, env);
        if self.out.len() <= self.end { self.types.insert(t, (start as u32, self.out.len() as u32)); }
    }
    fn ty1(&mut self, t: Ty, env: &Env) {
        let g = self.g;
        match g.tys[t as usize] {
            Tk::Param(i) if (i as usize) < env.args.len() => self.ty(env.args[i as usize], env.up.unwrap_or(&NOTHING)),
            Tk::Struct(a) | Tk::Enum(a) => { let a = &g.adts[a as usize]; self.item(a.module, a.name); }
            Tk::App(a, l, n) => {
                let l = g.tylist.slice(l as usize, n as usize);
                let a = &g.adts[a as usize];
                self.item(a.module, a.name);
                self.put("<");
                // The allocator that all have says nothing.
                let last = |t: Ty| match g.tys[(t & BASE) as usize] { Tk::Param(i) => env.args.get(i as usize).copied().unwrap_or(t), _ => t };
                let usual = l.len() > 1 && matches!(g.tys[(last(l[l.len() - 1]) & BASE) as usize], Tk::Struct(x) if x == g.lang[La::GLOBAL as usize]);
                self.args(&l[..l.len() - usual as usize], env);
                self.put(">");
            }
            Tk::Tuple(l, n) => { self.put("("); self.args(g.tylist.slice(l as usize, n as usize), env); self.put(if n == 1 { ",)" } else { ")" }); }
            Tk::Array(e, n) => { self.put("["); self.ty(e, env); self.put("; "); if n < LEN { self.put(&n.to_string()); } else { self.ty(n & !LEN, env); } self.put("]"); }
            Tk::Slice(e) => { self.put("["); self.ty(e, env); self.put("]"); }
            Tk::Ptr(i) => self.ty(i, env),
            Tk::FnPtr(l) => {
                let (p, r, _) = g.ptr_sig(l);
                self.put("fn(");
                self.args(p, env);
                self.put(")");
                if r != t::UNIT { self.put(" -> "); self.ty(r, env); }
            }
            Tk::FnDef(f, l) => self.func(f, g.tuple_of(l), env),
            Tk::Closure(c, l) => self.closure(c, g.tuple_of(l), env),
            Tk::Dyn(d, _) => {
                self.put("dyn ");
                let (tr, _, autos) = g.shape(d);
                let tr = if tr != NONE { tr } else { autos[0] };
                let x = &g.traits[tr as usize];
                self.item(x.module, x.name);
            }
            _ => self.put(&g.tyname(t)),
        }
    }
}
