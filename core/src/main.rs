// Who may use `unsafe`: these files, by DECISIONS.md, 28 December. In all others the compiler refuses it, and it also
// says if one of these needs it no more. `tools/idiom.py --new` refuses a branch that allows it in another place.
#![deny(unsafe_code, unfulfilled_lint_expectations)]

// What the system, the processor and the allocator ask for.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[expect(unsafe_code)]
mod crash;
#[expect(unsafe_code)]
mod heap;
#[expect(unsafe_code)]
mod sha;
#[expect(unsafe_code)]
mod system;

// Until the design of ownership replaces them.
#[expect(unsafe_code)]
mod memory;
#[expect(unsafe_code)]
mod par;
#[expect(unsafe_code)]
mod plain;
#[expect(unsafe_code)]
mod shared;
#[expect(unsafe_code)]
mod told;
#[expect(unsafe_code)]
mod util;
#[expect(unsafe_code)]
mod zeroed;

// Exceptions, which are to go.
#[expect(unsafe_code)]
mod finished;
#[expect(unsafe_code)]
mod ir;

mod arm64;
mod arrays;
mod asm;
mod asm_arm;
mod asm_att;
mod asm_avx;
mod asm_x86;
mod attr;
mod attrform;
mod attributes;
mod back;
mod blame;
mod bodies;
mod brackets;
mod cabi;
mod cases;
mod ceval;
mod cfg;
mod cg;
mod change;
mod checkcfg;
mod closures;
mod codes;
mod collect;
mod column;
mod compile;
mod conversions;
mod decls;
mod derives;
mod drive;
mod entry;
mod excerpt;
mod expansions;
mod growing;
mod helps;
mod implementers;
mod impls;
mod importable;
mod instances;
mod internal;
mod invocation;
mod numbers;
mod overlaps;
mod recover;
mod report;
mod requires;
mod stdnames;
mod structs;
/// Elsewhere a crash explains nothing.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod crash {
    pub fn explain(_: &[String]) {}
    pub fn look_up(_: &str) {}
    pub fn tell_known() -> bool {
        false
    }
    pub fn leave(code: i32) -> ! {
        std::process::exit(code)
    }
}
mod around;
mod assoc;
mod atoms;
mod builtin;
mod calls;
mod crowd;
mod ctypes;
mod cycles;
mod dead;
mod discriminants;
mod distance;
mod dump;
mod edits;
mod elf;
mod enter;
mod fail;
mod features;
mod fields;
mod flat;
mod fx;
mod glob;
mod heads;
mod ids;
mod image;
mod imports;
mod inline;
mod insts;
mod itemattrs;
mod jitter;
mod jobs;
mod json;
mod keeper;
mod keeps;
mod keys;
mod keywords;
mod known;
mod labels;
mod layout;
mod layouts;
mod lenient;
mod lex;
mod life;
mod limits;
mod lines;
mod link;
mod linkargs;
mod linknames;
mod lint;
mod load;
mod lookup;
mod mac;
mod macho;
mod madetext;
mod malformed;
mod marks;
mod mention;
mod metavars;
mod mistakes;
mod needsdrop;
mod neon;
mod nudge;
mod objs;
mod offsets;
mod op;
mod opt;
mod opts;
mod order;
mod origins;
mod other_type;
mod outlive;
mod placeholders;
mod places;
mod pm;
mod pre;
mod realstd;
mod reflect;
mod side;
mod traits;
mod typenames;
mod types;
mod vecs;
mod whose;
#[rustfmt::skip] // generated
mod routines;
mod project;
mod simdcheck;
mod similar;
mod similar_macros;
mod sizeless;
mod spans;
mod spelled;
mod spelling;
mod sse;
mod stability;
mod stdpack;
mod stores;
mod symbols;
mod target;
mod transmute;
#[rustfmt::skip] // generated
mod unicode;
mod definitions;
mod follow;
mod forms;
mod front;
mod uncalled;
mod undefined;
mod unimplemented;
mod unmet;
mod unstable;
mod unwind;
mod used;
mod v128;
mod verify;
mod visible;
mod waits;
mod walk;
mod wasm;
mod wasmlink;
mod today;
mod today_text;
mod wanted;
mod why;
mod wording;
mod words;
mod x64;

use compile::compile;
use drive::drive;
use glob::*;
use image::Crate;
use load::X0;
use par::par;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

#[global_allocator]
static HEAP: heap::Global = heap::Global;

fn main() {
    #[cfg(target_os = "linux")]
    system::no_page();
    internal::listen();
    // See project.rs. Not for the compilers that make the images of the library.
    let tree = std::env::var("DERUST_TREE").ok();
    std::env::remove_var("DERUST_TREE");
    let world = std::env::var("DERUST_WORLD").ok();
    std::env::remove_var("DERUST_WORLD");
    keeper::serve();
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if world.is_none() && tree.is_none() && front::is_for_project(&args) {
        std::process::exit(front::run(&args));
    }
    // The library is that for the crates of the project, which say what they are made for.
    if let Some(target) = world.as_ref().and_then(|plan| project::target_of(plan)) {
        if !args.iter().any(|a| a.starts_with("--target")) {
            args.extend(["--target".into(), target]);
        }
    }
    let args: &'static [String] = args.leak();
    crash::explain(args);
    #[cfg(target_os = "linux")]
    if args.len() > 16 {
        system::many_files();
    }
    let o = opts::parse(args);
    image::look_in(&o.dirs);
    // Never unwind, drop or free anything on the way out.
    let code = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || -> i32 {
            par::low(64 << 20);
            let mut c = 0;
            for _ in 0..o.reps {
                c = match (&world, &tree) {
                    (Some(p), _) => project::run(p, &o, true),
                    (_, Some(p)) => project::run(p, &o, false),
                    _ => drive(&o),
                };
            }
            opts::end_of_report();
            wanted::tell();
            std::process::exit(internal::tell(c))
        })
        .unwrap()
        .join()
        .unwrap_or_else(|payload| {
            // An error that nobody waited for: it is told, without its place.
            if let Some(error) = payload.downcast_ref::<fail::CompileError>() {
                eprintln!("error: {}", error.msg);
                return 101;
            }
            // A crash beside errors that are known, which nobody caught either.
            internal::tell(crash::tell_known() as i32)
        });
    std::process::exit(code);
}

/// Sets the prelude to that of `edition`.
pub fn prelude_of(g: &G, edition: &str) {
    let m = |m: ModId, n: &str| {
        let found = g.lookup(m, g.syms.find(n)?, 0);
        (di(found) != 0).then(|| ModId::of(found))
    };
    let list = |root: ModId| {
        let all = m(root, "prelude")?;
        Some(["rust_2015", "rust_2018", "rust_2021", "rust_2024"].map(|x| m(all, x)))
    };
    if let Some(l) = list(g.core.peek().first) {
        for (i, m) in l.into_iter().enumerate() {
            g.prelc[i].set(m);
            g.prels[i].set(m);
        }
    }
    // The real std is a crate of its own.
    let std = g.names.get(ModId::TOP, lex::s::STD).ty;
    if std.is_some() && ModId::of(std) != g.core.peek().first {
        if let Some(l) = list(ModId::of(std)) {
            for (i, m) in l.into_iter().enumerate() {
                g.prels[i].set(m);
            }
        }
    }
    // It says `no_std` and brings in its own.
    if std == g.root.peek().def() {
        g.mac.feats.remove(Feature::NoStd);
    }
    g.prel
        .put(if g.feat(Feature::NoStd) { &g.prelc } else { &g.prels }[edition_ix(edition)].peek());
    let is_there = g.prelc[3].peek().is_some();
    g.intrm.put(is_there.then(|| m(g.core.peek().first, "intrinsics")).flatten());
}

/// `--library`: this crate is a part of the real library (alloc, std, or what they stand on), which may do what others
/// may not.
pub static INSIDE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[inline]
pub fn inside() -> bool {
    INSIDE.load(std::sync::atomic::Ordering::Relaxed)
}

/// May this crate have unstable features? Not with a stable rustc, which we are, unless `RUSTC_BOOTSTRAP` is 1 or names
/// the crate as `--crate-name` does.
pub static UNSTABLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Prints the time since the previous call when SUBT is set (profiling aid).
pub fn subt(n: &str) {
    static L: Mutex<Option<Instant>> = Mutex::new(None);
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("SUBT").is_some()) {
        return;
    }
    let now = Instant::now();
    if let Some(t) = L.lock().unwrap().replace(now) {
        eprintln!("    {n} {:.2}", (now - t).as_secs_f64() * 1e3);
    }
}
