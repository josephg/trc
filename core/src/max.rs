//! The way of `max` for a body, docs/design/max.md: what `Cg::go` would read becomes a body of the crate `opt/`, which
//! knows nothing of ours, and its code goes to where our own generator would have put it. Both have the same calling
//! convention, so any body may go either way: one that has something in it that is not done here yet is handed back.
use crate::{cg::*, glob::*, ir::*, places::*};
use derust_opt::{
    entity::Key,
    func::{Note, Slot, Symbol},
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

/// `MAX_STATS` in the environment: how many bodies went which way, and why. `MAX_RANGE=A..B`: only these, in the order
/// in which one thread makes them, to find one that is wrong. `MAX_ORDER=N`: the maps of the pipeline have another
/// order, which may change nothing.
#[derive(Default)]
struct Told {
    made: (usize, usize),
    back: BTreeMap<NotYet, (usize, usize)>,
    count: usize,
}
static TOLD: LazyLock<Mutex<Told>> = LazyLock::new(Default::default);
static WANTS_STATS: LazyLock<bool> = LazyLock::new(|| std::env::var_os("MAX_STATS").is_some());
static RANGE: LazyLock<Option<std::ops::Range<usize>>> = LazyLock::new(|| {
    if let Some(n) = std::env::var("MAX_ORDER").ok().and_then(|n| n.parse().ok()) {
        derust_opt::map::other_order(n);
    }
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
    // It is of this body only: whoever does not say what comes next would leave the name of the one before.
    let me = cg.me.take();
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
    let made = translate::body(cg, g, b, is_main, me);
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

/// What is left of a body once it is simplified.
pub struct Left {
    pub instructions: u32,
    /// Bytes in the frame.
    pub frame: u32,
    /// See `derust_opt::known::is_quiet`.
    pub is_quiet: bool,
}
/// Longer ones are not worth the time.
const MEASURED: usize = 600;
/// Measures bodies for the inliner, one for each thread.
pub struct Measure(Cg<crate::x64::X64>);
impl Measure {
    pub fn new() -> Self {
        // No code comes into it: only the lists are used.
        let mut cg: Cg<crate::x64::X64> = Gen::new(1 << 16, 0);
        cg.measures = true;
        Measure(cg)
    }
    /// `None`: it is too long, or the pipeline cannot do it.
    pub fn of(&mut self, g: &G, b: &Ir, depth: u32) -> Option<Left> {
        if g.target.arch != crate::target::Arch::X64 || b.insts.len() > MEASURED {
            return None;
        }
        self.0.depth(depth);
        let made = translate::body(&mut self.0, g, b, false, None);
        (self.0.csig, self.0.vregs) = (None, None);
        let f = derust_opt::shorten(&made.ok()?.0);
        let frame = f.slots.iter().filter(|s| s.1.lies.is_none()).map(|s| s.1.bytes).sum();
        Some(Left {
            instructions: derust_opt::lanes::warm_size(&f) as u32,
            frame,
            is_quiet: derust_opt::known::is_quiet(&f),
        })
    }
}

/// What the numbers in a body stand for.
#[derive(Default)]
pub struct Named {
    /// `Reloc::target`.
    pub symbols: Vec<u32>,
    pub notes: Vec<Noted>,
    /// Locals that a panic may ask for, with their places: at that offset in the slot, or if this is `NONE`, the slot
    /// has the address.
    pub seen: Vec<(usize, Slot, u32)>,
}
/// What there is to say about a call.
pub struct Noted {
    /// `Site::i`, if its place is told.
    pub site: Option<u32>,
    /// The node that is due if it panics, or `NONE`.
    pub due: u32,
    pub piece: Option<Piece>,
}
/// Part of a `DROP` in pieces, at that instruction.
#[derive(Clone, Copy)]
pub struct Piece {
    pub drop: usize,
    pub number: usize,
    /// Where the address of that value was saved, if the unwinder would not find it.
    pub at: Option<Slot>,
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
    let sites = o.notes.iter().filter_map(|(place, n)| {
        let i = named.notes[Note::index(*n)].site?;
        Some(Site { at: at + *place as u32, i, x: arg(0), y: arg(1) })
    });
    cg.sites.raw.extend(sites);
    if !cg.sites.raw.is_empty() || b.track {
        g.ask_report();
        cg.sites.end(g, b, at, Some(o.above));
    } else {
        cg.sites.none(at);
    }
    let calls = o.notes.iter().map(|(place, n)| {
        let n = &named.notes[Note::index(*n)];
        let saved = n.piece.and_then(|p| p.at).map(|s| o.slots[s] as i32);
        (at + *place as u32, n, saved)
    });
    let homes = named.seen.iter().filter(|x| x.0 != usize::MAX);
    let homes = homes.map(|(l, s, at)| (*l, o.slots[*s] + if *at == NONE { 0 } else { *at }, *at == NONE));
    // Which of rbx, rbp, r12 to r15 it has pushed, in that order, and how much lies below them.
    let pushed = o.kept.iter().map(|r| match r.0 {
        3 => 1,
        5 => 2,
        n => 4 << (n - 12),
    });
    let word = pushed.sum::<u32>() | o.frame / 8 << 7;
    cg.unwinds(g, b, at, word, homes, calls);
    (at, cg.code.n as u32)
}
