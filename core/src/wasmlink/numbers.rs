//! The numbers of fns, of their types and of table slots.
use super::{library::Runtime, own::*};
use crate::{cg::*, glob::*, link::*, util::*, wasm::*};
use std::collections::HashMap;

/// `Reloc::target` for wasm.
pub(super) enum Target {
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
    pub fn of(target: u32) -> Target {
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

/// The numbers of fns.
pub(super) struct FnNumbers<'g> {
    /// Names, as in `G::link_name`, and one of the fns that declare each.
    pub imports: Vec<(&'g str, FnId)>,
    /// The number of each fn in `G::fns`, or 0. Nobody asks for that of the first import.
    pub of_fn: Vec<u32>,
    /// That of the first fn in each batch.
    pub of_batch: Vec<u32>,
    pub batch_of: BatchOf,
    /// The signatures of all behind `OWN`.
    pub sigs: Vec<Sig>,
    /// Fns from outside that only code calls which never runs. A module does not start if an import does not exist, but
    /// a call needs a fn of the right type: these come last and only trap.
    pub missing: Vec<FnId>,
}

impl<'g> FnNumbers<'g> {
    /// `declared`: the fns of `extern` blocks, `reached`: those of them that code calls which may run. `ours`: so many
    /// of the batches are of fns of this crate.
    pub fn new(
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
                    x.has_body() && !x.is_generic() && places[*f].batch().is_some()
                });
                for (n, f) in coded.enumerate() {
                    of_fn[f.row()] = first + n as u32;
                }
            }
            sigs.extend(fns_in(cgs, b).iter().map(|f| f.sig));
        }
        for &f in &missing {
            of_fn[f.row()] = first_own + (OWN.len() + sigs.len()) as u32;
            sigs.push(imported(g, f));
        }

        // Fns that have the number of another: of their instance, or of what they declare.
        for &f in g.lates.lock().unwrap().iter().chain(&o.fns_of_image) {
            if let Where::Instance(i) = places[f].get() {
                of_fn[f.row()] = of_batch[o.batch_of.get(i).expect("a fn that is named is in the program").row()];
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
        FnNumbers {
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
    pub fn code(&self, code: CodeRef) -> u32 {
        match code.as_instance() {
            Some(i) => self.of_batch[self.batch_of.get(i).expect("code that is called is in the program").row()],
            None => self.of_fn[code.bits() as usize],
        }
    }

    /// Of that one of `OWN`.
    pub fn own(&self, i: usize) -> u32 {
        (self.imports.len() + i) as u32
    }

    /// How many fns have code.
    pub fn coded(&self) -> usize {
        OWN.len() + self.sigs.len()
    }
}

/// Which fns the code calls or takes the address of. Instances are not looked at.
pub(super) fn used_fns(g: &G, cgs: &[Wasm], o: &Order, code_objects: &[(u32, CodeRef)]) -> Vec<bool> {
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
pub(super) fn fns_in<'a>(cgs: &'a [Wasm], b: &Batch) -> &'a [FnStart] {
    let l = &cgs[b.worker as usize].fns;
    &l[l.partition_point(|f| f.at < b.start)..l.partition_point(|f| f.at < b.end)]
}

/// The types of fns that the module names, each once.
#[derive(Default)]
pub(super) struct Types {
    pub list: Vec<Sig>,
    pub numbers: HashMap<Sig, u32>,
}

impl Types {
    pub fn number(&mut self, sig: Sig) -> u32 {
        *self.numbers.entry(sig).or_insert_with(|| {
            self.list.push(sig);
            self.list.len() as u32 - 1
        })
    }
}

/// The fns whose address is taken.
#[derive(Default)]
pub(super) struct FnTable {
    /// Slot 1 and those behind it. Slot 0 stays empty, as no fn pointer is null.
    pub fns: Vec<u32>,
    pub slots: HashMap<u32, u32>,
}

impl FnTable {
    /// The slot of the fn with number `f`.
    pub fn enter(&mut self, f: u32) -> u32 {
        *self.slots.entry(f).or_insert_with(|| {
            self.fns.push(f);
            self.fns.len() as u32
        })
    }
}
