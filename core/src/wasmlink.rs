//! Writes wasm modules, directly from the code that `wasm.rs` has made, and has the runtime that goes with them.
//!
//! Three kinds of numbers go into the code only here, as nobody knows them before:
//!
//! - of fns (`FnNumbers`): imports, the few fns that the linker makes (`OWN`), then all others in the order of the
//!   code;
//! - of table slots (`FnTable`): what a fn pointer is;
//! - addresses (`Memory`): first the stack, which grows down, so that an overflow traps; then data, zeros, heap.
//!
//! wasm has numbers of any length, and the code has room for the longest. `shrink` writes each as short as it can be,
//! once to learn how long all is and once more, by several threads, into the module.
use crate::memory::Stretch;
use crate::{glob::*, link::*, util::*, wasm::*};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

mod code;
mod format;
mod library;
mod memory;
mod merge;
mod numbers;
mod own;
mod sections;

pub use library::{library, roots, CRATE};

use code::*;
use format::*;
use library::*;
use memory::*;
use numbers::*;
use own::*;
use sections::*;

/// How large the stack is, unless `-z stack-size=` says it. The data comes behind it, on a page.
const STACK: usize = 1 << 20;

/// Writes the module: where it is, and how long.
pub fn link(
    g: &G,
    cgs: &[Wasm],
    batches: &[Batch],
    fnpos: &VArr<FnPlace, FnId>,
    mut o: Order,
    threads: usize,
) -> Stretch {
    if let Some(f) = native_libs(g, &|_| None).archives.first() {
        crate::fail::unsupported(0, format!("unsupported: linking the static library `{f}` for wasm"));
    }
    let stack = g.orders.link.stack;
    let stack = stack.map_or(STACK, |n| (n as usize).next_multiple_of(4096));
    let code_objects = std::mem::take(&mut o.code_objects);
    let runtime = Runtime { g, fns: of_library(g) };

    let declared = externs(g, &o, true);
    let mut reached = declared.clone();
    drop_dead_imports(g, cgs, &o, fnpos, &code_objects, &mut reached);
    let named = if g.opt.has(crate::opt::INLINE) {
        Some(merge::merge(g, cgs, fnpos, batches.len(), &mut o))
    } else {
        None
    };
    let ends = linker_statics(g, cgs, &o);

    let asked = (&declared[..], &reached[..]);
    let numbers = FnNumbers::new(g, cgs, &mut o, batches.len(), fnpos, &runtime, &code_objects, asked);
    // Whoever runs the module gives it what `#[link(wasm_import_module = "..")]` says. Of others nobody knows.
    let is_open = |x: &&(&str, FnId)| !x.0.contains('\0') && !runtime.fns.contains(&x.1.row());
    let open: Vec<&str> = numbers.imports.iter().filter(is_open).map(|x| x.0).collect();
    if !open.is_empty() {
        // To say who refers to them.
        o.batch_of = numbers.batch_of.clone();
        crate::undefined::report(g, &crate::undefined::Code { cgs, order: &o, places: fnpos }, &open);
    }
    let Order { batches: all, literals, .. } = o;
    let mut types = Types::default();
    let import_types: Vec<u32> = numbers.imports.iter().map(|i| types.number(imported(g, i.1))).collect();
    let mut fn_types = vec![];
    for sig in OWNSIG.iter().chain(&numbers.sigs) {
        leb(&mut fn_types, types.number(*sig) as usize);
    }
    let mut object_at = vec![0u32; g.objs.len()];
    let table = table(cgs, &all, &code_objects, fnpos, &numbers, &mut object_at);
    let call_types = call_types(cgs, &all, &mut types);
    let memory = Memory::place(g, object_at, stack, ends, &literals);
    let start = Start::new(g);

    let mut head = b"\0asm\x01\0\0\0".to_vec();
    type_section(&mut head, &types.list);
    import_section(&mut head, &numbers.imports, &import_types, &runtime);
    section(&mut head, sect::FUNCTION, numbers.coded(), &fn_types);
    table_section(&mut head, &table);
    memory_section(&mut head, &memory);
    // Those of `HELP` that say where a panic comes from are made once, for programs that tell it; those without
    // messages have the globals for them too.
    let told = g.loud || numbers.batch_of.all().any(|(i, _)| routine_of(g.inst(i as usize).f).is_some());
    let exported = global_section(g, &mut head, &memory, told);
    export_section(g, &mut head, &exported, &g.exported(), &numbers, &start);
    element_section(&mut head, &table);
    let first_code = own_code(g, &numbers, &runtime, &start, memory.heap);

    let code = Coded {
        cgs,
        all: &all,
        helps: helps(g, &numbers, &runtime),
        numbers: &numbers,
        call_types,
        table,
        memory,
    };
    // Which code is whose: as it was before `merge`.
    let names =
        |g: &G| name_section(g, cgs, &all, named.as_ref().unwrap_or(&numbers.batch_of), fnpos, &numbers, threads);
    code.write(g, head, first_code, names, threads)
}

/// The numbers of the fns that `HELP` names.
fn helps(g: &G, numbers: &FnNumbers, runtime: &Runtime) -> [u32; HELP.len()] {
    HELP.map(|name| {
        let name = if name == "__panic" && quiet(g) { "__trap" } else { name };
        match OWN.iter().position(|own| *own == name) {
            Some(i) => numbers.own(i),
            None => runtime.find(name).map_or(0, |f| numbers.of_fn[f.row()]),
        }
    })
}

/// The code of the program, and all that its relocations stand for.
struct Coded<'a, 'g> {
    cgs: &'a [Wasm],
    all: &'a [Batch],
    numbers: &'a FnNumbers<'g>,
    helps: [u32; HELP.len()],
    /// See `call_types`.
    call_types: Vec<Vec<u32>>,
    table: FnTable,
    memory: Memory,
}

impl Coded<'_, '_> {
    /// Writes batch `i`, if it is said where, and says how long it is.
    fn batch(&self, i: usize, to: Option<(Stretch, usize)>) -> usize {
        let b = &self.all[i];
        let types = &self.call_types[b.worker as usize];
        shrink(&self.cgs[b.worker as usize], b, to, |target| match Target::of(target) {
            Target::Code(x) => (self.numbers.code(x), INDEX_ROOM),
            Target::Object(x) => (self.memory.object_at[x], ADDRESS_ROOM),
            Target::Address(x) => (self.table.slots[&self.numbers.code(x)], ADDRESS_ROOM),
            Target::Signature(x) => (types[x], INDEX_ROOM),
            Target::Help(x) => (self.helps[x], INDEX_ROOM),
        })
    }

    /// Writes the module: `head`, which is all in front of the code; the code, that of `OWN` first; data; and the
    /// names, if they are wanted.
    fn write(
        &self,
        g: &G,
        mut head: Vec<u8>,
        first_code: Vec<u8>,
        names: impl Fn(&G) -> Vec<u8>,
        threads: usize,
    ) -> Stretch {
        let sizes: Vec<AtomicUsize> = self.all.iter().map(|_| AtomicUsize::new(0)).collect();
        each_batch(threads, &long_bases(self.all), |i| sizes[i].store(self.batch(i, None), Relaxed));
        let last_code = [3, 0, op::UNREACHABLE, op::END].repeat(self.numbers.missing.len());
        let code: usize = sizes.iter().map(|x| x.load(Relaxed)).sum();
        head.push(sect::CODE);
        leb(&mut head, first_code.len() + code + last_code.len());
        head.extend(first_code);

        let mut bases = Vec::with_capacity(self.all.len());
        let mut at = head.len();
        for x in &sizes {
            bases.push(at);
            at += x.load(Relaxed);
        }
        let behind_code = at;
        let mut between = last_code;
        data_head(&mut between, &self.memory);
        let data = behind_code + between.len();
        let names = if g.symbols { names(g) } else { vec![] };
        let behind_data = data + self.memory.data_len();
        let img = new_image(behind_data + names.len(), threads);

        img.put(0, &head);
        img.put(behind_code, &between);
        img.put(behind_data, &names);
        self.memory.write(g, img, data);
        each_batch(threads, &bases, |i| {
            // `sizes` has how long each batch is, so no two threads write to the same place.
            self.batch(i, Some((img, bases[i])));
        });
        img
    }
}

/// The table of fns whose address is taken: slots in the order of the code, first those for objects, whose places go to
/// `object_at`. Threads made these, those for vtables in any order.
fn table(
    cgs: &[Wasm],
    all: &[Batch],
    code_objects: &[(u32, CodeRef)],
    fnpos: &VArr<FnPlace, FnId>,
    numbers: &FnNumbers,
    object_at: &mut [u32],
) -> FnTable {
    let mut table = FnTable::default();
    let mut l: Vec<_> = code_objects
        .iter()
        .filter(|x| match x.1.as_instance() {
            Some(i) => numbers.batch_of.get(i).is_some(),
            None => fnpos[FnId::at(x.1.bits())] != FnPlace::UNMADE,
        })
        .map(|x| (numbers.code(x.1), x.0))
        .collect();
    l.sort_by_key(|x| x.0);
    for (f, object) in l {
        object_at[object as usize] = table.enter(f);
    }
    for b in all {
        for r in b.relocs(cgs) {
            if let Target::Address(x) = Target::of(r.target) {
                table.enter(numbers.code(x));
            }
        }
    }
    table
}

/// For each worker the numbers of the types that its indirect calls name.
fn call_types(cgs: &[Wasm], all: &[Batch], types: &mut Types) -> Vec<Vec<u32>> {
    let mut call_types: Vec<Vec<u32>> = cgs.iter().map(|c| vec![NONE; c.isigs.len()]).collect();
    for b in all {
        let worker = b.worker as usize;
        for r in b.relocs(cgs) {
            if let Target::Signature(i) = Target::of(r.target) {
                if call_types[worker][i] == NONE {
                    call_types[worker][i] = types.number(cgs[worker].isigs[i]);
                }
            }
        }
    }
    call_types
}
