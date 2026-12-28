//! The sections of a module but for its code and data.
use super::{code::*, format::*, library::Runtime, memory::*, numbers::*, own::*};
use crate::{glob::*, link::*, util::*, wasm::*};

pub(super) fn type_section(o: &mut Vec<u8>, types: &[Sig]) {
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

pub(super) fn import_section(o: &mut Vec<u8>, imports: &[(&str, FnId)], types: &[u32], runtime: &Runtime) {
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
pub(super) fn global_section<'a>(g: &'a G, o: &mut Vec<u8>, memory: &Memory, told: bool) -> Vec<(&'a str, u8, usize)> {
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
pub(super) fn export_section(
    g: &G,
    o: &mut Vec<u8>,
    others: &[(&str, u8, usize)],
    fns: &[FnId],
    numbers: &FnNumbers,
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

/// How many slots the table has.
pub(super) fn table_section(o: &mut Vec<u8>, table: &FnTable) {
    if table.fns.is_empty() {
        return;
    }
    let mut s = vec![TYPE_FN_REF, 1];
    // At least and at most so many slots.
    for _ in 0..2 {
        leb(&mut s, table.fns.len() + 1);
    }
    section(o, sect::TABLE, 1, &s);
}

pub(super) fn memory_section(o: &mut Vec<u8>, memory: &Memory) {
    let mut s = vec![0];
    leb(&mut s, memory.heap.div_ceil(PAGE));
    section(o, sect::MEMORY, 1, &s);
}

/// What is in front of the data: one piece of it, for the address `Memory::stack`.
pub(super) fn data_head(o: &mut Vec<u8>, memory: &Memory) {
    let len = memory.data_len();
    if len == 0 {
        return;
    }
    let mut s = vec![1, 0];
    i32_const(&mut s, memory.stack);
    s.push(op::END);
    leb(&mut s, len);
    o.push(sect::DATA);
    leb(o, s.len() + len);
    o.extend(&s);
}

/// What is in the slots of the table.
pub(super) fn element_section(o: &mut Vec<u8>, table: &FnTable) {
    if table.fns.is_empty() {
        return;
    }
    let mut s = vec![0];
    i32_const(&mut s, 1);
    s.push(op::END);
    leb(&mut s, table.fns.len());
    for f in &table.fns {
        leb(&mut s, *f as usize);
    }
    section(o, sect::ELEMENT, 1, &s);
}

/// The section with the names of all fns, for `-g`: imported ones, `OWN`, and those of `all`.
#[cold]
pub(super) fn name_section(
    g: &G,
    cgs: &[Wasm],
    all: &[Batch],
    batch_of: &BatchOf,
    fnpos: &VArr<FnPlace, FnId>,
    numbers: &FnNumbers,
    threads: usize,
) -> Vec<u8> {
    // `symbols` tells places, which are looked up here: those that the code would have if nothing was made shorter.
    let bases = long_bases(all);
    let mut number_at = vec![];
    for (i, b) in all.iter().enumerate() {
        let place = |(k, f): (usize, &FnStart)| (bases[i] as u32 + f.at - b.start, numbers.of_batch[i] + k as u32);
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
