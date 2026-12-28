//! The evaluators (`Fx`) that a thread keeps from one question to the next, of which there are thousands: a new one
//! clears 32 KB and gets a table of all symbols.
//!
//! What is kept borrows nothing, so it does not keep a crate from going away. But it knows things of the crate that it
//! was used for, as what names mean there. So it only ever serves that one again, by `G::id`, which no other crate of
//! this process gets.
use crate::{
    fx::{Fx, Room},
    glob::G,
    mac::{XRoom, X},
};
use std::cell::RefCell;

/// What an evaluator is used for. Each kind has its own, as one may need another while it is at work.
#[derive(Clone, Copy)]
pub enum For {
    Constants,
    Questions,
    Bodies,
}
struct Kept {
    of: usize,
    room: Room,
    x: XRoom,
    readers: Vec<Kept>,
}
impl Kept {
    fn new(fx: Fx) -> Self {
        let Fx { g, readers, reader: _, ahead: _, x, room } = fx;
        Kept {
            of: g.id,
            room,
            x: x.put_aside(),
            readers: readers.into_iter().map(|r| Kept::new(*r)).collect(),
        }
    }
    /// For the same crate as before.
    fn used(self, g: &G) -> Fx<'_> {
        assert!(self.of == g.id, "an evaluator of another crate");
        let readers = self.readers.into_iter().map(|r| Box::new(r.used(g))).collect();
        Fx { g, readers, reader: None, ahead: Default::default(), x: Box::new(X::with(g, self.x)), room: self.room }
    }
}
/// In a project a thread works for one crate after the other: it keeps those for a few.
const FEW: usize = 6;
thread_local! {
    static KEPT: [RefCell<Vec<Kept>>; 3] = const { [const { RefCell::new(vec![]) }; 3] };
}

/// One that this thread has kept for `g`, or a new one.
pub fn take(what: For, g: &G) -> Fx<'_> {
    let old = KEPT.with(|k| {
        let mut l = k[what as usize].borrow_mut();
        let at = l.iter().rposition(|x| x.of == g.id)?;
        Some(l.remove(at))
    });
    old.map(|x| x.used(g))
        .filter(|fx| fx.has_all_names())
        .unwrap_or_else(|| Fx::new(g))
}
/// Keeps `fx`. Not after an error, when its state is not to be trusted.
pub fn put(what: For, fx: Fx) {
    let new = Kept::new(fx);
    let old = KEPT.with(|k| {
        let mut l = k[what as usize].borrow_mut();
        l.push(new);
        (l.len() > FEW).then(|| l.remove(0))
    });
    // Its memory goes to others, for which nobody may hold the list.
    drop(old);
}
