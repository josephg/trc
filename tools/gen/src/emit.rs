//! Whole programs: bodies are generated in parallel, level by level, then assembled.

use crate::body::{Gen, Shared};
use crate::names;
use crate::world::*;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;

pub(crate) const SUPPORT: &str = r#"
extern "C" {
    fn putchar(c: i32) -> i32;
    fn exit(code: i32) -> !;
}

/// Hides a value from constant propagation.
#[inline(never)]
pub fn hide(x: u64) -> u64 {
    x
}

/// Combines a value into a checksum.
pub fn mix(acc: u64, value: u64) -> u64 {
    let x = (acc ^ value).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x ^ (x >> 29)
}

pub fn stop() -> ! {
    unsafe { exit(3) }
}

fn print_byte(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}

pub fn print_hex(x: u64) {
    let digits = b"0123456789abcdef";
    let mut shift = 64;
    while shift > 0 {
        shift -= 4;
        print_byte(digits[((x >> shift) & 15) as usize]);
    }
    print_byte(b'\n');
}
"#;

struct Slot<'w> {
    gen: Gen<'w>,
    /// Text of each fn of the module, indexed like `order`.
    fns: Vec<(FnId, String)>,
    text: String,
}

fn indent(out: &mut String, s: &str) {
    // Used for multi-line items only.
    for (i, l) in s.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(l);
    }
}

fn doc(g: &mut Gen, out: &mut String, ind: &str) {
    let code = g.code_lines as f64 + 20.0;
    let lack = code * 0.43 - g.comments as f64;
    if lack < 1.0 {
        return;
    }
    let n = (g.rng.range(1, 10) as usize).min(lack as usize);
    for _ in 0..n {
        let k = g.rng.range(4, 9) as usize;
        let s = names::sentence(&mut g.rng, k);
        out.push_str(&format!("{ind}/// {s}.\n"));
    }
    g.comments += n;
}

fn adt(g: &mut Gen, w: &World, id: AdtId, out: &mut String) {
    let a = w.adt(id);
    g.set_this(None);
    doc(g, out, "");
    out.push_str("#[derive(Clone, Copy)]\n");
    let from = out.len();
    let vis = if g.rng.pct(65) { "pub" } else { "pub(crate)" };
    let params: Vec<&str> = a.g.params.iter().map(|&p| w.adt(p).name).collect();
    let lt = if a.lifetime { "<'a>".into() } else if params.is_empty() { String::new() } else { format!("<{}>", params.join(", ")) };
    out.push_str(&format!("{vis} {} {}{lt}", if a.is_enum { "enum" } else { "struct" }, a.name));
    if a.is_enum {
        out.push_str(" {\n");
        for v in &a.variants {
            if g.rng.pct(20) {
                doc(g, out, "    ");
            }
            out.push_str(&format!("    {}", v.name));
            match v.shape {
                Shape::Unit => {}
                Shape::Tuple => {
                    let t: Vec<String> = v.fields.iter().map(|f| g.ty(f.ty, "'a ")).collect();
                    out.push_str(&format!("({})", t.join(", ")));
                }
                Shape::Named => {
                    let t: Vec<String> = v.fields.iter().map(|f| format!("{}: {}", f.name, g.ty(f.ty, "'a "))).collect();
                    let s = t.join(", ");
                    if s.len() <= 35 {
                        out.push_str(&format!(" {{ {s} }}"));
                    } else {
                        out.push_str(&format!(" {{\n        {},\n    }}", t.join(",\n        ")));
                    }
                }
            }
            if let Some(d) = v.disc {
                out.push_str(&format!(" = {d}"));
            }
            out.push_str(",\n");
        }
        out.push_str("}\n");
    } else {
        let v = &a.variants[0];
        let fvis = |f: &Field, r: bool| if f.private { "" } else if r { "pub(crate) " } else { "pub " };
        match v.shape {
            Shape::Unit => out.push_str(";\n"),
            Shape::Tuple => {
                let t: Vec<String> = v.fields.iter().map(|f| format!("{}{}", fvis(f, false), g.ty(f.ty, "'a "))).collect();
                out.push_str(&format!("({});\n", t.join(", ")));
            }
            Shape::Named => {
                out.push_str(" {\n");
                for f in &v.fields {
                    if g.rng.pct(20) {
                        doc(g, out, "    ");
                    }
                    let r = g.rng.pct(30);
                    let t = g.ty(f.ty, "'a ");
                    out.push_str(&format!("    {}{}: {t},\n", fvis(f, r), f.name));
                }
                out.push_str("}\n");
            }
        }
    }
    let _ = from;
}

fn konst(g: &mut Gen, w: &World, c: ConstId, ind: &str, out: &mut String) {
    let k = w.konst(c);
    let t = g.ty(k.ty, "");
    let kw = if !k.is_static { "const" } else if k.is_mut { "static mut" } else { "static" };
    let from = out.len();
    out.push_str(&format!("{ind}{}{kw} {}: {t} = {};\n", k.vis, k.name, k.init));
    g.code_lines += out[from..].matches('\n').count();
}

fn attrs(g: &mut Gen, w: &World, f: FnId, ind: &str, out: &mut String) {
    let fu = w.func(f);
    let r = g.rng.below(100);
    let s = match r {
        0..=24 if fu.lines <= 8 => "#[inline]",
        0..=9 => "#[inline]",
        25..=29 if fu.ret != Ty::Unit => "#[must_use]",
        30..=31 => "#[allow(clippy::too_many_arguments)]",
        32 => "#[cold]",
        _ => return,
    };
    out.push_str(&format!("{ind}{s}\n"));
    g.code_lines += 1;
}

fn assemble(s: &mut Slot, w: &World, budget: u64) {
    let g = &mut s.gen;
    let m = g.m;
    let md = &w.mods[m as usize];
    let mut out = String::with_capacity(md.lines as usize * 60);
    let texts: std::collections::HashMap<FnId, &String> = s.fns.iter().map(|(f, t)| (*f, t)).collect();
    if g.rng.pct(70) {
        let n = g.rng.range(1, 3);
        for _ in 0..n {
            let t = names::sentence(&mut g.rng, 7);
            out.push_str(&format!("//! {t}.\n"));
        }
        out.push('\n');
        g.comments += n as usize;
    }
    for u in &md.uses {
        out.push_str(u);
        out.push('\n');
    }
    g.code_lines += md.uses.iter().map(|u| u.matches('\n').count() + 1).sum::<usize>();
    let uses = out.len();
    if !md.uses.is_empty() {
        out.push('\n');
    }
    for a in &md.aliases {
        // Not through `ty`, which might pick the alias itself.
        let t = match a.ty {
            Ty::P(p) => p.name(),
            Ty::Adt(x) => w.adt(x).name,
            _ => unreachable!(),
        };
        out.push_str(&format!("pub type {} = {t};\n", a.name));
        g.code_lines += 1;
    }
    for &c in &md.consts {
        if g.rng.pct(30) {
            doc(g, &mut out, "");
        }
        konst(g, w, c, "", &mut out);
    }
    if !md.consts.is_empty() {
        out.push('\n');
    }
    // Types, impls and free fns, interleaved.
    let mut free = md.free.iter();
    let emit_free = |g: &mut Gen, f: FnId, out: &mut String| {
        doc(g, out, "");
        attrs(g, w, f, "", out);
        out.push_str(texts[&f]);
        out.push('\n');
    };
    let imp = |g: &mut Gen, b: &ImplBlock, out: &mut String| {
        let a = w.adt(b.adt);
        g.set_this(None);
        let p = g.path(Item::Adt(b.adt));
        g.code_lines += 2;
        out.push_str(&if !a.g.params.is_empty() { g.impl_head(b.adt, None, b.fns.len() % 2 == 0) } else if a.lifetime { format!("impl<'a> {p}<'a> {{\n") } else { format!("impl {p} {{\n") });
        for &c in &b.consts {
            konst(g, w, c, "    ", out);
        }
        for (i, &f) in b.fns.iter().enumerate() {
            if i > 0 || !b.consts.is_empty() {
                out.push('\n');
            }
            doc(g, out, "    ");
            attrs(g, w, f, "    ", out);
            out.push_str("    ");
            indent(out, texts[&f]);
        }
        out.push_str("}\n\n");
    };
    let text = |f: FnId| texts[&f].clone();
    for &t in &md.traits {
        doc(g, &mut out, "");
        g.trait_decl(t, &text, &mut out);
    }
    for &a in &md.adts {
        let from = out.len();
        adt(g, w, a, &mut out);
        let t = &out[from..];
        g.code_lines += t.matches('\n').count() - t.matches("///").count();
        out.push('\n');
        for b in md.impls.iter().filter(|b| b.adt == a) {
            imp(g, b, &mut out);
        }
        for b in md.timpls.iter().filter(|b| b.adt == a) {
            g.trait_impl(b, &text, &mut out);
        }
        if g.rng.pct(40) {
            if let Some(&f) = free.next() {
                emit_free(g, f, &mut out);
            }
        }
    }
    for b in md.impls.iter().filter(|b| w.adt(b.adt).module != m) {
        imp(g, b, &mut out);
    }
    for b in md.timpls.iter().filter(|b| w.adt(b.adt).module != m) {
        g.trait_impl(b, &text, &mut out);
    }
    for &f in free {
        emit_free(g, f, &mut out);
    }
    out.push_str(&g.x.text);
    out.push_str(&g.drivers(budget));
    if w.real() {
        let macros = g.macro_text();
        if !macros.is_empty() {
            out.insert_str(uses, &format!("\n{macros}"));
        }
        out.insert_str(uses, &g.trait_uses());
    }
    s.text = out;
}

fn nest(w: &World, texts: &[String], m: usize, depth: usize, out: &mut String) {
    // Bodies of modules are not indented, so that lines have the length they would have in separate files.
    let _ = depth;
    let mut at_start = true;
    let line = |out: &mut String, l: &str| {
        out.push_str(l);
        out.push('\n');
    };
    if m > 0 {
        for l in texts[m].lines() {
            // Inner doc comments and `use` stay first; the rest follows.
            line(out, l);
            at_start = false;
        }
    }
    let _ = at_start;
    for &c in &w.mods[m].children {
        let vis = if m == 0 { "" } else { "pub " };
        out.push('\n');
        line(out, &format!("{vis}mod {} {{", w.mods[c as usize].name));
        nest(w, texts, c as usize, depth + 1, out);
        line(out, "}");
    }
}

fn threads() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get()).min(5)
}

pub fn program(cfg: Cfg) -> String {
    let seed = cfg.seed;
    let w = World::plan(cfg);
    let sh = Shared {
        cost: w.fns.iter().map(|_| AtomicU64::new(0)).collect(),
        called: w.fns.iter().map(|_| AtomicBool::new(false)).collect(),
    };
    // Constructors only call constructors of earlier types.
    if w.real() {
        w.real_ctor_costs(&sh.cost);
    }
    for a in w.adts.iter().filter(|_| !w.real()) {
        let c = a.variants.iter().map(|v| v.fields.iter().map(|f| match f.ty {
            Ty::Adt(x) => sh.cost[w.adt(x).ctor as usize].load(Relaxed),
            _ => 3,
        }).sum::<u64>()).max().unwrap_or(0);
        sh.cost[a.ctor as usize].store(c + 10, Relaxed);
    }
    let slots: Vec<Mutex<Slot>> = (1..w.mods.len())
        .map(|m| Mutex::new(Slot { gen: Gen::new(&w, &sh, m as u32), fns: vec![], text: String::new() }))
        .collect();
    // Big modules first would balance better, but the queue is long enough.
    let each = |f: &(dyn Fn(&mut Slot, usize) + Sync)| {
        let next = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..threads().min(slots.len()) {
                s.spawn(|| loop {
                    let i = next.fetch_add(1, Relaxed);
                    let Some(x) = slots.get(i) else { break };
                    f(&mut x.lock().unwrap(), i);
                });
            }
        });
    };
    let publish = |s: &mut Slot| {
        for f in s.gen.called.drain(..) {
            sh.called[f as usize].store(true, Relaxed);
            sh.called[w.slot(f)].store(true, Relaxed);
        }
    };
    for level in 0..=6u8 {
        // Costs and `called` flags of other modules are read only for lower levels, i.e. earlier rounds; the
        // flags of this round are published at its end to keep the output independent of scheduling.
        each(&|s, i| {
            let md = &w.mods[i + 1];
            let all = md.free.iter().chain(md.impls.iter().flat_map(|b| &b.fns));
            let extra = w.extra(i + 1);
            for &f in all.chain(&extra) {
                let fu = w.func(f);
                if (if fu.ctor { 0 } else { fu.level + 1 }) == level {
                    let t = s.gen.function(f);
                    s.fns.push((f, t));
                }
            }
        });
        for s in &slots {
            publish(&mut s.lock().unwrap());
        }
        if w.real() {
            w.real_costs(&sh.cost);
        }
    }
    let budget = (60_000_000 / slots.len() as u64).min(2_000_000);
    each(&|s, _| assemble(s, &w, budget));
    let mut texts = vec![String::new()];
    texts.extend(slots.into_iter().map(|s| s.into_inner().unwrap().text));
    let mut out = String::with_capacity(texts.iter().map(|t| t.len() * 5 / 4).sum::<usize>() + 10_000);
    out.push_str(&format!("// Generated by minigen: seed {seed}, {} code lines, profile {}.\n", w.cfg.lines, w.cfg.profile));
    out.push_str(SUPPORT);
    if w.real() {
        out.push_str(crate::real::PRELUDE);
    }
    if w.cfg.closures {
        out.push_str(crate::body::CLOSURE_PRELUDE);
    }
    if w.cfg.drops {
        out.push_str(crate::body::DROP_PRELUDE);
    }
    if w.cfg.macros {
        out.push_str(crate::body::MACRO_PRELUDE);
        if w.cfg.drops {
            out.push_str(crate::body::MACRO_DROP_PRELUDE);
        }
        out.push_str(&crate::body::macro_root(&w));
    }
    let mut rng = crate::rng::Rng::stream(seed, 7);
    for (name, ty, max) in [("BYTES", "u8", 255), ("HALVES", "u16", 65535), ("WORDS", "u32", 65535), ("LONGS", "u64", 1 << 40), ("SIZES", "usize", 4095)] {
        out.push_str(&format!("\npub static {name}: [{ty}; 64] = ["));
        for i in 0..64 {
            out.push_str(if i % 8 == 0 { "\n    " } else { " " });
            out.push_str(&format!("{},", rng.range(0, max)));
        }
        out.push_str("\n];\n");
    }
    nest(&w, &texts, 0, 0, &mut out);
    out.push_str("\nfn main() {\n    let seed = hide(1);\n");
    for &c in &w.mods[0].children {
        out.push_str(&format!("    {}::run_all(seed);\n", w.mods[c as usize].name));
    }
    if w.cfg.drops {
        out.push_str("    print_hex(owning::traced());\n    print_hex(owning::live());\n");
    }
    out.push_str("}\n");
    out
}
