//! Writes wasm modules, directly from the code that `wasm.rs` has made, and has the runtime that goes with them.
//!
//! Three kinds of numbers go into the code only here, as nobody knows them before:
//!
//! - of fns (`Numbers`): imports, the few fns that the linker makes (`OWN`), then all others in the order of the code;
//! - of table slots (`Table`): what a fn pointer is;
//! - addresses (`Memory`): first the stack, which grows down, so that an overflow traps; then data, zeros, heap.
//!
//! wasm has numbers of any length, and the code has room for the longest. `shrink` writes each as short as it can be,
//! once to learn how long all is and once more, by several threads, into the module.
use crate::{cg::*, glob::*, link::*, util::*, wasm::*};
use std::{
    collections::HashMap,
    ops::Range,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

/// How large the stack is, unless `-z stack-size=` says it. The data comes behind it, on a page.
const STACK: usize = 1 << 20;
/// Memory is counted in these.
const PAGE: usize = 65536;

/// Numbers of the sections, in their order.
mod sect {
    pub const TYPE: u8 = 1;
    pub const IMPORT: u8 = 2;
    pub const FUNCTION: u8 = 3;
    pub const TABLE: u8 = 4;
    pub const MEMORY: u8 = 5;
    pub const GLOBAL: u8 = 6;
    pub const EXPORT: u8 = 7;
    pub const ELEMENT: u8 = 9;
    pub const CODE: u8 = 10;
    pub const DATA: u8 = 11;
}

/// What is imported or exported.
mod kind {
    pub const FN: u8 = 0;
    pub const MEMORY: u8 = 2;
    pub const GLOBAL: u8 = 3;
}

mod op {
    pub const UNREACHABLE: u8 = 0;
    pub const IF: u8 = 0x04;
    pub const END: u8 = 0x0b;
    pub const CALL: u8 = 0x10;
    pub const LOCAL_GET: u8 = 0x20;
    pub const LOCAL_SET: u8 = 0x21;
    pub const GLOBAL_GET: u8 = 0x23;
    pub const MEMORY_SIZE: u8 = 0x3f;
    pub const MEMORY_GROW: u8 = 0x40;
    pub const I32_CONST: u8 = 0x41;
    pub const I64_CONST: u8 = 0x42;
    /// Followed by one of the next two.
    pub const MORE: u8 = 0xfc;
    pub const MEMORY_COPY: u8 = 10;
    pub const MEMORY_FILL: u8 = 11;
}

/// The type `i32`; `i64`, `f32` and `f64` are the numbers below it, in the order of `wasm::I32` and the others.
const TYPE_I32: u8 = 0x7f;
const TYPE_FN_REF: u8 = 0x70;
/// Begins the type of a fn.
const TYPE_FN: u8 = 0x60;
/// An `if` that has no value.
const NO_VALUE: u8 = 0x40;

const RT: &str = include_str!("wasmrt.rs");

/// The crate of the library with what wasm lacks: `CRATE`. Its fns are C's, but for those that only it calls.
pub fn library(t: &crate::target::Target) -> String {
    let l: Vec<&str> = RT.split("//---").collect();
    let parts = if t.name == "wasm32-wasip1" {
        vec![l[0], l[1], l[2], l[3], include_str!("wasi/libc.rs")]
    } else {
        vec![l[0], l[1], l[3]]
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
fn of_library(g: &G) -> Range<usize> {
    let Some(i) = g.crates.iter().position(|c| c.name == CRATE && c.metadata == "std") else {
        return 0..0;
    };
    // In a project other crates have rows between those of the library and those of this one.
    let end = if g.win.no == 0 {
        g.base.fns.row()
    } else {
        crate::shared::ground_len(g.fns.table)
    };
    let first = |m: u32| {
        let (mut a, mut b) = (NBF.row(), end);
        while a < b {
            let c = (a + b) / 2;
            if g.fns[FnId::new(c)].module < m {
                a = c + 1;
            } else {
                b = c;
            }
        }
        a
    };
    first(g.crates[i].root)..g.crates.get(i + 1).map_or(end, |c| first(c.root))
}

/// A panic is nothing but a trap.
fn quiet(g: &G) -> bool {
    !g.loud && g.aborts
}

/// What `link` calls of that crate: always, if `help` is `None`, or because code refers to that one of `HELP`.
pub fn roots(g: &G, help: Option<usize>) -> Vec<FnId> {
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
        .map(FnId::new)
        .filter(|&f| g.fns[f].has_body() && l.contains(&g.link_name(&g.fns[f])))
        .collect()
}
/// The fns that the linker makes, by their places in `OWN`.
mod own {
    pub const TRAP: usize = 0;
    pub const START: usize = 1;
    pub const MEMORY_GROW: usize = 2;
    pub const MEMORY_SIZE: usize = 3;
    pub const HEAP_BASE: usize = 4;
    pub const MEMORY_COPY: usize = 5;
    pub const MEMORY_FILL: usize = 6;
    pub const OVERFLOW: usize = 7;
    pub const STOP: usize = 8;
}

/// Their names, for the runtime, which calls them, and for `-g`.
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

/// `Reloc::target` for wasm.
enum Target {
    /// Calls a fn or an instance.
    Code(CodeRef),
    Object(usize),
    /// Calls that one of `HELP`.
    Help(usize),
    /// The type of an indirect call, a place in `Wasm::isigs`.
    Signature(usize),
    /// The table slot of a fn or an instance.
    Address(CodeRef),
}

impl Target {
    #[inline(always)]
    fn of(target: u32) -> Target {
        const SIGNATURE: u32 = RSIG & !RPANIC;
        match RelocTarget::of(target) {
            RelocTarget::Code(x) => Target::Code(x),
            RelocTarget::Object(x) => Target::Object(x),
            RelocTarget::Routine(x) if x & SIGNATURE != 0 => Target::Signature((x & !SIGNATURE) as usize),
            RelocTarget::Routine(x) => Target::Help(x as usize),
            RelocTarget::Address(x) => Target::Address(x),
        }
    }
}

/// Appends `v` as a number without a sign.
fn leb(o: &mut Vec<u8>, mut v: usize) {
    while v > 127 {
        o.push(v as u8 | 128);
        v >>= 7;
    }
    o.push(v as u8);
}

/// Appends `i32.const v`.
fn i32_const(o: &mut Vec<u8>, v: usize) {
    o.push(op::I32_CONST);
    let mut v = v as i64;
    while !(-64..64).contains(&v) {
        o.push(v as u8 | 128);
        v >>= 7;
    }
    o.push(v as u8 & 127);
}

/// Appends section `id`, a list of `n` things that `body` has.
fn section(o: &mut Vec<u8>, id: u8, n: usize, body: &[u8]) {
    let mut count = vec![];
    leb(&mut count, n);
    o.push(id);
    leb(o, count.len() + body.len());
    o.extend(&count);
    o.extend(body);
}

fn str(o: &mut Vec<u8>, s: &str) {
    leb(o, s.len());
    o.extend(s.as_bytes());
}

/// The crate with the runtime.
struct Runtime<'g> {
    g: &'g G,
    fns: Range<usize>,
}

impl Runtime<'_> {
    /// Its fn `name`, if it has one with a body.
    fn find(&self, name: &str) -> Option<FnId> {
        let g = self.g;
        self.fns
            .clone()
            .map(FnId::new)
            .find(|&f| g.fns[f].has_body() && g.link_name(&g.fns[f]) == name)
    }
}

/// The numbers of fns.
struct Numbers<'g> {
    /// Names, as in `G::link_name`, and one of the fns that declare each.
    imports: Vec<(&'g str, FnId)>,
    /// The number of each fn in `G::fns`, or 0. Nobody asks for that of the first import.
    of_fn: Vec<u32>,
    /// That of the first fn in each batch.
    of_batch: Vec<u32>,
    /// `Order::batch_of`: the batch of each instance.
    batch_of: Vec<u32>,
    /// The signatures of all behind `OWN`.
    sigs: Vec<Sig>,
    /// Fns from outside that only code calls which never runs. A module does not start if an import does not exist, but
    /// a call needs a fn of the right type: these come last and only trap.
    missing: Vec<FnId>,
}

impl<'g> Numbers<'g> {
    /// `declared`: the fns of `extern` blocks, `reached`: those of them that code calls which may run. `ours`: so many
    /// of the batches are of fns of this crate.
    fn new(
        g: &'g G,
        cgs: &[Wasm],
        o: &mut Order,
        ours: usize,
        places: &VArr<FnPlace, FnId>,
        runtime: &Runtime,
        code_objects: &[(u32, CodeRef)],
        (declared, reached): (&[FnId], &[FnId]),
    ) -> Self {
        let name = |f: FnId| g.link_name(&g.fns[f]);
        let outside: Vec<FnId> = declared
            .iter()
            .copied()
            .filter(|&f| runtime.find(name(f)).is_none() && !OWN.contains(&name(f)))
            .collect();
        // Unlike elsewhere, a call only works with the types that the fn has.
        let mut seen: HashMap<&str, Sig> = HashMap::new();
        let clash: Vec<FnId> = declared
            .iter()
            .copied()
            .filter(|&f| {
                g.fns[f].cabi && {
                    let n = name(f);
                    let sig = imported(g, f);
                    sig != *seen.entry(n).or_insert_with(|| {
                        let real = runtime.find(n).map(|f| imported(g, f));
                        real.or_else(|| OWN.iter().position(|x| *x == n).map(|i| OWNSIG[i]))
                            .unwrap_or(sig)
                    })
                }
            })
            .collect();

        let (mut imports, mut missing, mut of_fn) = (vec![], vec![], vec![0u32; g.fns.len()]);
        if !outside.is_empty() || !clash.is_empty() {
            let used = used_fns(g, cgs, o, code_objects);
            for &f in clash.iter().filter(|f| used[f.row()]) {
                fail(
                    g.fns[f].sig,
                    format!("`{}` has another signature elsewhere, or in the library: not possible on wasm", name(f)),
                );
            }
            for &f in outside.iter().filter(|f| used[f.row()]) {
                if reached.len() < declared.len() && !reached.contains(&f) && !g.in_lib(g.fns[f].module) {
                    missing.push(f);
                    continue;
                }
                let i = imports.iter().position(|x: &(&str, FnId)| x.0 == name(f)).unwrap_or_else(|| {
                    imports.push((name(f), f));
                    imports.len() - 1
                });
                of_fn[f.row()] = i as u32;
            }
        }

        let first_own = imports.len() as u32;
        let mut sigs: Vec<Sig> = vec![];
        let mut of_batch = Vec::with_capacity(o.batches.len());
        for (i, b) in o.batches.iter().enumerate() {
            let first = first_own + (OWN.len() + sigs.len()) as u32;
            of_batch.push(first);
            if i < ours {
                let coded = b.fns().filter(|f| {
                    let x = &g.fns[*f];
                    x.has_body() && x.np == 0 && places[*f].batch().is_some()
                });
                for (n, f) in coded.enumerate() {
                    of_fn[f.row()] = first + n as u32;
                }
            }
            sigs.extend(fns_in(cgs, b).iter().map(|f| f.1));
        }
        for &f in &missing {
            of_fn[f.row()] = first_own + (OWN.len() + sigs.len()) as u32;
            sigs.push(imported(g, f));
        }

        // Fns that have the number of another: of their instance, or of what they declare.
        for &f in g.lates.lock().unwrap().iter().chain(&o.fns_of_image) {
            if let Where::Instance(i) = places[f].get() {
                of_fn[f.row()] = of_batch[o.batch_of[i as usize] as usize];
            }
        }
        for &f in declared {
            if let Some(x) = runtime.find(name(f)) {
                of_fn[f.row()] = of_fn[x.row()];
            } else if let Some(i) = OWN.iter().position(|x| *x == name(f)) {
                of_fn[f.row()] = first_own + i as u32;
            }
        }
        // What each declaration is for this program: in a project that is not in the row of the fn, which is for all.
        for f in g.connected.keys().filter_map(|declared| declared.as_fn()) {
            if let Some(same) = g.meant(f) {
                of_fn[f.row()] = of_fn[same.row()];
            }
        }
        if g.direct.peek().bits() == u32::MAX && g.win.no == 0 {
            for f in (NBF.row()..g.fns.len()).map(FnId::new) {
                let x = &g.fns[f];
                if let Some(same) = x.code.same().filter(|_| x.intr == 0) {
                    of_fn[f.row()] = of_fn[same.row()];
                }
            }
        }
        Numbers {
            imports,
            of_fn,
            of_batch,
            batch_of: std::mem::take(&mut o.batch_of),
            sigs,
            missing,
        }
    }

    /// Of a fn or an instance.
    #[inline(always)]
    fn code(&self, code: CodeRef) -> u32 {
        match code.as_instance() {
            Some(i) => self.of_batch[self.batch_of[i as usize] as usize],
            None => self.of_fn[code.bits() as usize],
        }
    }

    /// Of that one of `OWN`.
    fn own(&self, i: usize) -> u32 {
        (self.imports.len() + i) as u32
    }

    /// How many fns have code.
    fn coded(&self) -> usize {
        OWN.len() + self.sigs.len()
    }
}

/// Which fns the code calls or takes the address of. Instances are not looked at.
fn used_fns(g: &G, cgs: &[Wasm], o: &Order, code_objects: &[(u32, CodeRef)]) -> Vec<bool> {
    let mut used = vec![false; g.fns.len()];
    let mut mark = |code: CodeRef| {
        if let Some(f) = code.as_fn() {
            used[f.row()] = true;
        }
    };
    for b in &o.batches {
        for r in b.relocs(cgs) {
            if let Target::Code(x) | Target::Address(x) = Target::of(r.target) {
                mark(x);
            }
        }
    }
    code_objects.iter().for_each(|x| mark(x.1));
    used
}

/// The fns in the code of `b`: where each begins, and its signature.
fn fns_in<'a>(cgs: &'a [Wasm], b: &Batch) -> &'a [(u32, Sig)] {
    let l = &cgs[b.worker as usize].fns;
    &l[l.partition_point(|f| f.0 < b.start)..l.partition_point(|f| f.0 < b.end)]
}

/// The types of fns that the module names, each once.
#[derive(Default)]
struct Types {
    list: Vec<Sig>,
    numbers: HashMap<Sig, u32>,
}

impl Types {
    fn number(&mut self, sig: Sig) -> u32 {
        *self.numbers.entry(sig).or_insert_with(|| {
            self.list.push(sig);
            self.list.len() as u32 - 1
        })
    }
}

/// The fns whose address is taken.
#[derive(Default)]
struct Table {
    /// Slot 1 and those behind it. Slot 0 stays empty, as no fn pointer is null.
    fns: Vec<u32>,
    slots: HashMap<u32, u32>,
}

impl Table {
    /// The slot of the fn with number `f`.
    fn enter(&mut self, f: u32) -> u32 {
        *self.slots.entry(f).or_insert_with(|| {
            self.fns.push(f);
            self.fns.len() as u32
        })
    }
}

/// Statics that only the linker can give a value, as it says something about memory. No other one can come from
/// outside.
#[derive(Clone, Copy, PartialEq)]
enum End {
    Data,
    HeapStart,
    /// Of the memory that the module begins with.
    Heap,
}

impl End {
    fn named(name: &str) -> Option<End> {
        match name {
            "__data_end" => Some(End::Data),
            "__heap_base" => Some(End::HeapStart),
            "__heap_end" => Some(End::Heap),
            _ => None,
        }
    }
}

/// Where objects are in memory.
struct Memory {
    /// The address of each object; for one that stands for a fn its table slot.
    object_at: Vec<u32>,
    /// Data begins where the stack does, as that grows down.
    stack: usize,
    data_end: usize,
    /// Behind the zeros, which are not in the file.
    heap: usize,
}

impl Memory {
    /// Places all that has no address yet: the statics and constants of the source, and `literals`. `ends` are the
    /// objects with an address in them that is known only at the end, and have no bytes.
    fn place(g: &G, mut object_at: Vec<u32>, stack: usize, ends: &[(usize, End)], literals: &[usize]) -> Memory {
        let (start, made) = (g.base.objs as usize, g.nstr1.peek() as usize);
        let all = || (start..made).chain(literals.iter().copied());
        let mut at = stack;
        for x in ends {
            object_at[x.0] = at as u32;
            at += 4;
        }
        // Not to be placed: they get the address of the first.
        let same = equal_constants(g, all());
        for x in &same {
            object_at[x.0] = 1;
        }
        let mut zeros = vec![];
        for i in all() {
            let o = g.ob(i);
            if object_at[i] != 0 {
                continue;
            }
            if o.nowhere() {
                object_at[i] = o.align;
                continue;
            }
            if (i < made || o.var) && is_large_zero(o) {
                zeros.push(i);
                continue;
            }
            at = align_up(at, o.align.max(1) as usize);
            object_at[i] = at as u32;
            at += o.bytes.len();
        }
        let data_end = at;
        for i in zeros {
            at = align_up(at, g.ob(i).align.max(16) as usize);
            object_at[i] = at as u32;
            at += g.ob(i).bytes.len();
        }
        for (i, first) in same {
            object_at[i] = object_at[first];
        }
        let heap = align_up(at, 16);
        if heap > 0x7fff_0000 {
            fail(0, "program too large");
        }
        Memory { object_at, stack, data_end, heap }
    }

    fn end(&self, end: End) -> usize {
        match end {
            End::Data => self.data_end,
            End::HeapStart => self.heap,
            End::Heap => self.heap.next_multiple_of(PAGE),
        }
    }

    /// The objects with bytes in the module.
    fn data(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        // Not all of `g.objs`: the names of instances with constants in them, `f::<{ S { a: 1 } }>`, may have made more
        // since.
        let l = self.object_at.iter().map(|x| *x as usize).enumerate();
        l.filter(|x| (self.stack..self.data_end).contains(&x.1))
    }
}

/// How the program starts.
struct Start {
    wasi: bool,
    /// There is a `main` that `_start` or, without WASI, `main` calls.
    main: bool,
    /// That goes through `lang_start` of the real std.
    real: bool,
}

/// Writes the module: where it is, and how long.
pub fn link(
    g: &G,
    cgs: &[Wasm],
    batches: &[Batch],
    fnpos: &VArr<FnPlace, FnId>,
    mut o: Order,
    threads: usize,
) -> (*mut u8, usize) {
    if let Some(f) = native_libs(g, &|_| None).archives.first() {
        fail(0, format!("unsupported: linking the static library `{f}` for wasm"));
    }
    let stack = g.orders.link.stack;
    let stack = stack.map_or(STACK, |n| (n as usize).next_multiple_of(4096));
    let code_objects = std::mem::take(&mut o.code_objects);
    let runtime = Runtime { g, fns: of_library(g) };

    let declared = externs(g, &o, true);
    let mut reached = declared.clone();
    drop_dead_imports(g, cgs, &o, fnpos, &code_objects, &mut reached);
    let named = if g.opt.has(crate::opt::INLINE) {
        merge(g, cgs, fnpos, batches.len(), &mut o)
    } else {
        vec![]
    };
    let ends = linker_statics(g, cgs, &o);

    let asked = (&declared[..], &reached[..]);
    let numbers = Numbers::new(g, cgs, &mut o, batches.len(), fnpos, &runtime, &code_objects, asked);
    // Whoever runs the module gives it what `#[link(wasm_import_module = "..")]` says. Of others nobody knows.
    let is_open = |x: &&(&str, FnId)| !x.0.contains('\0') && !runtime.fns.contains(&x.1.row());
    let open: Vec<&str> = numbers.imports.iter().filter(is_open).map(|x| x.0).collect();
    if !open.is_empty() {
        // To say who refers to them.
        o.batch_of = numbers.batch_of.clone();
        crate::undefined::report(g, &crate::undefined::Code { cgs, order: &o, places: fnpos }, &open);
    }
    let Order { batches: all, literals, .. } = o;
    let helps = HELP.map(|name| {
        let name = if name == "__panic" && quiet(g) { "__trap" } else { name };
        match OWN.iter().position(|own| *own == name) {
            Some(i) => numbers.own(i),
            None => runtime.find(name).map_or(0, |f| numbers.of_fn[f.row()]),
        }
    });

    let mut types = Types::default();
    let import_types: Vec<u32> = numbers.imports.iter().map(|i| types.number(imported(g, i.1))).collect();
    let mut fn_types = vec![];
    for sig in OWNSIG.iter().chain(&numbers.sigs) {
        leb(&mut fn_types, types.number(*sig) as usize);
    }

    // Slots in the order of the code, first those for objects: threads made these, those for vtables in any order.
    let (mut table, mut object_at) = (Table::default(), vec![0u32; g.objs.len()]);
    let mut l: Vec<_> = code_objects
        .iter()
        .filter(|x| match x.1.as_instance() {
            Some(i) => numbers.batch_of[i as usize] != u32::MAX,
            None => fnpos[FnId::at(x.1.bits())] != FnPlace::UNMADE,
        })
        .map(|x| (numbers.code(x.1), x.0))
        .collect();
    l.sort_by_key(|x| x.0);
    for (f, object) in l {
        object_at[object as usize] = table.enter(f);
    }
    // For each worker the types that its indirect calls name.
    let mut call_types: Vec<Vec<u32>> = cgs.iter().map(|c| vec![NONE; c.isigs.len()]).collect();
    for b in &all {
        let worker = b.worker as usize;
        for r in b.relocs(cgs) {
            match Target::of(r.target) {
                Target::Address(x) => {
                    table.enter(numbers.code(x));
                }
                Target::Signature(i) if call_types[worker][i] == NONE => {
                    call_types[worker][i] = types.number(cgs[worker].isigs[i]);
                }
                _ => {}
            }
        }
    }
    let memory = Memory::place(g, object_at, stack, &ends, &literals);

    // ---- all that is in front of the code
    let mut o = b"\0asm\x01\0\0\0".to_vec();
    type_section(&mut o, &types.list);
    import_section(&mut o, &numbers.imports, &import_types, &runtime);
    section(&mut o, sect::FUNCTION, numbers.coded(), &fn_types);
    if !table.fns.is_empty() {
        let mut s = vec![TYPE_FN_REF, 1];
        // At least and at most so many slots.
        for _ in 0..2 {
            leb(&mut s, table.fns.len() + 1);
        }
        section(&mut o, sect::TABLE, 1, &s);
    }
    let mut s = vec![0];
    leb(&mut s, memory.heap.div_ceil(PAGE));
    section(&mut o, sect::MEMORY, 1, &s);
    // Those of `HELP` that say where a panic comes from are made once, for programs that tell it; those without
    // messages have the globals for them too.
    let told =
        g.loud || (0..g.insts.len()).any(|i| numbers.batch_of[i] != u32::MAX && routine_of(g.inst(i).f).is_some());
    let exported = global_section(g, &mut o, &memory, told);

    let out = g.exported();
    let main = g.main.peek().is_some();
    let wasi = g.target.name == "wasm32-wasip1";
    let start = Start {
        wasi,
        // Without WASI, whoever calls `main` gets the number. Unless a fn of the program has that name, with
        // `#![no_main]`.
        main: main && (wasi || !out.iter().any(|&f| g.export_name(f) == "main")),
        real: main && g.real_std("rt", "lang_start", 1).is_some(),
    };
    export_section(g, &mut o, &exported, &out, &numbers, &start);
    if !table.fns.is_empty() {
        let mut s = vec![0];
        i32_const(&mut s, 1);
        s.push(op::END);
        leb(&mut s, table.fns.len());
        for f in &table.fns {
            leb(&mut s, *f as usize);
        }
        section(&mut o, sect::ELEMENT, 1, &s);
    }

    // ---- how long the code is
    let mut first_code = vec![];
    leb(&mut first_code, numbers.coded());
    for i in 0..OWN.len() {
        let body = own_body(g, i, &numbers, &runtime, &start, memory.heap);
        leb(&mut first_code, body.len());
        first_code.extend(body);
    }
    let write = |i: usize, to: Option<*mut u8>| {
        let b = &all[i];
        let types = &call_types[b.worker as usize];
        shrink(&cgs[b.worker as usize], b, to, |target| match Target::of(target) {
            Target::Code(x) => (numbers.code(x), INDEX_ROOM),
            Target::Object(x) => (memory.object_at[x], ADDRESS_ROOM),
            Target::Address(x) => (table.slots[&numbers.code(x)], ADDRESS_ROOM),
            Target::Signature(x) => (types[x], INDEX_ROOM),
            Target::Help(x) => (helps[x], INDEX_ROOM),
        })
    };
    let sizes: Vec<AtomicUsize> = all.iter().map(|_| AtomicUsize::new(0)).collect();
    each_batch(threads, &long_bases(&all), |i| sizes[i].store(write(i, None), Relaxed));
    let last_code = [3, 0, op::UNREACHABLE, op::END].repeat(numbers.missing.len());
    let code: usize = sizes.iter().map(|x| x.load(Relaxed)).sum();
    o.push(sect::CODE);
    leb(&mut o, first_code.len() + code + last_code.len());
    o.extend(first_code);

    // ---- where all is in the module
    let mut bases = Vec::with_capacity(all.len());
    let mut at = o.len();
    for x in &sizes {
        bases.push(at);
        at += x.load(Relaxed);
    }
    let behind_code = at;
    let mut d = last_code;
    let data_len = memory.data_end - stack;
    if data_len > 0 {
        // One piece of data, for the address `stack`.
        let mut s = vec![1, 0];
        i32_const(&mut s, stack);
        s.push(op::END);
        leb(&mut s, data_len);
        d.push(sect::DATA);
        leb(&mut d, s.len() + data_len);
        d.extend(&s);
    }
    let data = behind_code + d.len();
    let names = if g.symbols {
        // Which code is whose: as it was before `merge`.
        let batch_of = if named.is_empty() { &numbers.batch_of } else { &named };
        name_section(g, cgs, &all, batch_of, fnpos, &numbers, threads)
    } else {
        vec![]
    };
    let behind_data = data + data_len;
    let total = behind_data + names.len();
    let img = Img({
        let p = reserve(total);
        all_used(threads, &[(p, total)]);
        p
    });

    // ---- and there it is written
    // SAFETY: inside of the `total` bytes at `img`, and no other thread writes yet.
    let put = |off: usize, b: &[u8]| unsafe {
        debug_assert!(off + b.len() <= total);
        std::ptr::copy_nonoverlapping(b.as_ptr(), img.0.add(off), b.len())
    };
    put(0, &o);
    put(behind_code, &d);
    put(behind_data, &names);
    let in_module = |address: usize| data + address - stack;
    for (i, address) in memory.data() {
        let object = g.ob(i);
        let p = in_module(address);
        put(p, &object.bytes);
        for &(at, to, add) in &object.relocs {
            put(p + at as usize, &memory.object_at[to as usize].wrapping_add(add).to_le_bytes());
        }
    }
    for &(object, end) in &ends {
        put(in_module(memory.object_at[object] as usize), &(memory.end(end) as u32).to_le_bytes());
    }
    each_batch(threads, &bases, |i| {
        let img = &img;
        // SAFETY: `sizes` has how long each batch is, so no two threads write to the same place.
        write(i, Some(unsafe { img.0.add(bases[i]) }));
    });
    (img.0, total)
}

/// The room that code has for the number of a fn or type, and for an address.
const INDEX_ROOM: u32 = 4;
const ADDRESS_ROOM: u32 = 5;

/// Where each batch would be if nothing was made shorter.
fn long_bases(all: &[Batch]) -> Vec<usize> {
    let mut at = 0;
    let next = |b: &Batch| {
        let base = at;
        at += b.size();
        base
    };
    all.iter().map(next).collect()
}

/// The objects that stand for statics of `extern` blocks.
fn linker_statics(g: &G, cgs: &[Wasm], o: &Order) -> Vec<(usize, End)> {
    let mut names = vec![];
    let l = extern_statics(g, cgs, o, &mut names);
    let end = |(object, name): (usize, usize)| {
        let end = End::named(names[name]).unwrap_or_else(|| {
            let cells = g.cells.lock().unwrap();
            let c = cells.iter().find(|c| c.0 as usize == object).unwrap().1;
            fail(
                g.consts[c].tok - 1,
                format!("undefined symbol `{}`: a wasm module cannot import a static", names[name]),
            )
        });
        (object, end)
    };
    l.into_iter().map(end).collect()
}

fn type_section(o: &mut Vec<u8>, types: &[Sig]) {
    let mut s = vec![];
    for t in types {
        s.push(TYPE_FN);
        let (result, params) = parts(*t);
        leb(&mut s, params.len());
        s.extend(params.iter().map(|t| TYPE_I32 - t));
        match result {
            0 => s.push(0),
            TWO => s.extend([2, TYPE_I32, TYPE_I32]),
            t => s.extend([1, TYPE_I32 + 1 - t as u8]),
        }
    }
    section(o, sect::TYPE, types.len(), &s);
}

fn import_section(o: &mut Vec<u8>, imports: &[(&str, FnId)], types: &[u32], runtime: &Runtime) {
    if imports.is_empty() {
        return;
    }
    let mut s = vec![];
    for (&(name, f), t) in imports.iter().zip(types) {
        // `#[link(wasm_import_module = "..")]` is in front of the name.
        let (module, name) = name.split_once('\0').unwrap_or_else(|| {
            let ours = runtime.fns.contains(&f.row());
            (if ours { "wasi_snapshot_preview1" } else { "env" }, name)
        });
        str(&mut s, module);
        str(&mut s, name);
        s.push(kind::FN);
        leb(&mut s, *t as usize);
    }
    section(o, sect::IMPORT, imports.len(), &s);
}

/// The globals: the stack pointer; if `told`, `CALLER`, `WHAT` and `WHERE`; and what `--export` asks for that is no fn.
/// Returns what of that is exported: name, kind, number.
fn global_section<'a>(g: &'a G, o: &mut Vec<u8>, memory: &Memory, told: bool) -> Vec<(&'a str, u8, usize)> {
    const CONSTANT: u8 = 0;
    const VARIABLE: u8 = 1;
    let (mut s, mut n) = (vec![], 0);
    let mut global = |variable: u8, value: usize| {
        s.extend([TYPE_I32, variable]);
        i32_const(&mut s, value);
        s.push(op::END);
        n += 1;
        n - 1
    };
    global(VARIABLE, memory.stack);
    if told {
        for _ in [CALLER, WHAT, WHERE] {
            global(VARIABLE, 0);
        }
    }
    // Fns with a name of their own are exported anyway; what is left are the names that a linker makes.
    let mut exported = vec![("memory", kind::MEMORY, 0)];
    for (name, must) in &g.orders.link.exports {
        if exported.iter().any(|x| x.0 == name) {
            continue;
        }
        let number = if name == "__stack_pointer" {
            0
        } else if let Some(end) = End::named(name) {
            global(CONSTANT, memory.end(end))
        } else if !must || g.exported().iter().any(|&f| g.export_name(f) == name) {
            continue;
        } else {
            fail(0, format!("symbol exported via --export not found: {name}"))
        };
        exported.push((name, kind::GLOBAL, number));
    }
    section(o, sect::GLOBAL, n, &s);
    exported
}

/// `others`: what is exported and no fn; `fns`: those with a name for others.
fn export_section(
    g: &G,
    o: &mut Vec<u8>,
    others: &[(&str, u8, usize)],
    fns: &[FnId],
    numbers: &Numbers,
    start: &Start,
) {
    let mut s = vec![];
    let mut export = |name: &str, kind: u8, number: usize| {
        str(&mut s, name);
        s.push(kind);
        leb(&mut s, number);
    };
    for &(name, kind, number) in others {
        export(name, kind, number);
    }
    let starts = start.main || start.wasi;
    if starts {
        let name = match start {
            Start { wasi: true, main: true, .. } => "_start",
            Start { wasi: true, .. } => "_initialize",
            _ => "main",
        };
        let number = if start.real && !start.wasi {
            numbers.of_fn[g.main.peek().unwrap().row()]
        } else {
            numbers.own(own::START)
        };
        export(name, kind::FN, number as usize);
    }
    for &f in fns {
        export(g.export_name(f), kind::FN, numbers.of_fn[f.row()] as usize);
    }
    section(o, sect::EXPORT, others.len() + starts as usize + fns.len(), &s);
}

/// The body of that one of `OWN`. What nothing leads to is not there, and not called: see `roots`.
fn own_body(g: &G, i: usize, numbers: &Numbers, runtime: &Runtime, start: &Start, heap: usize) -> Vec<u8> {
    let call = |f: &mut Vec<u8>, callee: Option<FnId>| {
        if let Some(n) = callee.map(|c| numbers.of_fn[c.row()]).filter(|n| *n != 0) {
            f.push(op::CALL);
            leb(f, n as usize);
        }
    };
    let main = g.main.peek();
    // No variables.
    let mut f = vec![0];
    match i {
        own::STOP => f.push(op::UNREACHABLE),
        // Nobody calls it: `main` is exported itself.
        own::START if start.real && !start.wasi => {}
        own::START if start.real => {
            // What `lang_start` returns is how the program ends: it is kept in a variable, one of type i32.
            f = vec![1, 1, TYPE_I32];
            call(&mut f, main);
            f.extend([op::LOCAL_SET, 0]);
            call(&mut f, runtime.find("__end"));
            f.extend([op::LOCAL_GET, 0, op::IF, NO_VALUE, op::LOCAL_GET, 0]);
            call(&mut f, runtime.find("exit"));
            f.extend([op::UNREACHABLE, op::END]);
        }
        own::START => {
            call(&mut f, main);
            call(&mut f, runtime.find("__end"));
        }
        own::TRAP | own::OVERFLOW if quiet(g) => f.push(op::UNREACHABLE),
        own::TRAP | own::OVERFLOW => {
            match runtime.find("__report").filter(|_| g.loud) {
                Some(report) => {
                    let overflow = (i == own::OVERFLOW) as u8;
                    f.extend([op::GLOBAL_GET, WHAT, op::GLOBAL_GET, WHERE]);
                    f.extend([op::I64_CONST, overflow, op::I64_CONST, 0]);
                    call(&mut f, Some(report));
                }
                None => call(&mut f, runtime.find("__panic")),
            }
            f.push(op::UNREACHABLE);
        }
        own::MEMORY_GROW => f.extend([op::LOCAL_GET, 0, op::MEMORY_GROW, 0]),
        own::MEMORY_SIZE => f.extend([op::MEMORY_SIZE, 0]),
        own::MEMORY_COPY | own::MEMORY_FILL => {
            f.extend([op::LOCAL_GET, 0, op::LOCAL_GET, 1, op::LOCAL_GET, 2, op::MORE]);
            if i == own::MEMORY_COPY {
                f.extend([op::MEMORY_COPY, 0, 0]);
            } else {
                f.extend([op::MEMORY_FILL, 0]);
            }
        }
        own::HEAP_BASE => i32_const(&mut f, heap),
        _ => unreachable!(),
    }
    f.push(op::END);
    f
}

/// The section with the names of all fns, for `-g`: imported ones, `OWN`, and those of `all`.
#[cold]
fn name_section(
    g: &G,
    cgs: &[Wasm],
    all: &[Batch],
    batch_of: &[u32],
    fnpos: &VArr<FnPlace, FnId>,
    numbers: &Numbers,
    threads: usize,
) -> Vec<u8> {
    // `symbols` tells places, which are looked up here: those that the code would have if nothing was made shorter.
    let bases = long_bases(all);
    let mut number_at = vec![];
    for (i, b) in all.iter().enumerate() {
        let place = |(k, f): (usize, &(u32, Sig))| (bases[i] as u32 + f.0 - b.start, numbers.of_batch[i] + k as u32);
        number_at.extend(fns_in(cgs, b).iter().enumerate().map(place));
    }
    let imports = numbers.imports.iter().map(|i| i.0.split_once('\0').map_or(i.0, |x| x.1));
    let first = imports.chain(OWN).enumerate();
    let mut names: Vec<(u32, Vec<u8>)> = first.map(|(i, n)| (i as u32, n.as_bytes().to_vec())).collect();
    crate::symbols::symbols(g, all, &bases, batch_of, fnpos, &[], threads).each(|p, n| {
        if let Ok(i) = number_at.binary_search_by_key(&p, |x| x.0) {
            names.push((number_at[i].1, n.to_vec()));
        }
    });
    names.sort_unstable();
    names.dedup_by_key(|x| x.0);

    let mut list = vec![];
    leb(&mut list, names.len());
    for (i, n) in &names {
        leb(&mut list, *i as usize);
        leb(&mut list, n.len());
        list.extend(n);
    }
    // A section of its own kind, `name`, with the part for fns.
    let mut body = vec![];
    str(&mut body, "name");
    body.push(1);
    leb(&mut body, list.len());
    body.extend(list);
    let mut o = vec![0];
    leb(&mut o, body.len());
    o.extend(body);
    o
}

/// Of instances with the same code only the first stays: those of a generic fn for two types with the same layout, for
/// example. The first `ours` batches have none, and those without arguments are none without the code of the image,
/// where the result has to be the same. The result: `Order::batch_of` without those that are gone.
fn merge(g: &G, cgs: &[Wasm], fnpos: &VArr<FnPlace, FnId>, ours: usize, o: &mut Order) -> Vec<u32> {
    // For each batch the one that stays in its place.
    let mut is: Vec<u32> = (0..o.batches.len() as u32).collect();
    // Where a relocation leads, by batch and not by instance: a kind and a number.
    let to = |is: &[u32], c: &Wasm, t: u32| {
        match Target::of(t) {
            Target::Code(x) | Target::Address(x) => {
                let instance = x.as_instance().or_else(|| match fnpos[FnId::at(x.bits())].get() {
                    // One of an image that is named as itself.
                    Where::Instance(i) => Some(i),
                    _ => None,
                });
                match instance {
                    Some(i) => (t >> 30, is[o.batch_of[i as usize] as usize] as u64),
                    None => ((t >> 30) + 5, x.bits() as u64),
                }
            }
            // Workers have their own numbers for signatures.
            Target::Signature(i) => (4, c.isigs[i]),
            Target::Object(_) | Target::Help(_) => ((t >> 30) + 5, (t & 0x3fff_ffff) as u64),
        }
    };
    let relocs = |b: &Batch| b.relocs(cgs);
    let code = |b: &Batch| cgs[b.worker as usize].code().part(b.start as usize, b.end as usize);
    let sigs = |b: &Batch| fns_in(cgs, b).iter().map(|f| f.1);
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
            let x = g.inst(i);
            able[*p as usize] = *p as usize >= ours && x.f.as_fn().is_none_or(|f| f < NBF || g.fns[f].np != 0);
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
        (ours..o.batches.len())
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
    // The new number of each batch.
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
    let old = |at: u32| c.code().byte(at as usize);
    let unsigned = |v: u32| (32 - (v | 1).leading_zeros()).div_ceil(7);
    // What an address needs, as a signed number.
    let short = |v: u32, n: u32| {
        if n == INDEX_ROOM {
            unsigned(v)
        } else {
            (33 - (v ^ (v as i32 >> 31) as u32).leading_zeros()).div_ceil(7)
        }
    };
    let relocs = &c.relocs()[b.first_reloc as usize..b.end_reloc as usize];
    let x = c.fns.partition_point(|f| f.0 < b.start);
    let y = x + c.fns[x..].iter().take_while(|f| f.0 < b.end).count();
    // How much is written, and the next relocation.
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
        // The size is in front of the body, as a number that is made shorter too.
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
                    std::ptr::copy_nonoverlapping(
                        c.code().part(from as usize, r.at as usize).as_ptr(),
                        to.add(at),
                        (r.at - from) as usize,
                    );
                }
                at += (r.at - from) as usize;
                number(to, &mut at, v, short(v, z));
                from = r.at + z;
            }
            unsafe {
                std::ptr::copy_nonoverlapping(
                    c.code().part(from as usize, end as usize).as_ptr(),
                    to.add(at),
                    (end - from) as usize,
                );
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
