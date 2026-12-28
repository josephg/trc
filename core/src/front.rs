//! `derust build`, `check` and `run`: in a folder with a `Cargo.toml`, what cargo would do, with one process of the
//! engine (`project.rs`) for all crates, macros and build scripts. `plan/` works out what is to be done; here it is
//! found out what of that is done already, see `designs/build/DESIGN.md`.
//!
//! Each call has a folder of its own, named by a hash of all that decides it but the text of its files. In it lies a
//! `record`: the files and variables that it was made from. As long as these are the same, a build script need not run
//! again and a macro not be made again; and if that holds for all that the user asked for, there is nothing to do.
use crate::keeper::Wanted;
use derust_plan::script::{heard, Hears, Told};
use derust_plan::{Around, Call, Command, Compiler, Error, Kind, Options, Plan, Result};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{self, Stdio};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Are these words of a command line for a project, and not for a single file?
pub fn is_for_project(words: &[String]) -> bool {
    matches!(words.first().map(String::as_str), Some("build" | "check" | "run")) || words == ["stop"]
}
/// Does it; the exit code.
pub fn run(words: &[String]) -> i32 {
    if words == ["stop"] {
        return match crate::keeper::stop() {
            Ok(n) => {
                eprintln!(
                    "staying processes ended: {n}. None stays with `DERUST_KEEP=0`, or `[derust] keep = false` in \
                    ~/.cargo/config.toml"
                );
                0
            }
            Err(e) => {
                eprintln!("error: {e}");
                1
            }
        };
    }
    match Build::new(words).and_then(|b| b.run()) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            101
        }
    }
}
fn said<T>(text: String) -> Result<T> {
    Err(Error::Said(text))
}
fn cannot<T>(what: &str, path: &Path, r: std::io::Result<T>) -> Result<T> {
    r.or_else(|e| said(format!("cannot {what} `{}`: {e}", path.display())))
}

// ---- what a call was made from ----

/// The time of the last change in nanoseconds, and the length.
fn stamp(path: &Path) -> Option<(u128, u64)> {
    let m = std::fs::metadata(path).ok()?;
    let t = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some((t.as_nanos(), m.len()))
}
/// A file that changes so shortly before a build begins may change once more with the same time.
const SHORTLY: u128 = 20_000_000;

/// The text of a record: a line for each file, with time and length, and for each variable, with its value.
#[derive(Default)]
struct Record(String);
impl Record {
    /// `began`: what has changed since then may not be what was read, and counts as changed.
    fn file(&mut self, path: &Path, began: u128) {
        let (time, len) = stamp(path).filter(|s| s.0 + SHORTLY < began).unwrap_or((0, 0));
        // A folder counts with all that is in it.
        if path.is_dir() {
            let mut l = vec![];
            files_in(path, &mut l);
            let _ = writeln!(self.0, "folder {} {}", l.len(), path.display());
            l.iter().for_each(|f| self.file(f, began));
        } else {
            let _ = writeln!(self.0, "file {time} {len} {}", path.display());
        }
    }
    fn variable(&mut self, name: &str) {
        match std::env::var(name) {
            Ok(v) => writeln!(self.0, "variable {name}={}", v.escape_default()),
            Err(_) => writeln!(self.0, "unset {name}"),
        }
        .expect("a string can be written to");
    }
    /// Is all as it was?
    fn holds(text: &str) -> bool {
        text.lines().all(|line| {
            let (kind, rest) = line.split_once(' ').unwrap_or((line, ""));
            let mut words = rest.splitn(3, ' ');
            match kind {
                "file" => {
                    let time = words.next().and_then(|w| w.parse().ok());
                    let len = words.next().and_then(|w| w.parse().ok());
                    let path = Path::new(words.next().unwrap_or(""));
                    // One that a script names and that was not there has no time, and may still be missing: it is due.
                    time.zip(len).is_some_and(|s| s.0 != 0 && stamp(path) == Some(s))
                }
                "folder" => rest.split_once(' ').is_some_and(|(n, path)| {
                    let mut l = vec![];
                    files_in(Path::new(path), &mut l);
                    n.parse() == Ok(l.len())
                }),
                "variable" => rest
                    .split_once('=')
                    .is_some_and(|(n, v)| std::env::var(n).is_ok_and(|now| now.escape_default().to_string() == v)),
                "unset" => std::env::var_os(rest).is_none(),
                "says" => true,
                _ => false,
            }
        })
    }
}
/// All files in a folder, but for what builds and git put there.
fn files_in(folder: &Path, l: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for e in entries.flatten() {
        let name = e.file_name();
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            if name != "target" && name != ".git" {
                files_in(&e.path(), l);
            }
        } else {
            l.push(e.path());
        }
    }
}

/// The option `-C name=..` of a call, or `--name ..`.
fn option<'a>(c: &'a Call, name: &str) -> Option<&'a str> {
    let mut pairs = c.words.iter().zip(c.words.iter().skip(1));
    pairs.find_map(|(a, b)| match name.starts_with("--") {
        true => (a == name).then_some(b.as_str()),
        false => (a == "-C").then(|| b.strip_prefix(name)?.strip_prefix('=')).flatten(),
    })
}
/// The folder of a call, which has `out`.
fn place(c: &Call) -> &Path {
    if c.kind == Kind::Run {
        &c.makes
    } else {
        c.makes.parent().unwrap_or(&c.makes)
    }
    .parent()
    .expect("a call has a folder of its own")
}
/// What the script has printed.
fn output(c: &Call) -> PathBuf {
    place(c).join("output")
}
/// The rule for make that the compiler writes for a crate.
fn rule(c: &Call) -> PathBuf {
    let name = option(c, "--crate-name").unwrap_or("");
    c.makes
        .with_file_name(format!("{name}{}.d", option(c, "extra-filename").unwrap_or("")))
}
/// The files and variables that the compiler has read for a crate.
fn read_by(c: &Call) -> Option<(Vec<PathBuf>, Vec<String>)> {
    let text = std::fs::read_to_string(rule(c)).ok()?;
    let (mut files, mut variables) = (vec![], vec![]);
    for line in text.lines().skip(1) {
        if let Some(v) = line.strip_prefix("# env-dep:") {
            variables.push(v.split('=').next().unwrap_or(v).to_string());
        } else if let Some(f) = line.strip_suffix(':') {
            files.push(c.folder.join(f.replace("\\ ", " ")));
        }
    }
    Some((files, variables))
}

// ---- what is due ----

/// What is known of each call before the build.
struct State {
    /// Is what it makes there, and made from what is there now?
    is_fresh: Vec<bool>,
    /// What the scripts have said that need not run.
    told: HashMap<usize, Told>,
}
/// The words and variables that a call has from build scripts, as they are in its record.
fn says(hears: &[Hears], told: &HashMap<usize, Told>) -> Option<String> {
    if !hears.iter().all(|h| told.contains_key(&h.run())) {
        return None;
    }
    Some(format!("says {:?}\n", heard(hears, |run| &told[&run])))
}
impl State {
    fn of(plan: &Plan) -> State {
        let mut s = State { is_fresh: vec![], told: HashMap::new() };
        for (i, c) in plan.calls.iter().enumerate() {
            let is_fresh = c.needs.iter().all(|n| s.is_fresh[*n]) && s.holds(c);
            if is_fresh && c.kind == Kind::Run {
                let text = std::fs::read_to_string(output(c)).unwrap_or_default();
                match Told::parse(&text, &c.makes, &c.package) {
                    Ok(t) => drop(s.told.insert(i, t)),
                    Err(_) => {
                        s.is_fresh.push(false);
                        continue;
                    }
                }
            }
            s.is_fresh.push(is_fresh);
        }
        s
    }
    fn holds(&self, c: &Call) -> bool {
        let Ok(record) = std::fs::read_to_string(place(c).join("record")) else {
            return false;
        };
        // A library is only in the memory of the process that made it: its record says that it was right.
        let is_there = matches!(c.kind, Kind::Library)
            || if c.kind == Kind::Run {
                output(c).exists()
            } else {
                c.makes.exists()
            };
        is_there && says(&c.hears, &self.told).is_some_and(|s| record.starts_with(&s)) && Record::holds(&record)
    }
}

/// What a line of the plan is for the engine.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    /// Nobody needs it.
    No,
    /// A script that has run: only what it said counts.
    Old,
    Do,
}
/// What has to be done of a plan. A library is made again for whoever needs it, as it is kept nowhere.
fn parts(plan: &Plan, state: &State) -> Vec<Part> {
    let mut parts = vec![Part::No; plan.calls.len()];
    let mut todo: Vec<usize> = (0..plan.calls.len())
        .filter(|i| !state.is_fresh[*i] && plan.calls[*i].is_root)
        .collect();
    while let Some(i) = todo.pop() {
        if parts[i] == Part::Do {
            continue;
        }
        parts[i] = Part::Do;
        for n in &plan.calls[i].needs {
            match plan.calls[*n].kind {
                Kind::Run if state.is_fresh[*n] => {
                    if parts[*n] == Part::No {
                        parts[*n] = Part::Old;
                    }
                }
                Kind::Macro | Kind::Program if state.is_fresh[*n] => {}
                _ => todo.push(*n),
            }
        }
    }
    parts
}

// ---- a build ----

struct Build {
    options: Options,
    plan: Plan,
    around: Around,
    began: Instant,
    /// The same as a time of files.
    began_at: u128,
}
impl Build {
    fn new(words: &[String]) -> Result<Build> {
        let (began, now) = (Instant::now(), SystemTime::now());
        let options = Options::parse(words)?;
        let folder = std::env::current_dir().or_else(|e| said(format!("there is no current folder: {e}")))?;
        let exe = std::env::current_exe().or_else(|e| said(format!("cannot find this program: {e}")))?;
        let around = Around {
            folder,
            environment: std::env::vars_os()
                .filter_map(|(n, v)| Some((n.into_string().ok()?, v.into_string().ok()?)))
                .collect(),
            compiler: Compiler::ask(&exe)?,
            cargo: std::env::var_os("CARGO").map_or("cargo".into(), PathBuf::from),
            rustdoc: "rustdoc".into(),
            cores: crate::par::cores(),
            inside: Some("derust"),
        };
        let plan = match derust_plan::plan(&options, &around) {
            Err(Error::AskCargo(wanted)) => {
                fetch(&options, &around, &wanted)?;
                derust_plan::plan(&options, &around)?
            }
            other => other?,
        };
        let began_at = now.duration_since(UNIX_EPOCH).map_or(0, |t| t.as_nanos());
        Ok(Build { options, plan, around, began, began_at })
    }
    fn tell(&self, verb: &str, text: &str) {
        if !self.options.quiet {
            eprintln!("{verb:>12} {text}");
        }
    }
    fn run(self) -> Result<i32> {
        self.plan.warnings.iter().for_each(|w| eprintln!("warning: {w}"));
        cannot("make the folder", &self.plan.folder, std::fs::create_dir_all(&self.plan.folder))?;
        // Two builds in one folder would write the same files.
        let path = self.plan.folder.join(".lock");
        let lock = cannot("open", &path, std::fs::File::create(&path))?;
        if lock.try_lock().is_err() {
            self.tell("Blocking", "waiting for another build in this folder");
            cannot("lock", &path, lock.lock())?;
        }
        let code = self.build()?;
        if code != 0 {
            return Ok(code);
        }
        let how = match self.options.profile.as_str() {
            "dev" => "unoptimized",
            _ => "optimized",
        };
        let seconds = self.began.elapsed().as_secs_f64();
        self.tell("Finished", &format!("`{}` profile [{how}] target(s) in {seconds:.2}s", self.options.profile));
        drop(lock);
        if self.options.command == Command::Run {
            return self.start();
        }
        Ok(0)
    }
    fn build(&self) -> Result<i32> {
        let state = State::of(&self.plan);
        let parts = parts(&self.plan, &state);
        let warnings = self.plan.folder.join("warnings");
        if parts.iter().all(|p| *p != Part::Do) {
            // As cargo does: what was told is still so.
            eprint!("{}", std::fs::read_to_string(&warnings).unwrap_or_default());
            self.link()?;
            return Ok(0);
        }
        let count = parts
            .iter()
            .zip(&self.plan.calls)
            .filter(|x| *x.0 == Part::Do && x.1.kind != Kind::Run)
            .count();
        self.tell("Building", &format!("{count} crates in one process"));
        for (c, _) in self.plan.calls.iter().zip(&parts).filter(|x| *x.1 == Part::Do) {
            let folder = if c.kind == Kind::Run {
                &c.makes
            } else {
                c.makes.parent().unwrap_or(&c.makes)
            };
            cannot("make the folder", folder, std::fs::create_dir_all(folder))?;
            // It may be left half made. A library is only in memory, and good or not by its files.
            if c.kind != Kind::Library {
                let _ = std::fs::remove_file(place(c).join("record"));
            }
        }
        let (code, told) = self.engine(&state, &self.text(&parts))?;
        self.note(&parts, code == 0);
        if code != 0 {
            return Ok(code);
        }
        let _ = std::fs::write(&warnings, told);
        self.link()?;
        Ok(0)
    }
    /// The part of the plan that is to be done, with the numbers that its lines have there.
    fn text(&self, parts: &[Part]) -> String {
        let mut numbers = vec![None; parts.len()];
        let mut next = 0;
        for (n, _) in numbers.iter_mut().zip(parts).filter(|x| *x.1 != Part::No) {
            *n = Some(next);
            next += 1;
        }
        let calls = self.plan.calls.iter().zip(parts).filter(|x| *x.1 != Part::No);
        calls.map(|(c, p)| c.text(*p == Part::Old, |i| numbers[i]) + "\n").collect()
    }
    /// Has the engine build a plan: the exit code, and what it told.
    fn engine(&self, state: &State, plan: &str) -> Result<(i32, String)> {
        // What changes with each command says nothing.
        let of_shell = ["PWD", "OLDPWD", "SHLVL", "_"];
        let mut variables: Vec<(String, String)> = self.around.environment.clone().into_iter().collect();
        variables.retain(|v| !of_shell.contains(&v.0.as_str()));
        if self.plan.keep {
            let whole = self.plan.text();
            let threads = self.options.jobs.unwrap_or(self.around.cores);
            let mut h = DefaultHasher::new();
            (&whole, &variables, threads, &self.around.compiler.says).hash(&mut h);
            let mut fixed = self
                .plan
                .calls
                .iter()
                .zip(&state.is_fresh)
                .filter(|x| matches!(x.0.kind, Kind::Run | Kind::Macro));
            let r = crate::keeper::build(&Wanted {
                folder: &self.plan.folder,
                compiler: &self.around.compiler.path,
                key: h.finish(),
                may_stay: fixed.all(|x| *x.1),
                threads,
                plan,
                variables: &variables,
            });
            match r {
                Ok(done) => {
                    show(&done.told);
                    if let Some((process, size)) = done.begun {
                        let how =
                            format!("in process {process} with {size} MB for the next build; `derust stop` ends it");
                        self.tell("Staying", &how);
                    }
                    return Ok((done.code, done.told));
                }
                Err(e) => eprintln!("warning: no process stays for the next build: {e}"),
            }
        }
        self.engine_once(plan)
    }
    fn engine_once(&self, text: &str) -> Result<(i32, String)> {
        let plan = self.plan.folder.join("plan");
        cannot("write", &plan, std::fs::write(&plan, text))?;
        let mut command = process::Command::new(&self.around.compiler.path);
        command.args(["x.rs".to_string(), format!("-j{}", self.options.jobs.unwrap_or(self.around.cores))]);
        command
            .env("DERUST_WORLD", plan)
            .env_remove("RUSTFLAGS")
            .stdin(Stdio::null())
            .stderr(Stdio::piped());
        let child = command.spawn();
        let mut child = child.or_else(|e| said(format!("cannot start the compiler: {e}")))?;
        let mut told = vec![];
        let _ = child.stderr.take().expect("it was asked for").read_to_end(&mut told);
        let told = String::from_utf8_lossy(&told).into_owned();
        show(&told);
        let status = child.wait().or_else(|e| said(format!("the compiler was lost: {e}")))?;
        match status.code() {
            Some(code) => Ok((code, told)),
            None => said(format!("the compiler died: {status}")),
        }
    }
    /// Writes down what each call that was done was made from.
    fn note(&self, parts: &[Part], is_whole: bool) {
        let mut told: HashMap<usize, Told> = HashMap::new();
        // After a build that failed only what has been made since it began.
        let is_made = |c: &Call| {
            let file = match c.kind {
                Kind::Run => output(c),
                Kind::Library => rule(c),
                Kind::Macro | Kind::Program => c.makes.clone(),
            };
            is_whole || stamp(&file).is_some_and(|s| s.0 >= self.began_at)
        };
        for (i, (c, p)) in self.plan.calls.iter().zip(parts).enumerate() {
            if c.kind == Kind::Run && *p != Part::No {
                let text = std::fs::read_to_string(output(c)).unwrap_or_default();
                told.extend(Told::parse(&text, &c.makes, &c.package).ok().map(|t| (i, t)));
            }
            if *p != Part::Do || !is_made(c) {
                continue;
            }
            let Some(mut record) = says(&c.hears, &told).map(Record) else {
                continue;
            };
            if c.kind == Kind::Run {
                let Some(t) = told.get(&i) else { continue };
                t.asked.iter().for_each(|v| record.variable(v));
                for f in &t.files {
                    record.file(&c.package_folder.join(f), self.began_at);
                }
                if t.files.is_empty() && t.asked.is_empty() && c.is_local {
                    record.file(&c.package_folder, self.began_at);
                }
            } else {
                let Some((files, variables)) = read_by(c) else { continue };
                variables
                    .iter()
                    .filter(|v| !c.variables.iter().any(|x| x.0 == **v))
                    .for_each(|v| record.variable(v));
                // What was downloaded nobody changes, but a script may have written a part of it.
                let out = c.variables.iter().find(|v| v.0 == "OUT_DIR").map(|v| Path::new(&v.1));
                for f in files.iter().filter(|f| c.is_local && !out.is_some_and(|o| f.starts_with(o))) {
                    record.file(f, self.began_at);
                }
            }
            let _ = std::fs::write(place(c).join("record"), record.0);
        }
    }
    /// Puts the programs where the user looks for them.
    fn link(&self) -> Result<()> {
        if self.options.command == Command::Check {
            return Ok(());
        }
        for p in &self.plan.programs {
            let made = &self.plan.calls[p.call].makes;
            if stamp(made) == stamp(&p.link) {
                continue;
            }
            let _ = std::fs::remove_file(&p.link);
            if let Some(folder) = p.link.parent() {
                cannot("make the folder", folder, std::fs::create_dir_all(folder))?;
            }
            if std::fs::hard_link(made, &p.link).is_err() {
                cannot("copy", made, std::fs::copy(made, &p.link))?;
            }
        }
        Ok(())
    }
    /// Runs the program in place of this process.
    fn start(&self) -> Result<i32> {
        let p = self.plan.programs.first().expect("`run` has one program");
        let c = &self.plan.calls[p.call];
        let mut words = self.plan.runner.clone().unwrap_or_default();
        words.push(p.link.to_string_lossy().into_owned());
        words.extend(self.options.arguments.iter().cloned());
        self.tell("Running", &format!("`{}`", words.join(" ")));
        let mut command = process::Command::new(&words[0]);
        let of_compiler = ["CARGO_CRATE_NAME", "CARGO_BIN_NAME", "CARGO_PRIMARY_PACKAGE", "OUT_DIR"];
        let own = c.variables.iter().filter(|v| !of_compiler.contains(&v.0.as_str()));
        command.args(&words[1..]).envs(own.map(|v| (&v.0, &v.1)));
        let e = std::os::unix::process::CommandExt::exec(&mut command);
        said(format!("cannot run `{}`: {e}", words[0]))
    }
}

/// Shows what the engine told. Which crate of the plan has failed it says for those who work on it: the errors say that
/// to all others, if there are any.
fn show(told: &str) {
    let is_known = told.lines().any(|l| l.starts_with("error"));
    let lines = told
        .split_inclusive('\n')
        .filter(|l| !is_known || !l.starts_with("project: crate "));
    eprint!("{}", lines.collect::<String>());
}
/// Lets cargo download what is missing, and choose versions if there are none.
fn fetch(options: &Options, around: &Around, wanted: &derust_plan::Wanted) -> Result<()> {
    let manifest = derust_plan::manifest(options, &around.folder)?;
    let mut command = process::Command::new(&around.cargo);
    command.arg("fetch").arg("--manifest-path").arg(manifest);
    if !wanted.all_platforms {
        command.args(["--target", options.target.as_ref().unwrap_or(&around.compiler.host)]);
        if options.target.is_some() {
            command.args(["--target", &around.compiler.host]);
        }
    }
    command
        .args(options.offline.then_some("--offline"))
        .args(options.locked.then_some("--locked"));
    if !options.quiet {
        eprintln!("{:>12} cargo: {}", "Asking", wanted.why);
    }
    match command.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(_) => said(format!("{}, and `cargo fetch` failed", wanted.why)),
        Err(e) => said(format!("{}, and cargo cannot be started: {e}", wanted.why)),
    }
}
