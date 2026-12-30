//! Reads text of which rustc says that it is Rust, for its form alone: names mean nothing here and types don't matter.
//! No such text may be `Wrong::Syntax` for the reader, as an error of it stands. What it can't read has a name in
//! `Missing`.

use crate::world::World;
use derust_body::items::{Body, BodyId, Generics, Owner, ScopeId};
use derust_body::problem::{Missing, Problem, Wrong};
use derust_body::token::{closing, lex, Kind};
use derust_body::Worker;
use derust_traits::env::Envs;
use derust_traits::items::Scheme;
use derust_traits_world::ItemNumber;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// The bodies of all functions in a text, with their brackets, and how many were left out as they stand in a macro.
/// `None`: it cannot be cut into tokens.
pub fn functions(world: &mut World, text: &str) -> Option<(Vec<String>, usize)> {
    let mut toks = Vec::new();
    lex(text, 0, &mut world.symbols, &mut toks).ok()?;
    let (mut found, mut in_macros) = (Vec::new(), 0);
    let mut at = 0;
    while at < toks.len() {
        let is_fn = toks[at].kind == Kind::Fn && toks.get(at + 1).is_some_and(|t| t.kind == Kind::Ident);
        at += 1;
        if !is_fn {
            continue;
        }
        // The block behind the parameters; a `;` first: it has none.
        while at < toks.len() && !matches!(toks[at].kind, Kind::OpenBrace | Kind::Semi) {
            at = if toks[at].kind.is_open() {
                closing(&toks, at)? + 1
            } else {
                at + 1
            };
        }
        if toks.get(at).is_some_and(|t| t.kind == Kind::OpenBrace) {
            let end = closing(&toks, at)?;
            // Within a macro that is declared or called here, it is no text of Rust yet.
            if toks[at..end].iter().any(|t| matches!(t.kind, Kind::Dollar | Kind::DotDotDot)) {
                in_macros += 1;
                continue;
            }
            found.push(text[toks[at].at as usize..=toks[end].at as usize].to_string());
        }
    }
    Some((found, in_macros))
}

/// Puts a body without a name into the world.
pub fn add_body(world: &mut World, text: &str, scope: ScopeId) -> Option<BodyId> {
    let from = world.toks.len();
    lex(text, 0, &mut world.symbols, &mut world.toks).ok()?;
    crate::load::without_attributes(&mut world.toks, from);
    let unit = world.global().unit();
    let body = Body {
        owner: Owner::Fn,
        is_unsafe: true,
        scope,
        toks: from as u32..world.toks.len() as u32,
        params: Vec::new(),
        ret: Scheme { erased: unit, written: unit },
        coroutine: None,
        env: Envs::EMPTY,
        outlives: Vec::new(),
        generics: Generics::default(),
        own_trait: None,
        own: Vec::new(),
        aliases: Default::default(),
        closures: Vec::new(),
    };
    world.bodies.push(body);
    world.items_of_bodies.push(ItemNumber(0));
    Some(BodyId::new(world.bodies.len() - 1))
}

/// Where the form of a text is called wrong; else what the reader can't read of it yet.
fn form(worker: &mut Worker<'_, World>, body: BodyId) -> Result<Option<Missing>, u32> {
    let mut problems = worker.problems(body);
    problems.sort_by_key(|(_, at)| *at);
    let mut missing = None;
    for (problem, at) in problems {
        match problem {
            // What comes behind it may only seem wrong, but not behind a macro, which is passed over whole, nor behind
            // a closure, which these bodies have no numbers for.
            Problem::Missing(Missing::Macro) => missing = Some(Missing::Macro),
            Problem::Missing(Missing::ClosureOutOfTable) => {}
            Problem::Missing(what) => return Ok(Some(what)),
            Problem::Wrong(Wrong::Syntax) => return Err(at),
            Problem::Wrong(_) => {}
        }
    }
    Ok(missing)
}

/// Reads the forms of files `.txt`, one in a line, and all functions of files `.rs`. Prints what fails, and the counts.
/// `least`: so many there have to be.
pub fn read(mut world: World, least: usize, paths: &[String]) -> bool {
    let scope = world.bodies[0].scope;
    let mut bodies = Vec::new();
    let (mut uncut, mut in_macros) = (0, 0);
    for path in paths {
        let text = std::fs::read_to_string(path).expect("a file with text");
        let forms = if path.ends_with(".txt") {
            let lines = text.lines().filter(|l| !l.is_empty() && !l.starts_with("//"));
            Some((lines.map(|l| format!("{{ {l} }}")).collect(), 0))
        } else {
            functions(&mut world, &text)
        };
        uncut += usize::from(forms.is_none());
        let (forms, left_out) = forms.unwrap_or_default();
        in_macros += left_out;
        for form in forms {
            match add_body(&mut world, &form, scope) {
                Some(body) => bodies.push((body, path, form)),
                None => uncut += 1,
            }
        }
    }
    let mut worker = Worker::new(&world);
    let mut missing: BTreeMap<Missing, usize> = BTreeMap::new();
    let (mut failed, mut crashed) = (0, 0);
    static PANIC: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
    std::panic::set_hook(Box::new(|p| *PANIC.lock().expect("free") = p.to_string()));
    for (body, path, text) in &bodies {
        let show = |what: &str, at: usize| {
            let from = text.floor_char_boundary(at.saturating_sub(30));
            let to = text.floor_char_boundary((at + 40).min(text.len()));
            println!("{what}: {path}: {}", text[from..to].replace('\n', " "))
        };
        match catch_unwind(AssertUnwindSafe(|| form(&mut worker, *body))) {
            Ok(Ok(None)) => {}
            Ok(Ok(Some(what))) => *missing.entry(what).or_default() += 1,
            Ok(Err(at)) => {
                failed += 1;
                show("called wrong", at as usize)
            }
            Err(_) => {
                crashed += 1;
                worker = Worker::new(&world);
                show("crash", 0);
                println!("    {}", PANIC.lock().expect("free"))
            }
        }
    }
    println!(
        "{} forms read, {failed} called wrong, {crashed} crashes; \
         left out: {uncut} texts that are not cut into tokens, {in_macros} functions with a `$` or `...`, as in a macro",
        bodies.len()
    );
    for (what, n) in missing {
        println!("  {n:5} missing: {what:?}")
    }
    if bodies.len() < least {
        println!("too few: at least {least} are wanted")
    }
    failed + crashed == 0 && bodies.len() >= least
}
