//! What is known of the finished body of a fn for certain arguments: what the inliner has made of it for all who call
//! it. Many threads ask at once, and the first answer counts.
use crate::ir::Kept;
use derust_rows::told::ToldRef;
use std::sync::atomic::{AtomicU8, Ordering::*};

#[derive(Clone, Copy, Default)]
pub enum Finished {
    #[default]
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
/// Which of these it is.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Is {
    NotYet,
    Making,
    Never,
    Endless,
    Ring,
    Circle,
    There,
}
impl Is {
    const ALL: [Is; 7] = [Is::NotYet, Is::Making, Is::Never, Is::Endless, Is::Ring, Is::Circle, Is::There];
    fn of(x: Finished) -> Is {
        match x {
            Finished::NotYet => Is::NotYet,
            Finished::Making => Is::Making,
            Finished::Never => Is::Never,
            Finished::Endless => Is::Endless,
            Finished::Ring => Is::Ring,
            Finished::Circle => Is::Circle,
            Finished::There(_) => Is::There,
        }
    }
}

/// Where it is noted.
pub struct Place {
    is: AtomicU8,
    /// The body of one that is there. It is told before that is, and the first one stays: any other is the same.
    there: ToldRef<Kept>,
}
impl Default for Place {
    fn default() -> Self {
        Place { is: AtomicU8::new(Is::NotYet as u8), there: ToldRef::NOTHING }
    }
}
impl Place {
    fn meant(&self, is: u8) -> Finished {
        match Is::ALL[is as usize] {
            Is::NotYet => Finished::NotYet,
            Is::Making => Finished::Making,
            Is::Never => Finished::Never,
            Is::Endless => Finished::Endless,
            Is::Ring => Finished::Ring,
            Is::Circle => Finished::Circle,
            Is::There => Finished::There(self.there.get().expect("the body is told first")),
        }
    }
    fn tell(&self, x: Finished) -> u8 {
        if let Finished::There(k) = x {
            self.there.get_or_set(k);
        }
        Is::of(x) as u8
    }
    #[inline]
    pub fn now(&self) -> Finished {
        self.meant(self.is.load(Acquire))
    }
    /// Puts `to` in place of `from`. If that is not there any more: what is.
    pub fn change(&self, from: Finished, to: Finished) -> Result<(), Finished> {
        match self.is.compare_exchange(Is::of(from) as u8, self.tell(to), AcqRel, Acquire) {
            Ok(_) => Ok(()),
            Err(now) => Err(self.meant(now)),
        }
    }
    /// For what is the same whoever finds it.
    pub fn put(&self, x: Finished) {
        self.is.store(self.tell(x), Release);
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
            let place = Place::default();
            place.put(x);
            assert_eq!(std::mem::discriminant(&place.now()), std::mem::discriminant(&x));
            assert!(!matches!(x, There(_)) || matches!(place.now(), There(x) if std::ptr::eq(x, k)));
        }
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
