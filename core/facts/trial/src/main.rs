//! Does an edit come to what a clean build comes to? A pretended language (`language/`) uses the facts, and a second
//! implementation (`oracle.rs`) gives the right answer from nothing, with names and types of its own.
//!
//! ```text
//! trial cases                          hand-written projects, each also cancelled after 0, 1, 2 .. facts at every step
//! trial random FROM TO SECONDS JOBS    made projects with 40 edits each, a quarter of them cancelled
//! trial mistakes MOST                  is each planted mistake found, by the cases or by one of so many projects?
//! trial commits FOLDER [FROM COUNT]    real commits, in six ways side by side
//! trial long FOLDER EDITS [THREADS]    edits there and back: is there as much of everything as before?
//! trial clean FOLDER ROUNDS THREADS    how long a clean build takes
//! trial edits FOLDER PLACES THREADS    how long edits take
//! trial show SEED STEP                 the project of a failure, and both answers
//! ```
//! A folder has `start/` and `steps`: see `steps.rs`. Each command that compares ends with how many builds it compared.
mod checks;
/// The allocator of the compiler, as the facts will live on it: one that loses memory shows in `long`.
#[path = "../../../src/heap.rs"]
#[allow(unsafe_code, unsafe_op_in_unsafe_fn)]
mod heap;
mod language;
mod measure;
mod memory;
mod oracle;
mod print;
mod project;
mod random;
mod steps;
mod typed;
mod world;

use std::{path::Path, process::ExitCode};

#[global_allocator]
static HEAP: heap::Global = heap::Global;

fn main() -> ExitCode {
    // Solving and printing go as deep as the projects are.
    let all = std::thread::Builder::new().stack_size(4 << 30).spawn(run).unwrap();
    all.join().unwrap_or(ExitCode::FAILURE)
}
fn run() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let word = |at: usize| args.get(at).map_or("", |a| a.as_str());
    let number = |at: usize, default: usize| word(at).parse().unwrap_or(default);
    println!("sources {}", env!("SOURCES"));
    let folder = Path::new(word(1));
    let checked = match word(0) {
        "cases" => checks::cases(None),
        "random" => checks::random(number(1, 0)..number(2, 1000), number(3, 60) as u64, number(4, 1)),
        "mistakes" => checks::mistakes(number(1, 20_000)),
        "commits" => checks::commits(folder, number(2, 0), number(3, usize::MAX)),
        "long" => measure::long(folder, number(2, 10_000), number(3, 1)),
        "clean" => measure::clean(folder, number(2, 10), number(3, 1)),
        "edits" => measure::edits(folder, number(2, 40), number(3, 1)),
        "show" => checks::show(number(1, 0), number(2, 0)),
        other => Err(format!("no command `{other}`: see main.rs")),
    };
    match checked {
        Ok(line) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(what) => {
            println!("FAILED {what}");
            ExitCode::FAILURE
        }
    }
}
