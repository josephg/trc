//! Constant evaluation: constants and statics go through the ordinary reader of bodies, and what does not fold on the
//! way is run by an interpreter of the IR.
//!
//! | | |
//! |---|---|
//! | `named.rs` | the constants and statics of the program: when they are read, and what they get |
//! | `instances.rs` | constants with parameters, for certain arguments |
//! | `unnamed.rs` | lengths of arrays, discriminants and constant arguments |
//! | `turn.rs` | which thread evaluates, and what it is at |
//! | `machine.rs`, `machine/` | the interpreter |
//! | `place.rs` | values in objects: their fields, variants, and what is in them |
//! | `valid.rs`, `lent.rs` | what may not be the value of a constant |
use crate::{
    fx::{wide, Fx},
    glob::*,
    ir::*,
    keeps,
    lex::*,
};
use std::ops::{Deref, DerefMut};

mod instances;
mod lent;
mod machine;
mod named;
mod place;
mod turn;
mod unnamed;
mod valid;

pub use instances::{for_all, inst, obj, CPAR, CPAR_HI, CPAR_LO};
pub use machine::{busy, LIMIT, TINY};
pub use named::{all, build, closure, declare, eval, need, settle_value, type_of};
pub use turn::{active, later, within};
pub use unnamed::{value_of_text, wide_of, Around, TypeParam, Unnamed};
pub use valid::NO_OFFSET;

/// Reads what belongs to constants. The thread keeps it for the next one, as to make another takes as long as compiling
/// a fn; but not after an error, which may have left anything in it.
pub struct Evaluator<'g>(Option<Box<Fx<'g>>>);
impl<'g> Evaluator<'g> {
    pub fn new(g: &'g G) -> Self {
        Evaluator(Some(Box::new(keeps::take(keeps::For::Constants, g))))
    }
}
impl Drop for Evaluator<'_> {
    fn drop(&mut self) {
        if let Some(fx) = self.0.take().filter(|_| !std::thread::panicking()) {
            keeps::put(keeps::For::Constants, *fx);
        }
    }
}
impl<'g> Deref for Evaluator<'g> {
    type Target = Fx<'g>;
    fn deref(&self) -> &Fx<'g> {
        self.0.as_ref().expect("it goes when this does")
    }
}
impl<'g> DerefMut for Evaluator<'g> {
    fn deref_mut(&mut self) -> &mut Fx<'g> {
        self.0.as_mut().expect("it goes when this does")
    }
}

/// While it lives this thread sees what is behind opaque types, or not. Then it is as before.
pub struct Shown(bool);
impl Shown {
    pub fn set(on: bool) -> Shown {
        Shown(crate::glob::show(on))
    }
}
impl Drop for Shown {
    fn drop(&mut self) {
        crate::glob::show(self.0);
    }
}

/// Reads an initialiser, a second time if a local changed while an operand still referred to it, see `Fx::func`.
fn twice<R>(fx: &mut Fx, mut f: impl FnMut(&mut Fx) -> R) -> R {
    fx.retry(|fx| {
        fx.unfat();
        let mut r = f(fx);
        if fx.need_safe {
            fx.safe = true;
            r = f(fx);
        }
        r = fx.settle_fat(r, &mut f);
        fx.safe = false;
        r
    })
}
/// The IR just made; if it has `opaque` types an instance of it, where they are what is behind them.
fn body<'b>(g: &G, opaque: bool, b: &'b mut Body, own: &'b mut Own) -> Ir<'b> {
    if !opaque {
        return b.ir();
    }
    // The next to use this one, perhaps for a closure, does not set it.
    b.late = true;
    let kept: Ir<'b> = *b.keep(g);
    b.late = false;
    let _shown = Shown::set(true);
    kept.instance(g, g.intern_tuple(&[]), own)
}
/// Runs what `fx` has read as the initialiser that begins at `tk`, and returns the object with its value.
fn run_read(g: &G, fx: &mut Fx, tk: u32, into: machine::Destination) -> u32 {
    let room = &mut fx.room;
    let mut own = Own::default();
    let ir = body(g, room.opqs, &mut room.b, &mut own);
    machine::run(g, &ir, machine::Start { tk, marks: &room.marks, into, is_promoted: false }).obj
}
