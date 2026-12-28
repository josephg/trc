//! Does what is written for drops, and the time that it takes, grow in line with the length of a function? Bodies made
//! here, in the scope of one of `small/programs.rs`.

use crate::forms::add_body;
use crate::world::World;
use derust_body::code::Verdict;
use derust_body::door::Door;
use derust_body::items::BodyId;
use derust_body::problem::Missing;
use derust_body::Worker;
use std::time::Instant;

/// So many variables, and then something for each, or for the last one first.
fn variables(n: usize, each: impl Fn(usize) -> String, backwards: bool, end: &str) -> String {
    let made = (0..n).map(|i| format!("let mut a{i} = make(1);\n"));
    let used = (0..n).map(|i| each(if backwards { n - 1 - i } else { i }));
    format!("{{ {}{}{end} }}", made.collect::<String>(), used.collect::<String>())
}
/// Loops within each other, `deep` of them, each of which moves a variable of each around it that it does not have
/// again at its end.
fn loops(n: usize, deep: usize) -> String {
    let nest = |i: usize| {
        let open =
            (0..deep).map(|k| format!("let mut a{i}_{k} = make(1); loop {{ if 1 == 2 {{ break }} eat(a{i}_{k});\n"));
        let close = (0..deep).rev().map(|k| match k {
            0 => "step(); }\n".to_string(),
            _ => format!("a{i}_{} = make(2); step(); }}\n", k - 1),
        });
        open.chain(close).collect::<String>()
    };
    format!("{{ {} }}", (0..n).map(nest).collect::<String>())
}

struct Case {
    name: &'static str,
    text: Box<dyn Fn(usize) -> String>,
}
fn cases() -> Vec<Case> {
    let case = |name, text: Box<dyn Fn(usize) -> String>| Case { name, text };
    let eat = |i| format!("eat(a{i});\n");
    vec![
        case("moved, the first one first", Box::new(move |n| variables(n, eat, false, "step();"))),
        case("moved, the last one first", Box::new(move |n| variables(n, eat, true, "step();"))),
        case("moved in one branch", Box::new(|n| variables(n, |i| format!("if 1 == 2 {{ eat(a{i}) }}\n"), false, ""))),
        case("assigned", Box::new(|n| variables(n, |i| format!("a{i} = make(2);\n"), false, ""))),
        case(
            "ways out",
            Box::new(|n| {
                let body = variables(n, |i| format!("if 1 == 2 {{ eat(a{i}); return }}\n"), false, "");
                body
            }),
        ),
        case(
            "alternatives with a guard",
            Box::new(|n| {
                // 100 for each match, any two of which fit some value.
                let all: Vec<String> = (0..50).map(|i| format!("({i}, _) | (_, {i})")).collect();
                let one = format!("match (1, 2) {{ {} if 1 == 2 => step(), _ => step() }}\n", all.join(" | "));
                format!("{{ {} }}", one.repeat(n / 100))
            }),
        ),
        case("loops 5 deep", Box::new(|n| loops(n / 5, 5))),
        case("loops 20 deep", Box::new(|n| loops(n / 20, 20))),
    ]
}

/// Prints each case with 1,000 and 10,000 variables. `false`: something grows faster than the text.
pub fn grow(mut world: World) -> bool {
    let bodies: Vec<_> = world.bodies().collect();
    let model = bodies
        .into_iter()
        .find(|body| world.w.name(world.body(*body).d).ends_with("::drops::moved"));
    let scope = world.body(model.expect("the program whose names are used")).scope;
    const SIZES: [usize; 2] = [1_000, 10_000];
    let cases = cases();
    let mut made: Vec<(&str, usize, BodyId)> = Vec::new();
    for case in &cases {
        for size in SIZES {
            let body = add_body(&mut world, &(case.text)(size), scope).expect("it can be cut into tokens");
            made.push((case.name, size, body))
        }
    }
    // More than an `Exit` can count.
    let much = format!("{{ loop {{ {} }} }}", variables(66_000, |_| String::new(), false, "break"));
    let much = add_body(&mut world, &much, scope).expect("it can be cut into tokens");
    let mut worker = Worker::new(&world);
    let mut good = true;
    let mut before = None;
    for (name, size, body) in made {
        let start = Instant::now();
        let checked = worker.check(body, None);
        let time = start.elapsed().as_secs_f64() * 1e3;
        let Verdict::Code(code) = checked.verdict else {
            println!("{name}, {size}: {:?}", checked.verdict);
            good = false;
            continue;
        };
        let f = &code.fns[0];
        let (insts, nodes, entries) = (f.insts.len(), f.drops.len() + f.parts.len(), f.unwind.len());
        println!("{name}, {size}: {insts} instructions, {nodes} nodes, {entries} entries, {time:.1} ms");
        // The time only roughly, as others use the machine as well.
        let bad = nodes > 20 * insts || before.is_some_and(|(small, was)| size > small && time > 60.0 * was + 20.0);
        if bad {
            println!("    that grows too fast");
            good = false
        }
        before = (size == SIZES[0]).then_some((size, time));
    }
    let too_many = matches!(worker.check(much, None).verdict, Verdict::Missing(Missing::TooManyDrops, _));
    println!("66,000 values dropped by one `break`: {}", if too_many { "an error by name" } else { "NOT REFUSED" });
    good && too_many
}
