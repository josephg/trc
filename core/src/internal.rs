//! What becomes of a panic of the compiler itself: it is never silent. Many ask with `guard` whether something is
//! right, and go on without an answer, as a lint does; with a crash they must not, as nobody would hear of it. So the
//! hook for panics, which runs before anybody can catch one, ends the compiler: with the place, and code 70.
//!
//! If the program has errors that are known, those are told as ever, and the code stays theirs. One line more says that
//! the compiler crashed while it looked for others, and where. The same goes for memory that is not there: crash.rs.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;

/// The code with which the compiler ends after a crash.
const CODE: i32 = 70;

/// The program has an error that is known, and will be told.
static ERRORS: AtomicBool = AtomicBool::new(false);
/// The crashes since then, each once, and what the compiler could not decide, as it says itself.
static CRASHES: Mutex<Vec<String>> = Mutex::new(vec![]);
static UNDECIDED: Mutex<Vec<String>> = Mutex::new(vec![]);

/// An error of the compiler itself was told, and one of the program: the code is that of the program, if it has any.
static OWN_TOLD: AtomicBool = AtomicBool::new(false);
static OTHERS_TOLD: AtomicBool = AtomicBool::new(false);

/// Another build begins: what the last one has found says nothing of it.
pub fn forget() {
    for flag in [&ERRORS, &OWN_TOLD, &OTHERS_TOLD] {
        flag.store(false, Relaxed);
    }
    for list in [&CRASHES, &UNDECIDED] {
        list.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}
/// From now on a crash takes the place of no error.
pub fn errors_are_known() {
    ERRORS.store(true, Relaxed);
}

/// An error is told. `is_own`: it says that the compiler has failed.
pub fn is_told(is_own: bool) {
    let flag = if is_own { &OWN_TOLD } else { &OTHERS_TOLD };
    flag.store(true, Relaxed);
}

/// What `DERUST_STRICT` asks for beside the checks of its own (`G::watched`): a crash and the command are added to a
/// file. `PATH` ends as without it; `count:PATH` goes on after a crash that is caught: tools/caught.py.
struct Notes {
    file: String,
    goes_on: bool,
}
impl Notes {
    fn asked() -> Option<Notes> {
        let to = std::env::var("DERUST_STRICT").ok().filter(|to| to.contains('/'))?;
        Some(match to.strip_prefix("count:") {
            Some(file) => Notes { file: file.into(), goes_on: true },
            None => Notes { file: to, goes_on: false },
        })
    }
    fn add(&self, crash: &str) {
        let command = std::env::args().collect::<Vec<_>>().join(" ");
        let text = format!("CRASH {}\n    {command}\n", crash.replace('\n', " "));
        let file = std::fs::File::options().create(true).append(true).open(&self.file);
        if let Err(e) = file.and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes())) {
            eprintln!("error: cannot write `{}`: {e}", self.file);
        }
    }
}

/// From here on every panic is heard. One of a `CompileError` is none: it is raised without the hook.
pub fn listen() {
    if let Some(to) = std::env::var("DERUST_STRICT").ok().filter(|to| !to.is_empty()) {
        crate::crash::look_up(&to);
    }
    let notes = Notes::asked();
    let tell = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        let text = panic.payload_as_str().unwrap_or("a panic without a text");
        // Whoever read it has gone, as in `derust --map .. | grep -q ..`.
        if text.starts_with("failed printing to ") {
            return tell(panic);
        }
        let place = panic
            .location()
            .map_or(String::new(), |at| format!("{}:{}:{}", at.file(), at.line(), at.column()));
        if let Some(notes) = &notes {
            notes.add(&format!("panicked at {place}: {text}"));
            if notes.goes_on {
                return tell(panic);
            }
        }
        let crash = format!("{text}, at {place}");
        let trace = std::backtrace::Backtrace::capture();
        if trace.status() == std::backtrace::BacktraceStatus::Captured {
            // Only if `RUST_BACKTRACE` asks for it.
            eprintln!("{crash}\n{trace}");
        }
        if ERRORS.load(Relaxed) {
            let mut crashes = CRASHES.lock().unwrap_or_else(|e| e.into_inner());
            if !crashes.contains(&crash) {
                crashes.push(crash);
            }
            return;
        }
        // Another thread may crash, too: it waits here for the end, as two messages at once would be torn.
        static TELLING: Mutex<()> = Mutex::new(());
        let _alone = TELLING.lock().unwrap_or_else(|e| e.into_inner());
        tell(panic);
        let command = std::env::args().skip(1).collect::<Vec<_>>().join(" ");
        eprintln!("error: internal compiler error: {crash}, build {}\n    {command}", env!("DERUST_ID"));
        crate::crash::leave(CODE)
    }));
}

/// Crashes if `DERUST_STRICT` is `crash:PLACE`, for tests/crash.py: in a lint, which would go on without it, in a go
/// that looks for more errors, and in another thread than the first.
#[cold]
pub fn try_out(place: &str) {
    if is_asked("crash:", place) {
        let _ = crate::fail::guard(|| panic!("as asked for, in {place}"));
    }
}
/// Is `DERUST_STRICT` `what` and `place`?
#[cold]
pub fn is_asked(what: &str, place: &str) -> bool {
    std::env::var("DERUST_STRICT").is_ok_and(|asked| asked.strip_prefix(what) == Some(place))
}
/// The compiler could not find something out, and errors that are known go before that. It is told behind them. What
/// `guard` has made of a crash is known already, with its place.
#[cold]
pub fn remember(undecided: String) {
    let said = without_head(&undecided);
    let is_crash = |known: &String| known.starts_with(said);
    if CRASHES.lock().unwrap_or_else(|e| e.into_inner()).iter().any(is_crash) {
        return;
    }
    let mut all = UNDECIDED.lock().unwrap_or_else(|e| e.into_inner());
    if !all.iter().any(|known| known == said) {
        all.push(said.into());
    }
}

fn without_head(undecided: &str) -> &str {
    undecided
        .strip_prefix(crate::fail::INTERNAL)
        .map_or(undecided, |said| said.trim_start_matches(": "))
}

/// The message `told` is the error that the compiler ends with: a later go may have found the same undecided thing
/// again, which is not told a second time.
#[cold]
pub fn is_the_error(told: &str) {
    let mut all = UNDECIDED.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|known| known != without_head(told));
}

/// All errors have been told, and the compiler would end with `code`. Tells the crashes, one line for each, and what
/// was not decided; with crashes it does not end well. If the compiler has failed and that is all, the code says so.
pub fn tell(code: i32) -> i32 {
    let told = |list: &Mutex<Vec<String>>, what: &str| {
        let mut all = list.lock().unwrap_or_else(|e| e.into_inner()).clone();
        all.sort();
        for text in &all {
            crate::opts::last_error(&format!("{what}: {text}, build {}", env!("DERUST_ID")));
        }
        !all.is_empty()
    };
    let crashed = told(&CRASHES, "the compiler crashed while it looked for other errors");
    told(&UNDECIDED, "the compiler could not decide something while it looked for other errors");
    let has_failed = OWN_TOLD.load(Relaxed) && !OTHERS_TOLD.load(Relaxed);
    if crashed && code == 0 || has_failed && code != 0 {
        CODE
    } else {
        code
    }
}
