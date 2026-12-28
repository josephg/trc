//! How much work the questions are. The counts are the same in each run on one thread, the times are not.
use super::*;

pub type Portion<'a> = (&'a Asked, &'a [Question]);

/// Questions in portions that a thread takes at a time.
pub fn portions(asked: &[Asked], len: usize) -> Vec<Portion<'_>> {
    asked
        .iter()
        .flat_map(|asked| asked.questions.chunks(len).map(move |part| (asked, part)))
        .collect()
}
/// Answers all questions. What came out stands in the tables of the world.
pub fn settle(world: &World, portions: &[Portion], threads: usize, rules: Rules) -> Counts {
    let found = on_threads(threads, portions, |(asked, questions)| {
        let mut counts = Counts::default();
        for question in questions.iter() {
            let mut a = asker(world, asked, question, rules);
            answer(&mut a, question, env_of(world, question));
            counts += &a.counts;
        }
        counts
    });
    let mut all = Counts::default();
    found.iter().for_each(|counts| all += counts);
    all
}

pub fn counts(options: &Options) {
    let (mut world, asked) = load_with_questions(options);
    let portions = portions(&asked, 256);
    println!("{} questions, on one thread", portions.iter().map(|p| p.1.len()).sum::<usize>());
    for rules in crate::BOTH_RULES {
        world.forget();
        for run in ["first", "again"] {
            let start = Instant::now();
            let n = settle(&world, &portions, 1, rules);
            eprintln!("{} {run}: {:.1?}", name_of(rules), start.elapsed());
            let answers = world.known(rules, Mode::Check).len();
            println!(
                "{} {run}: {answers} answers, {} worked out, {} hits, {} marks",
                name_of(rules),
                n.worked,
                n.hits,
                n.marked
            );
            println!("    {} searches, {} impls looked at, {} fit, {} trials", n.searched, n.looked, n.fit, n.trials);
            println!("    {} steps, {} remembered by form", n.steps, n.remembered);
        }
    }
    println!("{} terms, {} sets of bounds", world.terms().len(), world.envs().len());
}
