//! Variables that are `mut` and never changed. What would be an error without the `mut` needs it; in doubt it does.
//! rustc: `lint_unused_mut`.
use crate::steps::{self, Endless, How, Step};
use derust_body::code::{Borrow, By, Code, LocalId, PlaceId, Within};
use derust_body::door::Door;
use derust_traits::term::Primitive;

#[derive(Clone, Copy, Default)]
struct Seen {
    is_changed: bool,
    writes: u32,
    has_begun: bool,
    /// Since it began another way has come in, so that a write may be the second one there.
    is_late: bool,
}

pub fn needless_mut(door: &impl Door, code: &Code) -> Vec<LocalId> {
    let is_asked = |n: &usize| code.locals[*n].mutable && code.locals[*n].name.is_some();
    if !(0..code.locals.len()).any(|n| is_asked(&n)) {
        return vec![];
    }
    let mut seen = vec![Seen::default(); code.locals.len()];
    let endless = Endless { never: door.terms().primitive(Primitive::Never), calls: &[] };
    // Whether the place is reached without a reference or pointer.
    let is_own = |way: Option<PlaceId>, len: u32| match way {
        Some(place) => !code.way(place).iter().any(|step| {
            matches!(step.from, Within::Shared | Within::Unique | Within::Raw { .. } | Within::Static { .. })
        }),
        // Nothing is known of the way.
        None => len == 0,
    };
    for (id, f) in code.fns.iter().enumerate() {
        // The parameters are the first locals of their function, and have a value.
        let first = code.locals.iter().position(|local| local.owner.index() == id).unwrap_or(0);
        for of in seen.iter_mut().skip(first).take(f.params as usize) {
            of.writes = 1
        }
    }
    for f in &code.fns {
        steps::each(endless, code, f, |step, _| match step {
            Step::Do { how, place, way } => {
                let of = &mut seen[place.local.index()];
                match how {
                    How::Write if place.len == 0 => {
                        of.writes += 1;
                        of.is_changed |= of.writes > 1 || of.is_late
                    }
                    How::Write | How::Lend(Borrow::Mut | Borrow::TwoPhase | Borrow::RawMut) | How::Capture(By::Mut) => {
                        of.is_changed |= way.is_none() || is_own(way, place.len)
                    }
                    _ => {}
                }
            }
            Step::Begin(local, _) => seen[local.index()].has_begun = true,
            Step::Label(_) => seen.iter_mut().for_each(|of| of.is_late = of.has_begun),
            _ => {}
        })
    }
    // Of one that is never reached nothing is known.
    let is_needless = |n: &usize| !seen[*n].is_changed && (seen[*n].has_begun || seen[*n].writes > 0);
    (0..code.locals.len()).filter(is_asked).filter(is_needless).map(|n| LocalId(n as u32)).collect()
}
