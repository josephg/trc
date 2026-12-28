//! What is in a program, for people and tools.
use super::*;

/// For `--map` and tools/sizes.py: what is in the program, how large and what refers to what. A line is `c` for code or
/// `o` for data, its number, size, name, and behind a tab numbers of the same kind. The first `own` pieces of code are
/// those of the program.
#[cold]
pub fn show_all<C: Gen>(g: &G, cgs: &[C], o: &Order, fnpos: &VArr<FnPlace, FnId>, own: usize) {
    let mut names = vec![String::from("the program"); o.batches.len()];
    for (i, batch) in o.batch_of.all() {
        let x = g.inst(i as usize);
        names[batch.row()] = match x.f.get() {
            Callable::Closure(c) => {
                let t = g.clos[c].tok;
                format!("{{closure}} {}:{}", g.cut(t).map_or("", |c| c.file.path), g.place(t).0)
            }
            Callable::Fn(f) if f < NBF => format!("made here {}<{}>", f.bits(), g.tyname(x.args)),
            Callable::Fn(f) => g.fn_path(f, &g.tuple_of(x.args)),
        };
    }
    let code_of: crate::HashMap<u32, CodeRef> = o.code_objects.iter().copied().collect();
    // Batches of the program are one behind the other, so that is where its fns are.
    let code = |code: CodeRef| {
        let of_batch = |batch: BatchId| format!(" c{}", batch.bits());
        let instance = |i: u32| o.batch_of.get(i).map_or(String::new(), of_batch);
        if let Some(i) = code.as_instance() {
            return instance(i);
        }
        let mut f = FnId::at(code.bits());
        if !g.fns[f].has_body() {
            let Some(own) = g.meant(f) else { return String::new() };
            f = own;
        }
        match fnpos[f].get() {
            Where::Batch { batch, .. } => of_batch(batch),
            Where::Instance(i) => instance(i),
            Where::Unmade => String::new(),
        }
    };
    let show = |t: RelocTarget| match t {
        RelocTarget::Object(o) => format!(" o{o}"),
        RelocTarget::Routine(k) => crate::wasmlink::roots(g, Some(k as usize))
            .into_iter()
            .map(|f| code(CodeRef::of_fn(f)))
            .collect(),
        RelocTarget::Code(x) | RelocTarget::Address(x) => code(x),
    };

    for (i, b) in o.batches.iter().enumerate() {
        let unw = cgs[b.worker as usize].unw();
        let for_unwinder = unw.refs(b).filter(|_| o.unwinds).map(RelocTarget::Code);
        let refs: String = b
            .relocs(cgs)
            .iter()
            .map(|r| r.refers_to())
            .chain(for_unwinder)
            .map(show)
            .collect();
        // The first one stands for all of the program.
        let others: String = if i == 0 {
            (1..own).map(|i| format!(" c{i}")).collect()
        } else {
            String::new()
        };
        println!("c{i} {} {}\t{others}{refs}", b.size(), names[i].replace(['\n', '\t'], " "));
    }
    for i in (g.base.objs as usize..g.nstr1.peek() as usize).chain(o.literals.iter().copied()) {
        let x = g.ob(i);
        let its_code = code_of.get(&(i as u32)).map(|t| show(RelocTarget::Code(*t)));
        let refs: String = x.relocs.iter().map(|r| format!(" o{}", r.1)).chain(its_code).collect();
        let name = if let Some(own) = x.own {
            g.name(g.consts[own].name).to_string()
        } else {
            let shown = |b: &u8| if (32..127).contains(b) { *b as char } else { '.' };
            x.bytes.iter().take(40).map(shown).collect()
        };
        println!("o{i} {} {name}\t{refs}", x.bytes.len());
    }
}

/// `MAP=1`: where each fn of the program is, for profiles, as there is no table of symbols. `tools/profile.py` reads
/// it.
#[cold]
pub(super) fn show_addresses(
    g: &G,
    batches: &[Batch],
    bases: &[usize],
    batch_of: &BatchOf,
    fnpos: &VArr<FnPlace, FnId>,
) {
    let name = |f: CallableBits, args: Ty| match f.get() {
        Callable::Closure(_) => "closure".to_string(),
        Callable::Fn(f) if f < NBF => format!("made here {}", f.bits()),
        Callable::Fn(f) => g.fn_path(f, &g.tuple_of(args)),
    };
    let show = |at: usize, name: String| eprintln!("MAP {at:x} {name}");
    for (i, batch) in batch_of.all() {
        let x = g.inst(i as usize);
        show(bases[batch.row()], name(x.f, x.args));
    }
    let no_args = g.intern_tuple(&[]);
    for f in g.all(&g.fns) {
        // All 0 is also what fns of other crates have. The first fn of the program is lost with them.
        let is_known = g.fns[f].has_body() && fnpos[f] != FnPlace::in_batch(BatchId::at(0), 0);
        let Some((batch, at)) = fnpos[f].batch().filter(|_| is_known) else {
            continue;
        };
        if let Some(b) = batches.get(batch.row()).filter(|b| (b.start..b.end).contains(&at)) {
            show(bases[batch.row()] + (at - b.start) as usize, name(f.into(), no_args));
        }
    }
}
