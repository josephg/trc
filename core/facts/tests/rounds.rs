//! What is marked between two rounds of a build is settled in the same build. Facts made by hand show it: one of the
//! first round has read something which changes between the rounds.
use derust_facts::{holds, Asker, Facts, Keeping, Mistake, Options, Question, Stopped, Trial, World};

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
holds! { impl Holds<()> for enum Key { Early, Between, Late } }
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
    type Shared = ();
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
    fn hold(&mut self, (): ()) {}
    fn release(&mut self, (): ()) {}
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
    build.finish(&mut world).or_panic();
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
    build.finish(&mut world).or_panic();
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

/// Each asks for the one before it and for the first, so that threads wait for each other, and for one that panics.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Link(u32);
holds! { impl Holds<()> for struct Link(number) }
struct Chain {
    panics_at: Option<u32>,
}
impl World for Chain {
    type Key = Link;
    type Value = u32;
    type Shared = ();
    type Notes = ();
    fn make<'b>(&'b self, Link(number): &'b Link, ask: &mut Asker<'_, 'b, Chain>) -> Result<u32, Stopped> {
        ask.note(Question::new(number));
        std::thread::sleep(std::time::Duration::from_micros(200));
        if self.panics_at == Some(*number) {
            std::panic::resume_unwind(Box::new("planned"));
        }
        match number.checked_sub(1) {
            Some(before) => Ok(1 + ask.get_by_key(&Link(before))?.expect("no ring")),
            None => Ok(0),
        }
    }
    fn is_same(old: &u32, new: &u32) -> bool {
        old == new
    }
    fn has_errors(_: &u32) -> bool {
        false
    }
    fn keeping(_: &Link) -> Keeping {
        Keeping::Readers
    }
    fn hold(&mut self, (): ()) {}
    fn release(&mut self, (): ()) {}
    fn count_new(&mut self, (): &()) {}
    fn sweep_new(&mut self, (): ()) {}
}

/// Nobody waits for ever for a fact whose making has panicked. It is due as before, the caller hears of the panic, and
/// the next build makes what is missing.
#[test]
fn a_panic_ends_the_round() {
    const LINKS: u32 = 200;
    for threads in [1, 8] {
        let mut world = Chain { panics_at: None };
        let options = Options { threads, alone_below: 1, stack: 16 << 20, trial: Trial::default() };
        let mut facts = Facts::new(options);
        let build = |world: &mut Chain, facts: &mut Facts<Chain>, panics_at| {
            world.panics_at = panics_at;
            let all: Vec<_> = (0..LINKS).map(|number| facts.find_or_add(&Link(number))).collect();
            facts.make(all.iter().copied());
            let mut build = facts.build(None);
            build.round(world, all);
            let ended = build.finish(world);
            assert_eq!(ended.counts.is_complete, panics_at.is_none());
            assert_eq!(ended.panics.is_empty(), panics_at.is_none());
            for panicked in ended.panics {
                assert_eq!(panicked.with.downcast_ref(), Some(&"planned"));
                assert_eq!(facts.key(panicked.fact), panics_at.map(Link).as_ref());
                assert_eq!(facts.value(panicked.fact), None);
            }
        };
        for panics_at in [0, 77, LINKS - 1] {
            build(&mut world, &mut facts, Some(panics_at));
        }
        build(&mut world, &mut facts, None);
        facts.check();
        assert!(facts.iter().all(|(_, Link(number), value)| value == Some(number)));
        assert_eq!(facts.len(), LINKS as usize);
    }
}
