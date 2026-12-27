//! The way of `max` for a body, docs/design/max.md: what `Cg::go` would read becomes a body of the crate `opt/`, which knows nothing
//! of ours, and its code goes to where our own generator would have put it. Both have the same calling convention, so any body
//! may go either way: one that has something in it that is not done here yet is handed back.
use crate::{cg::*, glob::*, ir::*, places::*};
use derust_opt::{
    entity::Key,
    func::{Note, Symbol},
    x64::encode::{Goes, Output},
};
use std::{
    collections::BTreeMap,
    sync::{LazyLock, Mutex},
};

mod calls;
mod drops;
mod translate;
mod vectors;

/// Why a body is handed back.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct NotYet(pub &'static str);

/// `MAX_STATS` in the environment: how many bodies went which way, and why. `MAX_RANGE=A..B`: only these, in the order in which one
/// thread makes them, to find one that is wrong.
#[derive(Default)]
struct Told {
    made: (usize, usize),
    back: BTreeMap<NotYet, (usize, usize)>,
    count: usize,
}
static TOLD: LazyLock<Mutex<Told>> = LazyLock::new(Default::default);
static WANTS_STATS: LazyLock<bool> = LazyLock::new(|| std::env::var_os("MAX_STATS").is_some());
static RANGE: LazyLock<Option<std::ops::Range<usize>>> = LazyLock::new(|| {
    let v = std::env::var("MAX_RANGE").ok()?;
    let (from, to) = v.split_once("..")?;
    Some(from.parse().ok()?..to.parse().ok()?)
});

/// Prints what all threads did.
pub fn report() {
    if !*WANTS_STATS {
        return;
    }
    let t = std::mem::take(&mut *TOLD.lock().expect("nobody panics with it"));
    eprintln!("max: {} bodies, {} instructions", t.made.0, t.made.1);
    let mut l: Vec<_> = t.back.into_iter().collect();
    l.sort_by_key(|x| std::cmp::Reverse(x.1 .1));
    for (NotYet(why), (bodies, instructions)) in l {
        eprintln!("max: handed back {bodies} bodies, {instructions} instructions: {why}");
    }
}

/// Makes the code of `b` behind what `cg` has, and gives where it is. `None`: nothing has changed.
pub fn func<I: Send + Sync>(cg: &mut Cg<I>, g: &G, b: &Ir, is_main: bool) -> Option<(u32, u32)>
where
    Cg<I>: Emit,
{
    use crate::features::isa;
    // Its code is for x86-64-v3 at least. What is made for any processor may be asked for by one that has less.
    let needed = isa::AVX | isa::BMI1 | isa::BMI2 | isa::LZCNT | isa::POPCNT;
    if g.target.arch != crate::target::Arch::X64 || g.isa & needed != needed || cg.any {
        return None;
    }
    if let Some(range) = &*RANGE {
        let mut told = TOLD.lock().expect("nobody panics with it");
        told.count += 1;
        if !range.contains(&(told.count - 1)) {
            return None;
        }
        if range.len() == 1 {
            eprintln!("max: body {}, {} instructions", told.count - 1, b.insts.len());
        }
    }
    let made = translate::body(cg, g, b, is_main);
    if *WANTS_STATS {
        let mut told = TOLD.lock().expect("nobody panics with it");
        let x = match &made {
            Ok(_) => &mut told.made,
            Err(why) => told.back.entry(*why).or_default(),
        };
        *x = (x.0 + 1, x.1 + b.insts.len());
    }
    // What `call_val` and `cabi` leave for `Cg::call`.
    (cg.csig, cg.vregs) = (None, None);
    let (f, named) = made.ok()?;
    let dump = *crate::instances::DUMP;
    if dump {
        eprintln!("{f}");
    }
    let f = derust_opt::optimise(&f);
    if dump {
        eprintln!("{f}");
    }
    Some(put(cg, g, b, derust_opt::x64::compile(&f), &named))
}

/// What the numbers in a body stand for.
#[derive(Default)]
pub struct Named {
    /// `Reloc::target`.
    pub symbols: Vec<u32>,
    /// `Site::i`.
    pub notes: Vec<u32>,
}
fn put<I: Send + Sync>(cg: &mut Cg<I>, g: &G, b: &Ir, o: Output, named: &Named) -> (u32, u32)
where
    Cg<I>: Emit,
{
    let pad = cg.nudge.align(cg.code.n as u32, 16);
    cg.nops(pad);
    let at = cg.code.n as u32;
    cg.code.put(&o.bytes);
    for r in &o.relocations {
        assert_eq!(r.add, -4, "the linker counts from behind the field");
        let target = match r.to {
            Goes::Symbol(s) => named.symbols[Symbol::index(s)],
            Goes::Trap(_) => RPANIC,
        };
        cg.relocs.push(Reloc { at: at + r.at as u32, target });
    }
    cg.start = at;
    cg.sites.raw.clear();
    let arg = |n| Opnd::Reg(<Cg<I> as Emit>::arg(n));
    let sites = o.notes.iter().map(|(place, n)| Site {
        at: at + *place as u32,
        i: named.notes[Note::index(*n)],
        x: arg(0),
        y: arg(1),
    });
    cg.sites.raw.extend(sites);
    if !cg.sites.raw.is_empty() || b.track {
        g.ask_report();
        cg.sites.end(g, b, at, Some(o.above));
    } else {
        cg.sites.none(at);
    }
    cg.unw.note(at, NONE);
    (at, cg.code.n as u32)
}
