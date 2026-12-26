//! Direct writer of wasm modules, and the runtime that goes with them.
//!  Function numbers: imports, a few of our own (`OWN`), ordinary fns in source order, instances. Memory: stack, data,
//! zeros, heap.
use crate::{cg::*, glob::*, link::*, util::*, wasm::*};
use std::{
    collections::HashMap,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

/// How large the stack is, unless `-z stack-size=` says it. The data comes behind it, on a page.
const STACK: usize = 1 << 20;
const RT: &str = include_str!("wasmrt.rs");
/// The crate of the library with what wasm lacks: `CRATE`. Its fns are C's, but for those that only it calls.
pub fn library(t: &crate::target::Target) -> String {
    let l: Vec<&str> = RT.split("//---").collect();
    let parts = if t.name == "wasm32-wasip1" {
        vec![l[0], l[1], l[2], include_str!("wasi/libc.rs")]
    } else {
        vec![l[0], l[2]]
    };
    let mut o = String::from("#![no_std]\n#![allow(warnings)]\n");
    for line in parts.join("//---").lines() {
        let name = line.strip_prefix("    fn ").and_then(|r| r.split('(').next());
        let out = name.is_some_and(|n| {
            !n.starts_with("__")
                || n.starts_with("__wasilibc_")
                || HELP.contains(&n)
                || ["__end", "__errno_location"].contains(&n)
        });
        if out {
            o.push_str("    #[no_mangle] pub extern \"C\" ");
            o.push_str(line.trim_start());
        } else {
            o.push_str(line);
        }
        o.push('\n');
    }
    o
}
pub const CRATE: &str = "derust_wasm";
/// The fns of `CRATE`, or nothing.
fn of_library(g: &G) -> std::ops::Range<usize> {
    let Some(i) = g.crates.iter().position(|c| c.name == CRATE && c.metadata == "std") else {
        return 0..0;
    };
    let first = |m: u32| {
        let (mut a, mut b) = (NBF as usize, g.base.fns as usize);
        while a < b {
            let c = (a + b) / 2;
            if g.fns[c].module < m {
                a = c + 1;
            } else {
                b = c;
            }
        }
        a
    };
    first(g.crates[i].root)..g.crates.get(i + 1).map_or(g.base.fns as usize, |c| first(c.root))
}
/// A panic is nothing but a trap.
fn quiet(g: &G) -> bool {
    !g.loud && g.aborts
}
/// What `link` calls of that crate: always, if `help` is `None`, or because code refers to that one of `HELP`.
pub fn roots(g: &G, help: Option<usize>) -> Vec<u32> {
    if g.target.arch != crate::target::Arch::Wasm32 {
        return vec![];
    }
    let l: &[&str] = match help {
        None if g.target.name == "wasm32-wasip1" => &["__end", "exit"],
        None => &[],
        Some(0 | 5 | 7) if quiet(g) => &[],
        // See the bodies of `OWN`.
        Some(0 | 7) => {
            if g.loud {
                &["__report"]
            } else {
                &["__panic"]
            }
        }
        Some(i) if i >= HELP.len() => &[],
        Some(i) => &HELP[i..=i],
    };
    if l.is_empty() {
        return vec![];
    }
    of_library(g)
        .filter(|&f| g.fns[f].body != 0 && l.contains(&g.link_name(&g.fns[f])))
        .map(|f| f as u32)
        .collect()
}
const OWN: [&str; 9] = [
    "__trap",
    "_start",
    "__memory_grow",
    "__memory_size",
    "__heap_base",
    "__memory_copy",
    "__memory_fill",
    "__over",
    "__stop",
];

const OWNSIG: [Sig; OWN.len()] = [0, 0, 1 | 1 << 3, 1, 1, 3 << 3, 3 << 3, 0, 0];

fn leb(o: &mut Vec<u8>, mut v: usize) {
    while v > 127 {
        o.push(v as u8 | 128);
        v >>= 7;
    }
    o.push(v as u8);
}
/// A constant expression or operand: `i32.const v`.
fn cons(o: &mut Vec<u8>, v: usize) {
    o.push(0x41);
    let mut v = v as i64;
    while !(-64..64).contains(&v) {
        o.push(v as u8 | 128);
        v >>= 7;
    }
    o.push(v as u8 & 127);
}
fn section(o: &mut Vec<u8>, id: u8, n: usize, body: &[u8]) {
    let mut c = vec![];
    leb(&mut c, n);
    o.push(id);
    leb(o, c.len() + body.len());
    o.extend(&c);
    o.extend(body);
}
fn str(o: &mut Vec<u8>, s: &str) {
    leb(o, s.len());
    o.extend(s.as_bytes());
}
pub fn link(
    g: &G,
    cgs: &[Wasm],
    batches: &[Batch],
    fnpos: &VArr<FnPlace>,
    mut o: Order,
    threads: usize,
) -> (*mut u8, usize) {
    let stack = crate::linkargs::args()
        .stack
        .map_or(STACK, |n| (n as usize).next_multiple_of(4096));
    let (start, lit) = (g.base.objs as usize, *g.nstr1 as usize);
    let code_objects = std::mem::take(&mut o.code_objects);
    if let Some(f) = native_libs(g, &|_| None).1.first() {
        fail(0, format!("unsupported: linking the static library `{f}` for wasm"));
    }
    let ext = externs(g, &o, true);
    let mut near = ext.clone();
    drop_dead_imports(g, cgs, &o, fnpos, &code_objects, &mut near);
    let ext: Vec<usize> = ext.into_iter().map(|f| f as usize).collect();
    // Which code is whose, for the names.
    let mut named = vec![];
    if g.opt.has(crate::opt::INLINE) {
        named = merge(g, cgs, fnpos, batches.len(), &mut o);
    }
    // What a linker of wasm says about memory; no other static can come from outside.
    const ENDS: [&str; 3] = ["__data_end", "__heap_base", "__heap_end"];
    let mut names = vec![];
    let ends = extern_statics(g, cgs, &o, &mut names);
    if let Some(x) = ends.iter().find(|x| !ENDS.contains(&names[x.1])) {
        let c = g.cells.lock().unwrap().iter().find(|c| c.0 as usize == x.0).unwrap().1;
        fail(
            g.consts[c as usize].tok - 1,
            format!("undefined symbol `{}`: a wasm module cannot import a static", names[x.1]),
        );
    }
    let Order { batches: all, literals, batch_of, fns_of_image, .. } = o;
    let wasi = g.target.name == "wasm32-wasip1";
    // Imported fns: those of the runtime, our own, or from outside.
    let rt: Vec<usize> = of_library(g).collect();
    let find = |n: &str| rt.iter().copied().find(|&f| g.fns[f].body != 0 && g.link_name(&g.fns[f]) == n);
    let mut fidx = vec![0u32; g.fns.len()];
    let outside: Vec<usize> = ext
        .iter()
        .copied()
        .filter(|&f| {
            let n = g.link_name(&g.fns[f]);
            find(n).is_none() && !OWN.contains(&n)
        })
        .collect();
    let mut imports: Vec<(&str, usize)> = vec![];
    // Those that only code calls that never runs: a module does not start if an import does not exist, but a call needs
    // a fn of the right type.
    let mut gone: Vec<usize> = vec![];
    // Unlike elsewhere, a call only works with the types that the fn has.
    let mut seen: HashMap<&str, Sig> = HashMap::new();
    let clash: Vec<usize> = ext
        .iter()
        .copied()
        .filter(|&f| {
            g.fns[f].cabi && {
                let n = g.link_name(&g.fns[f]);
                let s = imported(g, f as u32);
                s != *seen.entry(n).or_insert_with(|| {
                    find(n)
                        .map(|f| imported(g, f as u32))
                        .or_else(|| OWN.iter().position(|x| *x == n).map(|i| OWNSIG[i]))
                        .unwrap_or(s)
                })
            }
        })
        .collect();
    if !outside.is_empty() || !clash.is_empty() {
        let mut used = vec![false; g.fns.len()];
        for b in &all {
            for r in b.relocs(cgs) {
                if let RelocTarget::Code(x) | RelocTarget::Address(x) = r.refers_to() {
                    if instance_in(x).is_none() {
                        used[x as usize] = true;
                    }
                }
            }
        }
        for &(_, code) in &code_objects {
            if instance_in(code).is_none() {
                used[code as usize] = true;
            }
        }
        for &f in &clash {
            if used[f] {
                fail(
                    g.fns[f].sig,
                    format!(
                        "`{}` has another signature elsewhere, or in the library: not possible on wasm",
                        g.link_name(&g.fns[f])
                    ),
                );
            }
        }
        for &f in &outside {
            if used[f] {
                if near.len() < ext.len() && !near.contains(&(f as u32)) && !g.in_lib(g.fns[f].module) {
                    gone.push(f);
                    continue;
                }
                let n = g.link_name(&g.fns[f]);
                let i = imports.iter().position(|x| x.0 == n).unwrap_or_else(|| {
                    imports.push((n, f));
                    imports.len() - 1
                });
                fidx[f] = i as u32;
            }
        }
    }
    let base = imports.len() as u32;
    // Fns in the order of the code.
    let mut sigs: Vec<Sig> = vec![];
    let mut first = Vec::with_capacity(all.len());
    for (i, b) in all.iter().enumerate() {
        first.push(base + (OWN.len() + sigs.len()) as u32);
        let c = &cgs[b.worker as usize];
        let (x, y) = (c.fns.partition_point(|f| f.0 < b.start), c.fns.partition_point(|f| f.0 < b.end));
        if i < batches.len() {
            let mut n = first[i];
            for f in b.first_fn..b.end_fn {
                let q = &g.fns[f as usize];
                if q.body != 0 && q.np == 0 && fnpos[f as usize].batch().is_some() {
                    fidx[f as usize] = n;
                    n += 1;
                }
            }
        }
        sigs.extend(c.fns[x..y].iter().map(|f| f.1));
    }
    for (i, &f) in gone.iter().enumerate() {
        fidx[f] = base + (OWN.len() + sigs.len() + i) as u32;
    }
    sigs.extend(gone.iter().map(|&f| imported(g, f as u32)));
    for &f in g.lates.lock().unwrap().iter().chain(&fns_of_image) {
        if let Where::Instance(i) = fnpos[f as usize].get() {
            fidx[f as usize] = first[batch_of[i as usize] as usize];
        }
    }
    for &f in &ext {
        let n = g.link_name(&g.fns[f]);
        if let Some(x) = find(n) {
            fidx[f] = fidx[x];
        } else if let Some(i) = OWN.iter().position(|x| *x == n) {
            fidx[f] = base + i as u32;
        }
    }
    if *g.direct == u32::MAX {
        for f in NBF as usize..g.fns.len() {
            let x = &g.fns[f];
            if x.body == 0 && x.intr == 0 && x.import & crate::attr::OWN != 0 {
                let y = x.import & !crate::attr::OWN;
                fidx[f] = fidx[y as usize];
            }
        }
    }
    let help = HELP.map(|h| {
        OWN.iter()
            .position(|o| *o == if h == "__panic" && quiet(g) { "__trap" } else { h })
            .map_or_else(|| find(h).map_or(0, |f| fidx[f]), |i| base + i as u32)
    });
    let func = |t: u32| match instance_in(t) {
        Some(i) => first[batch_of[i as usize] as usize],
        None => fidx[t as usize],
    };
    // Fns whose address is taken, in the order of the code; 0 is not a fn.
    let mut table: Vec<u32> = vec![];
    let mut slot: HashMap<u32, u32> = HashMap::new();
    let mut types: Vec<Sig> = vec![];
    let mut tyof: HashMap<Sig, u32> = HashMap::new();
    let mut ty = |s: Sig| {
        *tyof.entry(s).or_insert_with(|| {
            types.push(s);
            types.len() as u32 - 1
        })
    };
    let mut enter = |t: u32| {
        let f = func(t);
        *slot.entry(f).or_insert_with(|| {
            table.push(f);
            table.len() as u32
        })
    };
    let imp_ty: Vec<u32> = imports.iter().map(|i| ty(imported(g, i.1 as u32))).collect();
    let mut sec_fn = vec![];
    for s in OWNSIG.iter().chain(&sigs) {
        leb(&mut sec_fn, ty(*s) as usize);
    }
    let mut oaddr = vec![0u32; g.objs.len()];
    // Threads made these objects, those for vtables in any order.
    let mut l: Vec<_> = code_objects
        .iter()
        .filter(|x| match instance_in(x.1) {
            Some(i) => batch_of[i as usize] != u32::MAX,
            None => fnpos[x.1 as usize] != FnPlace::UNMADE,
        })
        .collect();
    l.sort_by_key(|x| func(x.1));
    for x in l {
        oaddr[x.0 as usize] = enter(x.1);
    }
    let mut ity: Vec<Vec<u32>> = cgs.iter().map(|c| vec![NONE; c.isigs.len()]).collect();
    for b in &all {
        let c = &cgs[b.worker as usize];
        for r in b.relocs(cgs) {
            if let RelocTarget::Address(x) = r.refers_to() {
                enter(x);
            } else if r.target >> 29 == RSIG >> 29 {
                let i = (r.target & ((1 << 29) - 1)) as usize;
                let e = &mut ity[b.worker as usize][i];
                if *e == NONE {
                    *e = ty(c.isigs[i]);
                }
            }
        }
    }
    // Data.
    let ob = |i: usize| g.ob(i);
    let mut at = stack;
    let mut zeros = vec![];
    // The slots that are filled in at the end: their objects have no bytes.
    for x in &ends {
        oaddr[x.0] = at as u32;
        at += 4;
    }
    let same = equal_constants(g, (start..lit).chain(literals.iter().copied()));
    for x in &same {
        oaddr[x.0] = 1;
    }
    for i in (start..lit).chain(literals.iter().copied()) {
        if oaddr[i] != 0 {
            continue;
        }
        if ob(i).nowhere() {
            oaddr[i] = ob(i).align;
            continue;
        }
        let o = ob(i);
        if (i < lit || o.var) && is_large_zero(o) {
            zeros.push(i);
            continue;
        }
        at = align_up(at, o.align.max(1) as usize);
        oaddr[i] = at as u32;
        at += o.bytes.len();
    }
    let dend = at;
    for &i in &zeros {
        at = align_up(at, ob(i).align.max(16) as usize);
        oaddr[i] = at as u32;
        at += ob(i).bytes.len();
    }
    for &(i, j) in &same {
        oaddr[i] = oaddr[j];
    }
    let heap = align_up(at, 16);
    if heap > 0x7fff_0000 {
        fail(0, "program too large");
    }
    // Everything in front of the code.
    let mut o = b"\0asm\x01\0\0\0".to_vec();
    let mut s = vec![];
    for t in &types {
        s.push(0x60);
        let (r, p) = parts(*t);
        leb(&mut s, p.len());
        s.extend(p.iter().map(|t| 0x7f - t));
        s.extend(match r {
            0 => &[0u8][..],
            1 => &[1, 0x7f],
            2 => &[1, 0x7e],
            3 => &[1, 0x7d],
            4 => &[1, 0x7c],
            _ => &[2, 0x7f, 0x7f],
        });
    }
    section(&mut o, 1, types.len(), &s);
    s.clear();
    for (i, t) in imports.iter().zip(&imp_ty) {
        let (m, n) = i.0.split_once('\0').unwrap_or((
            if rt.contains(&i.1) {
                "wasi_snapshot_preview1"
            } else {
                "env"
            },
            i.0,
        ));
        str(&mut s, m);
        str(&mut s, n);
        s.push(0);
        leb(&mut s, *t as usize);
    }
    if !imports.is_empty() {
        section(&mut o, 2, imports.len(), &s);
    }
    section(&mut o, 3, OWN.len() + sigs.len(), &sec_fn);
    if !table.is_empty() {
        s.clear();
        s.extend([0x70, 1]);
        for _ in 0..2 {
            leb(&mut s, table.len() + 1);
        }
        section(&mut o, 4, 1, &s);
    }
    s.clear();
    s.push(0);
    leb(&mut s, heap.div_ceil(65536));
    section(&mut o, 5, 1, &s);
    // The routines are made once, for programs that tell where a panic comes from; those without messages have them
    // too.
    let told = g.loud || (0..g.insts.len()).any(|i| batch_of[i] != u32::MAX && (FRT..NBF).contains(&g.insts[i].f));
    s.clear();
    s.extend([0x7f, 1]);
    cons(&mut s, stack);
    s.push(0xb);
    if told {
        for _ in 0..3 {
            s.extend([0x7f, 1, 0x41, 0, 0xb]);
        }
    }
    let mut globals = if told { 4 } else { 1 };
    // `--export`: fns with a name of their own are exports anyway; what is left are the names that a linker makes.
    let mut known = vec![("memory", 2, 0)];
    for (n, must) in &crate::linkargs::args().exports {
        if known.iter().any(|x| x.0 == n) {
            continue;
        }
        let value = match &n[..] {
            "__stack_pointer" => {
                known.push((n, 3, 0));
                continue;
            }
            "__data_end" => dend,
            "__heap_base" => heap,
            "__heap_end" => heap.next_multiple_of(65536),
            _ if !must || g.exported().iter().any(|&f| g.export_name(f) == n) => continue,
            _ => fail(0, format!("symbol exported via --export not found: {n}")),
        };
        s.extend([0x7f, 0]);
        cons(&mut s, value);
        s.push(0xb);
        known.push((n, 3, globals));
        globals += 1;
    }
    section(&mut o, 6, globals, &s);
    s.clear();
    for (n, kind, i) in &known {
        str(&mut s, n);
        s.push(*kind);
        leb(&mut s, *i);
    }
    let (main, out) = (*g.main != u32::MAX, g.exported());
    // Without WASI, whoever calls `main` gets the number.
    let real = main && g.real_std("rt", "lang_start", 1).is_some();
    // Unless a fn of the program has that name, with `#![no_main]`.
    let main = main && (wasi || !out.iter().any(|&f| g.export_name(f) == "main"));
    if main || wasi {
        str(
            &mut s,
            match (wasi, main) {
                (true, true) => "_start",
                (true, _) => "_initialize",
                _ => "main",
            },
        );
        s.push(0);
        leb(
            &mut s,
            if real && !wasi {
                fidx[*g.main as usize]
            } else {
                base + 1
            } as usize,
        );
    }
    for &f in &out {
        str(&mut s, g.export_name(f));
        s.push(0);
        leb(&mut s, fidx[f as usize] as usize);
    }
    section(&mut o, 7, known.len() + (main || wasi) as usize + out.len(), &s);
    if !table.is_empty() {
        s.clear();
        s.push(0);
        cons(&mut s, 1);
        s.push(0xb);
        leb(&mut s, table.len());
        for f in &table {
            leb(&mut s, *f as usize);
        }
        section(&mut o, 9, 1, &s);
    }
    // Code: our own fns first.
    // What nothing leads to is not there: see `roots`.
    let call = |s: &mut Vec<u8>, f: Option<usize>| {
        if let Some(f) = f.filter(|f| fidx[*f] != 0) {
            s.push(0x10);
            leb(s, fidx[f] as usize);
        }
    };
    let mut c = vec![];
    leb(&mut c, OWN.len() + sigs.len());
    for i in 0..OWN.len() {
        let mut f = vec![0];
        match i {
            8 => f.push(0),
            1 if real && !wasi => {}
            1 if real => {
                // What `lang_start` returns is how the program ends.
                f = vec![1, 1, 0x7f];
                call(&mut f, Some(*g.main as usize));
                f.extend([0x21, 0]);
                call(&mut f, find("__end"));
                f.extend([0x20, 0, 0x04, 0x40, 0x20, 0]);
                call(&mut f, find("exit"));
                f.extend([0, 0xb]);
            }
            0 | 7 if quiet(g) => f.push(0),
            0 | 7 => {
                if let (true, Some(r)) = (g.loud, find("__report")) {
                    f.extend([0x23, WHAT, 0x23, WHERE, 0x42, (i == 7) as u8, 0x42, 0]);
                    call(&mut f, Some(r));
                } else {
                    call(&mut f, find("__panic"));
                }
                f.push(0);
            }
            1 => {
                call(&mut f, Some(*g.main as usize).filter(|f| *f != u32::MAX as usize));
                call(&mut f, find("__end"));
            }
            2 => f.extend([0x20, 0, 0x40, 0]),
            3 => f.extend([0x3f, 0]),
            5 => f.extend([0x20, 0, 0x20, 1, 0x20, 2, 0xfc, 10, 0, 0]),
            6 => f.extend([0x20, 0, 0x20, 1, 0x20, 2, 0xfc, 11, 0]),
            _ => cons(&mut f, heap),
        }
        f.push(0xb);
        leb(&mut c, f.len());
        c.extend(f);
    }
    // Code was made without knowing numbers of fns and addresses, with room for the largest.
    let write = |i: usize, to: Option<*mut u8>| {
        let b = &all[i];
        let c = &cgs[b.worker as usize];
        shrink(c, b, to, |t| match RelocTarget::of(t) {
            RelocTarget::Code(x) => (func(x), 4),
            RelocTarget::Object(x) => (oaddr[x], 5),
            RelocTarget::Address(x) => (slot[&func(x)], 5),
            RelocTarget::Routine(x) if x >> 29 != 0 => (ity[b.worker as usize][(x & ((1 << 29) - 1)) as usize], 4),
            RelocTarget::Routine(x) => (help[x as usize], 4),
        })
    };
    let sizes: Vec<AtomicUsize> = all.iter().map(|_| AtomicUsize::new(0)).collect();
    let rough: Vec<usize> = all
        .iter()
        .scan(0, |n, b| {
            let x = *n;
            *n += (b.end - b.start) as usize;
            Some(x)
        })
        .collect();
    each_batch(threads, &rough, |i| sizes[i].store(write(i, None), Relaxed));
    let code: usize = sizes.iter().map(|x| x.load(Relaxed)).sum();
    o.push(10);
    leb(&mut o, c.len() + code + 4 * gone.len());
    o.extend(c);
    let mut bases = Vec::with_capacity(all.len());
    let mut at = o.len();
    for x in &sizes {
        bases.push(at);
        at += x.load(Relaxed);
    }
    let mut d = [3, 0, 0, 0xb].repeat(gone.len());
    if dend > stack {
        s.clear();
        s.extend([1, 0]);
        cons(&mut s, stack);
        s.push(0xb);
        leb(&mut s, dend - stack);
        d.push(11);
        leb(&mut d, s.len() + dend - stack);
        d.extend(&s);
    }
    let data = at + d.len();
    let section = if g.symbols {
        name_section(
            g,
            cgs,
            &all,
            if named.is_empty() { &batch_of } else { &named },
            fnpos,
            (&imports, &first),
            threads,
        )
    } else {
        vec![]
    };
    let end = data + dend - stack;
    let total = end + section.len();
    let img = Img({
        let p = reserve(total);
        all_used(threads, &[(p, total)]);
        p
    });
    let put = |off: usize, b: &[u8]| unsafe {
        debug_assert!(off + b.len() <= total);
        std::ptr::copy_nonoverlapping(b.as_ptr(), img.0.add(off), b.len())
    };
    put(0, &o);
    put(at, &d);
    put(end, &section);
    // Not `g.objs`: the names of instances with constants in them, `f::<{ S { a: 1 } }>`, may have made more.
    for i in 0..oaddr.len() {
        if (oaddr[i] as usize) < stack || oaddr[i] as usize >= dend {
            continue;
        }
        let p = data + oaddr[i] as usize - stack;
        put(p, &ob(i).bytes);
        for &(q, t, add) in &ob(i).relocs {
            put(p + q as usize, &oaddr[t as usize].wrapping_add(add).to_le_bytes());
        }
    }
    for x in &ends {
        let v = match names[x.1] {
            "__data_end" => dend,
            "__heap_base" => heap,
            _ => heap.next_multiple_of(65536),
        };
        put(data + oaddr[x.0] as usize - stack, &(v as u32).to_le_bytes());
    }
    each_batch(threads, &bases, |i| {
        write(
            i,
            Some(unsafe {
                {
                    let r = &img;
                    r.0
                }
                .add(bases[i])
            }),
        );
    });
    (img.0, total)
}
/// The section with the names of all fns, for `-g`: imported ones, `OWN`, and those of `all`, whose first number is in
/// `first`.
#[cold]
fn name_section(
    g: &G,
    cgs: &[Wasm],
    all: &[Batch],
    batch_of: &[u32],
    fnpos: &VArr<FnPlace>,
    (imports, first): (&[(&str, usize)], &[u32]),
    threads: usize,
) -> Vec<u8> {
    // Where each would be in the code if nothing was made shorter.
    let bases: Vec<usize> = all
        .iter()
        .scan(0, |n, b| {
            let x = *n;
            *n += (b.end - b.start) as usize;
            Some(x)
        })
        .collect();
    let mut at = vec![];
    for (i, b) in all.iter().enumerate() {
        let c = &cgs[b.worker as usize];
        let (x, y) = (c.fns.partition_point(|f| f.0 < b.start), c.fns.partition_point(|f| f.0 < b.end));
        at.extend(
            c.fns[x..y]
                .iter()
                .enumerate()
                .map(|(k, f)| (bases[i] as u32 + f.0 - b.start, first[i] + k as u32)),
        );
    }
    let mut l: Vec<(u32, Vec<u8>)> = imports
        .iter()
        .map(|i| i.0.split_once('\0').map_or(i.0, |x| x.1))
        .chain(OWN)
        .enumerate()
        .map(|(i, n)| (i as u32, n.as_bytes().to_vec()))
        .collect();
    crate::symbols::symbols(g, all, &bases, batch_of, fnpos, &[], threads).each(|p, n| {
        if let Ok(i) = at.binary_search_by_key(&p, |x| x.0) {
            l.push((at[i].1, n.to_vec()));
        }
    });
    l.sort_unstable();
    l.dedup_by_key(|x| x.0);
    let mut s = vec![];
    leb(&mut s, l.len());
    for (i, n) in &l {
        leb(&mut s, *i as usize);
        leb(&mut s, n.len());
        s.extend(n);
    }
    let mut body = vec![];
    str(&mut body, "name");
    body.push(1);
    leb(&mut body, s.len());
    body.extend(s);
    let mut o = vec![0];
    leb(&mut o, body.len());
    o.extend(body);
    o
}

/// Of instances with the same code only the first stays: those of a generic fn for two types with the same layout, for
/// example. Those before `n` are no instances, and those without arguments are none without the code of the image,
/// where the result has to be the same. The result: `Order::batch_of` without those that are gone.
fn merge(g: &G, cgs: &[Wasm], fnpos: &VArr<FnPlace>, n: usize, o: &mut crate::link::Order) -> Vec<u32> {
    let mut is: Vec<u32> = (0..o.batches.len() as u32).collect();
    // Where a relocation leads, by batch and not by instance.
    let to = |is: &[u32], c: &Wasm, t: u32| {
        match RelocTarget::of(t) {
            RelocTarget::Code(x) | RelocTarget::Address(x) => {
                let instance = instance_in(x).or_else(|| match fnpos[x as usize].get() {
                    // One of an image that is named as itself.
                    Where::Instance(i) => Some(i),
                    _ => None,
                });
                match instance {
                    Some(i) => (t >> 30, is[o.batch_of[i as usize] as usize] as u64),
                    None => ((t >> 30) + 5, x as u64),
                }
            }
            RelocTarget::Routine(x) if x >> 29 != 0 => (4, c.isigs[(x & ((1 << 29) - 1)) as usize]),
            RelocTarget::Object(_) | RelocTarget::Routine(_) => ((t >> 30) + 5, (t & 0x3fff_ffff) as u64),
        }
    };
    let relocs = |b: &Batch| b.relocs(cgs);
    let code = |b: &Batch| unsafe {
        std::slice::from_raw_parts(cgs[b.worker as usize].code().p.add(b.start as usize), (b.end - b.start) as usize)
    };
    let sigs = |b: &Batch| {
        let l = &cgs[b.worker as usize].fns;
        l[l.partition_point(|f| f.0 < b.start)..l.partition_point(|f| f.0 < b.end)]
            .iter()
            .map(|f| f.1)
    };
    let alike = |is: &[u32], a: &Batch, b: &Batch| {
        let (x, y) = (&cgs[a.worker as usize], &cgs[b.worker as usize]);
        code(a) == code(b)
            && sigs(a).eq(sigs(b))
            && relocs(a).len() == relocs(b).len()
            && relocs(a)
                .iter()
                .zip(relocs(b))
                .all(|(p, q)| p.at - a.start == q.at - b.start && to(is, x, p.target) == to(is, y, q.target))
    };
    let mut able = vec![false; o.batches.len()];
    for (i, p) in o.batch_of.iter().enumerate() {
        if *p != u32::MAX {
            let x = &g.insts[i];
            able[*p as usize] = *p as usize >= n && (x.f & CLOF != 0 || x.f < NBF || g.fns[x.f as usize].np != 0);
        }
    }
    // Only those whose bytes are there twice are looked at any further, and all bytes only of those that end the same.
    let again = |mut l: Vec<(u64, u32)>| -> Vec<(u64, u32)> {
        l.sort_unstable();
        l.chunk_by(|a, b| a.0 == b.0)
            .filter(|c| c.len() > 1)
            .flatten()
            .copied()
            .collect()
    };
    let ends = |b: &Batch| {
        let c = code(b);
        c.last_chunk::<8>().map_or(0, |c| u64::from_le_bytes(*c))
            ^ (c.len() as u64) << 40
            ^ ((b.end_reloc - b.first_reloc) as u64) << 24
    };
    let bytes = |b: &Batch| {
        code(b).chunks(8).fold(0, |h, c| {
            let mut w = [0; 8];
            w[..c.len()].copy_from_slice(c);
            crate::util::mix(h ^ u64::from_le_bytes(w), 0x9E37_79B9_7F4A_7C15)
        })
    };
    let mut twice = again(
        (n..o.batches.len())
            .filter(|k| able[*k])
            .map(|k| (ends(&o.batches[k]), k as u32))
            .collect(),
    );
    twice = again(twice.iter().map(|t| (bytes(&o.batches[t.1 as usize]), t.1)).collect());
    twice.sort_unstable_by_key(|t| t.1);
    // Those that call the same may be the same once that is one.
    for _ in 0..4 {
        let mut seen: crate::HashMap<u64, u32, crate::glob::Bh> = Default::default();
        let mut found = false;
        for &(text, k) in &twice {
            if is[k as usize] != k {
                continue;
            }
            let b = &o.batches[k as usize];
            let c = &cgs[b.worker as usize];
            let h = relocs(b).iter().fold(text, |h, r| {
                let (k, x) = to(&is, c, r.target);
                crate::util::mix(h ^ ((k as u64) << 58 ^ x), 0x9E37_79B9_7F4A_7C15)
            });
            let first = *seen.entry(h).or_insert(k);
            if first != k && alike(&is, &o.batches[first as usize], b) {
                is[k as usize] = first;
                found = true;
            }
        }
        for (_, k) in &twice {
            is[*k as usize] = is[is[*k as usize] as usize];
        }
        if !found {
            break;
        }
    }
    let mut at = vec![0; is.len()];
    let mut all = Vec::with_capacity(is.len());
    for k in 0..is.len() {
        at[k] = if is[k] == k as u32 {
            all.push(o.batches[k]);
            all.len() as u32 - 1
        } else {
            at[is[k] as usize]
        };
    }
    let named = o
        .batch_of
        .iter()
        .map(|p| {
            if *p != u32::MAX && is[*p as usize] == *p {
                at[*p as usize]
            } else {
                u32::MAX
            }
        })
        .collect();
    for p in o.batch_of.iter_mut().filter(|p| **p != u32::MAX) {
        *p = at[*p as usize];
    }
    o.batches = all;
    named
}

/// Writes the fns of `b` to `to`, if there is one, with the numbers that `value` tells in as few bytes as they need,
/// and says how many bytes that is.
fn shrink(c: &Wasm, b: &Batch, to: Option<*mut u8>, value: impl Fn(u32) -> (u32, u32)) -> usize {
    let old = |at: u32| unsafe { *c.code().p.add(at as usize) };
    let unsigned = |v: u32| (32 - (v | 1).leading_zeros()).div_ceil(7);
    // What an address needs, as a signed number.
    let short = |v: u32, n: u32| {
        if n == 4 {
            unsigned(v)
        } else {
            (33 - (v ^ (v as i32 >> 31) as u32).leading_zeros()).div_ceil(7)
        }
    };
    let relocs = &c.relocs()[b.first_reloc as usize..b.end_reloc as usize];
    let x = c.fns.partition_point(|f| f.0 < b.start);
    let y = x + c.fns[x..].iter().take_while(|f| f.0 < b.end).count();
    let (mut n, mut r) = (0, 0);
    for i in x..y {
        let (start, end) = (c.fns[i].0, if i + 1 < y { c.fns[i + 1].0 } else { b.end });
        let first = r;
        let mut less = 0;
        while r < relocs.len() && relocs[r].at < end {
            let (v, z) = value(relocs[r].target);
            less += z - short(v, z);
            r += 1;
        }
        let mut body = start;
        while old(body) > 127 {
            body += 1;
        }
        body += 1;
        let size = end - body - less;
        if let Some(to) = to {
            let mut at = n;
            number(to, &mut at, size, unsigned(size));
            let mut from = body;
            for r in &relocs[first..r] {
                let (v, z) = value(r.target);
                unsafe {
                    std::ptr::copy_nonoverlapping(c.code().p.add(from as usize), to.add(at), (r.at - from) as usize);
                }
                at += (r.at - from) as usize;
                number(to, &mut at, v, short(v, z));
                from = r.at + z;
            }
            unsafe {
                std::ptr::copy_nonoverlapping(c.code().p.add(from as usize), to.add(at), (end - from) as usize);
            }
        }
        n += (unsigned(size) + size) as usize;
    }
    n
}
/// `v` in `n` bytes.
fn number(to: *mut u8, at: &mut usize, v: u32, n: u32) {
    for j in 0..n {
        unsafe {
            *to.add(*at) = (v as i32 >> (7 * j)) as u8 & 127 | ((j + 1 != n) as u8) << 7;
        }
        *at += 1;
    }
}
