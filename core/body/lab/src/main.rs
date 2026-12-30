//! Checks the bodies of one crate and compares them with rustc.
//!
//!     derust-body-lab DIR CRATE check [--show N] [--only TEXT]
//!     derust-body-lab DIR CRATE spoil              one fact of rustc's changed in each body: all must be found wrong
//!     derust-body-lab DIR CRATE code               for each body a number made of all its instructions, with types by
//!     what they
//!     are: the same for two builds that write the same
//!     derust-body-lab DIR CRATE notes              whether a body is the same without notes of what it has asked,
//!                                              and with all that a borrow checker wants, and whether that is whole
//!     derust-body-lab DIR CRATE lines REFUSED FILE..  what a borrow checker is told: see `lines.rs`
//!     derust-body-lab DIR CRATE written LEAST      the types of `let` and `as` with their lifetimes, against rustc
//!     derust-body-lab DIR CRATE verdicts FILE      functions that rustc takes or refuses: see `verdicts.rs`
//!     derust-body-lab DIR CRATE ends SECONDS FILE  whether the reader comes to an end: see `ends.rs`
//!     derust-body-lab DIR CRATE count ROUNDS [--no-notes] [--tell | --tell-all] [--borrows]  all bodies so many times,
//!     for
//!                                              `perf stat`; also with what a borrow checker is told, and with it
//!     derust-body-lab DIR CRATE borrows [--only TEXT]  what `derust-borrows` finds, and how long it takes: rustc took
//!     all
//!                                              these bodies, so it must be nothing
//!     derust-body-lab DIR CRATE read LEAST FILE..       reads forms of Rust, for their syntax alone: see `forms.rs`
mod compare;
mod ends;
mod forms;
mod growth;
mod lines;
mod load;
mod order;
mod told;
mod verdicts;
mod world;

use compare::differ;
use derust_body::code::{Callee, Code, Const, Verdict};
use derust_body::door::Door;
use derust_body::facts::Facts;
use derust_body::told::Tells;
use derust_body::types::{Tys, TysAt};
use derust_body::Worker;
use derust_traits::ids::ImplId;
use derust_traits::term::Kind as TermKind;
use derust_traits::terms::Terms;
use load::load;
use rustc_hash::FxBuildHasher;
use std::collections::BTreeMap;
use std::hash::BuildHasher;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use world::World;

static PANIC: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::thread::Builder::new()
        .stack_size(1 << 30)
        .spawn(move || run(&args))
        .expect("a thread")
        .join()
        .expect("no panic");
}
/// rustc took all these bodies.
fn borrows(world: &World, only: &str) {
    std::panic::set_hook(Box::new(|_| {}));
    let mut worker = Worker::new(world);
    worker.tell(Tells::Scopes);
    let (mut checked, mut faults) = (0, 0);
    let mut took = std::time::Duration::ZERO;
    for body in world.bodies().filter(|body| world.name_of(*body).contains(only)) {
        // With what this lab leaves out the reader may panic.
        let is_code = catch_unwind(AssertUnwindSafe(|| matches!(worker.check(body, None).verdict, Verdict::Code(_))));
        if is_code.is_err() {
            worker = Worker::new(world);
            worker.tell(Tells::Scopes)
        }
        if !is_code.unwrap_or(false) {
            continue;
        }
        let found = catch_unwind(AssertUnwindSafe(|| {
            let Verdict::Code(code) = worker.check(body, None).verdict else {
                return None;
            };
            let start = std::time::Instant::now();
            let found = derust_borrows::check(world, body, code);
            took += start.elapsed();
            if !only.is_empty() {
                let mut toks = vec![];
                world.tokens(&world.body(body).toks, &mut toks);
                for (n, toks) in toks.chunks(10).enumerate() {
                    let words: Vec<_> = toks
                        .iter()
                        .map(|tok| match world.symbols.text(tok.sym) {
                            "" => format!("{:?}", tok.kind),
                            text => text.to_string(),
                        })
                        .collect();
                    println!("{} {}", n * 10, words.join(" "))
                }
                println!("{}", derust_borrows::show(world.global(), code))
            }
            Some(found)
        }));
        match found {
            Ok(found) => {
                checked += u32::from(found.is_some());
                for fault in found.into_iter().flatten() {
                    faults += 1;
                    println!("FAULT {}: E{:04} {fault:?}", world.name_of(body), fault.what.code().unwrap_or(0))
                }
            }
            Err(_) => {
                faults += 1;
                println!("FAULT {}: panic", world.name_of(body));
                worker = Worker::new(world);
                worker.tell(Tells::Scopes)
            }
        }
    }
    println!("{checked} bodies checked, {faults} faults, {took:.1?}");
    std::process::exit(i32::from(faults > 0 || checked == 0))
}
fn run(args: &[String]) {
    let after = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    let (world, mut said) = match load(Path::new(&args[0]), &args[1]) {
        Ok(both) => both,
        Err(why) => return eprintln!("{}: {why}", args[1]),
    };
    if args[2] == "read" {
        let least = args[3].parse().expect("the least number of forms");
        std::process::exit(i32::from(!forms::read(world, least, &args[4..])));
    }
    let mut facts = 0;
    for (n, body) in said.iter_mut().enumerate() {
        facts += body.exprs.len() + body.binds.len() + body.calls.len() + body.closures.len();
        if args[2] != "spoil" {
            continue;
        }
        // Each kind of fact in turn, wherever there is one.
        let unit = world.global().make(TermKind::Slice, &[world.global().unit()]);
        let at = n / 4;
        match n % 4 {
            0 if !body.calls.is_empty() => {
                let i = at % body.calls.len();
                body.calls[i].3.push(unit)
            }
            1 if !body.binds.is_empty() => {
                let i = at % body.binds.len();
                body.binds[i].2 = unit
            }
            2 if !body.closures.is_empty() => body.closures[0].4.push("vnothing".into()),
            3 if !body.exprs.is_empty() => {
                let i = at % body.exprs.len();
                body.exprs[i].3 = "NU".into()
            }
            _ if !body.exprs.is_empty() => {
                let i = at % body.exprs.len();
                body.exprs[i].2 = unit
            }
            _ => body.odd.push("no fact".into()),
        }
    }
    match &*args[2] {
        "check" | "spoil" => {
            let show: usize = after("--show").and_then(|n| n.parse().ok()).unwrap_or(0);
            let mut why: BTreeMap<String, usize> = BTreeMap::new();
            let (mut right, mut wrong, mut odd, mut shown) = (0, 0, 0, 0);
            std::panic::set_hook(Box::new(|p| {
                // Where in our own text it was, whatever helper of std or the solver it came through.
                let trace = std::backtrace::Backtrace::force_capture().to_string();
                let at = trace
                    .lines()
                    .filter(|l| l.contains("check/src/") && !l.contains("bin/joined"))
                    .take(4)
                    .map(|l| l.trim().rsplit('/').next().unwrap_or("").to_string())
                    .collect::<Vec<_>>()
                    .join(" < ");
                *PANIC.lock().expect("free") = format!("{} {p}", if at.is_empty() { "?".into() } else { at });
            }));
            let mut worker = Worker::new(&world);
            for body in world.bodies() {
                let name = world.name_of(body);
                if after("--only").is_some_and(|only| !name.contains(only.as_str())) {
                    continue;
                }
                let said = &said[body.index()];
                if !said.odd.is_empty() {
                    odd += 1;
                    *why.entry(format!("odd: {}", said.odd[0])).or_default() += 1;
                    continue;
                }
                let mut facts = Facts::default();
                let result = catch_unwind(AssertUnwindSafe(|| {
                    let checked = worker.check(body, Some(&mut facts));
                    let mut list = differ(&world, body, &facts, &checked, said);
                    // E0658, which rustc tells beside its facts.
                    let lacking = checked.unstable.iter();
                    list.extend(lacking.map(|(name, at)| format!("unstable {} at {at}", world.symbols.text(*name))));
                    list
                }));
                let list = match result {
                    Ok(list) => list,
                    Err(_) => {
                        worker = Worker::new(&world);
                        vec![format!("panic {}", PANIC.lock().expect("free").replace('\n', " "))]
                    }
                };
                if list.is_empty() {
                    right += 1;
                    continue;
                }
                wrong += 1;
                let kind = list[0]
                    .split_whitespace()
                    .take(if list[0].starts_with("panic") {
                        4
                    } else if list[0].starts_with("error") {
                        2
                    } else {
                        1
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                *why.entry(kind).or_default() += 1;
                if shown < show {
                    shown += 1;
                    println!("{name}");
                    for line in list.iter().take(4) {
                        println!("    {line}")
                    }
                }
            }
            let total = right + wrong + odd;
            println!(
                "{}: {right} of {total} right ({:.1} %), {wrong} wrong, {odd} left out",
                args[1],
                100.0 * f64::from(right) / f64::from(total.max(1))
            );
            println!("  {facts} facts of rustc's");
            let mut why: Vec<_> = why.into_iter().collect();
            why.sort_by_key(|w| std::cmp::Reverse(w.1));
            for (kind, n) in why.iter().take(14) {
                println!("  {n:5} {kind}")
            }
        }
        "notes" => std::process::exit(i32::from(!notes_change_nothing(&world))),
        "borrows" => borrows(&world, after("--only").map_or("", |text| text)),
        "code" => {
            std::panic::set_hook(Box::new(|_| {}));
            let mut worker = Worker::new(&world);
            let (mut flags, mut nodes) = (0, 0);
            for body in world.bodies() {
                let text = catch_unwind(AssertUnwindSafe(|| match worker.check(body, None).verdict {
                    Verdict::Code(code) => {
                        flags += code.fns.iter().map(|f| f.flags()).sum::<usize>();
                        nodes += code.fns.iter().map(|f| f.drops.len()).sum::<usize>();
                        // As the lab wrote it.
                        let mut code = code.clone();
                        code.locals.iter_mut().for_each(|local| local.at = 0);
                        code.fns.iter_mut().for_each(|f| f.begins = 0);
                        let text = format!("Some({:?}) []", with_terms(&world, code));
                        written(
                            &world,
                            &text
                                .replace(", tys: []", "")
                                .replace(", told: []", "")
                                .replace(", closure: None", "")
                                // For a borrow checker alone.
                                .replace(", mutable: false", "")
                                .replace(", mutable: true", "")
                                .replace(", at: 0 }", " }")
                                .replace(", begins: 0", "")
                                .replace(", copies: false", "")
                                .replace(", copies: true", "")
                                .replace(", ways: [], spots: [], steps: []", ""),
                        )
                    }
                    Verdict::Wrong(_) | Verdict::Missing(..) if said[body.index()].odd.is_empty() => "refused".into(),
                    // Nothing was compared for it, so the lab's list of refused bodies lacks it.
                    Verdict::Wrong(_) | Verdict::Missing(..) => "left-out".into(),
                }));
                if text.is_err() {
                    worker = Worker::new(&world)
                }
                let text = text.unwrap_or_default();
                let hash = if matches!(&*text, "refused" | "left-out") {
                    text.clone()
                } else {
                    format!("{:016x}", FxBuildHasher.hash_one(&text))
                };
                println!("{hash} {} {}", text.len(), world.name_of(body));
                if after("--only").is_some_and(|only| world.name_of(body).contains(only.as_str())) {
                    println!("{text}")
                }
            }
            println!("in all {flags} flags and {nodes} nodes for drops")
        }
        "order" => {
            let wanted = std::fs::read_to_string(&args[3]).expect("the order of rustc's programs");
            let mut worker = Worker::new(&world);
            std::process::exit(i32::from(!order::compare(&world, &wanted, &mut worker)));
        }
        "lines" => {
            let wanted: Vec<_> = args[3..]
                .iter()
                .map(|path| std::fs::read_to_string(path).expect("a file"))
                .collect();
            std::process::exit(i32::from(!lines::compare(world, &wanted)))
        }
        "written" => {
            let least = args[3].parse().expect("a number");
            std::process::exit(i32::from(!lines::compare_written(&world, &said, least)))
        }
        "verdicts" => {
            let text = std::fs::read_to_string(&args[3]).expect("the functions of `verdicts.rs`");
            std::process::exit(i32::from(!verdicts::compare(world, &text)))
        }
        "ends" => {
            let limit = args[3].parse().expect("a number of seconds");
            let text = std::fs::read_to_string(&args[4]).expect("the functions of `within.rs`");
            std::process::exit(i32::from(!ends::all_end(world, &text, limit)))
        }
        "grow" => std::process::exit(i32::from(!growth::grow(world))),
        "count" => {
            // All bodies so many times, for `perf stat`; none with 0, which costs what loading costs.
            let rounds: usize = args[3].parse().expect("a number of rounds");
            let has = |switch: &str| args.iter().any(|arg| arg == switch);
            let borrows = has("--borrows");
            let tells = match () {
                _ if has("--tell-all") => Tells::All,
                _ if borrows || has("--tell") => Tells::Scopes,
                _ => Tells::Nothing,
            };
            std::panic::set_hook(Box::new(|_| {}));
            let new_worker = || {
                let mut worker = Worker::new(&world);
                if args.iter().any(|arg| arg == "--no-notes") {
                    worker.note_nothing()
                }
                worker.tell(tells);
                worker
            };
            let mut worker = new_worker();
            for _ in 0..rounds {
                for body in world.bodies() {
                    let read = |worker: &mut Worker<_>| {
                        if let Verdict::Code(code) = worker.check(body, None).verdict
                            && borrows
                        {
                            std::hint::black_box(derust_borrows::check(&world, body, code));
                        }
                    };
                    if catch_unwind(AssertUnwindSafe(|| read(&mut worker))).is_err() {
                        worker = new_worker()
                    }
                }
            }
        }
        _ => eprintln!("check, spoil, code or count"),
    }
}

/// Reads each body with notes and without, and with what a borrow checker wants, by workers that take turns: only what
/// was asked for may differ. `false`: something else does, or nothing was there to compare; or what is told of scopes
/// is not whole.
fn notes_change_nothing(world: &World) -> bool {
    std::panic::set_hook(Box::new(|p| *PANIC.lock().expect("free") = p.to_string()));
    let new_worker = |which: usize| {
        let mut worker = Worker::new(world);
        if which > 0 {
            worker.note_nothing()
        }
        worker.tell(if which == 2 { Tells::All } else { Tells::Nothing });
        worker
    };
    let mut workers = [0, 1, 2].map(new_worker);
    let (mut asked, mut read, mut told, mut different, mut faults) = (0, 0, 0, 0, 0);
    for body in world.bodies() {
        let said = [0, 1, 2].map(|which| {
            let said = catch_unwind(AssertUnwindSafe(|| {
                let checked = workers[which].check(body, None);
                let notes = (checked.asked.len(), checked.reads.len());
                let Verdict::Code(code) = checked.verdict else {
                    return (format!("{:?}", checked.verdict), notes, 0, None);
                };
                let mut code = code.clone();
                let fault = (which == 2)
                    .then(|| told::fault_of(&Terms::new(world.global()), &code))
                    .flatten();
                let told = code.fns.iter().map(|f| f.told.len()).sum();
                code.fns.iter_mut().for_each(|f| f.told.clear());
                code.ways.clear();
                code.spots.clear();
                code.fns.iter_mut().for_each(|f| f.begins = 0);
                code.steps.clear();
                (format!("{code:?}"), notes, told, fault)
            }));
            said.unwrap_or_else(|_| {
                workers[which] = new_worker(which);
                (format!("panic: {}", PANIC.lock().expect("free")), (0, 0), 0, None)
            })
        });
        let [(with, notes, none, _), (without, no_notes, none_either, _), (telling, _, all, fault)] = said;
        (asked, read, told) = (asked + notes.0, read + notes.1, told + all);
        if with != without || with != telling || no_notes != (0, 0) || none + none_either != 0 {
            different += 1;
            println!("not the same with and without notes: {}", world.name_of(body));
            // From where they part.
            for (kind, other) in [("without", &without), ("telling", &telling)]
                .iter()
                .filter(|(_, other)| *other != &with)
            {
                let same = with.bytes().zip(other.bytes()).take_while(|(a, b)| a == b).count();
                let part = |text: &str| text.chars().skip(same.saturating_sub(80)).take(200).collect::<String>();
                println!("    with: {}\n    {kind}: {}", part(&with), part(other))
            }
        }
        if let Some(fault) = fault {
            faults += 1;
            println!("{}: {fault}", world.name_of(body))
        }
    }
    println!(
        "{asked} questions and {read} reads noted, {told} things told; {different} bodies differ without notes or by \
         telling, in {faults} what is told is not whole"
    );
    different + faults == 0 && asked > 0 && read > 0 && told > 0
}

/// With each list of type arguments as one term, as the first builds of this lab wrote them.
fn with_terms(world: &World, mut code: Code) -> Code {
    let term = |kind: TermKind, tys: Tys| {
        let TysAt::List(at) = tys.at else { return tys };
        let list = &code.tys[at as usize..][..tys.len as usize];
        // An open type is one of the body.
        if list.is_empty() || list.iter().any(|ty| ty.is_local()) {
            return Tys { at: TysAt::List(0), len: tys.len };
        }
        Tys { at: TysAt::Term(world.global().make(kind, list)), len: tys.len }
    };
    for callee in &mut code.callees {
        match callee {
            Callee::Fn { id, args, .. } => *args = term(TermKind::Function(*id), *args),
            Callee::Closure { of, args } => *args = term(TermKind::Function(*of), *args),
            Callee::Value => {}
        }
    }
    // Which closure of the text it is belongs to no instruction.
    for f in &mut code.fns {
        f.closure = None
    }
    for (_, value) in &mut code.consts {
        if let Const::Item(_, tys) | Const::Call { args: tys, .. } = value {
            *tys = term(TermKind::Tuple, *tys)
        }
    }
    code.tys.clear();
    code
}
/// Numbers of terms and impls differ from build to build: in their place, what they stand for.
fn written(world: &World, text: &str) -> String {
    let ts = Terms::new(world.global());
    let mut out = String::new();
    let text = text.replace("Tys { at: ", "");
    let mut rest = &*text;
    while let Some((at, mark)) = ["Term(Term(", "Term(", "List(", "ImplId("]
        .iter()
        .filter_map(|mark| rest.find(mark).map(|at| (at, *mark)))
        .min_by_key(|(at, _)| *at)
    {
        out.push_str(&rest[..at]);
        rest = &rest[at + mark.len()..];
        let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        let number = rest[..end].parse::<u32>().expect("the number of something");
        rest = &rest[end..];
        match mark {
            "ImplId(" => out.push_str(&world.w.impl_item(ImplId(number)).0.to_string()),
            // Types of the body, or none at all.
            "List(" => out.push('?'),
            _ => match world.global().nth(number) {
                Some(term) => out.push_str(&world.w.show(&ts, term)),
                None => out.push('?'),
            },
        }
        // Several types: how many there are, if there are any.
        if matches!(mark, "Term(Term(" | "List(") {
            rest = rest
                .trim_start_matches(')')
                .strip_prefix(", len: ")
                .expect("the length of a list");
            let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
            if &rest[..end] != "0" {
                out.push_str(&format!(", len: {}, skip: 0", &rest[..end]))
            }
            rest = &rest[end..];
        }
    }
    out + rest
}
