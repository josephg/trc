mod ceval; mod cg; mod fx; mod glob; mod heap; mod ir; mod lex; mod mac; mod macho; mod par; mod sha; mod util;
use glob::*;
use par::par;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::*};
use std::sync::Mutex;
use std::time::Instant;
use util::*;

#[global_allocator]
static HEAP: heap::Global = heap::Global;
static MAP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (mut input, mut out, mut threads, mut time, mut reps) = (None, "a.out".to_string(), 0usize, false, 1);
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() { "-o" => { i += 1; out = args[i].clone(); } "-j" => { i += 1; threads = args[i].parse().expect("-j N"); } "--time" => time = true, "--map" => MAP.store(true, Relaxed), "--reps" => { i += 1; reps = args[i].parse().expect("--reps N"); } a => input = Some(a.to_string()) }
        i += 1;
    }
    let Some(input) = input else { eprintln!("usage: derust input.rs -o output [-j N] [--time]"); std::process::exit(2) };
    // Never unwind, drop or free anything on the way out.
    let code = std::thread::Builder::new().stack_size(256 << 20).spawn(move || { let mut c = 0; for _ in 0..reps { c = compile(&input, &out, threads, time); } c }).unwrap().join().unwrap_or(101);
    std::process::exit(code);
}

/// Joins separately lexed chunks: links them with GAP tokens and pairs brackets across them. Only a
/// module body may span chunks; anything else means a bad split point.
fn stitch(toks: *mut u32, chunks: &mut [(usize, usize, usize)], res: Vec<Option<(usize, lex::Loose)>>) -> bool {
    let mut open: Vec<usize> = vec![];
    let n = chunks.len();
    for (i, r) in res.into_iter().enumerate() {
        let Some((cnt, l)) = r else { return false };
        chunks[i].2 = cnt;
        let base = chunks[i].0 + i;
        unsafe {
            for c in l.close { let (Some(o), c) = (open.pop(), base + c as usize) else { return false }; if c - o >= 1 << 26 { return false; } *toks.add(o) = lex::tok(lex::k::LC, (c - o) as u32); }
            for o in l.open { let o = o as usize; if *toks.add(base + o) != lex::k::LC || o < 2 || *toks.add(base + o - 2) != lex::kw(lex::s::MOD) { return false; } open.push(base + o); }
            if i + 1 < n { *toks.add(base + cnt) = lex::tok(lex::k::GAP, (chunks[i + 1].0 + 1 - chunks[i].0 - cnt) as u32); }
        }
    }
    open.is_empty()
}

/// Generates code for every requested instance, including those requested while doing so.
fn instances(g: &'static G, cgs: &Mutex<Vec<(usize, cg::Cg)>>, out: &VArr<macho::Batch>, threads: usize, errs: &Mutex<Vec<CompileError>>) {
    let (next, busy) = (Alone(AtomicUsize::new(0)), Alone(AtomicUsize::new(0)));
    let (next, busy) = (&next.0, &busy.0);
    let done: Mutex<Vec<(usize, cg::Cg)>> = Mutex::new(vec![]);
    let n = cgs.lock().unwrap().len();
    par(threads.min(n), |_| {
        let Some((w, mut c)) = cgs.lock().unwrap().pop() else { return };
        let mut own = ir::Own::default();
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
                        let mut r = macho::Batch { worker: w as u32, start: c.code.n as u32, r0: c.relocs.len() as u32, ..Default::default() };
                        let e = guard(|| {
                            if ins.f <= FDROP { c.depth = ins.depth; return if ins.f == FDROP { c.glue(g, ins.args) } else { c.clone_glue(g, ins.args) }; }
                            let b = unsafe { &*if ins.f & CLOF != 0 { g.clos[(ins.f & !CLOF) as usize].kept } else { g.gbodies.raw_get(ins.f) } }.instance(g, ins.args, &mut own);
                            c.depth = ins.depth;
                            c.func(g, &b, false);
                        });
                        if let Err(mut e) = e { if e.tok == 0 { e.tok = g.ftok(ins.f); } e.tok = g.srcpos(e.tok); errs.lock().unwrap().push(e); }
                        (r.end, r.r1) = (c.code.n as u32, c.relocs.len() as u32);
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
fn guard<R>(f: impl FnOnce() -> R) -> Result<R, CompileError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|e| match e.downcast::<CompileError>() { Ok(c) => *c, Err(e) => { let m = e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default(); CompileError { tok: 0, msg: format!("internal compiler error: {m}") } } })
}

fn compile(input: &str, out: &str, threads: usize, time: bool) -> i32 {
    let t0 = Instant::now();
    let mut marks: Vec<(&str, f64)> = vec![];
    let mut last = t0;
    macro_rules! mark { ($n:expr) => {{ let n = Instant::now(); marks.push(($n, (n - last).as_secs_f64() * 1e3)); last = n; }}; }
    // Read.
    let (src, len) = match util::map_file(input, 256, mac::TEXT) { Ok(v) => v, Err(e) => { eprintln!("error: {input}: {e}"); return 1; } };
    let threads = if threads == 0 { if len < 32 << 10 { 1 } else { 8.min(1 + len / (32 << 10)) } } else { threads };
    par::start(threads); // they can start while the tables are set up
    mark!("read");
    // Lex. Chunks split after a `}` in column 0; a chunk that does not lex cleanly on its own
    // means the guess was wrong, and the file is lexed serially instead.
    // Typically 0.53 bytes of tokens per byte of source. Several threads leave gaps, and would wait for each other on one huge page.
    // Behind them is room for the macros of `core` and for expansions.
    let ptok = len + 1024;
    let x0 = ptok + mac::PTOKS;
    if x0 >= lex::XMAX / 2 { eprintln!("error: {input}: file too large"); return 1; }
    let more = (2 * lex::XMAX - ptok) * 4;
    let toks = if threads > 1 && len < 4 << 20 { reserve(ptok * 4 + more) } else { reserve_more(ptok * 4, len / 2, more) } as *mut u32;
    let mut chunks = vec![];
    if threads > 1 {
        let want = (len / (threads * 4)).max(64 << 10);
        let mut s = 0;
        while s < len {
            let mut e = (s + want).min(len);
            while e < len && !(src[e - 1] == b'\n' && src[e - 2] == b'}' && src[e - 3] == b'\n') { e += 1; }
            chunks.push((s, e, 0)); s = e;
        }
    } else { chunks.push((0, len, 0)); }
    let mut scale = 1;
    let mut syms = lex::Syms::new(len, scale, chunks.len() == 1);
    let mut lexerr = None;
    let mut nprel = 0;
    loop {
        let res: Vec<Mutex<Option<(usize, lex::Loose)>>> = chunks.iter().map(|_| Mutex::new(None)).collect();
        let next = AtomicUsize::new(0);
        let tp = toks as usize;
        if chunks.len() == 1 { match lex::lex(&src, 0, len, toks, &syms, None, None) { Ok(n) => chunks[0].2 = n, Err(e) => { if !syms.full.load(Relaxed) { lexerr = Some(e); } } } } else {
            par(threads.min(chunks.len()), |_| loop { let i = next.fetch_add(1, Relaxed); if i >= chunks.len() { break; } let (s, e, _) = chunks[i]; let mut l = lex::Loose::default(); if let Ok(n) = lex::lex(&src, s, e, unsafe { (tp as *mut u32).add(s + i) }, &syms, None, Some(&mut l)) { *res[i].lock().unwrap() = Some((n, l)); } });
        }
        if syms.macs.load(Relaxed) && lexerr.is_none() && !syms.full.load(Relaxed) { nprel = mac::lex_prelude(src.as_ptr(), mac::text0(src.len()), unsafe { toks.add(ptok) }, &syms); }
        if syms.full.load(Relaxed) { scale *= 8; syms = lex::Syms::new(len, scale, chunks.len() == 1); lexerr = None; continue; }
        if chunks.len() == 1 || stitch(toks, &mut chunks, res.into_iter().map(|r| r.into_inner().unwrap()).collect()) { break; }
        chunks = vec![(0, len, 0)];
    }
    if let Some(lex::LexErr(p, m)) = lexerr { let line = 1 + src[..p.min(len)].iter().filter(|c| **c == b'\n').count(); eprintln!("error: {m}\n --> {input}:{line}"); return 1; }
    mark!("lex");
    let nt: usize = chunks.iter().map(|c| c.2).sum();
    let macs = syms.macs.load(Relaxed);
    let cap = nt + if macs { 1 << 22 } else { 1024 }; // macros make more than there is in the source
    let nsym = syms.count();
    let mac = Box::new(mac::Shared::new(x0, mac::text0(src.len()) + mac::PRELUDE.len() + 128, chunks.len()));
    let side = if macs { unsafe { toks.add(lex::XMAX) } } else { std::ptr::null_mut() };
    let g = G {
        src, toks, syms, path: input.to_string(), chunks,
        tys: VArr::new(LOCAL as usize), lay: VArr::new(LOCAL as usize), tylist: VArr::new(cap * 2 + (1 << 20)), tymap: Default::default(), gp: VArr::new(LOCAL as usize), appoff: VArr::new(LOCAL as usize), offs: VArr::new(1 << 26), insts: VArr::new(1 << 26), instmap: Default::default(), gbodies: VArr::new(cap), arena: VArr::large(1 << 31), clos: VArr::new(cap), fnobjs: Default::default(),
        modules: VArr::new(cap), globs: VArr::new(cap), fields: VArr::new(cap), adts: VArr::new(cap), variants: VArr::new(cap), fns: VArr::new(cap), consts: VArr::new(cap), aliases: VArr::new(cap),
        imports: Phase::new(vec![]), impls: Phase::new(vec![]), names: Phase::new(Names::new(if macs { nt / 24 } else { nt / 64 })), patsym: VArr::new(nsym + 1), cands: VArr::new(cap), traits: VArr::new(cap), bounds: VArr::new(cap * 4), timpls: VArr::new(cap), iitems: VArr::new(cap * 4), tsym: VArr::new(nsym + 1), titems: VArr::new(cap), atys: VArr::new(cap), ready: Phase::new(0), adtb: Phase::new(false), kinsts: VArr::new(1 << 24), kmap: Default::default(), klock: Default::default(), kbodies: VArr::new(cap), sels: VArr::new(1 << 26), selmap: Default::default(), dr: Phase::new(false), hc: Phase::new(false), nds: VArr::new(LOCAL as usize), dtarget: VArr::new(LOCAL as usize), objs: VArr::new(1 << 24), objlock: Default::default(), strs: Default::default(), nimports: AtomicU32::new(0), main: Phase::new(u32::MAX), nstr0: Phase::new(0), nstr1: Phase::new(0),
        nsym, x0: x0 as u32, side, mac,
    };
    let g: &'static G = Box::leak(Box::new(g));
    let r = guard(|| {
        for _ in 0..t::NPRIM { g.tys.push(Tk::Prim); g.gp.push(0); }
        for (sz, kd) in [(0, 0), (0, 0), (1, 8), (4, 10), (1, 12), (2, 13), (4, 14), (8, 15), (8, 15), (1, 8), (2, 9), (4, 10), (8, 11), (8, 11), (u32::MAX, 0)] { g.lay.push(Layout { size: sz, align: if sz == u32::MAX { 2 } else { sz.max(1) as u8 }, kind: kd }.pack()); }
        for i in 0..t::NPARAM { g.tys.push(Tk::Param(i)); g.gp.push(1); g.lay.push(Layout { size: u32::MAX, align: 0, kind: 0 }.pack()); }
        g.modules.push(Module { name: 0, parent: 0, globs: 0 });
        g.objs.push(Box::into_raw(Box::new(Obj { bytes: vec![], relocs: vec![], align: 1, cst: false })));
        // `trait Clone { fn clone(&self) -> Self; } trait Copy: Clone {}`
        let own = Trait { name: lex::s::COPY, module: 0, gt: 0, tok: 0, np: 1, f0: 0, nf: 0, c0: 0, nc: 0, t0: 0, nt: 0, b0: g.bounds.push(Bound { tr: CLONE, args: t::PARAM0 }), ns: 1, nb: 1, state: 2, sized: true };
        g.traits.push(own); g.traits.push(Trait { name: lex::s::CLONE, nf: 1, ns: 0, nb: 0, ..own });
        // `trait FnOnce<A> { type Output; } trait FnMut<A>: FnOnce<A> {} trait Fn<A>: FnMut<A> {}`
        let fa = g.intern_tuple(&[t::PARAM0, t::PARAM0 + 1]);
        g.traits.push(Trait { name: lex::s::FNONCE, np: 2, nt: 1, ns: 0, nb: 0, ..own });
        for (name, up) in [(lex::s::FNMUT, FNONCE), (lex::s::TFN, FNMUT)] { g.traits.push(Trait { name, np: 2, b0: g.bounds.push(Bound { tr: up, args: fa }), ..own }); }
        // `trait Drop { fn drop(&mut self); }`
        g.traits.push(Trait { name: lex::s::TDROP, f0: FDROP, nf: 1, ns: 0, nb: 0, ..own });
        let x = mkdef(d::ATYPE, g.atys.push(AType { name: lex::s::OUTPUT, tr: FNONCE, tok: 0, b0: 0, nb: 0 }));
        g.names.get_mut().slot(TROWN | FNONCE, lex::s::OUTPUT).ty = x;
        let x = mkdef(d::FN, g.fns.push(Func { name: lex::s::FCLONE, module: 0, self_ty: t::PARAM0, sig: 0, body: 0, params: g.tylist.push(t::PARAM0 | REF << 24), nparams: 1, ret: t::PARAM0, import: 0, igt: 0, gt: 0, tr: CLONE + 1, b0: 0, nb: 0, nig: 1, np: 1, has_self: true, sized: true }));
        g.names.get_mut().slot(TROWN | CLONE, lex::s::FCLONE).val = x;
        for _ in FCALL..FDROP { g.fns.push(Func { name: 0, tr: FN + 1, nparams: 0, np: 1, ..g.fns[FCLONE as usize] }); }
        g.fns.push(Func { name: lex::s::FDROP, tr: DROP + 1, params: g.tylist.push(t::PARAM0 | MUTREF << 24), ret: t::UNIT, ..g.fns[FCLONE as usize] });
        g.names.get_mut().slot(TROWN | DROP, lex::s::FDROP).val = mkdef(d::FN, FDROP);
        g.tsym.set(lex::s::FCLONE as usize, g.titems.push(TItem { def: x, tr: CLONE, next: 0 }) + 1);
        subt("-");
        let mut c = Collect::new(g, 0, 0);
        if macs { c.prelude(ptok as u32, nprel as u32); }
        while g.tok(c.p) == lex::k::HASH && g.tok(c.p + 1) == lex::k::BANG { c.attrs(); }
        let &(s, _, n) = g.chunks.last().unwrap();
        c.items((s + g.chunks.len() - 1 + n) as u32);
        subt("items");
        resolve_imports(g, &mut c);
        if *g.main == u32::MAX { fail(0, "`main` function not found in crate"); }
        subt("imports");
    });
    if let Err(e) = r { report(g, &e); return 1; }
    mark!("collect");
    let r = guard(|| signatures(g, threads));
    if let Err(e) = r { report(g, &e); return 1; }
    mark!("sigs");
    // Bodies: parse, check, lower and generate code, one function at a time, batches in parallel.
    let nf = g.fns.len();
    let mut batches: Vec<macho::Batch> = vec![];
    {
        let (mut f0, mut cost) = (0, 0);
        for f in 0..nf {
            let b = g.fns[f].body;
            if b != 0 { cost += 40 + (g.tok(b) >> 6); }
            if cost > 6000 || f + 1 == nf { batches.push(macho::Batch { f0: f0 as u32, f1: f as u32 + 1, ..Default::default() }); f0 = f + 1; cost = 0; }
        }
    }
    let fnpos: VArr<(u32, u32)> = VArr::new(nf + 1);
    fnpos.set_len(nf);
    let done: VArr<macho::Batch> = VArr::new(batches.len() + 1);
    done.set_len(batches.len());
    let next = AtomicUsize::new(0);
    let errs: Mutex<Vec<CompileError>> = Mutex::new(vec![]);
    let cgs: Mutex<Vec<(usize, cg::Cg)>> = Mutex::new(vec![]);
    par(threads.min(batches.len()), |w| {
        let mut fx = fx::Fx::new(g);
        let mut c = cg::Cg::new(cap * 16 + (1 << 20), len / 5 / threads);
        loop {
            let i = next.fetch_add(1, Relaxed);
            if i >= batches.len() { break; }
            let mut b = batches[i];
            (b.worker, b.start, b.r0) = (w as u32, c.code.n as u32, c.relocs.len() as u32);
            for f in b.f0..b.f1 {
                if g.fns[f as usize].body == 0 { continue; }
                if g.fns[f as usize].np != 0 {
                    // Generic: check once, keep the IR; instances are generated later.
                    match guard(|| fx.func(f as usize)) { Ok(()) => g.gbodies.set(f as usize, fx.b.keep(g)), Err(mut e) => { if e.tok == 0 { e.tok = g.fns[f as usize].sig; } e.tok = g.srcpos(e.tok); errs.lock().unwrap().push(e); fx = fx.anew(); } }
                    continue;
                }
                let r = guard(|| { fx.func(f as usize); fx.p = 0; c.depth = 0; c.func(g, &fx.b.ir(), f == *g.main) });
                match r { Ok((s, _)) => fnpos.set(f as usize, (i as u32, s)), Err(mut e) => { if e.tok == 0 { e.tok = g.fns[f as usize].sig; } e.tok = g.srcpos(e.tok); errs.lock().unwrap().push(e); fx = fx.anew(); } }
            }
            (b.end, b.r1) = (c.code.n as u32, c.relocs.len() as u32);
            done.set(i, b);
        }
        cgs.lock().unwrap().push((w, c));
    });
    subt("batches");
    let ibatch: VArr<macho::Batch> = VArr::new(if g.insts.len() == 0 { 1 } else { 1 << 26 });
    if errs.lock().unwrap().is_empty() && g.insts.len() != 0 { instances(g, &cgs, &ibatch, threads, &errs); }
    subt("instances");
    let mut errs = errs.into_inner().unwrap();
    if !errs.is_empty() { errs.sort_by(|a, b| (a.tok, &a.msg).cmp(&(b.tok, &b.msg))); for e in errs.iter().take(20) { report(g, e); } return 1; }
    let mut cgs = cgs.into_inner().unwrap();
    cgs.sort_by_key(|c| c.0);
    let cgs: Vec<cg::Cg> = cgs.into_iter().map(|c| c.1).collect();
    mark!("bodies");
    let (p, n) = match guard(|| macho::link(g, &cgs, done.slice(0, batches.len()), &fnpos, ibatch.raw(), threads)) { Ok(x) => x, Err(e) => { report(g, &e); return 1; } };
    mark!("link");
    if MAP.load(Relaxed) {
        let mut at = 0x1_0000_0400u64;
        for b in done.slice(0, batches.len()) { for f in b.f0..b.f1 { if g.fns[f as usize].body != 0 { println!("{:x} {}", at + (fnpos[f as usize].1 - b.start) as u64 * 4, g.name(g.fns[f as usize].name)); } } at += (b.end - b.start) as u64 * 4; }
    }
    let img = unsafe { std::slice::from_raw_parts(p, n) };
    let r = { use std::{io::Write, os::unix::fs::OpenOptionsExt}; let _ = std::fs::remove_file(out); std::fs::OpenOptions::new().write(true).create_new(true).mode(0o755).open(out).and_then(|mut f| f.write_all(img)) };
    if let Err(e) = r { eprintln!("error: {out}: {e}"); return 1; }
    mark!("write");
    if time {
        let _ = last;
        let total = t0.elapsed().as_secs_f64() * 1e3;
        let lines = g.src.iter().filter(|c| **c == b'\n').count();
        let st = cgs.iter().fold((0, 0, 0, 0, 0), |a, c| (a.0 + c.stats.insts, a.1 + c.stats.words, a.2 + c.stats.spills, a.3 + c.stats.locals, a.4 + c.stats.reglocals));
        eprintln!("{} | total {total:.2} ms | {:.2} Mlines/s, {lines} lines, {nt} tokens, {nf} fns, {} types | ir {} code {} B out {n} B | {threads} threads | spills {} reg {}/{}", marks.iter().map(|m| format!("{} {:.2}", m.0, m.1)).collect::<Vec<_>>().join("  "), lines as f64 / total / 1e3, g.tys.len(), st.0, st.1 * 4, st.2, st.4, st.3);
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
    let n = g.fns.len();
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
fn subt(n: &str) {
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
/// Resolves the header of a trait impl, matches its items with the trait's and enters it in the index.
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
    if !g.settled(args, np, &l) { fail(im.gt, "an impl's type parameter must appear in its trait or type"); }
    let t = g.traits[tr as usize];
    let id = g.timpls.len() as u32;
    let mut items = vec![0; (t.nf + t.nc + t.nt) as usize];
    let b0 = g.bounds.extend(&l);
    for &(n, x) in &im.items {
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
    if tr == DROP { drop_impl(g, ty, id, np, im); }
    if tr <= CLONE {
        let (Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..), 0) = (g.tys[(ty & BASE) as usize], mods(ty)) else { fail(im.ty_tok, format!("the trait `{}` may only be implemented for structs and enums", g.name(t.name))) };
        let a = g.adts.at(a as usize);
        if a.derive >> tr & 1 != 0 { fail(im.ty_tok, format!("conflicting implementations of trait `{}` for type `{}`: it is derived too", g.name(t.name), g.tyname(ty))); }
        a.derive |= 1 << (HAND + tr);
        *g.hc.get_mut() = true;
    }
    let e = g.names.get_mut().slot(TROWN | tr, HEAD | g.head(g.trargs(tr, &args)[0]));
    // Associated types keep their token until `impl_types`.
    for x in &mut items[(t.nf + t.nc) as usize..] { *x = 0; }
    g.timpls.push(TImpl { tr, args, np, b0, nb: l.len() as u32, items: g.iitems.extend(&items), next: e.val, tok: im.ty_tok });
    e.val = id + 1;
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
    if !im.items.iter().any(|x| dk(x.1) == d::ATYPE) { return; }
    let ti = g.timpls[id];
    fx.reset(); (fx.module, fx.self_ty) = (im.module, g.trargs(ti.tr, &ti.args)[0]);
    if im.gt != 0 { fx.generics(im.gt, 0, false); }
    fx.enter_impl(im, ti.tr, ti.args);
    for &(n, x) in &im.items {
        if dk(x) != d::ATYPE { continue; }
        fx.p = di(x) as u32;
        let ty = fx.ty();
        if ty == t::STR { fail(fx.p - 1, "the size of `str` is not known, as an associated type must be"); }
        if g.tok(fx.p) != lex::k::SEMI { fail(fx.p, "expected `;`"); }
        g.iitems.set((ti.items + g.iitem(g.names.get(TROWN | ti.tr, n).ty, ti.tr)) as usize, ty + 1);
    }
}
/// Rejects items of traits that need `Self` to be `Sized` where it may not be; for bodies see `Fx::check_unsized`.
fn self_by_value(g: &G) {
    for i in NBT as usize..g.traits.len() {
        let t = g.traits[i];
        if g.self_sized(i as u32) { continue; }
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

/// Resolves impl headers, field types, discriminants, signatures and constants.
fn signatures(g: &'static G, threads: usize) {
    let mut fx = fx::Fx::new(g);
    let tr = g.traits.len() as u32 > NBT;
    if tr { traits(g); }
    for im in g.impls.get_mut().iter() {
        if im.for_tok != 0 { trait_impl(g, &mut fx, im); continue; }
        fx.reset(); (fx.p, fx.module, fx.self_ty) = (im.ty_tok, im.module, NONE);
        let np = if im.gt != 0 { fx.enter_impl(im, NONE, 0); fx.generics(im.gt, 0, false).1 } else { 0 };
        let ty = fx.ty();
        if g.tok(fx.p) & 63 != lex::k::LC && g.tok(fx.p) != lex::kw(lex::s::WHERE) { fail(fx.p, "expected `{`"); }
        let (mut b0, mut nb) = (0, 0);
        if im.gt != 0 { let mut l = vec![]; fx.self_ty = ty; fx.where_bounds(&mut l); fx.param_bounds(im.gt, &mut l); if !l.is_empty() { (b0, nb) = (g.bounds.extend(&l), l.len() as u16); } }
        if mods(ty) != 0 || !matches!(g.tys[ty as usize], Tk::Struct(_) | Tk::Enum(_) | Tk::App(..)) { fail(im.ty_tok, "impl target must be a struct or enum"); }
        let owner = if let Tk::App(a, ..) = g.tys[ty as usize] { g.adts[a as usize].ty } else { ty };
        for &(n, x) in &im.items {
            if dk(x) == d::FN { let f = g.fns.at(di(x)); f.self_ty = ty; f.igt = im.gt; (f.b0, f.nb) = (b0, nb); } else if dk(x) == d::CONST { let c = g.consts.at(di(x)); (c.self_ty, c.igt, c.np, c.b0, c.nb) = (ty, im.gt, np, b0, nb as u32); g.patsym.set(n as usize, 1); } else { fail(di(x) as u32, "associated types are only allowed in impls of traits"); }
            let e = g.names.get_mut().slot(TYOWN | owner, n);
            if e.val == 0 { e.val = if dk(x) == d::FN && g.tsym.raw_get(n) != 0 { mkdef(d::CANDS, g.cands.push(Cand { def: x, next: 0 })) } else { x }; continue; }
            // Another impl has the name too: fine if it is for different arguments.
            let old = if dk(e.val) == d::CANDS { di(e.val) as u32 } else { let c = g.cands.push(Cand { def: e.val, next: 0 }); e.val = mkdef(d::CANDS, c); c };
            let mut c = old;
            loop {
                let Cand { def, next } = g.cands[c as usize];
                let st = match dk(def) { d::FN => g.fns[di(def)].self_ty, d::CONST => g.consts[di(def)].self_ty, _ => ty };
                if fx.overlap(st, ty) { fail(im.ty_tok, format!("duplicate definitions with name `{}`", g.name(n))); }
                if next == 0 { break; }
                c = next - 1;
            }
            g.cands.at(c as usize).next = g.cands.push(Cand { def: x, next: 0 }) + 1;
        }
    }
    if *g.dr { let n = lex::s::FDROP; g.tsym.set(n as usize, g.titems.push(TItem { def: mkdef(d::FN, FDROP), tr: DROP, next: g.tsym.raw_get(n) }) + 1); }
    let tr = tr || *g.dr || *g.hc;
    *g.ready.get_mut() = 1;
    if tr { for (id, im) in g.impls.get_mut().iter().filter(|im| im.for_tok != 0).enumerate() { impl_types(g, &mut fx, im, id); } }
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
            let mut c = Collect::new(g, p, m); c.attrs();
            p = c.p;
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
                let mut c = Collect::new(g, p, a.module); c.attrs(); p = c.p + 1;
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
            let mut c = Collect::new(g, p, a.module); c.attrs(); p = c.p + 1;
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
    if tr { self_by_value(g); overlaps(g, &mut fx); }
    for i in 0..g.timpls.len() { fx.check_impl(&g.timpls[i]); }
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
