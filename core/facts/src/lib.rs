//! Facts that own what they came to and the list of what they read. A clean build is the edit of an empty project.
//!
//! What a fact is and how it is made says the user of this crate, through the trait `World`. A signature is a fact, a
//! body, the code of an instance. Whatever is not a fact but may change, such as a text or a table of names, is asked
//! for by a `Question`.
//!
//! A build goes like this:
//!
//! 1. **The edit**, for which everything is the caller's own (`&mut Facts`). The world takes in what changed, and says
//!    which facts are new (`add`), gone (`forget`), have another text (`make_again`), and which questions may have
//!    another answer (`changed`). Whoever may depend on it is marked, through all that lies between.
//! 2. **Rounds** (`Build::round`), for which everything is only lent, so that many threads can work. A marked fact
//!    looks
//!    at what it read, in the order in which it asked, and is kept if nothing came out differently. Else it is made
//!    again, and if it comes to something else it tells those who read it. Between rounds the world is the caller's own
//!    again and may fill its tables from what was made; whoever read them is marked, and is due in the next round.
//! 3. **The end** (`Build::finish`): old results are let go, and what nobody needs any more is freed.
//!
//! **What always holds.** After a complete build every fact is clean, and a clean fact has read only clean facts. A
//! build that is cancelled leaves facts that are not clean, and never a clean one that has read such a one.
//!
//! **A panic** while a fact is made ends the build as if it had been cancelled, and `Build::finish` hands it over. The
//! fact stays due. The world has to bear that a `make` ends at any place: what it keeps of its own behind `&self`, it
//! must not leave half done.
//!
//! **Numbers.** What was removed keeps its number until a build is complete. Then no old result is left, and all there
//! is was made from what is there now, so the number can mean something new. The world must do the same with its own
//! numbers: `Counts::is_complete`.
//!
//! **Before the first edit** nothing is kept that only edits need: who read what, how often a fact is used, and why an
//! instance is there. `Facts::begin_edits` makes them, best when the answer is out and nobody waits.
#![forbid(unsafe_code)]

mod close;
mod edit;
mod fact;
mod ids;
mod queue;
mod readers;
mod reasons;
mod round;
mod slots;
mod state;
mod trial;
mod waits;

pub use close::{Counts, Ended};
pub use derust_holding::{holds, holds_nothing, Holds};
pub use edit::{Build, Facts, Options};
pub use ids::{FactId, Held, Question};
pub use round::{Asker, Panicked, Stopped};
pub use slots::{Number, Slots};
#[cfg(feature = "trial")]
pub use trial::{Mistake, Trial};

use std::{fmt::Debug, hash::Hash};

type Map<K, V> = std::collections::HashMap<K, V, rustc_hash::FxBuildHasher>;
type Set<K> = std::collections::HashSet<K, rustc_hash::FxBuildHasher>;

/// Who decides how long a fact is there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Keeping {
    /// The world, which adds it and forgets it: the signature of an item is there as long as the item.
    Owner,
    /// Those who read it. When the last one is gone, it goes too.
    Readers,
    /// The roots. It lives as long as a root leads to it, through what values name (`Held::Fact`). Such facts may lead
    /// to each other in a ring, so that counting would never free them.
    Roots,
}

/// What the facts are about. While a round runs it is shared by all threads and must not change; answers may be kept
/// in it that are the same whoever is first.
pub trait World: Sized + Sync {
    type Key: Clone + Eq + Hash + Debug + Send + Sync + Holds<Self::Shared>;
    /// What a fact comes to, its errors included. The facts that it names are those that it needs without having read
    /// them, all kept by `Keeping::Roots`: whom an instance calls.
    type Value: Send + Sync + Holds<Held<Self::Shared>>;
    /// What keys and values hold and the world counts, to free it: types.
    type Shared;
    /// What a thread wants to remember of its round, for `count_new` and `sweep_new`: types that it was the first to
    /// name.
    type Notes: Default + Send;

    /// Makes a fact. Whatever may change is asked for through `ask`, and nowhere else.
    fn make<'b>(&'b self, key: &'b Self::Key, ask: &mut Asker<'_, 'b, Self>) -> Result<Self::Value, Stopped>;
    /// Do those who read `old` find the same in `new`? What nobody can ask for, like errors, does not count.
    fn is_same(old: &Self::Value, new: &Self::Value) -> bool;
    fn has_errors(value: &Self::Value) -> bool;

    fn keeping(key: &Self::Key) -> Keeping;

    /// One more holds it. What a value holds counts from when it was made, and what a key holds if the roots keep the
    /// fact, from when the fact is known to the counts. Only called once there are edits.
    fn hold(&mut self, shared: Self::Shared);
    fn release(&mut self, shared: Self::Shared);
    /// What a thread noted is new: before anything is held.
    fn count_new(&mut self, notes: &Self::Notes);
    /// The same after all is held. What nobody holds can go.
    fn sweep_new(&mut self, notes: Self::Notes);
}
