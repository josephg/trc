//! What all comparisons need.
pub mod bodies;
pub mod compare;
pub mod habits;
pub mod pairs;
pub mod speed;

use crate::Options;
use derust_traits::{ids::*, items::Items, known::*, solve::*, term::*, terms::Terms};
use derust_traits_world::{
    asked::{self, Answered, Asked, From, Question},
    ItemNumber, World,
};
use std::{collections::BTreeMap, sync::Mutex, time::Instant};

pub fn name_of(rules: Rules) -> &'static str {
    match rules {
        Rules::Old => "old",
        Rules::New => "new",
    }
}

/// The files of questions in a folder that have answers, in order.
pub fn files(options: &Options) -> Vec<(String, From)> {
    let mut found = vec![];
    for entry in std::fs::read_dir(&options.folder).expect("the folder with the data") {
        let file = entry.expect("a file").file_name().into_string().expect("a name");
        for from in From::ALL {
            if let Some(name) = file.strip_suffix(&format!(".{}.old", from.suffix())) {
                if options.wants(name) {
                    found.push((name.to_string(), from));
                }
            }
        }
    }
    found.sort_by(|a, b| (&a.0, a.1.suffix()).cmp(&(&b.0, b.1.suffix())));
    found
}
pub fn load(options: &Options) -> World {
    let start = Instant::now();
    let mut world = World::read_all(&options.folder).expect("the files of the world");
    world.note_reads = options.reads;
    eprintln!("{}, read in {:.1?}", world.summary(), start.elapsed());
    world
}
pub fn load_with_questions(options: &Options) -> (World, Vec<Asked>) {
    load_with_files(options, files(options))
}
pub fn load_with_bodies(options: &Options) -> (World, Vec<Asked>) {
    load_with_files(options, files(options).into_iter().filter(|(_, from)| *from == From::Play).collect())
}
fn load_with_files(options: &Options, files: Vec<(String, From)>) -> (World, Vec<Asked>) {
    let mut world = load(options);
    let mut asked = vec![];
    for (name, from) in files {
        asked.push(world.read_asked(&options.folder, &name, from).expect("a file of questions"));
    }
    // As a compiler would by the size of the sources.
    if !options.is_crowded {
        world.make_room();
    }
    (world, asked)
}

/// Runs `f` on every item, on so many threads; results in the order of the items.
pub fn on_threads<X: Sync, Y: Send>(threads: usize, all: &[X], f: impl Fn(&X) -> Y + Sync) -> Vec<Y> {
    let next = Mutex::new(all.iter().enumerate());
    let results: Mutex<Vec<(usize, Y)>> = Mutex::new(vec![]);
    let work = || loop {
        let Some((i, one)) = next.lock().unwrap().next() else {
            break;
        };
        let result = f(one);
        results.lock().unwrap().push((i, result));
    };
    std::thread::scope(|scope| {
        for _ in 0..threads {
            std::thread::Builder::new()
                .stack_size(STACK)
                .spawn_scoped(scope, work)
                .expect("a thread");
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_by_key(|(i, _)| *i);
    results.into_iter().map(|(_, result)| result).collect()
}

/// What a body defines. The files don't say whether an item is an opaque type or a coroutine; as no item is both, it
/// does no harm to name it as either.
pub fn own(items: &[ItemNumber]) -> Vec<Own> {
    let either = |&ItemNumber(i): &ItemNumber| [Own::Opaque(OpaqueId(i)), Own::Coroutine(CoroutineId(i))];
    items.iter().flat_map(either).collect()
}
/// Somebody who asks what the crate of a file asks.
pub fn asker<'w>(world: &'w World, asked: &Asked, question: &Question, rules: Rules) -> Asker<'w, World> {
    let mode = if question.asker == asked::Asker::Code {
        Mode::Code
    } else {
        Mode::Check
    };
    let mut asker = Asker::new(world, rules, mode);
    asker.note_reads(world.note_reads);
    asker.sees = world.seen_from(&asked.name);
    if question.asker == asked::Asker::Body {
        asker.own = own(asked.own_of(question.within));
    }
    asker
}
pub fn env_of(world: &World, question: &Question) -> EnvId {
    match question.asker {
        asked::Asker::Code => derust_traits::env::Envs::EMPTY,
        _ => world.env_of(question.within),
    }
}

/// The variables of a file, by number and kind: rustc numbers each kind by itself.
pub type Entered = BTreeMap<(u32, VarKind), Term>;

fn numbered(kind: Kind) -> Option<(u32, VarKind)> {
    match kind {
        Kind::TypeVar(i) => Some((i, VarKind::Type)),
        Kind::IntVar(i) => Some((i, VarKind::Integer)),
        Kind::FloatVar(i) => Some((i, VarKind::Float)),
        Kind::ConstVar(i) => Some((i, VarKind::Const)),
        _ => None,
    }
}
/// The term with variables of this asker for those that it had in the file, for each the same one every time.
pub fn enter(a: &mut Asker<World>, entered: &mut Entered, term: Term) -> Term {
    let mut wanted = vec![];
    a.terms.visit(term, &mut |t| {
        wanted.extend(numbered(a.terms.kind(t)));
        a.terms.global.has(t, Flags::VAR)
    });
    for variable in wanted {
        entered.entry(variable).or_insert_with(|| a.variable(variable.1));
    }
    a.terms.map(term, &mut |terms, t, _| {
        if !terms.global.has(t, Flags::VAR) {
            return Some(t);
        }
        numbered(terms.kind(t)).map(|variable| entered[&variable])
    })
}
/// With variables numbered by first use and lifetimes erased: the form in which bindings are compared.
pub fn plain(a: &mut Asker<World>, term: Term) -> Term {
    let term = a.resolve(term);
    let mut variables: Vec<Term> = vec![];
    a.terms.map(term, &mut |terms, t, _| {
        let kind = terms.kind(t);
        if matches!(kind, Kind::LifetimeVar(_) | Kind::Static | Kind::Named(_)) {
            return Some(terms.global.erased());
        }
        kind.variable()?;
        let i = variables.iter().position(|&v| v == t).unwrap_or_else(|| {
            variables.push(t);
            variables.len() - 1
        }) as u32;
        let numbered = match kind {
            Kind::TypeVar(_) => Kind::TypeVar(i),
            Kind::IntVar(_) => Kind::IntVar(i),
            Kind::FloatVar(_) => Kind::FloatVar(i),
            _ => Kind::ConstVar(i),
        };
        Some(terms.global.make(numbered, &[]))
    })
}

/// What the solver says to a question.
pub struct Got {
    pub verdict: Verdict,
    /// For a goal about a trait.
    pub choice: Choice,
    /// What the variables became, as a tuple.
    pub bindings: Option<Term>,
}

pub fn answer(a: &mut Asker<World>, question: &Question, env: EnvId) -> Got {
    let goal = a.terms.erase(question.goal);
    let mut variables = Entered::new();
    let goal = enter(a, &mut variables, goal);
    let is_trait = matches!(a.terms.kind(goal), Kind::Trait(_) | Kind::ForAll(_));
    let Outcome { verdict, choice } = a.try_all(vec![Pending::new(goal, env)]);
    let bindings = (!variables.is_empty() && verdict != Verdict::No).then(|| {
        let all: Vec<Term> = variables.into_values().collect();
        let all = a.terms.make(Kind::Tuple, &all);
        plain(a, all)
    });
    Got { verdict, choice: if is_trait { choice } else { Choice::Undecided }, bindings }
}

pub fn as_answered(verdict: Verdict) -> Answered {
    match verdict {
        Verdict::Yes => Answered::Yes,
        Verdict::Maybe => Answered::Maybe,
        Verdict::TooDeep => Answered::TooDeep,
        Verdict::No => Answered::No,
    }
}
pub fn as_choice(world: &World, choice: Choice) -> asked::Choice {
    match choice {
        Choice::Undecided => asked::Choice::Unknown,
        Choice::Nothing => asked::Choice::None,
        Choice::Is(Source::Env(_) | Source::Declared { .. }) => asked::Choice::Bound,
        Choice::Is(Source::Impl(id)) => asked::Choice::Impl(Some(world.impl_item(id))),
        Choice::Is(Source::BuiltIn) => asked::Choice::BuiltIn,
        Choice::Is(Source::Object(_)) => asked::Choice::Object,
    }
}
pub fn show(world: &World, term: Term) -> String {
    world.show(&Terms::new(world.terms()), term)
}

/// How many of each kind there were.
#[derive(Default)]
pub struct Tally(pub BTreeMap<String, u64>);

impl Tally {
    pub fn add(&mut self, what: &str) {
        *self.0.entry(what.to_string()).or_default() += 1;
    }
    pub fn join(&mut self, other: Tally) {
        for (what, n) in other.0 {
            *self.0.entry(what).or_default() += n;
        }
    }
}
