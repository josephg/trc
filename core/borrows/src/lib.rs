//! Checks what the types of a body don't tell: each value is there where it is used (E0381, E0382), is not taken out of
//! what must stay whole (E0507 to E0509), and is only changed where that is allowed (E0384, E0594, E0596). It reads the
//! finished `Code` of `derust-body`, made with `Worker::tell`, and never the text. `designs/body/borrowck-plan.md` says
//! how loans and lifetimes come on top.
//!
//! - `steps`: what each instruction does with places, one after the other. Nobody else looks at an instruction.
//! - `may`: what each step tells by itself.
//! - `gone`: what hangs on the way that led there. Only for the few variables with which something can be wrong, which
//!   `first` finds.
//!
//! `types` is asked once something is wrong, and `words` says it as rustc does.
#![forbid(unsafe_code)]

mod first;
mod gone;
mod may;
pub mod needless;
mod steps;
mod types;
pub mod words;

use derust_body::code::{ClosureId, ClosureKind, Code, InstId, Place};
use derust_body::door::Door;
use derust_body::items::BodyId;
use derust_body::types::Ty;
use derust_traits::term::{Global, Primitive};
use steps::{Endless, Spot};
use types::Types;

/// Something that is wrong with a body. `At`: how places in the text are told.
#[derive(Clone, PartialEq, Debug)]
pub struct Fault<At = u32> {
    pub what: What,
    pub place: Place,
    /// A pattern takes it out of something, and `at` is that.
    pub by_pattern: bool,
    /// Where the message points at.
    pub at: At,
    /// For E0382: where the value was moved.
    pub moved: Vec<At>,
}
/// While a function is looked at.
type Found = Fault<Spot>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    /// Used, but no value was put there. `sometimes`: on some ways there was one.
    NotSet {
        sometimes: bool,
    },
    /// A part is assigned, but the whole has no value. `drops`: which has a `Drop` of its own.
    PartOfNotSet {
        drops: bool,
    },
    Moved {
        by: Use,
        partly: bool,
    },
    SetTwice {
        param: bool,
    },
    MovedOut(Held),
    Assigned(Fixed),
    LentMut(Fixed),
}
/// What is done with a value that is gone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use {
    Use,
    Borrow,
    /// A part of it is assigned.
    Part,
    /// The same, of something with a `Drop` of its own.
    PartOfDrop,
}
/// Why a value can't be taken out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Held {
    Shared,
    Unique,
    Raw {
        mutable: bool,
    },
    Static,
    /// By a closure that can be called more than once.
    Captured(ClosureKind),
    /// An element of an array or slice of this type.
    Element(Ty),
    /// Part of a type that has a `Drop` of its own.
    HasDrop(Ty),
}
/// Why it can't be changed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fixed {
    NotMut,
    Shared,
    RawConst,
    Static,
    /// By a closure that must be `Fn`.
    Captured,
}

impl What {
    /// rustc's number for it.
    pub fn code(self) -> u16 {
        match self {
            What::NotSet { .. } | What::PartOfNotSet { .. } => 381,
            What::Moved { .. } => 382,
            What::SetTwice { .. } => 384,
            What::MovedOut(Held::Element(_)) => 508,
            What::MovedOut(Held::HasDrop(_)) => 509,
            What::MovedOut(_) => 507,
            What::Assigned(_) => 594,
            What::LentMut(_) => 596,
        }
    }
}

/// All that is wrong, in the order of the text.
pub fn check(door: &impl Door, body: BodyId, code: &Code) -> Vec<Fault> {
    let toks = std::cell::OnceCell::new();
    check_at(door, code, |n| {
        let toks = toks.get_or_init(|| {
            let mut toks = vec![];
            door.tokens(&door.body(body).toks, &mut toks);
            toks
        });
        toks.get(n as usize).or(toks.last()).map_or(0, |tok| tok.at)
    })
}
/// The same for a body whose text is not the door's own, as its macros have been expanded. `place`: where the token of
/// this number stands.
pub fn check_at(door: &impl Door, code: &Code, place: impl Fn(u32) -> u32) -> Vec<Fault> {
    let mut faults = found(door.terms(), &[], code);
    if !faults.is_empty() {
        let endless = Types::new(door).endless_calls(code);
        if !endless.is_empty() {
            faults = found(door.terms(), &endless, code)
        }
    }
    if faults.is_empty() {
        return vec![];
    }
    let in_text = |spot| match spot {
        Spot::Text(at) => at,
        Spot::Token(n) | Spot::Place(_, n) => place(n),
    };
    let told = |Found { what, place, by_pattern, at, moved }: Found| Fault {
        what,
        place,
        by_pattern,
        at: in_text(at),
        moved: moved.into_iter().map(in_text).collect(),
    };
    let mut faults: Vec<Fault> = faults.into_iter().map(told).collect();
    faults.sort_by_key(|fault| fault.at);
    faults
}

fn found(terms: &Global, calls: &[(ClosureId, InstId)], code: &Code) -> Vec<Found> {
    let endless = Endless { never: terms.primitive(Primitive::Never), calls };
    let mut faults = Vec::new();
    let mut wrong = Vec::new();
    // What has the instructions of another one was looked at with that.
    for f in (0..code.fns.len()).filter(|f| code.fns[*f].like.is_none()) {
        let before = faults.len();
        gone::check(terms, endless, code, f, &mut faults);
        if faults.len() > before {
            wrong.push(code.fns[f].begins)
        }
    }
    // What a closure takes that is gone is not told if something is wrong in the closure.
    faults.retain(|fault| {
        !matches!((fault.what, fault.at), (What::Moved { .. }, Spot::Text(at)) if at > 0 && wrong.contains(&at))
    });
    faults
}

/// All steps of a body, for who looks for a mistake.
pub fn show(terms: &Global, code: &Code) -> String {
    use std::fmt::Write;
    let endless = Endless { never: terms.primitive(Primitive::Never), calls: &[] };
    let mut text = String::new();
    for f in &code.fns {
        steps::each(endless, code, f, |step, spot| {
            let line = match step {
                steps::Step::Do { how, place, .. } => {
                    let way = &code.projs[place.from as usize..][..place.len as usize];
                    format!("{how:?} {} {way:?}", place.local.index())
                }
                other => format!("{other:?}"),
            };
            writeln!(text, "{spot:?}: {line}").expect("a text takes all")
        });
        text.push_str("----\n")
    }
    text
}
