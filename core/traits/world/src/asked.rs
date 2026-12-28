//! What rustc asked of its solvers, and what they answered.
use crate::{read::Words, ItemNumber, World};
use derust_traits::{ids::CrateId, term::Term};
use rustc_hash::FxHashMap;
use std::{io, path::Path};

/// Which file questions come from.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum From {
    /// Of finished code, `NAME.world`.
    World,
    /// Of the type checker while it reads bodies, `NAME.play`.
    Play,
}

impl From {
    pub const ALL: [From; 2] = [From::World, From::Play];
    pub fn suffix(self) -> &'static str {
        match self {
            From::World => "world",
            From::Play => "play",
        }
    }
}

/// Who asked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asker {
    /// The type checker, in a body.
    Body,
    /// Of code that is checked already, where all types are known.
    Finished,
    /// The maker of code.
    Code,
}

#[derive(Debug)]
pub struct Question {
    pub id: u32,
    pub asker: Asker,
    /// The item in which it is asked.
    pub within: ItemNumber,
    pub goal: Term,
}

/// What happened in a body, in order.
#[derive(Clone, Copy, Debug)]
pub enum Event {
    /// Two types must be equal.
    Bind(Term, Term),
    /// A question, and what rustc said this time.
    Ask { goal: Term, is_trial: bool, said: Answered },
}

#[derive(Debug)]
pub struct Body {
    pub item: ItemNumber,
    /// The opaque types and coroutines that it defines.
    pub own: Vec<ItemNumber>,
    pub events: Vec<Event>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answered {
    Yes,
    Maybe,
    TooDeep,
    No,
    /// rustc gave up.
    GaveUp,
    /// The driver could not hand the question over.
    Unread,
}

impl Answered {
    pub(crate) fn from_letter(letter: char) -> Self {
        match letter {
            'Y' => Answered::Yes,
            'M' => Answered::Maybe,
            'O' => Answered::TooDeep,
            'N' => Answered::No,
            '!' => Answered::GaveUp,
            '?' => Answered::Unread,
            _ => panic!("an answer {letter}"),
        }
    }
    pub fn letter(self) -> char {
        match self {
            Answered::Yes => 'Y',
            Answered::Maybe => 'M',
            Answered::TooDeep => 'O',
            Answered::No => 'N',
            Answered::GaveUp => '!',
            Answered::Unread => '?',
        }
    }
}

/// By what a goal about a trait holds, as far as rustc's answer tells.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
    Unknown,
    None,
    Bound,
    Impl(Option<ItemNumber>),
    BuiltIn,
    Object,
}

impl Choice {
    pub fn letter(self) -> char {
        match self {
            Choice::Unknown => 'M',
            Choice::None => 'N',
            Choice::Bound => 'P',
            Choice::Impl(_) => 'I',
            Choice::BuiltIn => 'B',
            Choice::Object => 'O',
        }
    }
}

/// A relation that a solver registered.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RelationKind {
    Equal,
    /// The second lifetime lives at least as long as the first.
    Outlives,
    /// The first is a type.
    TypeOutlives,
}

/// The answer of one of rustc's solvers.
#[derive(Clone, Debug)]
pub struct Said {
    pub answered: Answered,
    pub choice: Choice,
    /// What the variables of the question became, as a tuple.
    pub bindings: Option<Term>,
    /// The lifetimes of the question by their numbers, and what they were for the solver.
    pub lifetimes: Vec<(u32, Term)>,
    pub relations: Vec<(RelationKind, Term, Term)>,
}

/// One file of questions, with the answers of both solvers of rustc.
pub struct Asked {
    pub name: Box<str>,
    pub from: From,
    pub questions: Vec<Question>,
    pub bodies: Vec<Body>,
    /// By the number of the question, for the old and the new solver.
    pub said: [FxHashMap<u32, Said>; 2],
}

impl Asked {
    /// The opaque types and coroutines that the body of an item defines.
    pub fn own_of(&self, item: ItemNumber) -> &[ItemNumber] {
        // An item that was played twice says the same each time.
        self.bodies.iter().rfind(|b| b.item == item).map_or(&[], |b| &b.own)
    }

    pub(crate) fn read(world: &mut World, folder: &Path, name: &str, from: From) -> io::Result<Asked> {
        let suffix = from.suffix();
        let mut asked = Asked {
            name: name.into(),
            from,
            questions: vec![],
            bodies: vec![],
            said: Default::default(),
        };
        world.read(&folder.join(format!("{name}.{suffix}")), |_, what, words| asked.line(what, words))?;
        for (said, solver) in asked.said.iter_mut().zip(["old", "new"]) {
            let path = folder.join(format!("{name}.{suffix}.{solver}"));
            if path.exists() {
                world.read(&path, |_, what, words| {
                    if what == "r" {
                        let id = words.number() as u32;
                        said.insert(id, answer(words));
                    }
                })?;
            }
        }
        Ok(asked)
    }

    fn line(&mut self, what: &str, words: &mut Words) {
        match what {
            "q" => {
                let id = words.number() as u32;
                let asker = match words.letter() {
                    'p' => Asker::Body,
                    'c' => Asker::Code,
                    _ => Asker::Finished,
                };
                let within = words.item();
                words.next();
                self.questions.push(Question { id, asker, within, goal: words.term() });
            }
            "play" => {
                let item = words.item();
                let own = words.list(Words::item);
                self.bodies.push(Body { item, own, events: vec![] });
            }
            "b" => self.event(Event::Bind(words.term(), words.term())),
            "a" | "s" => {
                words.next();
                let goal = words.term();
                self.event(Event::Ask { goal, is_trial: what == "s", said: Answered::from_letter(words.letter()) });
            }
            _ => {}
        }
    }
    fn event(&mut self, event: Event) {
        self.bodies.last_mut().expect("a body has begun").events.push(event);
    }
}

fn answer(words: &mut Words) -> Said {
    let answered = Answered::from_letter(words.letter());
    let choice = words.next().unwrap_or("-");
    let by = choice.get(1..).filter(|by| !by.is_empty()).map(|by| words.item_at(by));
    let choice = match choice.chars().next() {
        Some('N') => Choice::None,
        Some('P') => Choice::Bound,
        Some('I') => Choice::Impl(by),
        Some('B') => Choice::BuiltIn,
        Some('O') => Choice::Object,
        _ => Choice::Unknown,
    };
    let bindings = words.maybe_term();
    let (mut lifetimes, mut relations) = (vec![], vec![]);
    if words.next().is_some() {
        lifetimes = words.list(|w| {
            let (number, term) = w.word().split_once(':').expect("a number and a term");
            (number.parse().expect("the number of a lifetime"), w.term_at(term))
        });
        while let Some(word) = words.next() {
            let mut parts = word.split(':');
            let kind = match parts.next() {
                Some("t") => RelationKind::TypeOutlives,
                Some("o") => RelationKind::Outlives,
                _ => RelationKind::Equal,
            };
            let mut side = || words.term_at(parts.next().expect("two sides"));
            relations.push((kind, side(), side()));
        }
    }
    Said { answered, choice, bindings, lifetimes, relations }
}

/// Two impls of a trait, and whether some type fits both.
#[derive(Clone, Copy, Debug)]
pub struct Pair {
    pub impls: [ItemNumber; 2],
    /// One of them stands in the crate that asks, which would not compile if they overlapped.
    pub is_own: bool,
    pub said: Answered,
}

/// What rustc said about pairs of impls as one crate sees them, `NAME.pairs`.
pub struct Pairs {
    pub name: String,
    pub here: CrateId,
    /// Whether the crate has `feature(with_negative_coherence)`.
    pub negative_counts: bool,
    pub pairs: Vec<Pair>,
}

impl Pairs {
    /// `None`: the crate itself is not in the data.
    pub fn read(world: &mut World, path: &Path) -> io::Result<Option<Pairs>> {
        let name = path
            .file_stem()
            .and_then(|n| n.to_str())
            .expect("the name of a crate")
            .to_string();
        let (mut here, mut negative_counts, mut pairs) = (None, false, vec![]);
        world.read(path, |_, what, words| match what {
            "here" => {
                here = words.word().get(..16).and_then(|id| u64::from_str_radix(id, 16).ok());
                negative_counts = words.flag();
            }
            "pair" => {
                let impls = [words.item(), words.item()];
                let is_own = words.flag();
                pairs.push(Pair { impls, is_own, said: Answered::from_letter(words.letter()) });
            }
            _ => {}
        })?;
        let here = here.and_then(|id| world.crate_with(id));
        Ok(here.map(|here| Pairs { name, here, negative_counts, pairs }))
    }
}
