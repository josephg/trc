//! Every question against rustc: the verdict, the impl or bound chosen, and what the variables became.
use super::*;
use derust_traits_world::asked::Said;

/// What one file of questions gave.
#[derive(Default)]
struct Sum {
    line: String,
    asked: u64,
    /// Where the solver differs from rustc, and where rustc's two solvers do, with examples.
    differs: Tally,
    rustc_differs: Tally,
    examples: BTreeMap<String, Vec<String>>,
    rustc_examples: BTreeMap<String, Vec<String>>,
    gaps: BTreeMap<Gap, u64>,
}

/// `None`: the same. Else in what they differ.
fn difference(world: &World, got: &Got, said: &Said, goal: Term) -> Option<String> {
    let terms = Terms::new(world.terms());
    let inner = match terms.kind(goal) {
        Kind::ForAll(_) => terms.child(goal, 0),
        _ => goal,
    };
    let kind = match terms.kind(inner) {
        Kind::Trait(_) => "trait",
        Kind::NotTrait(_) => "not",
        Kind::Equal => "assoc",
        Kind::WellFormed => "wf",
        _ => "other",
    };
    let verdict = as_answered(got.verdict);
    if verdict != said.answered {
        return Some(format!("{kind}: verdict {} for {}", verdict.letter(), said.answered.letter()));
    }
    if said.bindings.is_some() && got.bindings != erased(world, said.bindings) {
        return Some(format!("{kind}: bindings, {}", said.answered.letter()));
    }
    let choice = as_choice(world, got.choice);
    let is_chosen = kind == "trait" && said.answered == Answered::Yes && said.choice != asked::Choice::Unknown;
    (is_chosen && choice != said.choice).then(|| format!("{kind}: by {} for {}", choice.letter(), said.choice.letter()))
}
fn erased(world: &World, term: Option<Term>) -> Option<Term> {
    term.map(|t| Terms::new(world.terms()).erase(t))
}
fn show_answer(world: &World, answered: Answered, choice: asked::Choice, bindings: Option<Term>) -> String {
    let by = match choice {
        asked::Choice::Impl(Some(item)) => format!(" {}", world.path(item)),
        _ => String::new(),
    };
    let bindings = bindings.map_or("-".into(), |b| show(world, b));
    format!("{} by {}{by} binds {bindings}", answered.letter(), choice.letter())
}
fn show_got(world: &World, got: &Got) -> String {
    show_answer(world, as_answered(got.verdict), as_choice(world, got.choice), got.bindings)
}
fn show_said(world: &World, said: &Said) -> String {
    show_answer(world, said.answered, said.choice, said.bindings)
}
fn text_of(gap: Gap) -> &'static str {
    match gap {
        Gap::AsyncClosure => "async closure",
        Gap::AutoTraitOfOddType => "auto trait of an odd type",
        Gap::BuiltInAssocType => "built-in associated type",
        Gap::HiddenTypeUnknown => "hidden type unknown",
        Gap::ImplWithoutItem => "impl without the associated item",
        Gap::NestedTooDeep => "nested too deep",
        Gap::OddTrait => "transmute, field or as-dyn trait",
        Gap::OutOfFuel => "out of fuel",
        Gap::PredicateNotCovered => "predicate not covered",
        Gap::UnknownAssoc => "unknown associated item",
        Gap::UnknownFunction => "unknown function",
        Gap::UnknownTrait => "unknown trait",
        Gap::UnknownType => "unknown type",
        Gap::UpcastUnderFor => "upcast under for",
        Gap::ValueNotWorkedOut => "value of a constant or of an unsized impl",
    }
}

/// Where rustc's two solvers differ, in the same words.
fn rustc_difference(world: &World, old: &Said, new: &Said) -> Option<String> {
    let are_chosen = old.answered == Answered::Yes && ![old.choice, new.choice].contains(&asked::Choice::Unknown);
    let letter = old.answered.letter();
    if old.answered != new.answered {
        Some(format!("verdict old {letter}, new {}", new.answered.letter()))
    } else if erased(world, old.bindings) != erased(world, new.bindings) {
        Some(format!("bindings, {letter}"))
    } else if are_chosen && old.choice != new.choice {
        Some(format!("by old {}, new {}", old.choice.letter(), new.choice.letter()))
    } else {
        None
    }
}

fn check_file(world: &World, asked: &Asked, show_most: usize) -> Sum {
    let mut sum = Sum::default();
    let (mut wrong, mut apart, mut unread) = ([0u64; 2], 0, 0);
    let add_example = |all: &mut BTreeMap<String, Vec<String>>, what: String, example: &dyn Fn() -> String| {
        let there = all.entry(what).or_default();
        if there.len() < show_most {
            there.push(example());
        }
    };
    for question in &asked.questions {
        let said = [0, 1].map(|i| asked.said[i].get(&question.id));
        let [Some(old), Some(new)] = said else {
            unread += 1;
            continue;
        };
        if [old, new]
            .iter()
            .any(|s| matches!(s.answered, Answered::Unread | Answered::GaveUp))
        {
            unread += 1;
            continue;
        }
        sum.asked += 1;
        let title = || {
            let (file, id, within) = (asked.from.suffix(), question.id, world.path(question.within));
            format!("{}.{file} {id} in {within}: {}", asked.name, show(world, question.goal))
        };
        if let Some(what) = rustc_difference(world, old, new) {
            apart += 1;
            sum.rustc_differs.add(&what);
            add_example(&mut sum.rustc_examples, what, &|| {
                format!("{}\n    old {}\n    new {}", title(), show_said(world, old), show_said(world, new))
            });
        }
        for (i, rules) in crate::BOTH_RULES.into_iter().enumerate() {
            let said = [old, new][i];
            let mut a = asker(world, asked, question, rules);
            let got = answer(&mut a, question, env_of(world, question));
            for (&gap, n) in &a.counts.gaps {
                *sum.gaps.entry(gap).or_default() += n;
            }
            let Some(what) = difference(world, &got, said, question.goal) else {
                continue;
            };
            wrong[i] += 1;
            let gap = a
                .counts
                .gaps
                .keys()
                .min()
                .map_or(String::new(), |&gap| format!(" ({})", text_of(gap)));
            let what = format!("{} {what}{gap}", name_of(rules));
            sum.differs.add(&what);
            add_example(&mut sum.examples, what, &|| {
                format!("{}\n    lab   {}\n    rustc {}", title(), show_got(world, &got), show_said(world, said))
            });
        }
    }
    let name = format!("{}.{}", asked.name, asked.from.suffix());
    sum.line = format!("{name:26} {:>9} {:>7} {:>7} {apart:>9} {unread:>9}", sum.asked, wrong[0], wrong[1]);
    sum
}

pub fn all(options: &Options) {
    const THREADS: usize = 6;
    let sums = if options.apart {
        on_threads(THREADS, &files(options), |(name, from)| {
            let mut world = World::read_one(&options.folder, name).expect("the files of a program");
            world.note_reads = options.reads;
            let asked = world.read_asked(&options.folder, name, *from).expect("a file of questions");
            let start = Instant::now();
            let sum = check_file(&world, &asked, options.show);
            if start.elapsed().as_secs() > 2 {
                eprintln!("slow: {name}.{} {:.1?}", from.suffix(), start.elapsed());
            }
            sum
        })
    } else {
        let (world, asked) = load_with_questions(options);
        on_threads(THREADS, &asked, |asked| check_file(&world, asked, options.show))
    };
    println!("{:26} {:>9} {:>7} {:>7} {:>9} {:>9}", "questions of", "asked", "old!=", "new!=", "rustc o!=n", "unread");
    let mut all = Sum::default();
    for sum in sums {
        println!("{}", sum.line);
        all.asked += sum.asked;
        all.differs.join(sum.differs);
        all.rustc_differs.join(sum.rustc_differs);
        for (to, from) in [(&mut all.examples, sum.examples), (&mut all.rustc_examples, sum.rustc_examples)] {
            for (what, examples) in from {
                to.entry(what).or_default().extend(examples);
            }
        }
        for (gap, n) in sum.gaps {
            *all.gaps.entry(gap).or_default() += n;
        }
    }
    println!("{} questions, each to both rule sets\n\nwhere the lab differs from rustc:", all.asked);
    print_tally(&all.differs);
    println!("\nwhere rustc's two solvers differ:");
    print_tally(&all.rustc_differs);
    let gaps: BTreeMap<&str, u64> = all.gaps.into_iter().map(|(gap, n)| (text_of(gap), n)).collect();
    println!("\nnot covered: {gaps:?}");
    if options.show > 0 {
        println!("\nexamples");
        for (what, examples) in all.examples.iter().chain(&all.rustc_examples) {
            println!("#### {what}");
            examples.iter().for_each(|example| println!("  {example}"));
        }
    }
}
fn print_tally(tally: &Tally) {
    for (what, n) in &tally.0 {
        println!("  {n:>7} {what}");
    }
}

/// One question, step by step.
pub fn one(options: &Options, name: &str, from: From, id: u32) {
    let mut world = if options.apart {
        World::read_one(&options.folder, name).expect("the files of a program")
    } else {
        load(options)
    };
    let asked = world.read_asked(&options.folder, name, from).expect("a file of questions");
    let world = &world;
    let question = asked
        .questions
        .iter()
        .find(|q| q.id == id)
        .expect("a question with this number");
    let env = env_of(world, question);
    println!("{} in {}", show(world, question.goal), world.path(question.within));
    for clause in world.envs().get(env).clauses() {
        println!("  where {}", show(world, clause.written));
    }
    for (rules, said) in crate::BOTH_RULES.into_iter().zip(&asked.said) {
        let mut a = asker(world, &asked, question, rules);
        a.settings.trace = Some(|line| println!("{line}"));
        let got = answer(&mut a, question, env);
        println!("{} lab   {}", name_of(rules), show_got(world, &got));
        if let Some(said) = said.get(&id) {
            println!("{} rustc {}", name_of(rules), show_said(world, said));
        }
    }
}
