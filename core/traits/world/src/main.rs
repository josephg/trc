//! Compares the solver with both of rustc's, on questions that rustc asked in real projects. `core/traits/check.py`
//! runs all of it; `designs/traits/lab-tuned/NOTES.md` says what the questions are. The tables are written as the lab
//! wrote them, so that they can be compared line by line: where they say "lab", they mean `core/traits`.
mod judge;

use derust_traits::{known::Rules, solve::STACK};
use derust_traits_world::asked::From;
use judge::{bodies, compare, habits, pairs, speed};
use std::path::{Path, PathBuf};

const USAGE: &str = "derust-traits-world COMMAND FOLDER [--only CRATE,..] [--show N] [--reads] [--crowded]
  hash                          of the sources that this was built from
  check FOLDER [--apart]        every answer against rustc's; --apart: each program in a world of its own
  one FOLDER CRATE play|world N one question, step by step
  bodies FOLDER                 the questions of bodies in their order, open ones waiting
  once FOLDER                   the same on one thread and without tests, to measure the solver
  habits FOLDER [--just NAME]   what must always hold: order, threads, alone, few-bounds, crates, edits, lifetimes, overlap
  pairs FOLDER                  pairs of impls, each program in a world of its own
  pair FOLDER CRATE IMPL IMPL   two impls, step by step
  counts FOLDER                 how much work it is, and how long it takes
  can-fail FOLDER               shows that the test of the order can fail";

pub struct Options {
    folder: PathBuf,
    /// Names of crates, with or without their version.
    only: Option<Vec<String>>,
    /// How many examples of each kind to write down.
    show: usize,
    /// Each program in a world of its own: they have nothing to do with each other, or break the rules for impls.
    apart: bool,
    just: Option<String>,
    /// Those who ask note what they read.
    reads: bool,
    /// The table of terms has no more room than at the start of any process.
    is_crowded: bool,
}

impl Options {
    fn wants(&self, name: &str) -> bool {
        let is_it = |only: &String| only == name || name.split('@').next() == Some(only);
        self.only.as_ref().is_none_or(|only| only.iter().any(is_it))
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let after = |name: &str| {
        arguments
            .iter()
            .position(|a| a == name)
            .and_then(|i| arguments.get(i + 1))
            .cloned()
    };
    let Some(command) = arguments.first() else {
        return eprintln!("{USAGE}");
    };
    if command == "hash" {
        return println!("{}", env!("TRAITS_HASH"));
    }
    let Some(folder) = arguments.get(1) else {
        return eprintln!("{USAGE}");
    };
    let options = Options {
        folder: Path::new(folder).to_path_buf(),
        only: after("--only").map(|only| only.split(',').map(String::from).collect()),
        show: after("--show").map_or(0, |n| n.parse().expect("a number")),
        apart: arguments.iter().any(|a| a == "--apart"),
        just: after("--just"),
        reads: arguments.iter().any(|a| a == "--reads"),
        is_crowded: arguments.iter().any(|a| a == "--crowded"),
    };
    let word = |i: usize| arguments.get(i).unwrap_or_else(|| panic!("{USAGE}")).as_str();
    let run = || {
        match command.as_str() {
            "check" => compare::all(&options),
            "one" => {
                let from = From::ALL.into_iter().find(|f| f.suffix() == word(3)).expect("play or world");
                compare::one(&options, word(2), from, word(4).parse().expect("the number of a question"));
            }
            "bodies" => return bodies::all(&options),
            "once" => bodies::once(&options),
            "habits" => return habits::all(&options),
            "pairs" => pairs::apart(&options),
            "pair" => pairs::one(&options, word(2), word(3), word(4)),
            "counts" => speed::counts(&options),
            "can-fail" => return habits::can_fail(&options),
            _ => {
                eprintln!("{USAGE}");
                return false;
            }
        }
        true
    };
    let holds = std::thread::scope(|scope| {
        let thread = std::thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, run)
            .expect("a thread");
        thread.join().unwrap_or_else(|_| std::process::exit(CRASHED))
    });
    if !holds {
        std::process::exit(1);
    }
}

/// As Rust itself ends after a panic. What does not hold ends with 1.
const CRASHED: i32 = 101;
const BOTH_RULES: [Rules; 2] = [Rules::Old, Rules::New];
