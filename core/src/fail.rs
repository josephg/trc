//! Errors: `fail` leaves by unwinding, `guard` catches. And whether this thread may look behind opaque types (`show`).
use crate::glob::*;

/// An error, or a warning of a lint: its first line and its place. `at`: file and offset, if there is no token at the
/// place.
#[derive(Clone)]
pub struct CompileError {
    pub tok: u32,
    pub msg: String,
    pub at: Option<FilePlace>,
    pub why: Why,
    /// `G::blame` has found the place to be told.
    pub placed: bool,
    /// The token there, or 0 if there is none.
    pub spot: u32,
    pub more: Option<Box<More>>,
}
/// What the compiler has to do with an error beside telling it. Who raises one says so: nobody finds it out from the text.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Why {
    /// The program is wrong.
    #[default]
    Ordinary,
    /// A constant has failed while it ran: only what needs its value fails, too. `is_ours`: it does what derust can't.
    OfRun { is_ours: bool },
    /// Nothing is wrong: it stands for something that derust can't compile yet.
    NotYet,
    /// The same, or a limit of ours, in words that begin with `unsupported`.
    Unsupported,
    /// Of a library that nobody has. rustc leaves it to the linker, which comes after all else.
    OfLinker,
    /// It only follows from another one, which is known: it is not told.
    Echo,
    /// The compiler has failed.
    Internal,
    /// The size of a type was asked for that has none here, see `G::has_no_layout`. An error of the program is behind
    /// it, or it is one of ours.
    NoLayout,
    /// A value too large for the target, for rustc as well; or only for us.
    TooLarge,
    TooLargeForUs,
    /// A body has told what its opaque types are, but has to be read again when that is known of the fns that it calls:
    /// `G::put_off`.
    ReadAgain,
    /// It is not known yet what an opaque type is.
    OpenOpaque,
    /// Something in another crate is wrong, which that crate tells.
    Elsewhere,
    /// Here stands what can't go on with the text before it: `expected ..`. Another parser may know better what was meant.
    Syntax,
    /// The same, where an item had to begin.
    NoItem,
    /// An item stands within an `enum`. All is said that helps.
    WithinEnum,
}
impl Why {
    /// Is it not the program that is wrong, but what derust can do? Such a one is only told alone.
    pub fn is_ours(self) -> bool {
        match self {
            Why::OfRun { is_ours } => is_ours,
            Why::NotYet
            | Why::Unsupported
            | Why::OfLinker
            | Why::Internal
            | Why::NoLayout
            | Why::TooLargeForUs
            | Why::ReadAgain => true,
            Why::Ordinary
            | Why::Echo
            | Why::TooLarge
            | Why::OpenOpaque
            | Why::Elsewhere
            | Why::Syntax
            | Why::NoItem
            | Why::WithinEnum => false,
        }
    }
    /// Does it end the reading of the text?
    pub fn is_of_syntax(self) -> bool {
        match self {
            Why::Syntax | Why::NoItem => true,
            Why::Ordinary
            | Why::OfRun { .. }
            | Why::NotYet
            | Why::Unsupported
            | Why::OfLinker
            | Why::Echo
            | Why::Internal
            | Why::NoLayout
            | Why::TooLarge
            | Why::TooLargeForUs
            | Why::ReadAgain
            | Why::OpenOpaque
            | Why::Elsewhere
            | Why::WithinEnum => false,
        }
    }
    /// Has the compiler failed? Then it ends with the code for that, if this is what it tells.
    pub fn is_internal(self) -> bool {
        match self {
            Why::Internal | Why::NoLayout => true,
            Why::Ordinary
            | Why::OfRun { .. }
            | Why::NotYet
            | Why::Unsupported
            | Why::OfLinker
            | Why::Echo
            | Why::TooLarge
            | Why::TooLargeForUs
            | Why::ReadAgain
            | Why::OpenOpaque
            | Why::Elsewhere
            | Why::Syntax
            | Why::NoItem
            | Why::WithinEnum => false,
        }
    }
}
pub type FilePlace = (&'static crate::load::File, usize);
/// What few errors have beside that.
#[derive(Clone, Default)]
pub struct More {
    /// 308 for `E0308`, where the text does not tell it, see `codes.rs`.
    pub code: u16,
    /// Of an attribute without the form that it has to have: its name.
    pub malformed: Option<String>,
    /// What rustc writes beside the place.
    pub label: String,
    pub is_unlabelled: bool,
    /// Of a value of another type: which one it should be of.
    pub wanted: Option<String>,
    /// Of a type that does not implement a trait.
    pub unmet: Option<Unmet>,
    /// Of an associated type that is another one than a bound says.
    pub other_type: Option<crate::other_type::OtherType>,
    /// From which type to which the value is to be cast.
    pub cast: Option<(String, String)>,
    /// Where the mark begins, if that is not where the error is: recover.rs knows an error by its place.
    pub begins: Option<u32>,
    /// How much is marked.
    pub extent: Option<crate::marks::Extent>,
    /// Other places, with what is said there.
    pub beside: Vec<Labelled>,
    /// The same for a text without tokens, as it could not be cut into them.
    pub in_text: Vec<InText>,
    /// What it says below all.
    pub remarks: Vec<Remark>,
    /// Errors that are told behind it.
    pub next: Vec<CompileError>,
}
impl CompileError {
    /// All that it says, in the order of the output.
    pub fn texts(&self) -> impl Iterator<Item = &str> {
        let more = self.more.iter().flat_map(|more| {
            let of_type = std::iter::once(&more.label).chain(&more.wanted);
            of_type.chain(more.remarks.iter().map(|remark| &remark.text))
        });
        std::iter::once(&self.msg).chain(more).map(|text| &text[..])
    }
}
/// A stretch of the text of the file that the error is in.
#[derive(Clone)]
pub struct InText {
    pub start: usize,
    pub end: usize,
    pub primary: bool,
    pub label: String,
}
/// `name` does not implement trait `tr` with the arguments `args`.
#[derive(Clone)]
pub struct Unmet {
    pub tr: TraitId,
    /// Its name, with a path if there is another of that name.
    pub of: String,
    /// The type, if it is known.
    pub me: Option<Ty>,
    pub name: String,
    pub args: Vec<String>,
    /// The trait that is asked for, if that is implemented only for what implements `tr`; else the same.
    pub asked: TraitId,
    /// The value is an argument of a macro like `println`, for a placeholder in its text.
    pub is_formatted: bool,
    /// The type that holds one of the type that lacks the trait.
    pub within: Option<String>,
    /// What before the value would make it one that has the trait: `&` or `&mut `.
    pub borrowed: Option<&'static str>,
    /// What is between this and what was asked for, in words.
    pub chain: Vec<Remark>,
    /// Another trait that the first line is about, of the same type: that was asked for, and needs this one.
    pub told: Option<Box<Unmet>>,
    /// The argument that is asked for a trait, where only a part of it lacks that and is marked.
    pub argument: Option<u32>,
}
/// `note: the lint level is defined here`
#[derive(Clone, Default)]
pub struct Remark {
    /// `note`, `help` or `warning`
    pub level: &'static str,
    pub text: String,
    /// The first is where it is, or each of them if `all_primary`.
    pub places: Vec<Labelled>,
    pub all_primary: bool,
    /// Or so many of the first, if not 0.
    pub primaries: usize,
    /// And stretches of the text, in the file of the error.
    pub in_text: Vec<InText>,
    /// Of a help: ways to change the text, of which one is enough.
    pub ways: Vec<Vec<Edit>>,
    pub applicability: Applicability,
    /// Is this said only once, however many errors it belongs to?
    pub once: bool,
}
/// May a tool make the change that a help proposes without asking? The words are those of rustc.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Applicability {
    /// It is what was meant.
    MachineApplicable,
    MaybeIncorrect,
    /// Something in it is to be filled in.
    HasPlaceholders,
    #[default]
    Unspecified,
}
impl Applicability {
    pub fn name(self) -> &'static str {
        match self {
            Applicability::MachineApplicable => "MachineApplicable",
            Applicability::MaybeIncorrect => "MaybeIncorrect",
            Applicability::HasPlaceholders => "HasPlaceholders",
            Applicability::Unspecified => "Unspecified",
        }
    }
}
/// What begins with token `tok`, and what is said there.
#[derive(Clone)]
pub struct Labelled {
    pub tok: u32,
    pub extent: crate::marks::Extent,
    pub label: String,
}
/// New text in the place of the tokens from `from` on up to `to`, which is not one of them. If there are none it goes
/// before `from`, or behind the token before that.
#[derive(Clone)]
pub struct Edit {
    pub from: u32,
    pub to: u32,
    pub is_behind: bool,
    pub with: String,
}
impl Edit {
    pub fn before(tok: u32, with: impl Into<String>) -> Edit {
        Edit { from: tok, to: tok, is_behind: false, with: with.into() }
    }
    pub fn behind(tok: u32, with: impl Into<String>) -> Edit {
        Edit { from: tok + 1, to: tok + 1, is_behind: true, with: with.into() }
    }
}
/// Where something is asked for, and told if it does not hold: at a token of the program, or nowhere if the compiler
/// itself asks, for code that it makes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Written(Option<std::num::NonZeroU32>);
impl Written {
    pub const NOWHERE: Written = Written(None);
    pub fn at(tok: u32) -> Written {
        Written(std::num::NonZeroU32::new(tok))
    }
    /// At the token before the one at `behind`.
    pub fn before(behind: u32) -> Written {
        behind.checked_sub(1).map_or(Written::NOWHERE, Written::at)
    }
    pub fn token(self) -> Option<u32> {
        self.0.map(|tok| tok.get())
    }
    /// The same for `CompileError::tok`.
    pub fn raised_at(self) -> u32 {
        self.token().unwrap_or_default()
    }
}
impl CompileError {
    pub fn on(site: Written, msg: impl Into<String>) -> CompileError {
        CompileError::new(site.raised_at(), msg)
    }
    #[track_caller]
    pub fn new(tok: u32, msg: impl Into<String>) -> CompileError {
        let msg = msg.into();
        CompileError {
            tok,
            msg,
            at: None,
            why: Why::Ordinary,
            placed: false,
            spot: 0,
            more: None,
        }
    }
    pub fn at(at: FilePlace, msg: impl Into<String>) -> CompileError {
        CompileError { at: Some(at), ..CompileError::new(0, msg) }
    }
    #[cold]
    /// `what` is right, as far as we know, but derust can't compile it yet.
    pub fn not_yet(tok: u32, what: &str) -> CompileError {
        CompileError::new(tok, format!("derust can't compile this yet: {what}")).because(Why::NotYet)
    }
    /// The compiler itself has failed.
    #[cold]
    pub fn internal(tok: u32, what: impl std::fmt::Display) -> CompileError {
        CompileError::new(tok, format!("{INTERNAL}: {what}")).because(Why::Internal)
    }
    #[cold]
    pub fn malformed(tok: u32, name: &str) -> CompileError {
        let mut error = CompileError::new(tok, format!("malformed `{name}` attribute input"));
        error.more.get_or_insert_default().malformed = Some(name.into());
        error
    }
    pub fn because(self, why: Why) -> CompileError {
        CompileError { why, ..self }
    }
    /// Of who needs something that has an error itself.
    #[cold]
    pub fn echo() -> CompileError {
        CompileError::new(0, "it follows from another error").because(Why::Echo)
    }
    pub fn with_code(mut self, code: u16) -> CompileError {
        self.more.get_or_insert_default().code = code;
        self
    }
    #[cold]
    pub fn label(mut self, label: impl Into<String>) -> CompileError {
        self.more.get_or_insert_default().label = label.into();
        self
    }
    /// How much is marked, where the table in core/src/marks.txt does not know it.
    #[cold]
    pub fn marking(mut self, extent: crate::marks::Extent) -> CompileError {
        self.more.get_or_insert_default().extent = Some(extent);
        self
    }
    #[cold]
    /// It is the type `ty` that does not implement the trait.
    pub fn about(mut self, ty: Ty) -> CompileError {
        if let Some(unmet) = self.more.as_mut().and_then(|more| more.unmet.as_mut()) {
            unmet.me = Some(ty);
        }
        self
    }
    pub fn unmet(mut self, unmet: Unmet) -> CompileError {
        self.more.get_or_insert_default().unmet = Some(unmet);
        self
    }
    /// Nothing is said beside the place, not even what marks.txt has for it.
    #[cold]
    pub fn unlabelled(mut self) -> CompileError {
        let more = self.more.get_or_insert_default();
        more.is_unlabelled = true;
        more.label.clear();
        self
    }
    /// Another place that is marked, with what is said there.
    #[cold]
    pub fn beside(mut self, tok: u32, extent: crate::marks::Extent, label: impl Into<String>) -> CompileError {
        let label = label.into();
        self.more.get_or_insert_default().beside.push(Labelled { tok, extent, label });
        self
    }
    /// `= note: text`
    #[cold]
    pub fn note(self, text: impl Into<String>) -> CompileError {
        self.remark(Remark { level: "note", text: text.into(), ..Remark::default() })
    }
    /// `= help: text`
    #[cold]
    pub fn help(self, text: impl Into<String>) -> CompileError {
        self.remark(Remark { level: "help", text: text.into(), ..Remark::default() })
    }
    #[cold]
    pub fn remark(mut self, remark: Remark) -> CompileError {
        self.more.get_or_insert_default().remarks.push(remark);
        self
    }
    #[cold]
    pub fn raise(self) -> ! {
        std::panic::resume_unwind(Box::new(self))
    }
    /// All of these, told one after the other.
    pub fn all(errors: impl IntoIterator<Item = CompileError>) -> Option<CompileError> {
        let mut errors = errors.into_iter();
        let mut first = errors.next()?;
        first.more.get_or_insert_default().next.extend(errors);
        Some(first)
    }
    /// rustc's number for it, as far as whoever raised it has said that. What the compiler does hangs on nothing else.
    pub fn number(&self) -> u16 {
        self.more.as_ref().map_or(0, |more| more.code)
    }
    /// `E0308`
    pub fn code(&self) -> Option<String> {
        match &self.more {
            Some(more) if more.code != 0 => Some(format!("E{:04}", more.code)),
            _ => crate::codes::of(&self.msg).map(String::from),
        }
    }
    pub fn has_code(&self, code: &str) -> bool {
        self.code().as_deref() == Some(code)
    }
}
#[cold]
pub fn fail(tok: u32, msg: impl Into<String>) -> ! {
    CompileError::new(tok, msg).raise()
}
/// Something that derust can't do, or not for a program as large as this. `msg` says so, from `unsupported` on.
#[cold]
pub fn unsupported(tok: u32, msg: impl Into<String>) -> ! {
    CompileError::new(tok, msg).because(Why::Unsupported).raise()
}
/// What stands at `tok` can't go on with the text before it. `msg` says so, from `expected` or `unexpected` on.
#[cold]
pub fn syntax(tok: u32, msg: impl Into<String>) -> ! {
    CompileError::new(tok, msg).because(Why::Syntax).raise()
}
/// A value of a type without a size is where one with a size has to be. `name`: of the type.
#[cold]
pub fn has_no_size(tok: u32, name: &str) -> ! {
    CompileError::new(tok, format!("the size for values of type `{name}` cannot be known at compilation time"))
        .with_code(277)
        .raise()
}
/// To know something of the program one has to know it already. `when`: what the compiler was about to do.
#[cold]
pub fn cycle(tok: u32, when: impl std::fmt::Display) -> ! {
    CompileError::new(tok, format!("cycle detected when {when}")).with_code(391).raise()
}
/// The compiler itself has failed.
#[cold]
pub fn internal(what: impl std::fmt::Display) -> ! {
    CompileError::internal(0, what).raise()
}
/// The attribute `name` at `tok` has not the form that it has to have.
#[cold]
pub fn malformed_attribute(tok: u32, name: &str) -> ! {
    CompileError::malformed(tok, name).raise()
}
/// `label`: which types.
#[cold]
pub fn mismatched(tok: u32, label: impl Into<String>) -> ! {
    CompileError::new(tok, "mismatched types").with_code(308).label(label).raise()
}

/// `f()`; what it says of token `from`, or the one before it, is said of `to()`. A wrong type has its place already.
pub fn moved<R>(from: u32, to: impl FnOnce() -> u32, f: impl FnOnce() -> R) -> R {
    guard(f).unwrap_or_else(|mut e| {
        if (e.tok == from || e.tok + 1 == from) && e.number() != 308 {
            e.tok = to();
        }
        std::panic::resume_unwind(Box::new(e))
    })
}
/// Runs `f`, which looks at one declaration. An error in it is told with all others: what comes behind it can go on.
pub fn gather(g: &crate::glob::G, f: impl FnOnce()) {
    if let Err(error) = guard(f) {
        // What leads back to itself would be followed without end by whoever comes behind. And nothing is wrong yet
        // where only a constant is still to come.
        let has_no_end = || [391, 72, 275].contains(&error.number());
        if error.why == Why::Internal || crate::door::rows::has_put_off() || has_no_end() {
            error.raise();
        }
        g.note_wrong(error);
    }
}
impl crate::glob::G {
    /// Could a field of this type not be read?
    pub fn is_spoiled(&self, a: AdtId) -> bool {
        self.broken.peek() && self.spoiled.lock().unwrap().contains(&a)
    }
    /// Was something wrong found in this text? What else could be said of it may only follow from that.
    pub fn is_wrong_within(&self, text: std::ops::Range<u32>) -> bool {
        self.broken.peek() && self.wrong.lock().unwrap().iter().any(|wrong| text.contains(&wrong.tok))
    }
    /// Something is wrong with a declaration. Whoever comes behind goes on as if that part of it were right.
    #[cold]
    pub fn note_wrong(&self, error: CompileError) {
        if error.why != Why::Echo {
            self.broken.put(true);
            self.note_in_body(error);
        }
    }
    /// The same within a body, which leaves the others as they are.
    #[cold]
    pub fn note_in_body(&self, mut error: CompileError) {
        if error.why == Why::Echo {
            return;
        }
        self.blame(&mut error);
        let mut all = self.wrong.lock().unwrap();
        if !all.iter().any(|known| (known.tok, known.spot, &known.msg) == (error.tok, error.spot, &error.msg)) {
            all.push(error)
        }
    }
}
/// How the text of an error begins that is the compiler's own.
pub const INTERNAL: &str = "internal compiler error";
/// Runs `f`; an error comes back as one. A crash comes back only beside errors that are known, and then it has been
/// noted before it is caught: see internal.rs.
pub fn guard<R>(f: impl FnOnce() -> R) -> Result<R, CompileError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|e| match e.downcast::<CompileError>() {
        Ok(c) => *c,
        Err(e) => {
            let m = e
                .downcast_ref::<String>()
                .cloned()
                .or(e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            CompileError::internal(0, m)
        }
    })
}
/// The same for who leaves the error to somebody else, who will meet it too. A crash goes on.
pub fn or_error<R>(f: impl FnOnce() -> R) -> Result<R, CompileError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|error| match error.downcast::<CompileError>() {
        Ok(error) => *error,
        Err(crash) => std::panic::resume_unwind(crash),
    })
}
/// The value of `f`. If the program is wrong there, `explain` gets the error on its way to whoever tells it. A crash
/// goes on as it is.
pub fn explained<R>(f: impl FnOnce() -> R, explain: impl FnOnce(CompileError) -> CompileError) -> R {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(value) => value,
        Err(error) => match error.downcast::<CompileError>() {
            Ok(error) => explain(*error).raise(),
            Err(crash) => std::panic::resume_unwind(crash),
        },
    }
}
/// What `f` finds out, for the words of an error that is told anyway. None if the program is wrong there, too. A crash
/// is none of that: it goes on.
#[track_caller]
pub fn unless_wrong<R>(f: impl FnOnce() -> R) -> Option<R> {
    let asked_at = std::panic::Location::caller();
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(found) => Some(found),
        Err(e) => match e.downcast::<CompileError>() {
            Ok(error) => {
                tell_dropped(&asked_at.to_string(), &error);
                None
            }
            Err(crash) => std::panic::resume_unwind(crash),
        },
    }
}
/// Something for the words of an error was left out: with `DERUST_DROPPED=1` it is said why, and `DERUST_DROPPED=PATH`
/// adds that to a file, to count over many programs. A message that says less than it should mostly lost it so.
#[cold]
pub fn tell_dropped(what: &str, why: &CompileError) {
    let Ok(to) = std::env::var("DERUST_DROPPED") else {
        return;
    };
    let line = format!("{what}: {} (token {})\n", why.msg.replace('\n', " "), why.tok);
    if !to.contains('/') {
        eprint!("dropped: {line}");
        return;
    }
    let file = std::fs::File::options().create(true).append(true).open(&to);
    if let Err(e) = file.and_then(|mut file| std::io::Write::write_all(&mut file, line.as_bytes())) {
        eprintln!("error: cannot write `{to}`: {e}");
    }
}

thread_local! {
    /// Does this thread generate code, so that it may know what opaque types are?
    static SHOWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
thread_local! {
    /// `G::auto` took something for granted that `G::leaked` must look at. What `auto` said yes to provided that this
    /// holds too: only `Fx` knows how the closures of the body it reads are called.
    pub static LEFT: std::cell::RefCell<Vec<(crate::keys::TraitId, Ty)>> = const { std::cell::RefCell::new(vec![]) };
    pub static GRANTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
pub fn shown() -> bool {
    SHOWN.get()
}
pub fn show(on: bool) -> bool {
    SHOWN.replace(on)
}
/// `f()`, which does not know what is behind opaque types.
pub fn hiding<R>(f: impl FnOnce() -> R) -> R {
    let _back = Back(show(false));
    f()
}
struct Back(bool);
impl Drop for Back {
    fn drop(&mut self) {
        show(self.0);
    }
}
/// `f()`, for which opaque types are what is behind them if `on`.
pub fn showing<R>(on: bool, f: impl FnOnce() -> R) -> R {
    let _back = Back(show(on || shown()));
    f()
}
