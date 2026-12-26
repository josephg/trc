//! Direct Mach-O executable writer (arm64 macOS), including the ad-hoc signature. No linker.
use crate::{cg::*, glob::*, link::*, objs::*, par::par, unwind::*, util::*};
use std::sync::atomic::{AtomicUsize, Ordering::*};

const PAGE: usize = 0x4000;
const BASE: u64 = 0x1_0000_0000;

struct W(Vec<u8>);
impl W {
    fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes())
    }
    fn u64(&mut self, v: u64) {
        self.0.extend(v.to_le_bytes())
    }
    fn n16(&mut self, s: &str) {
        let mut b = [0u8; 16];
        b[..s.len()].copy_from_slice(s.as_bytes());
        self.0.extend(b)
    }
    #[allow(clippy::too_many_arguments)]
    fn seg(&mut self, n: &str, va: u64, vs: u64, fo: u64, fs: u64, prot: u32, nsec: u32) {
        self.u32(0x19);
        self.u32(72 + 80 * nsec);
        self.n16(n);
        self.u64(va);
        self.u64(vs);
        self.u64(fo);
        self.u64(fs);
        self.u32(prot);
        self.u32(prot);
        self.u32(nsec);
        self.u32(0)
    }
    fn sect(&mut self, n: &str, s: &str, va: u64, sz: u64, off: u32, al: u32, fl: u32) {
        self.n16(n);
        self.n16(s);
        self.u64(va);
        self.u64(sz);
        for v in [off, al, 0, 0, fl, 0, 0, 0] {
            self.u32(v)
        }
    }
}
/// The install name of a library: of all its architectures, which have the same.
fn id(b: &[u8]) -> Option<String> {
    let n = |at: usize| Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().unwrap()));
    if n(0)? == 0xBEBA_FECA {
        let at = n(16)?.swap_bytes() as usize;
        return b.get(at..).filter(|_| at != 0).and_then(id);
    }
    if n(0)? != 0xFEED_FACF {
        return None;
    }
    let mut at = 32;
    for _ in 0..n(16)? {
        if n(at)? == 0xD {
            let s = b.get(at + n(at + 8)? as usize..at + n(at + 4)? as usize)?;
            return Some(String::from_utf8_lossy(s.split(|c| *c == 0).next()?).into());
        }
        at += n(at + 4)? as usize;
    }
    None
}
/// Room for the Mach-O header in front of the code.
pub const HDR: usize = 0x400;

/// Size of the code that calls `rt_report`: for a panic, and for `panic::locate`.
const TELL: usize = 288;
/// Of the code around `main` and of `unwind_::attempt`.
const AROUND: usize = 112;
/// Lays out, relocates, hashes and returns the finished image as (pointer, length).
/// `fnpos[f]` holds (batch, offset) for compiled functions.
pub fn link<C: Gen>(g: &G, cgs: &[C], fnpos: &VArr<(u32, u32)>, mut o: Order, threads: usize) -> (*mut u8, usize) {
    let fnobjs = std::mem::take(&mut o.fnobjs);
    let mut ext = externs(g, &o, false);
    live(g, cgs, &o, fnpos, &fnobjs, &mut ext);
    let (mut imp_names, exit) = imports(g, &ext);
    let end = ending(g, &mut imp_names, exit);
    let strong = imp_names.len();
    let cells = cells(g, cgs, &o, &mut imp_names);
    let weak = if cells.is_empty() {
        vec![]
    } else {
        weak(g, &cells, strong)
    };
    let copied = copies(g, &o);
    let boot = (!copied.is_empty()).then(|| {
        imp_names.push("_tlv_bootstrap");
        imp_names.len() - 1
    });
    let mut pan = Panics::new(g, cgs, &o, &mut imp_names);
    let (natives, archives) = natives(g, &id);
    // What the unwinder reads comes behind the code around, and has a frame more for each part of that and one for the
    // end.
    let (tries, full) = (o.tries, o.full);
    let unw = o.unw;
    let uw = (unw || o.walk).then(|| Tables::new(cgs, &o.all, !unw));
    let mut c = Objects::load(g, &archives, &mut imp_names, most(g, &copied), &|_| true);
    let ob = |i: usize| g.ob(i);
    let mut libs = W(vec![]);
    for l in &natives {
        let n = a(l.len() + 1, 8);
        for v in [0xC, 24 + n as u32, 24, 2, 0x10000, 0x10000] {
            libs.u32(v);
        }
        libs.0.extend(l.as_bytes());
        libs.0.resize(libs.0.len() + n - l.len(), 0);
    }
    // LC_RPATH
    let rpath = &crate::linkargs::args().rpath;
    for r in rpath {
        let n = a(12 + r.len() + 1, 8);
        for v in [0x8000001c, n as u32, 12] {
            libs.u32(v);
        }
        libs.0.extend(r.as_bytes());
        libs.0.resize(libs.0.len() + n - 12 - r.len(), 0);
    }
    let rest = c.data != 0;
    // Without libraries there is room for all in front of the code where that is made. What there may be more: a list
    // of fns, descriptors, what is copied and descriptors again.
    let more = [c.calls[0].1, c.calls[4].1, c.calls[3].1 | copied.len(), copied.len()]
        .iter()
        .filter(|x| **x != 0)
        .count();
    let hdr = a(
        HDR + libs.0.len()
            + if more != 0 && (rest || g.lines) {
                80 * (more + 1)
            } else {
                0
            },
        HDR,
    );
    let ni = imp_names.len();
    // The stubs, then the panic routine; the pointers, then its state.
    let around = ni * 12 + pan.as_ref().map_or(8, |p| p.size(TELL)).next_multiple_of(16);
    let (code_n, ptrs) = (
        around
            + uw.as_ref()
                .map_or(if tries || full { AROUND } else { 0 }, |t| (AROUND + t.room(5)).next_multiple_of(16)),
        ni * 8 + pan.is_some() as usize * 8 + unw as usize * 8,
    );
    let Place {
        objs,
        thread,
        batches,
        bases,
        ipos,
        extra: stubs,
        cstart,
        at,
        text,
        dat,
        dend,
        vend,
        most: widest,
        mut oaddr,
    } = place(
        g,
        o,
        &fnobjs,
        fnpos,
        Shape {
            hdr,
            stub: 12,
            extra: if c.text == 0 { code_n } else { code_n + c.align + c.text },
            dhead: a(ptrs, c.align) + c.data,
            page: PAGE,
            desc: 24,
            theirs: (c.calls[3].1, c.tls),
            each: copied.clone(),
        },
    );
    // The loader moves a program by any number of pages.
    if widest > PAGE {
        fail(0, "unsupported: a static with an alignment of more than a page");
    }
    if c.align > PAGE {
        fail(0, "unsupported: section of a C library with an alignment of more than a page");
    }
    (c.tb, c.db) = (a(stubs + code_n, c.align), text + a(ptrs, c.align));
    for &(o, i) in &cells {
        oaddr[o] = (text + i * 8) as u64;
    }
    let (batches, bases, panic, got) = (&batches[..], &bases[..], stubs + ni * 12, text);
    if text > 120 << 20 {
        fail(0, "program too large for direct branches");
    }
    let code = |t: u32| code_at(g, batches, bases, &ipos, fnpos, stubs, 12, t);
    // Linkedit: chained fixups.
    let npages = (dend - text) / PAGE;
    let mut names = vec![0u8];
    // The loader looks for all of them, used or not: in place of those that are in the program a name that there is.
    if !c.local.is_empty() {
        names.extend(b"_exit\0");
    }
    let noff: Vec<u32> = imp_names
        .iter()
        .enumerate()
        .map(|(i, n)| {
            if c.local.contains_key(&i) {
                return 1;
            }
            let o = names.len() as u32;
            names.push(b'_');
            names.extend(n.as_bytes());
            names.push(0);
            o
        })
        .collect();
    let mut fx = W(vec![]);
    let segsz = 22 + 2 * npages;
    let imp_off = a(56 + segsz, 4);
    for v in [0, 32, imp_off as u32, (imp_off + 4 * noff.len()) as u32, noff.len() as u32, 1, 0, 0, 4, 0, 0, 24, 0, 0] {
        fx.u32(v);
    }
    debug_assert_eq!(fx.0.len(), 56);
    // An import, or what is in the program under its name.
    let own = |f: u32| owned(g, f, fnpos, &code, &oaddr);
    let bind = |i: usize, add: i64| -> u64 {
        match c.local.get(&i) {
            Some(l) => match l {
                Spot::Sec(s, o) => (c.at(*s, *o) + add) as u64,
                Spot::Own(f) => (own(*f) + add) as u64,
                Spot::Zero => fail(0, "unsupported: symbol with a fixed address in a C library"),
            },
            None => {
                if !(0..256).contains(&add) {
                    fail(0, "unsupported: address far inside a static from an `extern` block in a constant");
                }
                1 << 63 | (add as u64) << 24 | i as u64
            }
        }
    };
    let mut numbers: Vec<(usize, u64)> = vec![];
    let mut slots: Vec<(usize, u64)> = (0..imp_names.len()).map(|i| (got + i * 8, bind(i, 0))).collect();
    for r in c.rels.iter().filter(|r| r.kind == K::Abs) {
        let at = c.at(r.sec, r.at as i64) as usize;
        if at % 4 != 0 {
            fail(0, "unsupported: pointer in a C library that is not aligned");
        }
        slots.push((
            at,
            match r.to {
                To::Import(i) => bind(i, r.add),
                To::At(Spot::Sec(s, o)) => (c.at(s, o) + r.add) as u64,
                To::At(Spot::Own(f)) => (own(f) + r.add) as u64,
                To::At(Spot::Zero) => fail(0, "unsupported: symbol with a fixed address in a C library"),
            },
        ));
    }
    if let Some(b) = boot {
        for x in &thread.objs {
            slots.push((oaddr[x.0] as usize, bind(b, 0)));
            numbers.push((oaddr[x.0] as usize + 16, (x.1 - thread.at) as u64));
        }
    }
    for &i in &objs {
        if oaddr[i] == 0 {
            continue;
        }
        let from = thread.bytes(i, oaddr[i]);
        for &(o, t, add) in &ob(i).relocs {
            if let Some(c) = cells.iter().find(|c| c.0 == t as usize) {
                slots.push((from + o as usize, bind(c.1, add as i32 as i64)));
                continue;
            }
            let (at, to) = (from + o as usize, |a: u64| a.wrapping_add_signed(add as i32 as i64));
            match number(oaddr[t as usize]) {
                None => slots.push((at, to(oaddr[t as usize]))),
                Some(n) => numbers.push((at, to(n))),
            }
        }
    }
    let (around, pers, starts_at) =
        (stubs + around, got + ni * 8 + pan.is_some() as usize * 8, |i: usize| code(RINST | g.uws[i].load(Relaxed)));
    if unw {
        slots.push((pers, starts_at(2) as u64));
    }
    slots.sort_unstable();
    slots.dedup();
    let mut starts = vec![0xffffu16; npages];
    for i in 0..slots.len() {
        let p = (slots[i].0 - text) / PAGE;
        if starts[p] == 0xffff {
            starts[p] = (slots[i].0 % PAGE) as u16;
        }
        if i + 1 < slots.len() && (slots[i + 1].0 - text) / PAGE == p {
            slots[i].1 |= ((slots[i + 1].0 - slots[i].0) as u64 / 4) << 51;
        }
    }
    fx.u32(segsz as u32);
    fx.0.extend((PAGE as u16).to_le_bytes());
    fx.0.extend(6u16.to_le_bytes());
    fx.u64(text as u64);
    fx.u32(0);
    fx.0.extend((npages as u16).to_le_bytes());
    if npages > 0xffff {
        fail(0, "data segment too large");
    }
    for s in &starts {
        fx.0.extend(s.to_le_bytes());
    }
    fx.0.resize(imp_off, 0);
    // All are in libSystem; with others, whichever has the name.
    for (i, o) in noff.iter().enumerate() {
        fx.u32(if natives.is_empty() { 1 } else { 0xFE } | (weak.contains(&i) as u32) << 8 | o << 9);
    }
    fx.0.extend(&names);
    let symbols = g.symbols.then(|| {
        let more = [
            (0, "__mh_execute_header"),
            (stubs, "stubs"),
            (panic, "panicked"),
            (around, "start"),
            (around + 32, "__rust_try"),
            (around + AROUND, ""),
        ];
        crate::symbols::symbols(g, batches, bases, &ipos, fnpos, &more, threads)
    });
    // With `-g` the lines are in a segment of their own. The library looks for one in the program, debuggers too, and
    // so it needs no `.dSYM` beside it.
    let lines = symbols
        .as_ref()
        .filter(|_| g.lines)
        .map(|s| crate::lines::tables(g, cgs, batches, bases, s, BASE, false, threads));
    let nlines = lines.as_ref().map_or(0, |l| l.size());
    let le = a(dend + nlines, PAGE);
    // The symbol table and its names, behind that.
    let syms_at = a(le + fx.0.len(), 8);
    let (nsyms, names_n) = symbols.as_ref().map_or((0, 0), |s| (s.n, s.text));
    let sig = a(
        if nsyms != 0 {
            syms_at + nsyms * 16 + names_n
        } else {
            le + fx.0.len()
        },
        16,
    );
    let nslots = sig.div_ceil(PAGE);
    const ID: &[u8] = b"mini\0";
    let hoff = 20 + 88 + ID.len();
    let total = sig + hoff + nslots * 32;
    let site = Around::new(cgs, batches, bases, total, threads);
    let img = Img(site.img.0);
    let put = |off: usize, b: &[u8]| unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), img.0.add(off), b.len()) };
    // Header.
    let mut h = W(vec![]);
    let nlibs = (natives.len() + rpath.len()) as u32;
    // MH_HAS_TLV_DESCRIPTORS
    let local = if thread.size != 0 { 1 << 23 } else { 0 };
    for v in [
        0xFEEDFACF,
        0x0100000C,
        0,
        2,
        11 + nlibs + symbols.is_some() as u32 + lines.is_some() as u32,
        0,
        0x00200085 | local,
        0,
    ] {
        h.u32(v);
    }
    let main = if unw { around } else { code(*g.main) };
    h.seg("__PAGEZERO", 0, BASE, 0, 0, 0, 0);
    h.seg("__TEXT", BASE, text as u64, 0, text as u64, 5, 2 + uw.is_some() as u32);
    // Sections may not overlap: with tables this one ends in front of them, though code of C libraries comes behind.
    h.sect(
        "__text",
        "__TEXT",
        BASE + hdr as u64,
        (if uw.is_some() { around + AROUND } else { cstart } - hdr) as u64,
        hdr as u32,
        2,
        0x80000400,
    );
    h.sect("__const", "__TEXT", BASE + cstart as u64, (at - cstart) as u64, cstart as u32, 0, 0);
    if let Some(t) = &uw {
        h.sect(
            "__unwind_info",
            "__TEXT",
            BASE + (around + AROUND) as u64,
            t.room(5) as u64,
            (around + AROUND) as u32,
            2,
            0,
        );
    }
    h.seg(
        "__DATA",
        BASE + text as u64,
        (vend - text) as u64,
        text as u64,
        (dend - text) as u64,
        3,
        1 + more as u32 + (more != 0 && rest) as u32,
    );
    let list = |i: usize| (c.db + c.calls[i].0, c.calls[i].1);
    let lists = [
        ("__mod_init_func", list(0), 3, 9),
        ("__thread_vars", list(4), 3, 0x13),
        ("__thread_data", (thread.at, thread.size), thread.align.max(1).ilog2(), 0x11),
        ("__thread_vars", (thread.desc, thread.objs.len() * 24), 3, 0x13),
    ];
    let mut at = text;
    for (name, (from, size), align, kind) in lists.into_iter().filter(|x| x.1 .1 != 0) {
        // Without data of C libraries only pointers are in front, and there is no room for a section more.
        if at == text && rest {
            h.sect("__data", "__DATA", BASE + at as u64, (from - at) as u64, at as u32, 3, 0);
        }
        h.sect(name, "__DATA", BASE + from as u64, size as u64, from as u32, align, kind);
        at = from + size;
    }
    h.sect(
        if at == text { "__data" } else { "__rest" },
        "__DATA",
        BASE + at as u64,
        (dat - at) as u64,
        at as u32,
        3,
        0,
    );
    if let Some(l) = &lines {
        let (va, mut from) = (BASE + vend as u64 - dend as u64, dend);
        h.seg("__DWARF", va + dend as u64, (le - dend) as u64, dend as u64, (le - dend) as u64, 1, 3);
        for (n, size) in crate::lines::SECTIONS.iter().zip(l.sizes()) {
            h.sect(&format!("__{n}"), "__DWARF", va + from as u64, size as u64, from as u32, 0, 0x0200_0000);
            from += size;
        }
    }
    h.seg(
        "__LINKEDIT",
        BASE + (vend + le - dend) as u64,
        a(total - le, PAGE) as u64,
        le as u64,
        (total - le) as u64,
        1,
        0,
    );
    for v in [0x80000034, 16, le as u32, fx.0.len() as u32] {
        h.u32(v);
    }
    h.u32(0xE);
    h.u32(32);
    h.u32(12);
    h.0.extend(b"/usr/lib/dyld\0\0\0\0\0\0\0");
    h.u32(0x80000028);
    h.u32(24);
    h.u64(main as u64);
    h.u64(crate::linkargs::args().stack.unwrap_or(0).next_multiple_of(0x4000));
    for v in [0xC, 56, 24, 2, 0x10000, 0x10000] {
        h.u32(v);
    }
    h.0.extend(b"/usr/lib/libSystem.B.dylib\0\0\0\0\0\0");
    h.0.extend(&libs.0);
    let uuid_at = h.0.len() + 8;
    h.u32(0x1B);
    h.u32(24);
    h.u64(0);
    h.u64(0);
    for v in [0x32, 24, 1, 11 << 16, 11 << 16, 0] {
        h.u32(v);
    }
    for v in [0x1D, 16, sig as u32, (total - sig) as u32] {
        h.u32(v);
    }
    if nsyms != 0 {
        for v in [2, 24, syms_at as u32, nsyms as u32, (syms_at + nsyms * 16) as u32, names_n as u32] {
            h.u32(v);
        }
    }
    let cmds = h.0.len() as u32 - 32;
    h.0[20..24].copy_from_slice(&cmds.to_le_bytes());
    assert!(h.0.len() <= hdr);
    put(0, &h.0);
    // Stubs and panic routine.
    let adr = |pc: usize, t: u64, r: u32| {
        let d = (t as i64 >> 12) - (pc as i64 >> 12);
        0x90000000 | r | (d as u32 & 3) << 29 | ((d >> 2) as u32 & 0x7ffff) << 5
    };
    for i in 0..imp_names.len() {
        let pc = stubs + i * 12;
        let t = (got + i * 8) as u64;
        for (j, w) in [adr(pc, t, 16), 0xf9400210 | ((t as u32 & 4095) / 8) << 10, 0xd61f0200]
            .iter()
            .enumerate()
        {
            put(pc + j * 4, &w.to_le_bytes());
        }
    }
    let d = (stubs + end * 12) as i64 - (panic + 4) as i64;
    if let Some(p) = &mut pan {
        let table = panic + TELL;
        p.t.place(bases, table);
        put(table, &p.t.b);
        let (write, state) = ((got + p.write * 8) as u64, (got + ni * 8) as u64);
        for (at, asks) in [(panic, 2), (panic + TELL / 2, 1)] {
            // Room for the registers and 31, which is 0; then `rt_report(registers, x30, sp, table, write, state)`.
            let mut w: Vec<u32> = vec![0xd10443ff];
            for i in (0..30).step_by(2) {
                w.push(0xa90003e0 | i << 15 | (i + 1) << 10 | i);
            }
            w.extend([0xa90f7ffe, 0x910003e0, 0xaa1e03e1, 0x910443e2]);
            let d = (table - at - w.len() * 4) as u32;
            w.push(0x10000003 | (d & 3) << 29 | (d >> 2) << 5);
            let pc = at + w.len() * 4;
            let give = asks == 2;
            let to = if give { starts_at(3) as u64 } else { write };
            w.extend([
                adr(pc, to, 4),
                if give {
                    0x91000084 | (to as u32 & 4095) << 10
                } else {
                    0xf9400084 | ((to as u32 & 4095) / 8) << 10
                },
                adr(pc + 8, state, 5),
                0x910000a5 | ((state as u32 & 4095) + asks) << 10,
            ]);
            let bl = |w: &mut Vec<u32>, to: usize| {
                let d = to as i64 - (at + w.len() * 4) as i64;
                w.push(0x94000000 | (d / 4) as u32 & 0x3ffffff);
            };
            bl(&mut w, code(p.report));
            if give {
                // As if the check had called it: the registers of the caller again.
                w.extend([0xf9407bfe, 0x910443ff]);
                let d = starts_at(0) as i64 - (at + w.len() * 4) as i64;
                w.push(0x14000000 | (d / 4) as u32 & 0x3ffffff);
            } else {
                w.extend([0x35000080, 0xf9407bfe, 0x910443ff, 0xd65f03c0]);
            }
            bl(&mut w, stubs + p.abort * 12);
            debug_assert!(w.len() * 4 <= TELL / 2);
            for (i, x) in w.iter().enumerate() {
                put(at + i * 4, &x.to_le_bytes());
            }
        }
    } else if full {
        put(panic, &(0x14000000 | ((starts_at(0) as i64 - panic as i64) / 4) as u32 & 0x3ffffff).to_le_bytes());
    } else {
        put(panic, &0x52800ca0u32.to_le_bytes());
        put(panic + 4, &(0x94000000 | (d / 4) as u32 & 0x3ffffff).to_le_bytes());
    }
    if tries {
        // The frame of glue; mov x19,x1; mov x20,x2; mov x8,x0; mov x0,x1; blr x8; mov w0,#0; 1: ldp x29,x30,[sp,#16];
        // ldp x20,x19,[sp],#32; ret. Pad: mov x1,x0; mov x0,x19; blr x20; mov w0,#1; b 1b
        let attempt = [
            0xa9be4ff4,
            0xa9017bfd,
            0x910043fd,
            0xaa0103f3,
            0xaa0203f4,
            0xaa0003e8,
            0xaa0103e0,
            0xd63f0100u32,
            0x52800000,
            0xa9417bfd,
            0xa8c24ff4,
            0xd65f03c0,
            0xaa0003e1,
            0xaa1303e0,
            0xd63f0280,
            0x52800020,
            0x17fffff9,
        ];
        for (i, w) in attempt.iter().enumerate() {
            put(around + 32 + i * 4, &w.to_le_bytes());
        }
    }
    if let Some(uw) = uw {
        let room = uw.room(5);
        let bl = |at: usize, to: usize| 0x94000000 | ((to as i64 - at as i64) / 4) as u32 & 0x3ffffff;
        // stp x29,x30,[sp,#-16]!; mov x29,sp; bl main; 1: ldp x29,x30,[sp],#16; ret. Pad: bl __unwind_main; mov
        // w0,#101; b 1b
        if unw {
            let start = [
                0xa9bf7bfd,
                0x910003fd,
                bl(around + 8, code(*g.main)),
                0xa8c17bfd,
                0xd65f03c0,
                bl(around + 20, starts_at(1)),
                0x52800ca0,
                0x17fffffc,
            ];
            for (i, w) in start.iter().enumerate() {
                put(around + i * 4, &w.to_le_bytes());
            }
        }
        let at = around as u32;
        let catch = |pad| if unw { vec![kind::TRY, pad] } else { vec![] };
        let c = uw.place(
            bases,
            &[
                (stubs as u32, 0, vec![]),
                (at, 0x0400_0000, catch(20)),
                (at + 32, 0x0400_0001, catch(48)),
                (at + AROUND as u32, 0, vec![]),
            ],
            text as u32,
        );
        let b = c.compact(around + AROUND, pers as u32, &code);
        if b.len() > room {
            fail(0, "internal: tables for the unwinder");
        }
        put(around + AROUND, &b);
    }
    for &i in &objs {
        if oaddr[i] != 0 && oaddr[i] < dend as u64 {
            put(thread.bytes(i, oaddr[i]), &ob(i).bytes);
        }
    }
    for (at, n) in &numbers {
        put(*at, &n.to_le_bytes());
    }
    c.put(img.0, &own, &|i| (stubs + i * 12) as i64, &|i| (got + i * 8) as i64);
    for (p, v) in &slots {
        put(*p, &v.to_le_bytes());
    }
    put(le, &fx.0);
    // Code: copy and relocate per batch.
    each(threads, bases, |i| {
        let b = &batches[i];
        let c = &cgs[b.worker as usize];
        let o = site.copy(cgs, b, i, bases[i]);
        for r in &c.relocs()[b.r0 as usize..b.r1 as usize] {
            let w = (r.at - b.start) as usize;
            let pc = bases[i] + w;
            unsafe {
                let p = o.add(w) as *mut u32;
                match r.target >> 30 {
                    0 => {
                        let t = code(r.target);
                        *p |= ((t as i64 - pc as i64) / 4) as u32 & 0x3ffffff;
                    }
                    3 => {
                        let t = code(r.target & 0x3fff_ffff) as u64;
                        *p |= adr(pc, t, 0);
                        *p.add(1) |= (t as u32 & 4095) << 10;
                    }
                    // `movz r, n` and a `nop`: it is a power of two.
                    1 if let Some(n) = number(oaddr[(r.target & 0x3fff_ffff) as usize]) => {
                        let n = n as u32;
                        let hi = (n >> 16 != 0) as u32;
                        *p = 0xd2800000 | *p & 31 | hi << 21 | (n >> (16 * hi)) << 5;
                        *p.add(1) = 0xd503201f;
                    }
                    1 => {
                        let t = oaddr[(r.target & 0x3fff_ffff) as usize];
                        *p |= adr(pc, t, 0);
                        *p.add(1) |= (t as u32 & 4095) << 10;
                    }
                    _ => {
                        *p |= (((match r.target - RPANIC {
                            0 => panic,
                            1 => panic + TELL / 2,
                            _ => around + 32,
                        }) as i64
                            - pc as i64)
                            / 4) as u32
                            & 0x3ffffff
                    }
                }
            }
        }
    });
    if let Some(l) = &lines {
        l.write(&img, dend, threads);
    }
    if let Some(s) = &symbols {
        // Of a local symbol in the first section.
        s.write(&img, syms_at, syms_at + nsyms * 16, threads, |x, name| {
            let mut e = [0u8; 16];
            e[..4].copy_from_slice(&name.to_le_bytes());
            (e[4], e[5]) = (0xe, 1);
            e[8..].copy_from_slice(&(BASE + x.at as u64).to_le_bytes());
            e
        });
    }
    // Signature. The UUID is derived from the page hashes, then page 0 is hashed again.
    let mut s = Vec::with_capacity(hoff);
    let be = |s: &mut Vec<u8>, v: u32| s.extend(v.to_be_bytes());
    let cd = (total - sig - 20) as u32;
    for v in [
        0xFADE0CC0,
        (total - sig) as u32,
        1,
        0,
        20,
        0xFADE0C02,
        cd,
        0x20400,
        0x20002,
        88 + ID.len() as u32,
        88,
        0,
        nslots as u32,
        sig as u32,
        0x2002000E,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        text as u32,
        0,
        1,
    ] {
        be(&mut s, v);
    }
    debug_assert_eq!(s.len(), 108);
    s.extend(ID);
    put(sig, &s);
    let hash = |i: usize| unsafe {
        let base = {
            let r = &img;
            r.0
        };
        let page = |j: usize| std::slice::from_raw_parts(base.add(j * PAGE), PAGE.min(sig - j * PAGE));
        let out = base.add(sig + hoff + i * 32);
        if i + 1 < nslots && page(i + 1).len() == PAGE && i % 2 == 0 {
            let h = crate::sha::sha256_lanes([page(i), page(i + 1)]);
            std::ptr::copy_nonoverlapping(h.as_ptr() as *const u8, out, 64);
            true
        } else {
            let h = crate::sha::sha256_lanes([page(i)]);
            std::ptr::copy_nonoverlapping(h[0].as_ptr(), out, 32);
            false
        }
    };
    let next = AtomicUsize::new(0);
    let th = if nslots < 16 { 1 } else { threads };
    par(th, |_| loop {
        let i = next.fetch_add(2, Relaxed);
        if i >= nslots {
            break;
        }
        if !hash(i) && i + 1 < nslots {
            hash(i + 1);
        }
    });
    unsafe {
        let hs = std::slice::from_raw_parts(img.0.add(sig + hoff), nslots * 32);
        let u = crate::sha::sha256_lanes([hs])[0];
        put(uuid_at, &u[..16]);
        let h = crate::sha::sha256_lanes([std::slice::from_raw_parts(img.0, PAGE)]);
        put(sig + hoff, &h[0]);
    }
    (img.0, total)
}
