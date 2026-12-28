//! What is marked between two rounds of a build is settled in the same build. Facts made by hand show it: one of the
//! first round has read something which changes between the rounds.
use derust_facts::{Asker, FactId, Facts, Keeping, Mistake, Options, Question, Stopped, Trial, World};

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Key {
    /// Made in the first round. It asks for `Between` once it is told to.
    Early,
    /// Kept only by its readers. It asks the world.
    Between,
    /// Has read `Between` from the beginning, and stops doing so in the second round. So nobody of that round asks for
    /// `Between`, though `Early` has.
    Late,
}
#[derive(Default)]
struct Hand {
    does_early_ask: bool,
    does_late_ask: bool,
    /// What the world answers. `Between` tells only whether it is even.
    number: u32,
}
const NUMBER: u32 = 1;
const DOES_LATE_ASK: u32 = 2;

impl World for Hand {
    type Key = Key;
    type Value = bool;
    type Notes = ();
    fn make<'b>(&'b self, key: &'b Key, ask: &mut Asker<'_, 'b, Hand>) -> Result<bool, Stopped> {
        match key {
            Key::Early if !self.does_early_ask => Ok(false),
            Key::Late if !self.does_late_ask => {
                ask.note(Question::new(DOES_LATE_ASK));
                Ok(false)
            }
            Key::Early | Key::Late => {
                if *key == Key::Late {
                    ask.note(Question::new(DOES_LATE_ASK));
                }
                Ok(*ask.get_by_key(&Key::Between)?.expect("no ring"))
            }
            Key::Between => {
                ask.note(Question::new(NUMBER));
                Ok(self.number % 2 == 0)
            }
        }
    }
    fn is_same(old: &bool, new: &bool) -> bool {
        old == new
    }
    fn has_errors(_: &bool) -> bool {
        false
    }
    fn keeping(key: &Key) -> Keeping {
        if *key == Key::Between {
            Keeping::Readers
        } else {
            Keeping::Owner
        }
    }
    fn leads_to(_: &bool) -> &[FactId] {
        &[]
    }
    fn hold_key(&mut self, _: &Key) {}
    fn release_key(&mut self, _: &Key) {}
    fn hold_value(&mut self, _: &bool) {}
    fn release_value(&mut self, _: &bool) {}
    fn count_new(&mut self, (): &()) {}
    fn sweep_new(&mut self, (): ()) {}
}

/// `Early` reads `Between` for the first time, and then the world says `number`. What `Early` came to.
fn early_after(number: u32, mistake: Option<Mistake>) -> bool {
    let mut world = Hand { does_early_ask: false, does_late_ask: true, number: 2 };
    let mut facts = Facts::new(Options { trial: Trial { mistake, shakes: false }, ..Options::default() });
    let (early, late) = (facts.add(Key::Early), facts.add(Key::Late));
    facts.make([early, late]);
    let mut build = facts.build(None);
    build.round(&world, vec![early, late]);
    build.finish(&mut world);
    facts.begin_edits(&mut world, []);

    world.does_early_ask = true;
    facts.make_again(early);
    let mut build = facts.build(None);
    build.round(&world, vec![early]);
    world.number = number;
    world.does_late_ask = false;
    build.changed(Question::new(NUMBER));
    build.changed(Question::new(DOES_LATE_ASK));
    let due = build.due().map(|(id, _)| id).collect();
    build.round(&world, due);
    build.finish(&mut world);
    facts.check();
    *facts.value(early).expect("it was made")
}

#[test]
fn what_is_marked_between_rounds_is_settled() {
    // Another number, and `Between` comes out as before.
    assert!(early_after(4, None));
}
#[test]
#[should_panic(expected = "Between")]
fn marks_that_wait_are_found() {
    early_after(4, Some(Mistake::MarksWait));
}
/// `Early` could not know what comes: the owner of the facts has made it too early, and hears of it.
#[test]
#[should_panic(expected = "has read in this build what changed after it")]
fn who_reads_too_early_is_told() {
    early_after(3, None);
}
