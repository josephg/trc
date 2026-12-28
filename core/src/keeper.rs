//! The process that a `derust build` leaves behind: it has the engine with all crates of the project in memory, so that
//! the next build does only what an edit asks for. `front.rs` decides what is to be done, and finds it by a socket.
//!
//! The engine is a child of it, which speaks by the lines of `DERUST_STAY` (`Project::serve`). What it tells goes into
//! a file, and whoever asked for the build shows that. One build is done at a time. Nobody has to end it: it goes when
//! nobody has asked for a while.
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::Shutdown;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The variable by which the process knows what it is: the path of its socket.
const KEEPER: &str = "DERUST_KEEPER";
/// So long after the last build it stays.
const IDLE: Duration = Duration::from_secs(10 * 60);

/// What a build asks for.
pub struct Wanted<'a> {
    /// Where the plan and what is told are.
    pub folder: &'a Path,
    pub compiler: &'a Path,
    /// Decides whether an engine is the right one: a hash of the whole plan, the variables and the compiler.
    pub key: u64,
    /// Is all as it was that an engine cannot see by itself, such as what build scripts have said?
    pub may_stay: bool,
    pub threads: usize,
    /// If a new engine begins it does this. It leaves out what needs not be done again.
    pub plan: &'a str,
    pub variables: &'a [(String, String)],
}
/// The folder with the sockets of this user.
fn place() -> std::io::Result<PathBuf> {
    // The path of a socket has to be short.
    let place = std::env::temp_dir().join(format!("derust-{}", crate::system::user()));
    match std::fs::DirBuilder::new().mode(0o700).create(&place) {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(e),
        _ => {}
    }
    // Nobody else may listen there, or answer.
    let m = std::fs::symlink_metadata(&place)?;
    if !m.is_dir() || m.uid() != crate::system::user() || m.mode() & 0o77 != 0 {
        return Err(std::io::Error::other(format!("`{}` belongs to somebody else", place.display())));
    }
    Ok(place)
}
fn socket(folder: &Path, compiler: &Path) -> std::io::Result<PathBuf> {
    let mut h = DefaultHasher::new();
    (folder, compiler, crate::image::ID).hash(&mut h);
    Ok(place()?.join(format!("{:016x}", h.finish())))
}

/// What came of a build.
pub struct Done {
    /// The exit code of the engine.
    pub code: i32,
    pub told: String,
    /// If an engine has begun for this build and stays: the process that has it, and how many MB it holds.
    pub begun: Option<(i64, i64)>,
}
/// Has the process that stays do a build, and starts one if there is none.
pub fn build(w: &Wanted) -> std::io::Result<Done> {
    let path = socket(w.folder, w.compiler)?;
    let mut stream = match UnixStream::connect(&path) {
        Ok(s) => s,
        Err(_) => begin(w, &path)?,
    };
    std::fs::write(w.folder.join("plan.new"), w.plan)?;
    let mut text = format!("{}\0{}\0{}\0", w.key, w.may_stay as u8, w.threads);
    for (n, v) in w.variables {
        text += &format!("{n}={v}\0");
    }
    stream.write_all(text.as_bytes())?;
    stream.shutdown(Shutdown::Write)?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer)?;
    let mut numbers = answer.split(' ').map(|n| n.parse::<i64>());
    let mut next = || numbers.next().and_then(|n| n.ok());
    let (Some(code), Some(start)) = (next(), next()) else {
        return Err(std::io::Error::other(format!("the process that stays says `{answer}`")));
    };
    let told = std::fs::read(w.folder.join("told"))?;
    let told = String::from_utf8_lossy(told.get(start as usize..).unwrap_or_default()).into_owned();
    Ok(Done { code: code as i32, told, begun: next().zip(next()) })
}
/// Ends all processes of this user that stay. How many there were.
pub fn stop() -> std::io::Result<usize> {
    let mut n = 0;
    for e in std::fs::read_dir(place()?)?.flatten() {
        match UnixStream::connect(e.path()) {
            // It ends when the build is done that it may be at.
            Ok(mut s) => {
                s.write_all(STOP.as_bytes())?;
                s.shutdown(Shutdown::Write)?;
                let _ = s.read_to_string(&mut String::new());
                n += 1;
            }
            Err(_) => std::fs::remove_file(e.path())?,
        }
    }
    Ok(n)
}
const STOP: &str = "stop";
fn begin(w: &Wanted, path: &Path) -> std::io::Result<UnixStream> {
    let log = std::fs::File::create(w.folder.join("keeper.log"))?;
    let mut c = Command::new(w.compiler);
    c.env(KEEPER, path).current_dir(w.folder).process_group(0);
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(log).spawn()?;
    let start = Instant::now();
    loop {
        match UnixStream::connect(path) {
            Err(e) if start.elapsed() > Duration::from_secs(5) => return Err(e),
            Err(_) => std::thread::sleep(Duration::from_millis(1)),
            Ok(s) => return Ok(s),
        }
    }
}
/// How many MB a process holds.
fn memory(process: u32) -> Option<u64> {
    let out = Command::new("ps")
        .args(["-o", "rss=", "-p", &process.to_string()])
        .output()
        .ok()?;
    let kb: u64 = String::from_utf8(out.stdout).ok()?.trim().parse().ok()?;
    Some(kb / 1024)
}

// ---- the process itself ----

/// The engine, once it has done its first build.
struct Engine {
    child: Child,
    to: ChildStdin,
    from: BufReader<ChildStdout>,
    key: u64,
}
impl Engine {
    /// Begins with the plan that the build has left, in the current folder. What it answers, too.
    fn new(key: u64, threads: &str, variables: &[&str]) -> std::io::Result<(Engine, i32)> {
        std::fs::rename("plan.new", "plan")?;
        let plan = std::env::current_dir()?.join("plan");
        let mut c = Command::new(std::env::current_exe()?);
        c.args(["x.rs", &format!("-j{threads}")]).env_clear();
        c.envs(variables.iter().filter_map(|v| v.split_once('=')));
        c.env("DERUST_WORLD", plan).env("DERUST_STAY", "1").env_remove("RUSTFLAGS");
        // After an edit within a body the quick way does not look for lints, also not for those that are errors. By
        // crates an edit gives what a clean build gives.
        if !variables.iter().any(|v| v.starts_with("DERUST_BY_CRATE=")) {
            c.env("DERUST_BY_CRATE", "1");
        }
        // What is appended is not lost if somebody empties the file.
        let _ = std::fs::remove_file("told");
        let told = std::fs::File::options().create(true).append(true).open("told")?;
        let mut child = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(told).spawn()?;
        let (to, from) = (child.stdin.take(), child.stdout.take());
        let mut e = Engine {
            child,
            to: to.expect("it was asked for"),
            from: BufReader::new(from.expect("this too")),
            key,
        };
        let code = e.answer();
        Ok((e, code))
    }
    /// The code of the build that it does. If it has ended instead, that is its answer.
    fn answer(&mut self) -> i32 {
        let mut line = String::new();
        while self.from.read_line(&mut line).is_ok_and(|n| n > 0) {
            if let Some(code) = line.strip_prefix("built ").and_then(|l| l.split(' ').next()?.parse().ok()) {
                return code;
            }
            line.clear();
        }
        self.child
            .wait()
            .ok()
            .and_then(|s| s.code())
            .filter(|c| *c != 0)
            .unwrap_or(CRASH)
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
/// The exit code of an engine that cannot go on, as its tables are full or the plan is another one.
const AGAIN: i32 = 75;
/// That after a crash, see internal.rs.
const CRASH: i32 = 70;

/// Is this process one that stays? Then it does not come back from here.
pub fn serve() {
    let Some(path) = std::env::var_os(KEEPER).map(PathBuf::from) else {
        return;
    };
    std::env::remove_var(KEEPER);
    let _ = std::fs::remove_file(&path);
    let listener = match UnixListener::bind(&path) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: cannot listen at `{}`: {e}", path.display());
            std::process::exit(1);
        }
    };
    // None while a build is done.
    let last = Arc::new(Mutex::new(Some(Instant::now())));
    let watched = last.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(5));
        // Held until the end: no build begins meanwhile.
        let last = watched.lock().unwrap();
        // Another one may have come in its place, or the folder is gone.
        if last
            .is_some_and(|t| t.elapsed() > IDLE || !Path::new("told").exists() && t.elapsed() > Duration::from_secs(30))
        {
            let _ = std::fs::remove_file(&path);
            // The engine ends when nobody can write to it any more.
            std::process::exit(0);
        }
    });
    let mut engine = None;
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        *last.lock().unwrap() = None;
        let answer = answer(&mut engine, &mut stream).unwrap_or_else(|e| e.to_string());
        let _ = stream.write_all(answer.as_bytes());
        *last.lock().unwrap() = Some(Instant::now());
    }
}
/// The exit code, and where in `told` begins what was told.
fn answer(engine: &mut Option<Engine>, stream: &mut UnixStream) -> std::io::Result<String> {
    let mut text = String::new();
    stream.read_to_string(&mut text)?;
    if text == STOP {
        *engine = None;
        if let Some(path) = stream.local_addr()?.as_pathname() {
            let _ = std::fs::remove_file(path);
        }
        std::process::exit(0);
    }
    let mut words = text.split_terminator('\0');
    let mut next = || words.next().unwrap_or("");
    let (key, may_stay, threads) = (next().parse().unwrap_or(0), next() == "1", next());
    let variables: Vec<&str> = words.collect();
    if let Some(e) = engine.as_mut().filter(|e| e.key == key && may_stay) {
        let start = std::fs::metadata("told").map_or(0, |m| m.len());
        if e.to.write_all(b"build\n").is_ok() {
            let code = e.answer();
            // After a crash nobody knows what is in its tables.
            if code != AGAIN && code != CRASH && e.child.try_wait().is_ok_and(|s| s.is_none()) {
                return Ok(format!("{code} {start}"));
            }
        }
    }
    // The memory of the old one is free before the new one begins.
    *engine = None;
    let (e, code) = Engine::new(key, threads, &variables)?;
    if code == CRASH || code == AGAIN {
        return Ok(format!("{code} 0"));
    }
    let size = memory(e.child.id()).unwrap_or(0);
    *engine = Some(e);
    Ok(format!("{code} 0 {} {size}", std::process::id()))
}
