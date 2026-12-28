//! What the writers of all file formats share: which code and data get into the program, in which order, and where.
//!  The way of a program through the files of this folder, called by `compile.rs` and by the writers `elf.rs`,
//! `macho.rs`, `wasmlink.rs`:
//! 1. `order.rs` starts at the fns of the program and finds all instances and objects that they need: an `Order`.
//! 2. `imports.rs`, `reached.rs` and `libraries.rs` say what comes from elsewhere.
//! 3. `place.rs` gives everything an address: a `Place`. From then on `CodeAddresses` finds that of any code.
//! 4. `site.rs` has the memory in which the program is put together, and goes over its code on several threads.
//!
//! Numbers that go around here:
//! - an object is an index into `G::objs`. From 0 on come those of an image (a library that was compiled before), from
//!   `G::base.objs` on those of the source, among them all statics, and from `G::nstr1` on those that were made while
//!   bodies were compiled. The last ones have their numbers from whichever thread came first, so nothing in the
//!   program may depend on them;
//! - a `CodeRef` is code: a fn, an index into `G::fns`, or an instance of a generic one, an index into `G::insts`;
//! - a batch is a piece of code that stays together, an index into `Order::batches`.
use crate::{
    cg::*,
    glob::*,
    keys::{BatchId, Maybe},
    util::*,
};

mod imports;
mod libraries;
mod order;
mod place;
mod reached;
mod sections;
mod show;
mod site;

pub use imports::*;
pub use libraries::*;
pub use order::*;
pub use place::*;
pub use reached::*;
pub use sections::*;
pub use show::show_all;
pub use site::*;

/// A run of consecutive functions compiled by one worker, or the code of one instance. The other fields say which part
/// of the worker's tables belongs to it, each from the first up to the end.
#[derive(Clone, Copy, Default)]
pub struct Batch {
    pub worker: u32,
    /// Bytes of the worker's code.
    pub start: u32,
    pub end: u32,
    pub first_reloc: u32,
    pub end_reloc: u32,
    /// Frames, in `Unw::frs`.
    pub first_frame: u32,
    pub end_frame: u32,
    /// Places that can panic, see `Sites`.
    pub first_site: u32,
    pub end_site: u32,
    /// Fns of the program. An instance has none: with it `end_fn` is not 0 if its code could not be made.
    pub first_fn: FnId,
    pub end_fn: FnId,
    /// Where in a line of the cache the code may begin, see `Nudge::need`.
    pub fit: [u32; 2],
}
impl Batch {
    /// Of an instance whose code could not be made.
    const FAILED: FnId = FnId::at(u32::MAX);
    /// The fns of the program that are in it.
    pub fn fns(&self) -> impl DoubleEndedIterator<Item = FnId> + ExactSizeIterator + Clone + use<> {
        self.first_fn.run(self.end_fn.bits() - self.first_fn.bits())
    }
    pub fn has_failed(&self) -> bool {
        self.end_fn != FnId::at(0)
    }
    pub fn fail(&mut self) {
        self.end_fn = Self::FAILED;
    }
}
crate::zeroed! {
    Batch { worker start end first_reloc end_reloc first_frame end_frame first_site end_site first_fn end_fn fit }
    FnPlace { batch at }
}

impl Batch {
    /// From here on what `code` makes belongs to this batch, until `finish`.
    pub fn begin<C: Gen>(&mut self, code: &C) {
        self.start = code.code().n as u32;
        self.first_reloc = code.relocs().len() as u32;
        self.first_frame = code.unw().frs.len() as u32;
        self.first_site = code.sites().count();
    }

    pub fn finish<C: Gen>(&mut self, code: &C) {
        self.end = code.code().n as u32;
        self.end_reloc = code.relocs().len() as u32;
        self.end_frame = code.unw().frs.len() as u32;
        self.end_site = code.sites().count();
        self.fit = code.need();
    }

    pub fn size(&self) -> usize {
        (self.end - self.start) as usize
    }

    /// Its relocations, in the order of the code. They count from the start of the worker's code, not of the batch.
    #[inline]
    pub fn relocs<'a, C: Gen>(&self, cgs: &'a [C]) -> &'a [Reloc] {
        &cgs[self.worker as usize].relocs()[self.first_reloc as usize..self.end_reloc as usize]
    }
}

/// Where the code of a fn is. The table with one for each fn is called `fnpos` everywhere; all 0 is one that is not
/// compiled yet.
#[derive(Clone, Copy, PartialEq)]
pub struct FnPlace {
    /// `AS_INSTANCE`, or the number of the batch.
    batch: u32,
    /// The instance, or the offset in the worker's code.
    at: u32,
}

/// `FnPlace`, taken apart.
pub enum Where {
    Batch {
        batch: BatchId,
        at: u32,
    },
    /// Its code is made as that of a generic fn without arguments: later than the other bodies, or only when it turns
    /// out to be needed.
    Instance(u32),
    /// `uncalled::find` thinks that nobody calls it, so there is no code. If somebody does, `Walk::made_late` has it
    /// made.
    Unmade,
}

impl FnPlace {
    const AS_INSTANCE: u32 = u32::MAX;
    pub const UNMADE: FnPlace = FnPlace { batch: Self::AS_INSTANCE, at: u32::MAX };

    pub fn in_batch(batch: BatchId, at: u32) -> FnPlace {
        FnPlace { batch: batch.bits(), at }
    }

    pub fn instance(i: u32) -> FnPlace {
        FnPlace { batch: Self::AS_INSTANCE, at: i }
    }

    #[inline]
    pub fn get(self) -> Where {
        if self.batch != Self::AS_INSTANCE {
            Where::Batch { batch: BatchId::at(self.batch), at: self.at }
        } else if self.at == Self::UNMADE.at {
            Where::Unmade
        } else {
            Where::Instance(self.at)
        }
    }

    /// The batch and the offset in the worker's code, if it is compiled with the bodies of the program.
    #[inline]
    pub fn batch(self) -> Option<(BatchId, u32)> {
        (self.batch != Self::AS_INSTANCE).then_some((BatchId::at(self.batch), self.at))
    }
}

/// By instance: the batch with its code, if the program has it.
#[derive(Clone, Default)]
pub struct BatchOf(Vec<Maybe<BatchId>>);

impl BatchOf {
    /// With room for so many instances, of which the program has none yet.
    fn new(instances: usize) -> BatchOf {
        BatchOf(vec![Maybe::NONE; instances])
    }

    /// Was there room for this one when the walk began?
    #[inline]
    fn has_room_for(&self, instance: u32) -> bool {
        (instance as usize) < self.0.len()
    }

    #[inline(always)]
    pub fn get(&self, instance: u32) -> Option<BatchId> {
        self.0[instance as usize].get()
    }

    #[inline]
    fn put(&mut self, instance: u32, batch: BatchId) {
        self.0[instance as usize] = Some(batch).into();
    }

    /// The instances that the program has, each with its batch.
    pub fn all(&self) -> impl Iterator<Item = (u32, BatchId)> + '_ {
        (0..).zip(&self.0).filter_map(|(i, batch)| Some((i, batch.get()?)))
    }

    /// With other batches, or without some.
    pub fn changed(&self, to: impl Fn(BatchId) -> Option<BatchId>) -> BatchOf {
        BatchOf(self.0.iter().map(|batch| batch.get().and_then(&to).into()).collect())
    }
}

/// `x` rounded up to a multiple of `n`, a power of two.
pub fn align_up(x: usize, n: usize) -> usize {
    (x + n - 1) & !(n - 1)
}

/// The place of `x` in the list, where it is put if it is new.
pub fn number_in<'a>(list: &mut Vec<&'a str>, x: &'a str) -> usize {
    list.iter().position(|y| *y == x).unwrap_or_else(|| {
        list.push(x);
        list.len() - 1
    })
}
