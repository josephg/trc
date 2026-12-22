mod arm64; mod cabi; mod ceval; mod cfg; mod cg; mod collect; mod elf; mod fx; mod glob; mod heap; mod imports;
mod inline; mod ir; mod lex; mod link; mod mac; mod macho; mod par; mod sha; mod target; mod util; mod wasm; mod wasmlink; mod x64;
use cg::Gen;
use glob::*;
use par::par;
use std::sync::atomic::{AtomicUsize, Ordering::*};
use std::sync::Mutex;
use std::time::Instant;
use util::*;

#[global_allocator]
static HEAP: heap::Global = heap::Global;
static MAP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (mut input, mut out, mut threads, mut time, mut reps) = (None, "a.out".to_string(), 0usize, false, 1);
    let mut target = target::host();
    let mut cfgs: Vec<String> = vec![];
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() { "-o" => { i += 1; out = args[i].clone(); } "--target" => { i += 1; target = target::find(&args[i]).unwrap_or_else(|| { eprintln!("error: unknown target `{}`; known: {}", args[i], target::TARGETS.map(|t| t.name).join(", ")); std::process::exit(2) }); } "--inline" => INLINE.store(true, Relaxed), "--core" => CORE.store(true, Relaxed), "-j" => { i += 1; threads = args[i].parse().expect("-j N"); } "--time" => time = true, "--cfg" => { i += 1; cfgs.push(args[i].clone()); } "--map" => MAP.store(true, Relaxed), "--reps" => { i += 1; reps = args[i].parse().expect("--reps N"); } a => input = Some(a.to_string()) }
        i += 1;
    }
    let Some(input) = input else { eprintln!("usage: derust input.rs -o output [-j N] [--time]"); std::process::exit(2) };
    // Never unwind, drop or free anything on the way out.
    let code = std::thread::Builder::new().stack_size(256 << 20).spawn(move || { let mut c = 0; for _ in 0..reps { c = match target.arch { target::Arch::Arm64 => compile::<cg::Cg<arm64::Arm64>>(target, &input, &out, threads, time, &cfgs), target::Arch::X64 => compile::<cg::Cg<x64::X64>>(target, &input, &out, threads, time, &cfgs), target::Arch::Wasm32 => compile::<wasm::Wasm>(target, &input, &out, threads, time, &cfgs) }; } c }).unwrap().join().unwrap_or(101);
    std::process::exit(code);
}

/// Joins separately lexed chunks: links them with GAP tokens and pairs brackets across them. Only a
/// module body may span chunks; anything else means a bad split point.
fn stitch(toks: *mut u32, chunks: &mut [(usize, usize, usize)], res: Vec<lex::Loose>) -> bool {
    let mut open: Vec<usize> = vec![];
    let n = chunks.len();
    for (i, l) in res.into_iter().enumerate() {
        let cnt = chunks[i].2;
        let base = chunks[i].0 + i;
        unsafe {
            for c in l.close { let (Some(o), c) = (open.pop(), base + c as usize) else { return false }; if c - o >= 1 << 26 { return false; } *toks.add(o) = lex::tok(lex::k::LC, (c - o) as u32); }
            for o in l.open { let o = o as usize; if *toks.add(base + o) != lex::k::LC || o < 2 || *toks.add(base + o - 2) != lex::kw(lex::s::MOD) { return false; } open.push(base + o); }
            if i + 1 < n { *toks.add(base + cnt) = lex::tok(lex::k::GAP, (chunks[i + 1].0 + 1 - chunks[i].0 - cnt) as u32); }
        }
    }
    open.is_empty()
}

/// The body of a fn of core, or a derived one, the first time something calls it.
#[cold]
fn lazy_body(g: &'static G, fx: &mut Option<fx::Fx<'static>>, f: u32) {
    let _l = g.lazy[f as usize % g.lazy.len()].lock().unwrap_or_else(|e| e.into_inner());
    if !g.gbodies.raw_get(f).is_null() { return; }
    let fx = fx.get_or_insert_with(|| fx::Fx::new(g));
    fx.func(f as usize);
    g.gbodies.set(f as usize, fx.b.keep(g));
}
/// Finds what the compiler must know of core.
fn lang_items(g: &G) {
    let m = |x: Def, n: &str| g.syms.find(n).map_or(0, |s| g.lookup(di(x) as u32, s, 0));
    let c = mkdef(d::MOD, *g.core);
    *g.prel.get_mut() = di(m(c, "prelude")) as u32;
    let l = g.lang.get_mut();
    for i in 0..g.traits.len() { let t = &g.traits[i]; if t.lang != 0 { l[t.lang as usize - 1] = i as u32; } }
    for i in 0..g.adts.len() { let t = &g.adts[i]; if t.lang != 0 { l[t.lang as usize - 1] = i as u32; } }
}
/// Makes the headers of derived impls: trait and type, one fn without tokens, and a bound for each parameter.
fn derives(g: &'static G) {
    *g.dfn0.get_mut() = g.fns.len() as u32;
    let n: u32 = (0..g.adts.len()).map(|i| (g.adts[i].der & 63).count_ones()).sum();
    g.names.get_mut().reserve(n as usize);
    let hasher = g.syms.find("Hasher").map_or(0, |s| { let h = g.syms.find("hash").unwrap(); di(g.lookup(di(g.lookup(*g.core, h, 0)) as u32, s, 0)) }) as u32;
    for i in 0..g.adts.len() {
        let a = *g.adts.at(i);
        if a.der & 63 == 0 { continue; }
        let l: Vec<Ty> = (0..a.np).map(|i| t::PARAM0 + i).collect();
        let ty = if a.np == 0 { a.ty } else { g.intern_app(i as u32, &l) };
        for (k, &(_, lang)) in DERIVES.iter().enumerate() {
            if a.der >> k & 1 == 0 || lang == La::DEBUG { continue; }
            let tr = g.lang[lang as usize];
            let x = g.traits[tr as usize];
            let args = if x.np == 1 { ty } else { g.intern_tuple(&[ty, ty]) };
            let mut b: Vec<Bound> = l.iter().map(|t| Bound { tr, args: if x.np == 1 { *t } else { g.intern_tuple(&[*t, *t]) } }).collect();
            let hash = lang == La::HASH;
            let nb = b.len();
            if hash { b.push(Bound { tr: hasher, args: t::PARAM0 + a.np }); }
            let b0 = if b.is_empty() { 0 } else { g.bounds.extend(&b) };
            let id = g.timpls.len() as u32;
            let mut items = vec![0; (x.nf + x.nc + x.nt) as usize];
            if x.nf != 0 {
                let r = ty | REF << 24;
                let (ps, ret) = match lang { La::DEFAULT => (vec![], ty), La::HASH => (vec![r, (t::PARAM0 + a.np) | MUTREF << 24], t::UNIT), _ => (vec![r, r], if lang == La::EQ { t::BOOL } else { let o = g.adts[g.lang[La::ORDERING as usize] as usize].ty; if lang == La::ORD { o } else { g.intern_app(g.lang[La::OPTION as usize], &[o]) } }) };
                let f = Func { name: g.fns[x.f0 as usize].name, module: a.module, self_ty: ty, sig: a.tok, body: a.tok, params: g.tylist.extend(&ps), nparams: ps.len() as u32, ret, import: 0, igt: a.gt, gt: 0, tr: IMPLF | id, b0, nb: b.len() as u16, nig: a.np as u16, np: (a.np + hash as u32) as u16, has_self: !ps.is_empty(), sized: false, cabi: false };
                items[0] = mkdef(d::FN, g.fns.push(f));
            }
            let head = HEAD | g.head(ty);
            g.timpls.push(TImpl { tr, args, np: a.np, b0, nb: nb as u32, items: g.iitems.extend(&items), next: 0, tok: a.tok });
            let n = g.names.get(TROWN | tr, head).val;
            g.timpls.at(id as usize).next = n;
            g.names.set(TROWN | tr, head, 1, id + 1);
        }
    }
}
/// What is derived must hold for every field.
fn derived_fields(g: &'static G, fx: &mut fx::Fx, from: usize) {
    for i in from..g.timpls.len() {
        let im = g.timpls[i];
        let (ty, np) = (g.trargs(im.tr, &im.args)[0], g.traits[im.tr as usize].np);
        let a = g.adt(ty).unwrap();
        let l = if let Tk::App(_, s, n) = g.tys[ty as usize] { g.tylist.slice(s as usize, n as usize) } else { &[] };
        fx.enter_wf(im.b0, im.nb, None);
        for f in g.fields.slice(a.f0 as usize, a.nf as usize) { let t = fx.nz(g.subst(f.ty, l)); fx.demand(im.tr, if np == 1 { t } else { g.intern_tuple(&[t, t]) }, a.tok - 1); }
    }
}
/// Take small fns into those that call them (prototype)?
static INLINE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static DUMP: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("DUMP").is_some());
/// Compile with our core (docs/design/core.md)?
pub static CORE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Generates code for every requested instance, including those requested while doing so.
fn instances<C: Gen>(g: &'static G, cgs: &Mutex<Vec<(usize, C)>>, out: &VArr<link::Batch>, threads: usize, errs: &Mutex<Vec<CompileError>>) {
    let (next, busy) = (Alone(AtomicUsize::new(0)), Alone(AtomicUsize::new(0)));
    let (next, busy) = (&next.0, &busy.0);
    let done: Mutex<Vec<(usize, C)>> = Mutex::new(vec![]);
    let n = cgs.lock().unwrap().len();
    par(threads.min(n), |_| {
        let Some((w, mut c)) = cgs.lock().unwrap().pop() else { return };
        let mut own = ir::Own::default();
        let fx: std::cell::RefCell<Option<fx::Fx>> = Default::default();
        let lazy = |f: u32| lazy_body(g, &mut fx.borrow_mut(), f);
        let mut inl = inline::Inl::new(g, &lazy);
        let inlines = INLINE.load(Relaxed);
        loop {
            // Announce work before looking for it: idle workers may leave only once nobody can add more.
            busy.fetch_add(1, SeqCst);
            let i = next.load(SeqCst);
            let len = g.insts.len();
            if i < len {
                // Several at a time while there are plenty: most instances are tiny.
                let k = ((len - i) / (2 * n)).clamp(1, 32);
                if next.compare_exchange(i, i + k, SeqCst, SeqCst).is_ok() {
                    for i in i..i + k {
                        let ins = g.inst_at(i);
                        let mut r = link::Batch { worker: w as u32, start: c.code().n as u32, r0: c.relocs().len() as u32, ..Default::default() };
                        let e = guard(|| {
                            if ins.f <= FDROP { c.depth(ins.depth); return if ins.f == FDROP { c.glue(g, ins.args) } else { c.clone_glue(g, ins.args) }; }
                            if ins.f & CLOF == 0 && g.gbodies.raw_get(ins.f).is_null() { lazy(ins.f); }
                            let b = unsafe { &*if ins.f & CLOF != 0 { g.clos[(ins.f & !CLOF) as usize].kept } else { g.gbodies.raw_get(ins.f) } }.instance(g, ins.args, &mut own);
                            c.depth(ins.depth);
                            if *DUMP { b.dump(g, &format!("instance {}", if ins.f & CLOF != 0 { "closure" } else { g.name(g.fns[ins.f as usize].name) })); }
                            let main = ins.f == *g.main;
                            if inlines && inl.run(&b) { let b = inl.out.ir(); if *DUMP { b.dump(g, "inlined"); } c.func(g, &b, main); return; }
                            c.func(g, &b, main);
                        });
                        if let Err(mut e) = e { if e.tok == 0 { e.tok = g.ftok(ins.f); } e.tok = g.srcpos(e.tok); errs.lock().unwrap().push(e); }
                        (r.end, r.r1) = (c.code().n as u32, c.relocs().len() as u32);
                        out.set(i, r);
                    }
                }
                busy.fetch_sub(1, SeqCst);
                continue;
            }
            if busy.fetch_sub(1, SeqCst) == 1 && next.load(SeqCst) >= g.insts.len() { break; }
            if !errs.lock().unwrap().is_empty() { break; }
            std::thread::yield_now();
        }
        done.lock().unwrap().push((w, c));
    });
    cgs.lock().unwrap().extend(done.into_inner().unwrap());
}

fn report(g: &G, e: &CompileError) {
    let tok = g.srcpos(e.tok);
    let (line, col) = if g.chunks.iter().enumerate().any(|(i, c)| tok as usize >= c.0 + i && tok as usize <= c.0 + i + c.2) { g.place(tok) } else { (0, 1) };
    eprintln!("error: {}\n --> {}:{}:{}", e.msg, g.path, line, col);
}
/// More than there are chunks: the tokens of each start one further from its bytes than those of the one before.
const GAPS: usize = 1024;
/// Where to cut the source: after a `}` in column 0. One thread takes it whole: then its tokens lie together, on huge pages where there are any.
fn chunks(src: &[u8], len: usize, threads: usize) -> Vec<(usize, usize, usize)> {
    // `CHUNK` is for tests: chunks of a few bytes. There is room for `GAPS` of them.
    let want = std::env::var("CHUNK").ok().and_then(|x| x.parse().ok()).unwrap_or(if threads > 1 { (len / (threads * 4)).clamp(64 << 10, 256 << 10) } else { usize::MAX }).max(len / (GAPS - 2));
    let (mut v, mut s) = (vec![], 0);
    while s < len || v.is_empty() {
        let mut e = s.saturating_add(want).min(len);
        while e < len && !(e > 2 && src[e - 1] == b'\n' && src[e - 2] == b'}' && src[e - 3] == b'\n') { e += 1; }
        v.push((s, e, 0)); s = e;
    }
    v
}
/// Lexes all chunks and walks the items in each. If anything is wrong and there are several, then maybe with the guess where to
/// cut, and all is done again in one piece: so errors never depend on the number of threads.
fn lex_all(g: &G, len: usize, threads: usize) -> Result<Vec<collect::Chunk>, CompileError> {
    loop {
        *g.mac.offsets.get_mut() = g.chunks.iter().map(|_| Default::default()).collect();
        let tp = g.toks as usize;
        let res = par::map(threads, g.chunks.len(), |_| (), |_, i| {
            let (s, e, _) = g.chunks[i];
            let (base, mut l) = (s + i, lex::Loose::default());
            if g.chunks.len() > 1 { soon_used(unsafe { (tp as *mut u32).add(base) } as *mut u8, (e - s) / 2); }
            let n = lex::lex(g.src, s, e, unsafe { (tp as *mut u32).add(base) }, &g.syms, None, Some(&mut l)).map_err(|e| Some(e))?;
            if l.open.iter().any(|o| *o < 2 || g.tok((base + *o as usize - 2) as u32) != lex::kw(lex::s::MOD)) { return Err(None); }
            Ok((n, l, guard(|| collect::walk(g, base as u32, (base + n) as u32))))
        });
        let one = g.chunks.len() == 1;
        let (mut loose, mut walks, mut bad) = (vec![], vec![], None);
        for (i, r) in res.into_iter().enumerate() {
            match r {
                Ok((n, l, Ok(w))) => { g.chunks.get_mut()[i].2 = n; loose.push(l); walks.push(w); }
                Ok((n, _, Err(e))) => { g.chunks.get_mut()[i].2 = n; bad = Some(e); break; }
                Err(e) => { bad = Some(CompileError { tok: 0, msg: e.map_or("unclosed bracket", |e: lex::LexErr| e.1).into() }); break; }
            }
        }
        if bad.is_none() && stitch(g.toks as *mut u32, g.chunks.get_mut(), loose) { return Ok(walks); }
        if one { return Err(bad.unwrap_or(CompileError { tok: 0, msg: "unclosed bracket".into() })); }
        *g.chunks.get_mut() = vec![(0, len, 0)];
    }
}

fn compile<C: Gen>(target: &'static target::Target, input: &str, out: &str, threads: usize, time: bool, cfgs: &[String]) -> i32 {
    let t0 = Instant::now();
    let mut marks: Vec<(&str, f64)> = vec![];
    let mut last = t0;
    macro_rules! mark { ($n:expr) => {{ let n = Instant::now(); marks.push(($n, (n - last).as_secs_f64() * 1e3)); last = n; }}; }
    // Read.
    let tail = if CORE.load(Relaxed) { [wasmlink::runtime(target), include_str!("lib/core.rs")].concat() } else { wasmlink::runtime(target).to_string() };
    let (src, len) = match util::map_file(input, tail.as_bytes(), 256, mac::TEXT) { Ok(v) => v, Err(e) => { eprintln!("error: {input}: {e}"); return 1; } };
    let threads = if threads == 0 { if len < 32 << 10 { 1 } else { 8.min(1 + len / (32 << 10)) } } else { threads };
    par::start(threads); // they can start while the tables are set up
    mark!("read");
    // Typically 0.53 bytes of tokens per byte of source. Several threads leave gaps, and would wait for each other on one huge page.
    // Behind them is room for the macros of `core` and for expansions.
    let ptok = len + GAPS;
    let x0 = ptok + mac::PTOKS;
    if x0 >= lex::XMAX / 2 { eprintln!("error: {input}: file too large"); return 1; }
    let more = (2 * lex::XMAX - ptok) * 4;
    let toks = if threads > 1 { reserve(ptok * 4 + more) } else { reserve_more(ptok * 4, len / 2, more) } as *mut u32;
    let cap = len + (1 << 22); // a token has at least a byte; macros make more than there is in the source
    let (pw, pk) = (1u32 << target.lg, 8 | target.lg);
    let g = G {
        target, pw, pk, src, toks, syms: Phase::new(lex::Syms::new(len)), path: input.to_string(), chunks: Phase::new(chunks(src, len, threads)),
        tys: VArr::new(LOCAL as usize), lay: VArr::new(LOCAL as usize), tylist: VArr::new(cap * 2), tymap: Default::default(), gp: VArr::new(LOCAL as usize), appoff: VArr::new(LOCAL as usize), offs: VArr::new(1 << 26), insts: VArr::new(1 << 26), instmap: Default::default(), gbodies: VArr::new(cap), arena: if threads > 1 { VArr::new(1 << 31) } else { VArr::large(1 << 31) }, clos: VArr::new(cap), fnobjs: Default::default(),
        modules: VArr::new(cap), globs: VArr::new(cap), fields: VArr::new(cap), adts: VArr::new(cap), variants: VArr::new(cap), fns: VArr::new(cap), consts: VArr::new(cap), aliases: VArr::new(cap),
        imports: VArr::new(cap), steps: VArr::new(cap), impls: VArr::new(cap), assoc: VArr::new(cap), names: Phase::new(Names::new()), patsym: VArr::new(cap), cands: VArr::new(cap), traits: VArr::new(cap), bounds: VArr::new(cap * 4), timpls: VArr::new(cap), iitems: VArr::new(cap * 4), tsym: VArr::new(cap), titems: VArr::new(cap), atys: VArr::new(cap), ready: Phase::new(0), core: Phase::new(0), prel: Phase::new(0), lang: Phase::new([0; LANGS.len()]), dfn0: Phase::new(u32::MAX), lazy: Default::default(), adtb: Phase::new(false), kinsts: VArr::new(1 << 24), kmap: Default::default(), klock: Default::default(), kbodies: VArr::new(cap), sels: VArr::new(1 << 26), selmap: Default::default(), dr: Phase::new(false), hc: Phase::new(false), nds: VArr::new(LOCAL as usize), dtarget: VArr::new(LOCAL as usize), objs: VArr::new(1 << 24), objlock: Default::default(), strs: Default::default(), main: Phase::new(u32::MAX), nstr0: Phase::new(0), nstr1: Phase::new(0),
        nsym: Phase::new(0), x0: x0 as u32, side: Phase::new(std::ptr::null_mut()), mac: Box::new(mac::Shared::new(x0, mac::text0(src.len()) + mac::PRELUDE.len() + 128 + cfg::TEXT, cap)),
        cfg: cfg::Cfg::new(target, cfgs),
    };
    let g: &'static G = Box::leak(Box::new(g));
    let r = guard(|| {
        g.names.get_mut().reserve(64); // these and the macros of `core`
        for _ in 0..t::NPRIM { g.tys.push(Tk::Prim); g.gp.push(0); }
        for (sz, kd) in [(0, 0), (0, 0), (1, 8), (4, 10), (1, 12), (2, 13), (4, 14), (8, 15), (pw, pk | 4), (1, 8), (2, 9), (4, 10), (8, 11), (pw, pk), (u32::MAX, 0)] { g.lay.push(Layout { size: sz, align: if sz == u32::MAX { 2 } else { sz.max(1) as u8 }, kind: kd }.pack()); }
        for i in 0..t::NPARAM { g.tys.push(Tk::Param(i)); g.gp.push(1); g.lay.push(Layout { size: u32::MAX, align: 0, kind: 0 }.pack()); }
        g.modules.push(Module::default());
        g.objs.push(Box::into_raw(Box::new(Obj { bytes: vec![], relocs: vec![], align: 1, cst: false })));
        // `trait Clone { fn clone(&self) -> Self; } trait Copy: Clone {}`
        let own = Trait { lang: 0, name: lex::s::COPY, module: 0, gt: 0, tok: 0, np: 1, f0: 0, nf: 0, c0: 0, nc: 0, t0: 0, nt: 0, b0: g.bounds.push(Bound { tr: CLONE, args: t::PARAM0 }), ns: 1, nb: 1, state: 2, sized: true };
        g.traits.push(own); g.traits.push(Trait { name: lex::s::CLONE, nf: 1, ns: 0, nb: 0, ..own });
        // `trait FnOnce<A> { type Output; } trait FnMut<A>: FnOnce<A> {} trait Fn<A>: FnMut<A> {}`
        let fa = g.intern_tuple(&[t::PARAM0, t::PARAM0 + 1]);
        g.traits.push(Trait { name: lex::s::FNONCE, np: 2, nt: 1, ns: 0, nb: 0, ..own });
        for (name, up) in [(lex::s::FNMUT, FNONCE), (lex::s::TFN, FNMUT)] { g.traits.push(Trait { name, np: 2, b0: g.bounds.push(Bound { tr: up, args: fa }), ..own }); }
        // `trait Drop { fn drop(&mut self); }`
        g.traits.push(Trait { name: lex::s::TDROP, f0: FDROP, nf: 1, ns: 0, nb: 0, ..own });
        let x = mkdef(d::ATYPE, g.atys.push(AType { name: lex::s::OUTPUT, tr: FNONCE, tok: 0, b0: 0, nb: 0 }));
        g.names.set(TROWN | FNONCE, lex::s::OUTPUT, 0, x);
        let x = mkdef(d::FN, g.fns.push(Func { name: lex::s::FCLONE, module: 0, self_ty: t::PARAM0, sig: 0, body: 0, params: g.tylist.push(t::PARAM0 | REF << 24), nparams: 1, ret: t::PARAM0, import: 0, igt: 0, gt: 0, tr: CLONE + 1, b0: 0, nb: 0, nig: 1, np: 1, has_self: true, sized: true, cabi: false }));
        g.names.set(TROWN | CLONE, lex::s::FCLONE, 1, x);
        for _ in FCALL..FDROP { g.fns.push(Func { name: 0, tr: FN + 1, nparams: 0, np: 1, ..g.fns[FCLONE as usize] }); }
        g.fns.push(Func { name: lex::s::FDROP, tr: DROP + 1, params: g.tylist.push(t::PARAM0 | MUTREF << 24), ret: t::UNIT, ..g.fns[FCLONE as usize] });
        g.names.set(TROWN | DROP, lex::s::FDROP, 1, mkdef(d::FN, FDROP));
        g.tsym.set(lex::s::FCLONE as usize, g.titems.push(TItem { def: x, tr: CLONE, next: 0 }) + 1);
    });
    if let Err(e) = r { report(g, &e); return 1; }
    let r = guard(|| lex_all(g, len, threads));
    mark!("lex");
    let r = r.and_then(|r| r).and_then(|chunks| guard(|| {
        subt("-");
        if g.syms.macs.load(Relaxed) {
            *g.side.get_mut() = unsafe { toks.add(lex::XMAX) };
            let n = mac::lex_prelude(src.as_ptr(), mac::text0(src.len()), unsafe { toks.add(ptok) }, &g.syms);
            mac::prelude(g, ptok as u32, n as u32);
        }
        *g.nsym.get_mut() = g.syms.count();
        collect::collect(g, chunks, threads);
        if *g.core != 0 { lang_items(g); subt("lang items"); }
        if *g.main == u32::MAX { fail(0, "`main` function not found in crate"); }
        subt("imports");
    }));
    if let Err(e) = r { report(g, &e); return 1; }
    let nt: usize = g.chunks.iter().map(|c| c.2).sum();
    mark!("collect");
    let r = guard(|| signatures(g, threads));
    if let Err(e) = r { report(g, &e); return 1; }
    mark!("sigs");
    // Bodies: parse, check, lower and generate code, one function at a time, batches in parallel.
    let nf = g.fns.len();
    let mut batches: Vec<link::Batch> = vec![];
    {
        let (mut f0, mut cost) = (0, 0);
        for f in 0..nf {
            let b = g.fns[f].body;
            if b != 0 { cost += 40 + (g.tok(b) >> 6); }
            if cost > 6000 || f + 1 == nf { batches.push(link::Batch { f0: f0 as u32, f1: f as u32 + 1, ..Default::default() }); f0 = f + 1; cost = 0; }
        }
    }
    let fnpos: VArr<(u32, u32)> = VArr::new(nf + 1);
    fnpos.set_len(nf);
    let done: VArr<link::Batch> = VArr::new(batches.len() + 1);
    done.set_len(batches.len());
    let next = AtomicUsize::new(0);
    let errs: Mutex<Vec<CompileError>> = Mutex::new(vec![]);
    let cgs: Mutex<Vec<(usize, C)>> = Mutex::new(vec![]);
    par(threads.min(batches.len()), |w| {
        let mut fx = fx::Fx::new(g);
        let inlines = INLINE.load(Relaxed);
        let mut c = C::new(nt * 64 + (1 << 28), len / 5 / threads);
        loop {
            let i = next.fetch_add(1, Relaxed);
            if i >= batches.len() { break; }
            let mut b = batches[i];
            (b.worker, b.start, b.r0) = (w as u32, c.code().n as u32, c.relocs().len() as u32);
            for f in b.f0..b.f1 {
                if g.fns[f as usize].body == 0 { continue; }
                if g.is_lazy(f as usize) { continue; }
                if g.fns[f as usize].np != 0 {
                    // Generic: check once, keep the IR; instances are generated later.
                    match guard(|| fx.func(f as usize)) { Ok(()) => g.gbodies.set(f as usize, fx.b.keep(g)), Err(mut e) => { if e.tok == 0 { e.tok = g.fns[f as usize].sig; } e.tok = g.srcpos(e.tok); errs.lock().unwrap().push(e); fx = fx.anew(); } }
                    continue;
                }
                let r = guard(|| { fx.func(f as usize);
                    if inlines {
                        // To be gone through again once all bodies are there, or to be taken in by others.
                        let again = (if *inline::SMALL == 0 { !fx.b.gcalls.is_empty() } else { fx.b.ncalls != 0 }) && inline::Inl::fit(&fx.b.ir());
                        if again || fx.b.insts.len() <= *inline::SMALL { g.gbodies.set(f as usize, fx.b.keep(g)); }
                        if again { let i = g.instance(f, g.intern_tuple(&[]), 0); return (u32::MAX, i); }
                    }
                    fx.p = 0; if *DUMP { fx.b.ir().dump(g, g.name(g.fns[f as usize].name)); } c.depth(0); c.func(g, &fx.b.ir(), f == *g.main) });
                match r { Ok((u32::MAX, x)) => fnpos.set(f as usize, (u32::MAX, x)), Ok((s, _)) => fnpos.set(f as usize, (i as u32, s)), Err(mut e) => { if e.tok == 0 { e.tok = g.fns[f as usize].sig; } e.tok = g.srcpos(e.tok); errs.lock().unwrap().push(e); fx = fx.anew(); } }
            }
            (b.end, b.r1) = (c.code().n as u32, c.relocs().len() as u32);
            done.set(i, b);
        }
        cgs.lock().unwrap().push((w, c));
    });
    subt("batches");
    let ibatch: VArr<link::Batch> = VArr::new(if g.insts.len() == 0 { 1 } else { 1 << 26 });
    if errs.lock().unwrap().is_empty() && g.insts.len() != 0 { instances(g, &cgs, &ibatch, threads, &errs); }
    subt("instances");
    let mut errs = errs.into_inner().unwrap();
    if !errs.is_empty() { errs.sort_by(|a, b| (a.tok, &a.msg).cmp(&(b.tok, &b.msg))); for e in errs.iter().take(20) { report(g, e); } return 1; }
    let mut cgs = cgs.into_inner().unwrap();
    cgs.sort_by_key(|c| c.0);
    let cgs: Vec<C> = cgs.into_iter().map(|c| c.1).collect();
    mark!("bodies");
    let (p, n) = match guard(|| C::link(g, &cgs, done.slice(0, batches.len()), &fnpos, ibatch.raw(), threads)) { Ok(x) => x, Err(e) => { report(g, &e); return 1; } };
    mark!("link");
    if MAP.load(Relaxed) {
        let mut at = 0x1_0000_0400u64;
        for b in done.slice(0, batches.len()) { for f in b.f0..b.f1 { if g.fns[f as usize].body != 0 { println!("{:x} {}", at + (fnpos[f as usize].1 - b.start) as u64, g.name(g.fns[f as usize].name)); } } at += (b.end - b.start) as u64; }
    }
    let img = unsafe { std::slice::from_raw_parts(p, n) };
    let r = { use std::{io::Write, os::unix::fs::OpenOptionsExt}; let _ = std::fs::remove_file(out); std::fs::OpenOptions::new().write(true).create_new(true).mode(0o755).open(out).and_then(|mut f| f.write_all(img)) };
    if let Err(e) = r { eprintln!("error: {out}: {e}"); return 1; }
    mark!("write");
    if time {
        let _ = last;
        let total = t0.elapsed().as_secs_f64() * 1e3;
        let lines = g.src.iter().filter(|c| **c == b'\n').count();
        let st = cgs.iter().fold((0, 0, 0, 0, 0), |a, c| (a.0 + c.stats().insts, a.1 + c.stats().bytes, a.2 + c.stats().spills, a.3 + c.stats().locals, a.4 + c.stats().reglocals));
        eprintln!("{} | total {total:.2} ms | {:.2} Mlines/s, {lines} lines, {nt} tokens, {nf} fns, {} types | ir {} code {} B out {n} B | {threads} threads | spills {} reg {}/{}", marks.iter().map(|m| format!("{} {:.2}", m.0, m.1)).collect::<Vec<_>>().join("  "), lines as f64 / total / 1e3, g.tys.len(), st.0, st.1, st.2, st.4, st.3);
    }
    0
}

/// Resolves some signatures and publishes their parameter lists. Returns the deferred ones.
fn sig_batch(g: &'static G, fx: &mut fx::Fx, fs: impl Iterator<Item = usize> + Clone, lazy: bool) -> Vec<usize> {
    let mut out = Vec::with_capacity(1024);
    let mut late = vec![];
    for f in fs.clone() {
        fx.reset_sig(); fx.nolazy = lazy; fx.deferred = false;
        fx.signature(f, &mut out);
        if fx.deferred { late.push(f); }
    }
    fx.nolazy = false;
    let base = g.tylist.extend(&out);
    for f in fs { g.fns.at(f).params += base; }
    if !fx.sigf.is_empty() {
        let base = g.bounds.extend(&fx.sigb);
        for &(f, b, n) in &fx.sigf { let f = g.fns.at(f as usize); (f.b0, f.nb) = (base + b, n as u16); }
        fx.sigb.clear(); fx.sigf.clear();
    }
    late
}
/// Resolves function signatures in parallel. Aliases are resolved up front; whatever needs a constant
/// evaluated is put aside and done serially, because evaluation memoises into shared tables.
fn fn_signatures(g: &'static G, fx: &mut fx::Fx, threads: usize) {
    let n = g.fns.len().min(*g.dfn0 as usize);
    let threads = threads.min(n / 512 + 1);
    if threads == 1 { sig_batch(g, fx, NBF as usize..n, false); return; }
    fx.resolve_aliases();
    subt(" aliases");
    let next = AtomicUsize::new(NBF as usize);
    let late: Mutex<Vec<usize>> = Mutex::new(vec![]);
    let errs: Mutex<Vec<CompileError>> = Mutex::new(vec![]);
    par(threads, |_| {
        let mut fx = fx::Fx::new(g);
        let mut mine = vec![];
        loop {
            let s = next.fetch_add(256, Relaxed);
            if s >= n { break; }
            match guard(|| sig_batch(g, &mut fx, s..(s + 256).min(n), true)) { Ok(l) => mine.extend(l), Err(mut e) => { e.tok = g.srcpos(e.tok); errs.lock().unwrap().push(e); } }
        }
        late.lock().unwrap().extend(mine);
    });
    subt(" par");
    if let Some(e) = errs.into_inner().unwrap().into_iter().min_by(|a, b| (a.tok, &a.msg).cmp(&(b.tok, &b.msg))) { std::panic::resume_unwind(Box::new(e)); }
    let mut late = late.into_inner().unwrap();
    late.sort_unstable();
    let nlate = late.len();
    sig_batch(g, fx, late.into_iter(), false);
    subt(&format!(" late({nlate})"));
}

/// Prints the time since the previous call when SUBT is set (profiling aid).
pub fn subt(n: &str) {
    static L: Mutex<Option<Instant>> = Mutex::new(None);
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("SUBT").is_some()) { return; }
    let now = Instant::now();
    if let Some(t) = L.lock().unwrap().replace(now) { eprintln!("    {n} {:.2}", (now - t).as_secs_f64() * 1e3); }
}

/// Resolves supertraits and other bounds of trait `i`, and those on its associated types.
pub fn trait_bounds(g: &G, i: usize) {
    let g: &'static G = unsafe { &*(g as *const G) };
    let t = *g.traits.at(i);
    if t.state != 0 { return; }
    g.traits.at(i).state = 1;
    let mut fx = fx::Fx::new(g);
    fx.enter_trait(i as u32, &t);
    let mut l = vec![];
    fx.super_bounds(t.tok, &mut l);
    // Those on `Self` in a `where` are supertraits too.
    let (mut sup, rest): (Vec<Bound>, Vec<Bound>) = l.into_iter().partition(|b| g.bself(b) == t::PARAM0);
    let ns = sup.len() as u32;
    sup.extend(rest); fx.param_bounds(t.gt, &mut sup);
    let x = g.traits.at(i);
    (x.b0, x.ns, x.nb, x.state, x.sized) = (g.bounds.extend(&sup), ns, sup.len() as u32, 2, fx.sized);
    let (b0, nb) = (x.b0 + ns, x.nb - ns);
    for f in t.f0..t.f0 + t.nf { let f = g.fns.at(f as usize); (f.b0, f.nb) = (b0, nb as u16); }
    for c in t.c0..t.c0 + t.nc { let c = g.consts.at(c as usize); (c.b0, c.nb) = (b0, nb); }
    for a in t.t0..t.t0 + t.nt {
        let tok = g.atys[a as usize].tok;
        if g.tok(tok) != lex::k::COLON { continue; }
        let mut l = vec![];
        let args = fx.identity(i as u32);
        fx.item_bounds(tok + 1, g.intern(Tk::Proj(a, args)), &mut l);
        let x = g.atys.at(a as usize); (x.b0, x.nb) = (g.bounds.extend(&l), l.len() as u32);
    }
}
fn traits(g: &'static G) {
    for i in NBT as usize..g.traits.len() { trait_bounds(g, i); }
    // Supertraits must not form a cycle.
    let mut state = vec![0u8; g.traits.len()];
    fn visit(g: &G, i: usize, state: &mut [u8]) {
        let t = g.traits[i];
        if state[i] == 1 { fail(t.tok, format!("cycle in the supertraits of `{}`", g.name(t.name))); }
        if state[i] == 2 { return; }
        state[i] = 1;
        for b in g.bounds.slice(t.b0 as usize, t.ns as usize) { if b.tr & BIND == 0 { visit(g, b.tr as usize, state); } }
        state[i] = 2;
    }
    for i in 0..state.len() { visit(g, i, &mut state); }
}
/// Resolves the header of a trait impl and matches its items with the trait's. `link_impl` does the rest.
fn trait_impl(g: &'static G, fx: &mut fx::Fx, im: &Impl) {
    use lex::{k, kw, s};
    fx.reset(); (fx.p, fx.module, fx.self_ty) = (im.for_tok + 1, im.module, NONE);
    let np = if im.gt != 0 { fx.generics(im.gt, 0, false).1 } else { 0 };
    fx.enter_impl(im, NONE, 0);
    let ty = fx.ty_unsized();
    fx.self_ty = ty;
    if mods(ty) == 0 && matches!(g.tys[ty as usize], Tk::Proj(..)) { fail(im.for_tok + 1, "unsupported: impl for an associated type"); }
    let q = fx.p;
    if g.tok(q) & 63 != k::LC && g.tok(q) != kw(s::WHERE) { fail(q, "expected `{`"); }
    fx.p = im.ty_tok;
    let Bound { tr, args } = fx.trait_ref(ty);
    if tr > CLONE && tr < DROP { fail(im.ty_tok, "manual implementations of `Fn` traits are not allowed"); }
    if fx.p != im.for_tok { fail(fx.p, "expected `for`"); }
    fx.enter_impl(im, tr, args);
    fx.p = q;
    let mut l = vec![];
    fx.where_bounds(&mut l); fx.param_bounds(im.gt, &mut l);
    if fx.deferred { return; }
    if !g.settled(args, np, &l) { fail(im.gt, "an impl's type parameter must appear in its trait or type"); }
    let t = g.traits[tr as usize];
    let id = im.id;
    let mut items = vec![0; (t.nf + t.nc + t.nt) as usize];
    let b0 = g.bounds.extend(&l);
    for &(n, x) in g.items(im) {
        let tx = { let e = g.names.get(TROWN | tr, n); if dk(x) == d::ATYPE { e.ty } else { e.val } };
        if tx == 0 || dk(tx) != dk(x) { fail(im.ty_tok, format!("`{}` is not a member of trait `{}`", g.name(n), g.name(t.name))); }
        match dk(x) {
            d::FN => { let f = g.fns.at(di(x)); (f.self_ty, f.igt, f.b0, f.nb, f.tr) = (ty, im.gt, b0, l.len() as u16, IMPLF | id); }
            d::CONST => { let c = g.consts.at(di(x)); (c.self_ty, c.igt, c.b0, c.nb, c.tr, c.np) = (ty, im.gt, b0, l.len() as u32, IMPLF | id, np); }
            _ => {}
        }
        let slot = &mut items[g.iitem(tx, tr) as usize];
        if *slot != 0 { fail(im.ty_tok, format!("duplicate definitions with name `{}`", g.name(n))); }
        *slot = x;
    }
    for i in 0..t.nc { let c = &g.consts[(t.c0 + i) as usize]; if items[(t.nf + i) as usize] == 0 && !has_init(g, c.tok) { fail(im.ty_tok, format!("not all trait items implemented, missing: `{}`", g.name(c.name))); } }
    for i in 0..t.nt { if items[(t.nf + t.nc + i) as usize] == 0 { fail(im.ty_tok, format!("not all trait items implemented, missing: `{}`", g.name(g.atys[(t.t0 + i) as usize].name))); } }
    for i in 0..t.nf { let f = &g.fns[(t.f0 + i) as usize]; if f.body == 0 && items[i as usize] == 0 { fail(im.ty_tok, format!("not all trait items implemented, missing: `{}`", g.name(f.name))); } }
    // Associated types keep their token until `impl_types`.
    for x in &mut items[(t.nf + t.nc) as usize..] { *x = 0; }
    let head = HEAD | g.head(g.trargs(tr, &args)[0]);
    g.timpls.set(id as usize, TImpl { tr, args, np, b0, nb: l.len() as u32, items: g.iitems.extend(&items), next: head, tok: im.ty_tok });
}
/// Enters trait impl `im` in the list of the trait and the outermost constructor of its `Self`, which `trait_impl` has left in `next`.
fn link_impl(g: &'static G, im: &Impl) {
    let x = g.timpls.at(im.id as usize);
    if x.tr == DROP { drop_impl(g, x.args, im.id, x.np, im); }
    if x.tr <= CLONE { hand_impl(g, x.tr, x.args, im); }
    let head = x.next;
    x.next = g.names.get(TROWN | x.tr, head).val;
    g.names.set(TROWN | x.tr, head, 1, im.id + 1);
}
/// Notes in the definition of `ty` that impl `id` is its `Drop`. That must be for all types of the kind.
fn drop_impl(g: &'static G, ty: Ty, id: u32, np: u32, im: &Impl) {
    let a = match if mods(ty) == 0 { g.tys[ty as usize] } else { Tk::Prim } { Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => a, _ => fail(im.ty_tok, "the `Drop` trait may only be implemented for local structs and enums") };
    let x = g.adts.at(a as usize);
    if let Tk::App(_, s, n) = g.tys[ty as usize] {
        let l = g.tylist.slice(s as usize, n as usize);
        if n != np || l.iter().enumerate().any(|(i, t)| t.wrapping_sub(t::PARAM0) >= t::NPARAM || l[..i].contains(t)) { fail(im.ty_tok, "`Drop` impls cannot be specialized"); }
    }
    if x.derive >> COPY & 1 != 0 { fail(im.ty_tok, "the trait `Copy` cannot be implemented for a type with a destructor"); }
    x.drop = id + 1;
    *g.dr.get_mut() = true;
}
/// Notes in the definition of `ty` that impl `im` is that of `tr`, `Copy` or `Clone`.
fn hand_impl(g: &'static G, tr: u32, ty: Ty, im: &Impl) {
    let name = g.name(g.traits[tr as usize].name);
    let (Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..), 0) = (g.tys[(ty & BASE) as usize], mods(ty)) else { fail(im.ty_tok, format!("the trait `{name}` may only be implemented for structs and enums")) };
    let a = g.adts.at(a as usize);
    if a.derive >> tr & 1 != 0 { fail(im.ty_tok, format!("conflicting implementations of trait `{name}` for type `{}`: it is derived too", g.tyname(ty))); }
    a.derive |= 1 << (HAND + tr);
    *g.hc.get_mut() = true;
}
/// What is `Copy` must be `Clone`, have no `drop`, and only fields that are `Copy`. For what is derived, only the first is checked here.
fn copies(g: &'static G, fx: &mut fx::Fx) {
    for i in 0..g.adts.len() {
        let a = &g.adts[i];
        if a.derive & 3 != 1 << COPY { continue; }
        let l: Vec<Ty> = (0..a.np).map(|i| t::PARAM0 + i).collect();
        fx.enter_wf(a.b0, a.nb, None);
        fx.assume_all(&l.iter().map(|t| Bound { tr: COPY, args: *t }).collect::<Vec<_>>());
        fx.demand(CLONE, if a.np == 0 { a.ty } else { g.intern_app(i as u32, &l) }, a.tok - 1);
    }
    for i in 0..g.timpls.len() {
        let im = g.timpls[i];
        if im.tr != COPY { continue; }
        let a = g.adt(im.args).unwrap();
        if a.drop != 0 { fail(im.tok, "the trait `Copy` cannot be implemented for a type with a destructor"); }
        let l = if let Tk::App(_, s, n) = g.tys[im.args as usize] { g.tylist.slice(s as usize, n as usize) } else { &[] };
        fx.enter_wf(im.b0, im.nb, None);
        for f in g.fields.slice(a.f0 as usize, a.nf as usize) { let t = fx.nz(g.subst(f.ty, l)); if fx.builtin(COPY, t) != 2 { fail(im.tok, format!("the trait `Copy` cannot be implemented for this type: a field is `{}`, which is not `Copy`", g.tyname(t))); } }
    }
}
/// The bounds of an impl of `Drop` must follow from those of the type.
fn drop_bounds(g: &'static G, fx: &mut fx::Fx) {
    for i in 0..g.adts.len() {
        let a = &g.adts[i];
        if a.derive >> COPY & 1 != 0 && g.nd(if a.np == 0 { a.ty } else { g.intern_app(i as u32, &(0..a.np).map(|i| t::PARAM0 + i).collect::<Vec<Ty>>()) }) == 2 { fail(a.tok, "the trait `Copy` cannot be implemented for this type: a field needs drop"); }
        if a.drop == 0 { continue; }
        let im = g.timpls[a.drop as usize - 1];
        if im.nb == 0 { continue; }
        // From the parameters of the impl to those of the type.
        let mut to = vec![0; im.np as usize];
        if let Tk::App(_, s, n) = g.tys[im.args as usize] { for (i, t) in g.tylist.slice(s as usize, n as usize).iter().enumerate() { to[(t - t::PARAM0) as usize] = t::PARAM0 + i as u32; } }
        fx.enter_wf(a.b0, a.nb, None);
        for b in g.bounds.slice(im.b0 as usize, im.nb as usize) { let t = g.subst(b.args, &to); let t = fx.nz(t); fx.demand(b.tr, t, im.tok); }
    }
}
/// Is there a `=` before the `;` that ends the const whose `:` is at `q`?
fn has_init(g: &G, mut q: u32) -> bool { loop { match g.tok(q) & 63 { lex::k::EQ => return true, lex::k::SEMI => return false, lex::k::LP | lex::k::LB => q += g.tok(q) >> 6, _ => {} } q += 1; } }
/// Reads the associated types of impl `id`, once all impls are entered.
fn impl_types(g: &'static G, fx: &mut fx::Fx, im: &Impl, id: usize) {
    if !g.items(im).iter().any(|x| dk(x.1) == d::ATYPE) { return; }
    let ti = g.timpls[id];
    fx.reset(); (fx.module, fx.self_ty) = (im.module, g.trargs(ti.tr, &ti.args)[0]);
    if im.gt != 0 { fx.generics(im.gt, 0, false); }
    fx.enter_impl(im, ti.tr, ti.args);
    for &(n, x) in g.items(im) {
        if dk(x) != d::ATYPE { continue; }
        fx.p = di(x) as u32;
        let ty = fx.ty();
        if ty == t::STR && *g.core == 0 { fail(fx.p - 1, "the size of `str` is not known, as an associated type must be"); }
        if g.tok(fx.p) != lex::k::SEMI { fail(fx.p, "expected `;`"); }
        g.iitems.set((ti.items + g.iitem(g.names.get(TROWN | ti.tr, n).ty, ti.tr)) as usize, ty + 1);
    }
}
/// Rejects items of traits that need `Self` to be `Sized` where it may not be; for bodies see `Fx::check_unsized`.
fn self_by_value(g: &G) {
    for i in NBT as usize..g.traits.len() {
        let t = g.traits[i];
        if g.self_sized(i as u32) || g.modules[t.module as usize].core { continue; }
        let no = |tk| fail(tk, "the size for values of type `Self` cannot be known: `Self: Sized` is needed");
        for b in g.bounds.slice(t.b0 as usize, t.nb as usize) { if b.tr & BIND == 0 && g.trargs(b.tr, &b.args)[1..].iter().any(|t| g.holds_self(*t, true)) { no(t.tok - 1); } }
        for f in g.fns.slice(t.f0 as usize, t.nf as usize) {
            if !f.sized && g.tylist.slice(f.params as usize, f.nparams as usize).iter().chain([&f.ret]).any(|t| g.holds_self(*t, f.body != 0)) { no(f.sig); }
        }
    }
}
/// Rejects impls of one trait that could apply to the same type.
fn overlaps(g: &'static G, fx: &mut fx::Fx) {
    let head = |x: &TImpl| g.head(g.trargs(x.tr, &x.args)[0]);
    for i in 0..g.timpls.len() {
        let a = g.timpls[i];
        let mut test = |j: usize| { let b = g.timpls[j]; if fx.conflict(&a, &b) { let l = i.max(j); fail(g.timpls[l].tok, format!("conflicting implementations of trait `{}` for type `{}`", g.name(g.traits[a.tr as usize].name), g.tyname(g.trargs(a.tr, &g.timpls[l].args)[0]))); } };
        if head(&a) == ANY { for j in 0..g.timpls.len() { let b = &g.timpls[j]; if b.tr == a.tr && j != i && (j < i || head(b) != ANY) { test(j); } } }
        else { let mut c = a.next; while c != 0 { test(c as usize - 1); c = g.timpls[c as usize - 1].next; } }
    }
}
/// Checks that types outside of bodies meet the bounds of the structs and enums they apply.
fn well_formed(g: &'static G, fx: &mut fx::Fx) {
    for f in NBF as usize..g.fns.len() {
        let f = g.fns[f];
        let l = g.tylist.slice(f.params as usize, f.nparams as usize);
        if !l.iter().chain([&f.ret, &f.self_ty]).any(|t| *t != NONE && *t & BASE >= t::NPRIM) { continue; }
        fx.enter_wf(0, 0, Some(&f));
        for t in l.iter().chain([&f.ret, &f.self_ty]) { if *t != NONE { let t = fx.nz(*t); fx.wf(t, f.sig); } }
    }
    for i in 0..g.adts.len() {
        let a = g.adts[i];
        fx.enter_wf(a.b0, a.nb, None);
        for f in g.fields.slice(a.f0 as usize, a.nf as usize) { let t = fx.nz(f.ty); fx.wf(t, a.tok - 1); }
    }
    for i in 0..g.timpls.len() {
        let m = g.timpls[i];
        let t = g.traits[m.tr as usize];
        fx.enter_wf(m.b0, m.nb, None);
        for t in g.trargs(m.tr, &m.args) { let t = fx.nz(*t); fx.wf(t, m.tok); }
        for v in g.iitems.slice((m.items + t.nf + t.nc) as usize, t.nt as usize) { let t = fx.nz(*v - 1); fx.wf(t, m.tok); }
    }
}

/// Resolves the header of an inherent impl and enters its items. Those whose name is taken go to `clash`: owner, name, item.
fn inherent_impl(g: &'static G, fx: &mut fx::Fx, im: &Impl, clash: &mut Vec<(Ty, u32, Def)>) {
    fx.reset(); (fx.p, fx.module, fx.self_ty) = (im.ty_tok, im.module, NONE);
    let np = if im.gt != 0 { fx.enter_impl(im, NONE, 0); fx.generics(im.gt, 0, false).1 } else { 0 };
    let own = *g.core != 0 && g.modules[im.module as usize].core;
    let ty = if own { fx.ty_unsized() } else { fx.ty() };
    if g.tok(fx.p) & 63 != lex::k::LC && g.tok(fx.p) != lex::kw(lex::s::WHERE) { fail(fx.p, "expected `{`"); }
    let mut l = vec![];
    if im.gt != 0 { fx.self_ty = ty; fx.where_bounds(&mut l); fx.param_bounds(im.gt, &mut l); }
    if fx.deferred { return; }
    let (b0, nb) = if l.is_empty() { (0, 0) } else { (g.bounds.extend(&l), l.len() as u16) };
    if mods(ty) != 0 || !matches!(g.tys[ty as usize], Tk::Struct(_) | Tk::Enum(_) | Tk::App(..)) && !(own && matches!(g.tys[ty as usize], Tk::Prim | Tk::Slice(_))) { fail(im.ty_tok, "impl target must be a struct or enum"); }
    let owner = if let Tk::App(a, ..) = g.tys[ty as usize] { g.adts[a as usize].ty } else if let Tk::Slice(_) = g.tys[ty as usize] { t::NEVER } else { ty };
    for &(n, x) in g.items(im) {
        if dk(x) == d::FN { let f = g.fns.at(di(x)); f.self_ty = ty; f.igt = im.gt; (f.b0, f.nb) = (b0, nb); } else if dk(x) == d::CONST { let c = g.consts.at(di(x)); (c.self_ty, c.igt, c.np, c.b0, c.nb) = (ty, im.gt, np, b0, nb as u32); g.mark(n); } else { fail(di(x) as u32, "associated types are only allowed in impls of traits"); }
        let y = if dk(x) == d::FN && g.tsym.raw_get(n) != 0 { mkdef(d::CANDS, g.cands.extend(&[Cand { def: x, next: 0 }])) } else { x };
        if !g.names.at(TYOWN | owner, n).define(1, y, 0) { clash.push((owner, n, x)); }
    }
}
/// Items of one name on one type are fine if they are for different arguments. Which of them got into the table first depends on
/// the threads, so nothing may depend on the order of the lists made here.
fn cands(g: &'static G, fx: &mut fx::Fx, clash: &[(Ty, u32, Def)]) {
    let mut bad = (u32::MAX, String::new());
    for &(owner, n, x) in clash {
        let old = g.names.get(TYOWN | owner, n).val;
        let mut c = if dk(old) == d::CANDS { di(old) as u32 } else { let c = g.cands.push(Cand { def: old, next: 0 }); g.names.set(TYOWN | owner, n, 1, mkdef(d::CANDS, c)); c };
        let of = |x: Def| match dk(x) { d::FN => { let f = &g.fns[di(x)]; (f.self_ty, f.sig) } d::CONST => { let c = &g.consts[di(x)]; (c.self_ty, c.tok) } _ => (owner, 1) };
        let at = |tok: u32| g.srcpos(tok - 1); // the name, if it is not generic
        let (ty, tok) = of(x);
        loop {
            let Cand { def, next } = g.cands[c as usize];
            let o = of(def);
            // Another definition of the same type itself, as a variant is, always overlaps.
            if dk(def) == d::VARIANT || fx.overlap(o.0, ty) { bad = bad.min((at(o.1).max(at(tok)), format!("duplicate definitions with name `{}`", g.name(n)))); }
            if next == 0 { break; }
            c = next - 1;
        }
        g.cands.at(c as usize).next = g.cands.push(Cand { def: x, next: 0 }) + 1;
    }
    if bad.0 != u32::MAX { fail(bad.0, bad.1); }
}
/// `f(fx, i, out)` for all `i < n`, by several threads in batches of `N`, each with a list `out`; these in order. What needs a constant evaluated or an
/// alias resolved (`Fx::deferred`: `f` must then write nothing) is done afterwards by one thread, because that memoises into shared tables.
fn each<R: Send>(g: &'static G, fx: &mut fx::Fx, threads: usize, n: usize, f: impl Fn(&mut fx::Fx, usize, &mut Vec<R>) + Sync) -> Vec<R> {
    const N: usize = 128;
    let l = par::map(threads.min(n / (4 * N) + 1), n.div_ceil(N), |_| fx::Fx::new(g), |fx, b| {
        let (mut out, mut late) = (vec![], vec![]);
        let (mut i, end) = (b * N, n.min((b + 1) * N));
        while i < end {
            let r = guard(|| while i < end { (fx.nolazy, fx.deferred) = (true, false); f(fx, i, &mut out); if fx.deferred { late.push(i); } i += 1; });
            // What went wrong after a wrong guess does not count.
            if let Err(e) = r { let d = fx.deferred; *fx = fx::Fx::new(g); if !d { return Err(e); } late.push(i); i += 1; }
        }
        Ok((out, late))
    });
    let (mut out, mut late) = (vec![], vec![]);
    for r in l { match r { Ok((o, l)) => { out.extend(o); late.extend(l); } Err(e) => std::panic::resume_unwind(Box::new(e)) } }
    fx.nolazy = false;
    for i in late { fx.deferred = false; f(fx, i, &mut out); }
    out
}

/// Resolves impl headers, field types, discriminants, signatures and constants.
fn signatures(g: &'static G, threads: usize) {
    let mut fx = fx::Fx::new(g);
    let tr = g.traits.len() as u32 > NBT;
    if tr { traits(g); }
    let impls = g.impls.slice(0, g.impls.len());
    let clash = each(g, &mut fx, threads, impls.len(), |fx, i, clash| if impls[i].for_tok != 0 { trait_impl(g, fx, &impls[i]) } else { inherent_impl(g, fx, &impls[i], clash) });
    cands(g, &mut fx, &clash);
    for im in impls { if im.for_tok != 0 { link_impl(g, im); } }
    let der0 = g.timpls.len();
    if *g.core != 0 { subt(" headers"); derives(g); subt(" derives"); }
    if *g.dr { let n = lex::s::FDROP; g.tsym.set(n as usize, g.titems.push(TItem { def: mkdef(d::FN, FDROP), tr: DROP, next: g.tsym.raw_get(n) }) + 1); }
    let tr = tr || *g.dr || *g.hc;
    *g.ready.get_mut() = 1;
    if tr { for im in impls { if im.for_tok != 0 { impl_types(g, &mut fx, im, im.id as usize); } } }
    *g.ready.get_mut() = 2;
    for i in 0..g.adts.len() {
        let a = *g.adts.at(i);
        if a.np == 0 { continue; }
        let mut l = vec![];
        fx.enter_adt(&a);
        if a.wh != 0 { fx.p = a.wh; fx.where_bounds(&mut l); }
        fx.param_bounds(a.gt, &mut l);
        if !l.is_empty() { let x = g.adts.at(i); (x.b0, x.nb) = (g.bounds.extend(&l), l.len() as u32); *g.adtb.get_mut() = true; }
    }
    subt("impls");
    // Two rounds: field types first (enum discriminants may use consts), then discriminants.
    let mut fields = |mut p: u32, a: &Adt, kind: u8| -> (u32, u32) {
        let (m, ty, gt) = (a.module, a.ty, a.gt);
        let first = g.fields.len() as u32;
        if kind == 2 { return (first, 0); }
        let end = p + (g.tok(p) >> 6);
        p += 1;
        let mut n = 0;
        while p < end {
            p = g.present(p, end, |q| g.skip_field(q, end));
            if p >= end { break; }
            if g.tok(p) == lex::kw(lex::s::PUB) { p += 1; if g.tok(p) & 63 == lex::k::LP && matches!(g.tok(p + 1), x if x == lex::kw(lex::s::CRATE) || x == lex::kw(lex::s::SUPER) || x == lex::kw(lex::s::SELF) || x == lex::kw(lex::s::IN)) { p += (g.tok(p) >> 6) + 1; } }
            let name = if kind == 0 { if g.tok(p) & 63 != lex::k::IDENT || g.tok(p + 1) != lex::k::COLON { fail(p, "expected field"); } p += 2; g.tok(p - 2) >> 6 } else { n };
            if gt != 0 { fx.enter_adt(a); } else { fx.reset(); }
            (fx.p, fx.module, fx.self_ty) = (p, m, if gt == 0 { ty } else { NONE });
            let fty = fx.ty();
            if kind == 0 { for j in first..first + n { if g.fields[j as usize].name == name { fail(p - 2, "field is already declared"); } } }
            g.fields.push(Field { name, ty: fty, off: 0 });
            n += 1; p = fx.p;
            if p < end { if g.tok(p) != lex::k::COMMA { fail(p, "expected `,`"); } p += 1; }
        }
        (first, n)
    };
    for i in 0..g.adts.len() {
        let a = *g.adts.at(i);
        let f0 = g.fields.len() as u32;
        if a.kind != 3 { let (f, n) = fields(a.tok, g.adts.at(i), a.kind); let x = g.adts.at(i); x.fields = f; x.nfields = n; } else {
            let mut p = a.tok + 1;
            for v in a.variants..a.variants + a.nvariants {
                p = g.present(p, NONE, |q| g.skip_variant(q)) + 1;
                let kd = g.variants[v as usize].kind;
                let (f, n) = fields(p, g.adts.at(i), kd);
                let x = g.variants.at(v as usize); x.fields = f; x.nfields = n;
                if kd != 2 { p += (g.tok(p) >> 6) + 1; }
                while g.tok(p) != lex::k::COMMA && g.tok(p) & 63 != lex::k::RC { if matches!(g.tok(p) & 63, lex::k::LP | lex::k::LB | lex::k::LC) { p += g.tok(p) >> 6; } p += 1; }
                p += 1;
            }
        }
        let x = g.adts.at(i); x.f0 = f0; x.nf = g.fields.len() as u32 - f0;
    }
    let mut fx = fx::Fx::new(g);
    for i in 0..g.adts.len() {
        let a = *g.adts.at(i);
        if a.kind != 3 { continue; }
        let mut p = a.tok + 1;
        let mut next = 0i64;
        for v in a.variants..a.variants + a.nvariants {
            p = g.present(p, NONE, |q| g.skip_variant(q)) + 1;
            if g.variants[v as usize].kind != 2 { p += (g.tok(p) >> 6) + 1; }
            if g.tok(p) == lex::k::EQ { fx.reset(); (fx.p, fx.module, fx.self_ty) = (p + 1, a.module, a.ty); next = fx.const_disc(); p = fx.p; }
            g.variants.at(v as usize).disc = next; next += 1;
            if g.tok(p) == lex::k::COMMA { p += 1; }
        }
    }
    subt("discs");
    for i in 0..g.adts.len() { let a = g.adts[i]; if a.np == 0 { g.layout(a.ty); } else if a.kind == 3 { g.enum_tag(i as u32); } }
    subt("layouts");
    fn_signatures(g, &mut fx, threads);
    subt("fnsigs");
    cabi::check(g);
    if tr { self_by_value(g); overlaps(g, &mut fx); }
    subt("overlaps");
    for i in 0..der0 { fx.check_impl(&g.timpls[i]); }
    subt("check impls");
    if der0 != g.timpls.len() { derived_fields(g, &mut fx, der0); }
    subt("derived fields");
    if *g.adtb { well_formed(g, &mut fx); }
    if *g.dr { drop_bounds(g, &mut fx); }
    if *g.hc { copies(g, &mut fx); }
    let mf = g.fns[*g.main as usize];
    if mf.nparams != 0 || mf.ret != t::UNIT { fail(mf.sig, "`main` must take no arguments and return `()`"); }
    *g.nstr0.get_mut() = g.objs.len() as u32;
    for c in 0..g.consts.len() { if g.consts[c].np == 0 { ceval::eval(g, c); } else { ceval::build(g, c); } }
    if tr { for c in 0..g.consts.len() { fx.check_const(c); } }
    subt("consts");
    *g.nstr1.get_mut() = g.objs.len() as u32;
}
