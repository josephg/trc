//! Functions that rustc takes or refuses, also for their moves and borrows, in a file that says in which lines. They
//! stand in the scope of `names::all`, and `make.sh` asks rustc whether the file is right.

use crate::forms::{add_body, functions};
use crate::world::World;
use derust_body::code::Verdict;
use derust_body::door::Door;
use derust_body::told::Tells;
use derust_body::Worker;

/// The errors that the reader should have: line and code. `//~ E0282` marks rustc's, and where there are also marks
/// `//> E0282`, those say where the reader has them.
fn marked(text: &str) -> Vec<(usize, u16)> {
    let with = |mark: &str| -> Vec<(usize, u16)> {
        let of_line = |(line, text): (usize, &str)| {
            let code = text.trim_end().rsplit_once(mark)?.1;
            Some((line, code.parse().expect("the number of an error")))
        };
        text.lines().enumerate().filter_map(of_line).collect()
    };
    let (theirs, ours) = (with("//~ E"), with("//> E"));
    let codes = |errors: &[(usize, u16)]| errors.iter().map(|e| e.1).collect::<Vec<_>>();
    if ours.is_empty() {
        return theirs;
    }
    assert_eq!(codes(&ours), codes(&theirs), "the same errors, in other lines:\n{text}");
    ours
}

/// `false`: the reader says something else of a function than the marks in it.
pub fn compare(mut world: World, text: &str) -> bool {
    let model = world.bodies().find(|body| world.name_of(*body).ends_with("::names::all"));
    let scope = world.body(model.expect("the function that uses all names")).scope;
    let (texts, _) = functions(&mut world, text).expect("the file can be cut into tokens");
    let bodies: Vec<_> = texts
        .iter()
        .map(|text| add_body(&mut world, text, scope).expect("it can be cut into tokens"))
        .collect();
    let mut worker = Worker::new(&world);
    worker.tell(Tells::Scopes);
    let mut wrong = 0;
    for (body, text) in bodies.iter().zip(&texts) {
        let wanted = marked(text);
        let line_of = |at: u32| text[..at as usize].matches('\n').count();
        let checked = worker.check(*body, None);
        let found = match checked.verdict {
            Verdict::Code(code) => {
                let mut all: Vec<_> = checked.unstable.iter().map(|(_, at)| (line_of(*at), 658)).collect();
                for fault in derust_borrows::check(&world, *body, code) {
                    all.push((line_of(fault.at), fault.what.code().unwrap_or(0)))
                }
                all.sort();
                all.dedup();
                Ok(all)
            }
            Verdict::Wrong(errors) => {
                let mut all: Vec<_> = errors.iter().map(|e| (line_of(e.at), e.wrong.code().unwrap_or(0))).collect();
                all.sort();
                all.dedup();
                Ok(all)
            }
            Verdict::Missing(what, at) => Err((what, line_of(at))),
        };
        if found.as_ref() != Ok(&wanted) {
            wrong += 1;
            println!("rustc says {wanted:?}, the reader {found:?} (lines from 0, and codes):\n{text}")
        }
    }
    println!("{} functions, {wrong} not as rustc says", bodies.len());
    wrong == 0 && !bodies.is_empty()
}
