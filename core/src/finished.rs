//! What is known of the finished body of a fn for certain arguments: what the inliner has made of it for all who call
//! it. Many threads ask at once, and the first answer counts.
use crate::ir::Kept;
use std::sync::atomic::{AtomicUsize, Ordering::*};

#[derive(Clone, Copy)]
pub enum Finished {
    NotYet,
    /// Somebody makes it.
    Making,
    /// There is none that callers could take in.
    Never,
    /// The same, because it leads to more and more fns without an end. So it is with all that take it in.
    Endless,
    /// It calls itself, but the others in the circle may not all be known yet.
    Ring,
    /// The same once the whole circle is known: all the others in it are at least at `Ring`.
    Circle,
    There(&'static Kept),
}
/// The same in one word.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Packed(usize);
impl From<Finished> for Packed {
    #[inline]
    fn from(x: Finished) -> Self {
        const { assert!(std::mem::align_of::<Kept>() > 5) };
        Packed(match x {
            Finished::NotYet => 0,
            Finished::Making => 1,
            Finished::Never => 2,
            Finished::Ring => 3,
            Finished::Circle => 4,
            Finished::Endless => 5,
            Finished::There(k) => std::ptr::from_ref(k).expose_provenance(),
        })
    }
}
impl From<Packed> for Finished {
    #[inline]
    fn from(x: Packed) -> Self {
        match x.0 {
            0 => Finished::NotYet,
            1 => Finished::Making,
            2 => Finished::Never,
            3 => Finished::Ring,
            4 => Finished::Circle,
            5 => Finished::Endless,
            // SAFETY: only `From<Finished>` makes a `Packed`, so any other word was a reference that stays.
            k => Finished::There(unsafe { &*std::ptr::with_exposed_provenance(k) }),
        }
    }
}

/// Where it is noted.
#[derive(Default)]
pub struct Place(AtomicUsize);
impl Place {
    #[inline]
    pub fn now(&self) -> Finished {
        Packed(self.0.load(Acquire)).into()
    }
    /// Puts `to` in place of `from`. If that is not there any more: what is.
    pub fn change(&self, from: Finished, to: Finished) -> Result<(), Finished> {
        let (from, to) = (Packed::from(from), Packed::from(to));
        match self.0.compare_exchange(from.0, to.0, AcqRel, Acquire) {
            Ok(_) => Ok(()),
            Err(now) => Err(Packed(now).into()),
        }
    }
    /// For what is the same whoever finds it.
    pub fn put(&self, x: Finished) {
        self.0.store(Packed::from(x).0, Release);
    }
}

#[cfg(test)]
mod tests {
    use super::{Finished::*, *};

    #[test]
    fn each_is_what_it_was() {
        let k: &'static Kept = {
            let body: &'static crate::ir::Body = Box::leak(Box::default());
            Box::leak(Box::new(body.ir()))
        };
        for x in [NotYet, Making, Never, Endless, Ring, Circle, There(k)] {
            assert_eq!(std::mem::discriminant(&Finished::from(Packed::from(x))), std::mem::discriminant(&x));
        }
        assert!(matches!(Packed::from(There(k)).into(), There(x) if std::ptr::eq(x, k)));
    }
    #[test]
    fn the_first_answer_counts() {
        let p = Place::default();
        assert!(p.change(NotYet, Making).is_ok());
        assert!(matches!(p.change(NotYet, Making), Err(Making)));
        assert!(p.change(Making, Never).is_ok());
        assert!(matches!(p.change(Making, Ring), Err(Never)));
        assert!(matches!(p.now(), Never));
    }
}
