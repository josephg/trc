//! Which loans an access is in the way of. rustc: `places_conflict` and `check_access_for_conflict`.
use super::regions::{Point, Region};
use crate::steps::Spot;
use derust_body::code::{Borrow, Place, Proj, Within};

/// What is lent.
#[derive(Clone, Debug)]
pub struct Loan {
    pub place: Place,
    /// By step of the way: what it starts from.
    pub way: Box<[Within]>,
    /// See `Walk::lengths`.
    pub lens: Box<[Option<u64>]>,
    pub how: Lent,
    pub region: Region,
    pub at: Point,
    /// `Borrow::TwoPhase`: up to there it only reads.
    pub active: Option<Point>,
    pub spot: Spot,
    pub by_closure: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lent {
    Shared,
    Mut,
    /// By a closure that changes what a `&mut` leads to, which need not be `mut` itself for this.
    Unique,
}
impl Lent {
    pub fn of(how: Borrow) -> Option<Lent> {
        match how {
            Borrow::Shared => Some(Lent::Shared),
            Borrow::Mut | Borrow::TwoPhase => Some(Lent::Mut),
            // What a raw pointer leads to nobody watches.
            Borrow::RawConst | Borrow::RawMut => None,
        }
    }
    pub fn is_mut(self) -> bool {
        self != Lent::Shared
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Access {
    Copied,
    LentShared,
    LentMut,
    /// The first phase: it only reads as yet.
    Reserved,
    /// Its second phase begins.
    Activated,
    /// See `Lent::Unique`.
    LentUnique,
    Moved,
    Assigned,
    /// The old value of a place that is assigned.
    Replaced,
    Dropped,
    /// The variable is gone.
    Ended,
}
/// How far an access goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Depth {
    /// The value itself, but nothing that it leads to.
    Shallow,
    Deep,
    /// What a drop reaches.
    Drop,
}
impl Access {
    fn depth(self) -> Depth {
        match self {
            Access::Assigned | Access::Ended => Depth::Shallow,
            Access::Dropped | Access::Replaced => Depth::Drop,
            _ => Depth::Deep,
        }
    }
}

/// Something that is done with a place.
#[derive(Clone, Debug)]
pub struct Event {
    pub access: Access,
    pub place: Place,
    pub lens: Box<[Option<u64>]>,
    pub at: Point,
    pub spot: Spot,
    /// The loan that this makes or activates: it is not in its own way there.
    pub own: Option<usize>,
}

/// Whether the loan would have to be over by then.
pub fn is_in_the_way(projs: &[Proj], number: usize, loan: &Loan, event: &Event) -> bool {
    if loan.place.local != event.place.local || event.own == Some(number) && event.access == Access::Activated {
        return false;
    }
    let is_active = loan.active.is_none_or(|active| !(loan.at < event.at && event.at <= active));
    let only_reads = !loan.how.is_mut() || !is_active;
    let is_harmless = match event.access {
        Access::Copied | Access::LentShared => only_reads,
        // rustc allows a `&` that was there before the first phase, but not one within it that lasts.
        Access::Reserved => !loan.how.is_mut(),
        Access::LentMut
        | Access::Activated
        | Access::LentUnique
        | Access::Moved
        | Access::Assigned
        | Access::Replaced
        | Access::Dropped
        | Access::Ended => false,
    };
    !is_harmless && meet(projs, loan, event)
}

/// Whether the access reaches what is lent.
fn meet(projs: &[Proj], loan: &Loan, event: &Event) -> bool {
    let (place, depth) = (event.place, event.access.depth());
    let way = |place: Place| &projs[place.from as usize..][..place.len as usize];
    let (lent, used) = (way(loan.place), way(place));
    for (n, (a, b)) in lent.iter().zip(used).enumerate() {
        let len = loan.lens.get(n).or(event.lens.get(n)).copied().flatten();
        if are_apart(*a, *b, loan.way.get(n) == Some(&Within::Union), len) {
            return false;
        }
    }
    // Behind the end of the access: does it go on to what is lent there?
    for (n, proj) in lent.iter().enumerate().skip(used.len()) {
        let from = loan.way.get(n).copied().unwrap_or(Within::Plain);
        match (proj, from, depth) {
            (Proj::Deref, _, Depth::Shallow) => return false,
            // What a reference leads to is not dropped with it.
            (
                Proj::Deref,
                Within::Shared | Within::Unique | Within::Raw { .. } | Within::Static { .. },
                Depth::Drop,
            ) => {
                return false;
            }
            // A `drop` of the user's may do anything with it.
            (Proj::Field { .. }, Within::HasDrop, Depth::Drop) => return true,
            _ => {}
        }
    }
    true
}
/// Whether the two steps from the same place lead to different ones for sure. `len`: of an array.
fn are_apart(a: Proj, b: Proj, of_union: bool, len: Option<u64>) -> bool {
    // The elements of an array that a step leads to, from the first to behind the last.
    let elements = |proj: Proj| {
        let len = len?;
        Some(match proj {
            Proj::At { index, from_end: false } => (index.into(), u64::from(index) + 1),
            Proj::At { index, from_end: true } => (len.checked_sub(index.into())?, len.checked_sub(index.into())? + 1),
            Proj::Sub { from, to } => (from.into(), len.checked_sub(to.into())?),
            _ => return None,
        })
    };
    if let (Some((a, end_a)), Some((b, end_b))) = (elements(a), elements(b)) {
        return end_a <= b || end_b <= a;
    }
    match (a, b) {
        (Proj::Field { variant: v, field: f }, Proj::Field { variant: w, field: g }) => (v, f) != (w, g) && !of_union,
        // One from each end: of one pattern, which wants so many elements that they are apart.
        // TODO of two patterns they may be one, and how many the second one wants is not told.
        (Proj::At { index: i, from_end: x }, Proj::At { index: j, from_end: y }) => x != y || i != j,
        (Proj::At { index, from_end: false }, Proj::Sub { from, .. })
        | (Proj::Sub { from, .. }, Proj::At { index, from_end: false }) => index < from,
        (Proj::At { index, from_end: true }, Proj::Sub { to, .. })
        | (Proj::Sub { to, .. }, Proj::At { index, from_end: true }) => index <= to,
        _ => false,
    }
}
/// Whether nobody can get at what was lent by the same way any more: it is another place from here on.
pub fn ends_loan(projs: &[Proj], loan: &Loan, event: &Event) -> bool {
    match event.access {
        Access::Ended => true,
        Access::Assigned => {
            let way = |place: Place| &projs[place.from as usize..][..place.len as usize];
            let used = way(event.place);
            // Of an element nobody knows which one it is.
            way(loan.place).starts_with(used) && !used.iter().any(|proj| matches!(proj, Proj::Index(_)))
        }
        _ => false,
    }
}
