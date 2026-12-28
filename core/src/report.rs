//! Tells errors and warnings, and what is wrong with `main`.
use crate::change::{Change, Patch};
use crate::excerpt::{self, Expansion, Mark, Part, Section};
use crate::expansions::Made;
use crate::fail::{unless_wrong, Edit, InText, Labelled, Remark};
use crate::fx::operands::Turn;
use crate::helps::Wrong;
use crate::lex::Token;
use crate::marks::{self, Extent};
use crate::{attr, drive::Stop, fx::Fx, glob::*, labels, lex, mac, opts};
use std::sync::atomic::Ordering::*;
use std::sync::{Mutex, MutexGuard};

/// The errors of a crate that all threads have found so far. Each goes on after an error, with the next fn.
#[derive(Default)]
pub struct Errors {
    all: Mutex<Vec<CompileError>>,
    /// The fns in whose bodies an error is, with that: there may be more, see recover.rs.
    bodies: Mutex<Vec<(FnId, CompileError)>>,
}

impl Errors {
    pub fn none(&self) -> bool {
        self.list().is_empty()
    }
    pub fn list(&self) -> MutexGuard<'_, Vec<CompileError>> {
        self.all.lock().unwrap()
    }
    pub fn add(&self, g: &G, mut e: CompileError) {
        g.blame(&mut e);
        if !e.is_internal() {
            crate::internal::errors_are_known();
        }
        self.list().push(e);
    }
    /// The same for one that `fx` has found, whose state is not to be trusted then.
    pub fn add_and_reset(&self, fx: &mut Fx, e: CompileError) {
        self.add(fx.g, e);
        fx.anew();
    }
    /// Adds the error of `f`, if it has one.
    pub fn check(&self, g: &G, f: impl FnOnce()) {
        if let Err(e) = guard(f) {
            self.add(g, e);
        }
    }
    /// What `read` makes of the body of `f`, if there is no error in it.
    pub fn in_body<'g, R>(&self, fx: &mut Fx<'g>, f: FnId, read: impl FnOnce(&mut Fx<'g>) -> R) -> Option<R> {
        match guard(|| read(fx)) {
            Ok(r) => Some(r),
            Err(e) => {
                self.add_of_body(fx, f, e);
                None
            }
        }
    }
    /// Adds `e`, the first error in the body of `f`: the others in it are looked for later.
    pub fn add_of_body(&self, fx: &mut Fx, f: FnId, mut e: CompileError) {
        if e.tok == 0 {
            e.tok = fx.lost(f);
        }
        self.add_and_reset(fx, e);
        let last = self.list().last().cloned();
        self.bodies.lock().unwrap().extend(last.map(|e| (f, e)));
    }
    /// Tells them in the order of the source, each once, and forgets them.
    pub fn tell(&self, g: &G) -> Result<(), Stop> {
        let mut errs = std::mem::take(&mut *self.list());
        if g.win.no != 0 && !errs.is_empty() {
            errs.retain(|e| e.msg != crate::instances::ELSEWHERE);
            if errs.is_empty() {
                return Err(Stop::Elsewhere);
            }
        }
        // They may come from that, and the next go has more rows.
        if !errs.is_empty() && crate::shared::is_full(g.win.no, 0) {
            return Err(Stop::Room);
        }
        errs.retain(|e| !g.is_consequence(e));
        if g.lenient.on {
            errs.extract_if(.., |e| e.has_code("E0046")).for_each(|e| g.keep(e));
        }
        // An item within the rest of a block that is not Rust is lost with it.
        errs.retain(|e| !g.is_put_away(e.tok));
        let kept = if g.lenient.on { g.take_kept() } else { vec![] };
        let mut bodies = std::mem::take(&mut *self.bodies.lock().unwrap());
        bodies.retain(|(_, first)| !g.is_put_away(first.tok));
        // That of an `async fn` was read before the others, to find out what it gives.
        for e in errs.iter().filter(|e| e.has_code("E0599") && e.tok < crate::X0) {
            let f = crate::around::fn_id_around(g, e.tok);
            let Some(f) = f.filter(|f| g.fns[*f].asyn && bodies.iter().all(|known| known.0 != *f)) else {
                continue;
            };
            bodies.push((f, e.clone()));
        }
        for (f, first) in bodies {
            errs.retain(|e| (e.tok, &e.msg) != (first.tok, &first.msg));
            let more = crate::recover::all_errors(g, f, first);
            errs.extend(
                more.into_iter()
                    .filter(|e| !g.is_consequence(e) && !g.doubts_loans(f, e, &kept)),
            );
        }
        leave_out_open_results(g, &mut errs);
        one_of_each_declaration(g, &mut errs, &kept);
        if g.lenient.on {
            leave_out_doubted(g, &mut errs, &kept);
        }
        // What was found before all is known is told as it was found with that, in the place of the old one: of a
        // constant it belongs to the declarations.
        let mut known = vec![];
        for old in kept {
            // Of a field several traits may be asked.
            let asked = |e: &CompileError| Some(e.more.as_ref()?.unmet.as_ref()?.asked);
            let is_same = |e: &CompileError| e.tok == old.tok && e.code() == old.code() && asked(e) == asked(&old);
            let better = errs.iter().position(|e| old.code().is_some() && is_same(e));
            match better {
                None => known.push(old),
                Some(at) if old.tok < crate::X0 && crate::around::fn_around(g, old.tok).is_none() => {
                    known.push(errs.remove(at));
                }
                Some(_) => {}
            }
        }
        tell_all(g, &errs, &known)
    }
}

/// Where the values of branches differ, nothing is known of the `impl Trait` that the fn gives: what the first of them
/// lacks is not told.
#[cold]
fn leave_out_open_results(g: &G, errs: &mut Vec<CompileError>) {
    let of_branches = |e: &&CompileError| e.msg.ends_with(" have incompatible types") && e.tok < crate::X0;
    let wanted = |e: &CompileError| Some((crate::around::fn_id_around(g, e.tok)?, e.more.as_ref()?.wanted.clone()?));
    let open: Vec<_> = errs.iter().filter(of_branches).filter_map(wanted).collect();
    errs.retain(|e| {
        let Some(unmet) = e.more.as_ref().and_then(|more| more.unmet.as_ref()) else {
            return true;
        };
        let is_result = |f: FnId| {
            let sig = g.fns[f].sig;
            (sig..g.fns[f].body()).contains(&e.tok) && g.tok(e.tok) == lex::kw(lex::s::IMPL)
        };
        !open.iter().any(|(f, first)| *first == unmet.name && is_result(*f))
    });
}

/// Leaves out what is said of a type or trait with a wrong declaration or a wrong impl: it may follow from that.
#[cold]
fn leave_out_doubted(g: &G, errs: &mut Vec<CompileError>, declared: &[CompileError]) {
    let about_types = ["E0277", "E0282", "E0283", "E0308", "E0369", "E0599"];
    // That there are two impls of a trait changes nothing in what a type has.
    let of_types = declared.iter().filter(|e| !e.has_code("E0277") && !e.has_code("E0119"));
    let heads = |e: &CompileError| {
        g.heads_of(e.tok)
            .into_iter()
            .map(|head| (head, e.has_code("E0392")))
            .collect::<Vec<_>>()
    };
    let doubtful: Vec<(u32, bool)> = of_types.flat_map(heads).collect();
    // A trait that there can be no `dyn` of is so wherever it is named.
    let no_dyn: Vec<String> = declared
        .iter()
        .chain(errs.iter())
        .filter(|e| e.has_code("E0038"))
        .map(|e| e.msg.clone())
        .collect();
    let no_dyn: Vec<&str> = no_dyn.iter().flat_map(|msg| crate::recover::words(msg)).collect();
    errs.retain(|e| {
        let mut names = e.texts().flat_map(crate::recover::words);
        let mut doubted = || {
            names.any(|name| {
                no_dyn.contains(&name)
                    || doubtful.iter().any(|(sym, is_unused)| {
                        // A parameter that is not used changes nothing in what the type has.
                        g.name(*sym) == name && !(*is_unused && e.has_code("E0599"))
                    })
            })
        };
        !(about_types.iter().any(|code| e.has_code(code)) && doubted())
    });
}

/// What several steps find of one declaration is told once: that a method takes `self` by value, of its head and its
/// body, and what an impl lacks, which one of the steps knows better.
#[cold]
fn one_of_each_declaration(g: &G, errs: &mut Vec<CompileError>, kept: &[CompileError]) {
    let of_self = |e: &CompileError| e.msg.starts_with("the size for values of type `Self` cannot be known");
    let lacks = |e: &CompileError| e.has_code("E0046");
    if !errs.iter().any(|e| of_self(e) || lacks(e)) {
        return;
    }
    let mut known: Vec<(bool, u32)> = kept
        .iter()
        .filter(|e| of_self(e) || lacks(e))
        .map(|e| (lacks(e), g.declaration(e.tok).0))
        .collect();
    // Nor are other impls of the trait looked at if one of them cannot be.
    let incoherent: Vec<TraitId> = errs.iter().chain(kept).filter_map(|e| g.never_coherent(e)).collect();
    errs.retain(|e| !lacks(e) || !g.trait_of_impl(e.tok).is_some_and(|tr| incoherent.contains(&tr)));
    errs.sort_by_key(|e| std::cmp::Reverse(if lacks(e) { e.msg.len() } else { 0 }));
    errs.retain(|e| {
        if e.tok == 0 || !(of_self(e) || lacks(e)) {
            return true;
        }
        let what = (lacks(e), g.declaration(e.tok).0);
        let first = !known.contains(&what);
        known.push(what);
        first
    });
}

/// An error as it is told, in words.
#[derive(Clone)]
pub struct Told {
    pub order: (u32, usize),
    /// How much further on it is told, of an operation: at which of its operands, and before or behind that.
    turn: (usize, Turn),
    pub code: Option<String>,
    pub msg: String,
    /// ` --> a.rs:1:5`
    pub place: String,
    /// The error with its lines, and what is said below. Empty if the text is not known.
    pub parts: Vec<Part>,
    /// The token of the macro call that made the place, or 0.
    pub call: u32,
    /// Of a field that something made by a `derive` is asked of: where that `derive` is.
    derive: Option<usize>,
    /// It is in a fn that gives `impl Trait`: to know what that is rustc reads the body with the declarations.
    of_opaque: bool,
    /// What is told behind it.
    pub next: Vec<Told>,
    /// Is its place known? Else it is the start of the crate.
    pub placed: bool,
    /// Is it told of a token of the program, and not of one that a macro has made?
    of_program: bool,
    pub named: Named,
    /// Was it found while a body was read, and not in a declaration?
    pub of_body: bool,
}

/// What stands around a name at the place of an error.
#[derive(Clone, Copy, PartialEq)]
pub enum Named {
    /// `name(..)`
    Called,
    /// `name::other` and no more
    Owner,
    Else,
}

impl Named {
    fn at(g: &G, tok: u32) -> Named {
        if g.tok(tok).kind() != lex::k::IDENT || g.original(tok - 1) == lex::k::PATH {
            return Named::Else;
        }
        let is_name = |q: u32| g.tok(q).kind() == lex::k::IDENT;
        let is_owner = g.tok(tok + 1) == lex::k::PATH && is_name(tok + 2);
        match g.tok(tok + 1).kind() {
            lex::k::LP => Named::Called,
            _ if is_owner && !(g.tok(tok + 3) == lex::k::PATH && is_name(tok + 4)) => Named::Owner,
            _ => Named::Else,
        }
    }
}

impl Told {
    pub fn has(&self, code: &str) -> bool {
        self.code.as_deref() == Some(code)
    }
    /// Is it about the text that `format_args!` reads?
    fn is_of_format(&self) -> bool {
        let of_format = [
            "argument never used",
            "named argument never used",
            "multiple unused formatting",
            "redundant argument",
            "invalid reference to positional",
            "unknown format trait",
            "invalid format string",
            "format argument must be",
        ];
        let begins = |begins: &&str| self.msg.starts_with(*begins);
        self.code.is_none() && (of_format.iter().any(begins) || self.msg.contains(" in format string, but "))
    }
    /// Is it the call of a macro none of whose rules fits?
    fn is_of_rules(&self) -> bool {
        let begins = ["no rules expected ", "unexpected end of macro invocation"];
        self.code.is_none() && begins.iter().any(|begins| self.msg.starts_with(begins))
    }
    /// The file and the line that it is told of.
    pub fn line(&self) -> &str {
        self.place.rsplit_once(':').map_or("", |(line, _)| line)
    }
}

/// Behind these, a trait that does not exist or a type without an end, rustc looks at no type of a body.
const ENDS_TYPES: [&str; 3] = ["E0404", "E0405", "E0072"];
/// What it finds before any types: what names mean, and where they may be.
const NAMES: [&str; 40] = [
    "E0106", "E0128", "E0261", "E0262", "E0263", "E0267", "E0268", "E0364", "E0365", "E0401", "E0403", "E0407",
    "E0408", "E0411", "E0412", "E0415", "E0416", "E0422", "E0423", "E0424", "E0425", "E0426", "E0428", "E0429",
    "E0430", "E0431", "E0432", "E0433", "E0434", "E0435", "E0437", "E0438", "E0531", "E0532", "E0573", "E0574",
    "E0576", "E0603", "E0658", "E0767",
];
/// What it finds in declarations nevertheless.
const DECLARED: [&str; 15] = [
    "E0046", "E0050", "E0053", "E0107", "E0117", "E0119", "E0124", "E0185", "E0186", "E0191", "E0195", "E0204",
    "E0207", "E0220", "E0392",
];

/// Behind a name that is defined twice in a module it looks at names only.
const ENDS_ALL: [&str; 5] = ["E0252", "E0254", "E0255", "E0260", "E0428"];

/// Leaves out of `all` those for which `doubtful` holds, unless there are no others.
fn leave_out(all: &mut Vec<Told>, doubtful: impl Fn(&Told) -> bool) {
    if all.iter().any(|e| !doubtful(e)) {
        all.retain(|e| !doubtful(e));
    }
}

/// Leaves out what rustc never says, if there is an error beside it: what only this compiler cannot do, and what the
/// linker would find after all else.
#[cold]
fn leave_out_ours(all: &mut Vec<Told>) {
    let ours = [
        "unsupported",
        "cannot find the library",
        "cannot find type `builtin`",
        "internal compiler error",
        "invalid constant expression",
    ];
    let is_ours = |e: &Told| ours.iter().any(|begins| e.msg.starts_with(begins));
    let remember = |l: &[Told]| {
        let internal = l.iter().filter(|e| e.msg.starts_with(crate::fail::INTERNAL));
        internal.for_each(|e| crate::internal::remember(e.msg.clone()));
    };
    if all.iter().all(is_ours) {
        all.sort_by_key(|e| e.order);
        if let [first, others @ ..] = &all[..] {
            remember(others);
            crate::internal::is_the_error(&first.msg);
        }
        all.truncate(1);
    } else {
        remember(all);
    }
    leave_out(all, is_ours);
}

/// Of what a lenient go finds behind other errors these nearly always follow from one of them.
const FOLLOWS: [&str; 3] = ["E0275", "E0391", "E0582"];
/// These too, unless the first error is of the same kind.
const FOLLOWS_OTHERS: [&str; 15] = [
    "E0015", "E0038", "E0050", "E0076", "E0080", "E0119", "E0199", "E0206", "E0282", "E0283", "E0382", "E0506",
    "E0583", "E0658", "E0700",
];
/// And these, without a code or with one that says more.
const FOLLOWING: [&str; 13] = [
    "`#[link_ordinal]` is only supported",
    "multiple impls satisfy",
    "attribute without generic parameters",
    "constant of non-structural type",
    "the constant `",
    "cycle detected",
    "file not found for module",
    "`proc-macro` crate types currently cannot",
    "constructing invalid value",
    "item takes ",
    "missing generics for associated type",
    "multiple declared defaults",
    "the size for values of type `ManuallyDrop<",
];
/// Is it about a closure or fn that takes or gives other types than a bound asks for?
fn is_signature(e: &Told) -> bool {
    e.msg.starts_with("expected `") && e.msg.contains("` signature, found")
}

/// Of several ways to say that a bound is not met at one place, leaves one: that without open types.
#[cold]
fn leave_one_bound(all: &mut Vec<Told>) {
    // A bound without the types in it, as far as the message is about one.
    let bare = |e: &Told| {
        let mut depth = 0;
        let mut text = e.msg.clone();
        text.retain(|c| {
            depth += (c == '<') as i32;
            let outside = depth == 0;
            depth -= (c == '>') as i32;
            outside
        });
        text
    };
    let general = |e: &Told| e.msg.ends_with("is not general enough");
    let open = |e: &Told| e.msg.contains('_');
    let bound = |e: &Told| e.has("E0277") || e.has("E0618");
    let told = all.clone();
    let mut at = 0;
    all.retain(|e| {
        at += 1;
        let covered = |(i, x): (usize, &Told)| {
            let same = bound(x) && (is_signature(e) && is_signature(x) || bare(e) == bare(x));
            let better = (open(x), i) < (open(e), at - 1);
            x.order == e.order && x.msg != e.msg && (bound(e) && same && better || general(e) && bound(x))
        };
        !told.iter().enumerate().any(covered)
    });
}

/// Does `e` follow from another error, as `first`, which ended the first go, is not of that kind?
#[cold]
fn follows(e: &Told, first: &Told) -> bool {
    if e.order == first.order || e.msg == first.msg {
        return false;
    }
    let is = |codes: &[&str]| codes.iter().any(|code| e.has(code));
    let signature = is_signature(e) || e.msg.ends_with("` is not a future") || e.msg.ends_with("cannot be unpinned");
    // A parameter by its number: it was read without the item that it is of.
    let nameless = e.msg.contains("`T0") || e.msg.contains("<T0");
    nameless
        || is(&FOLLOWS)
        || is(&FOLLOWS_OTHERS) && e.code != first.code
        || FOLLOWING.iter().any(|begins| e.msg.starts_with(begins))
        || signature
}

/// Leaves out what a lenient go should not have found beside other errors, and what has no place.
#[cold]
fn leave_out_doubtful(g: &G, all: &mut Vec<Told>, first: Option<&Told>) {
    let nowhere = |e: &Told| !e.placed;
    let placed: Vec<String> = all.iter().filter(|e| e.placed).map(|e| e.msg.clone()).collect();
    all.retain(|e| e.placed || !placed.contains(&e.msg));
    // The text of the program is Rust but for what ends a block, and for what ended the first go. A declaration that is
    // read without another one may seem not to be.
    let is_false =
        |e: &Told| e.of_program && e.code.is_none() && !g.ends_block(e) && crate::mac::syntax::is_of_syntax(&e.msg);
    leave_out(all, |e| nowhere(e) || is_false(e) && !first.is_some_and(|first| first.place == e.place));
    // What has a code knows better what is wrong at a place.
    let known: Vec<_> = all.iter().filter(|e| e.code.is_some()).map(|e| e.order).collect();
    leave_out(all, |e| e.code.is_none() && known.contains(&e.order));
    // A wrong import may have been that of the attribute.
    if all.iter().any(|e| e.has("E0432")) {
        leave_out(all, |e| e.code.is_none() && e.msg.starts_with("cannot find "));
    }
    // An attribute that stands for a macro ends it as well.
    let of_crate = |e: &Told| e.code.is_none() && e.msg.ends_with(" attribute cannot be used at crate level");
    if all.iter().any(of_crate) {
        all.retain(|e| of_crate(e) || e.code.is_none() && e.msg.starts_with("cannot find "));
    }
    // Without a crate that it needs rustc ends after the macros.
    if all.iter().any(|e| e.has("E0463")) {
        all.retain(|e| e.has("E0463") || e.code.is_none() && e.msg.starts_with("cannot find"));
    }
}

/// Which pass of rustc tells `e`: it goes over the crate once for the imports, once for the macros, once for the other
/// names and then for the types. `no_bodies`: is what is in the fns not looked at for types?
#[cold]
fn pass(e: &Told, no_bodies: bool) -> u8 {
    const IMPORTS: u8 = 0;
    const MACROS: u8 = 1;
    const NAMES_AT_ONCE: u8 = 2;
    const NAMES_WITH_HELP: u8 = 3;
    const MAIN: u8 = 4;
    // What may be written there, and what needs a feature.
    const WRITTEN: u8 = 5;
    const LOWERED: u8 = 6;
    const TYPES: u8 = 7;
    // What a later pass may know better waits for it.
    const FIRST_OF_PATH: u8 = 8;
    const CALLED: u8 = 9;
    const OVERLAPS: u8 = 10;
    const BODIES: u8 = 11;
    let types = if e.of_body && !e.of_opaque || e.derive.is_some() {
        BODIES
    } else {
        TYPES
    };
    let Some(code) = e.code.as_deref() else {
        let of_macro = ["cannot find macro `", "cannot find derive macro `", "cannot find attribute `"];
        return if e.is_of_format() || of_macro.iter().any(|begins| e.msg.starts_with(begins)) {
            MACROS
        } else {
            types
        };
    };
    let later = |pass| if no_bodies { pass } else { types };
    let is_of_import = |text: &str| text.starts_with("consider importing ") || text.contains(" inaccessible");
    let has_import = e.parts.iter().any(|part| is_of_import(&part.text));
    match code {
        "E0364" | "E0365" | "E0429" | "E0430" | "E0431" | "E0432" | "E0463" => IMPORTS,
        "E0128" | "E0261" | "E0262" | "E0263" | "E0401" | "E0403" | "E0407" | "E0408" | "E0415" | "E0416" | "E0426"
        | "E0434" | "E0435" | "E0437" | "E0438" => NAMES_AT_ONCE,
        "E0601" => MAIN,
        "E0774" => MACROS,
        "E0130" | "E0561" | "E0642" => WRITTEN,
        "E0214" => LOWERED,
        "E0658" if !e.msg.starts_with("use of unstable library feature") => WRITTEN,
        "E0433" if has_import => NAMES_WITH_HELP,
        "E0433" if e.named == Named::Owner => later(FIRST_OF_PATH),
        "E0433" => NAMES_AT_ONCE,
        "E0425" if e.named == Named::Called && !has_import => later(CALLED),
        "E0404" | "E0405" | "E0411" | "E0412" | "E0422" | "E0423" | "E0424" | "E0425" | "E0531" | "E0532" | "E0573"
        | "E0574" | "E0575" | "E0576" => NAMES_WITH_HELP,
        // How the item of an impl differs from that of the trait is looked at with the declarations.
        "E0046" | "E0049" | "E0050" | "E0053" | "E0185" | "E0186" | "E0195" | "E0276" => TYPES,
        "E0592" => OVERLAPS,
        _ => types,
    }
}

/// Tells `errs`, and those in declarations, in the order of the source, each once.
fn tell_all(g: &G, errs: &[CompileError], declared: &[CompileError]) -> Result<(), Stop> {
    let of_bodies = errs.iter().map(|e| Told { of_body: true, ..told_as(g, e) });
    let mut all: Vec<Told> = of_bodies.chain(declared.iter().map(|e| told_as(g, e))).collect();
    // What ended the first go is told in any case; the place that this go found for it is the better one.
    let first = crate::lenient::take_first();
    if let Some(first) = &first {
        // It has the better words for an error of syntax.
        if g.ends_block(first) {
            all.retain(|e| e.code.is_some() || e.line() != first.line());
        }
        let is_first = |e: &Told| e.order == first.order || e.msg == first.msg;
        let known = !g.ends_block(first) && all.iter().any(is_first);
        if all.is_empty() || !known && !g.was_left_out(&first.msg) {
            all.push(first.clone());
        }
        if !g.ends_block(first) {
            leave_out(&mut all, |e| follows(e, first));
        }
        // Nothing is known of the impls then.
        let circle = |e: &Told| e.msg.starts_with("cycle detected when computing whether impls specialize");
        if circle(first) {
            leave_out(&mut all, |e| !circle(e));
        }
    }
    if all.is_empty() {
        return Ok(());
    }
    leave_out_ours(&mut all);
    leave_one_bound(&mut all);
    if g.lenient.on {
        leave_out_doubtful(g, &mut all, first.as_ref());
    }
    // Behind the macros rustc goes no further then, not even to what is imported.
    if all.iter().any(Told::is_of_rules) {
        let is_before = |e: &Told| e.is_of_rules() || e.is_of_format() || g.ends_block(e) || e.has("E0428");
        all.retain(is_before);
    }
    if all.iter().any(|e| ENDS_TYPES.iter().any(|code| e.has(code))) {
        let bounds: Vec<Told> = declared.iter().filter(|e| e.has_code("E0277")).map(|e| told_as(g, e)).collect();
        all.retain(|e| {
            e.code.is_none() || {
                NAMES
                    .iter()
                    .chain(&ENDS_TYPES)
                    .chain(&DECLARED)
                    .chain(&["E0601"])
                    .any(|code| e.has(code))
            }
        });
        all.extend(bounds);
    }
    let codeless = |e: &Told| e.code.is_none() && !e.msg.starts_with("`Self` is not valid in the self type");
    let of_names = |e: &Told| codeless(e) || NAMES.iter().chain(&ENDS_ALL).any(|code| e.has(code));
    if all.iter().any(|e| ENDS_ALL.iter().any(|code| e.has(code))) {
        all.retain(of_names);
    }
    // Behind these it does not look for `main`.
    let ends_early = |e: &Told| e.has("E0658") || codeless(e) && !e.msg.starts_with("cannot find ");
    if all.iter().any(ends_early) {
        all.retain(|e| !e.has("E0601"));
    }
    // Of what is found in a declaration and in a body, too, the first stays.
    let declared: Vec<_> = all
        .iter()
        .filter(|e| !e.of_body)
        .map(|e| (e.order, e.call, e.msg.clone(), e.place.clone()))
        .collect();
    let is_told = |e: &Told| {
        declared
            .iter()
            .any(|x| (x.0, x.1) == (e.order, e.call) && x.2 == e.msg && x.3 == e.place)
    };
    all.retain(|e| !e.of_body || !is_told(e));
    let no_bodies = all.iter().any(|e| ENDS_TYPES.iter().chain(&ENDS_ALL).any(|code| e.has(code)));
    // What a `derive` makes stands behind the type, one impl behind the other.
    let when = |e: &Told| (e.order.0, e.derive.unwrap_or(e.order.1 + e.turn.0), e.order.1 + e.turn.0, e.turn.1);
    all.sort_by(|a, b| {
        let by_text =
            |a: &Told, b: &Told| (when(a), &a.msg, &a.place, a.call).cmp(&(when(b), &b.msg, &b.place, b.call));
        // The text is read before anything else.
        let pass = |e: &Told| (!g.ends_block(e), pass(e, no_bodies));
        pass(a).cmp(&pass(b)).then_with(|| by_text(a, b))
    });
    all.dedup_by(|a, b| (a.order, a.call) == (b.order, b.call) && a.msg == b.msg && a.place == b.place);
    // Of many errors the first decides whether one of syntax is told instead.
    let first = errs.iter().find(|e| told_as(g, e).order == all[0].order);
    let syntax = |first| mac::syntax::first(g).filter(|s| goes_first(g, first, s));
    if let Some(syntax) = first.filter(|_| !g.lenient.on).and_then(syntax) {
        all = vec![told_as(g, &syntax)];
    } else if let Some(syntax) = first.and_then(|first| in_other_words(g, first)) {
        all[0] = told_as(g, &syntax);
    }
    for e in &all {
        e.tell("error");
    }
    Err(Stop::Failed)
}

/// Tells the error of `r`, if it is one: then the compilation ends here.
pub fn told<T>(g: &G, r: Result<T, CompileError>) -> Result<T, Stop> {
    r.map_err(|e| {
        report(g, &e);
        Stop::Failed
    })
}

/// There is no `main`: is one declared in an `extern` block?
#[cold]
pub fn no_main(g: &G) -> &'static str {
    if !g.feat(Feature::NoStd) || g.feat(Feature::ExternStd) {
        return "undefined symbol: `main`";
    }
    if !g
        .exports
        .lock()
        .unwrap()
        .iter()
        .any(|e| e.1 == crate::linknames::HANDLER && e.0 >= g.base.fns.into())
    {
        return "`#[panic_handler]` function required, but not found";
    }
    if g.unwind {
        "unwinding panics are not supported without std"
    } else {
        "undefined symbol: `main`"
    }
}

#[cold]
pub fn foreign_main(g: &G) {
    for f in g.own_fns() {
        let f = &g.fns[f];
        if f.name == lex::s::MAIN && !f.has_body() && f.home.is_own() && f.self_ty == Ty::NONE && g.own(f.sig) {
            fail(attr::head_of(g, f.sig - 1), "the `main` function cannot be declared in an `extern` block");
        }
    }
}

/// The place behind all that the root file consists of; None if it is empty.
fn behind_root(g: &G) -> Option<crate::fail::FilePlace> {
    let first = g.cut(g.crates.last()?.tok)?;
    let file = first.file;
    let last = last_of_root(g).filter(|last| g.tok(*last).kind() != lex::k::EOF);
    // There may be a comment and nothing else.
    let of_text = || g.src[file.s..file.e].iter().rposition(|c| *c != b'\n');
    let end = match last {
        Some(last) => marks::stretch(g, last, Extent::Behind, "").1,
        None => file.s + of_text()? + 1,
    };
    Some((file, end))
}

/// The error for a crate without `main`: that others have that name, or something else has, may be the reason.
#[cold]
pub fn without_main(g: &G) -> CompileError {
    let (name, file) = g.crates.last().map_or(("", &g.path[..]), |of| {
        let file = g.cut(of.tok).map_or(&g.path[..], |cut| cut.file.path);
        (&of.name[..], file)
    });
    let msg = format!("`main` function not found in crate `{name}`");
    let place = behind_root(g);
    let mut error = CompileError::new(0, msg).with_code(601);
    error.at = place;
    let mut elsewhere: Vec<u32> = g
        .own_fns()
        .map(|f| &g.fns[f])
        .filter(|f| {
            f.name == lex::s::MAIN && f.home.is_own() && f.self_ty == Ty::NONE && f.sig < crate::X0 && g.own(f.sig)
        })
        .map(|f| attr::head_of(g, f.sig - 1))
        .collect();
    elsewhere.sort_unstable();
    let label = if elsewhere.is_empty() {
        format!("consider adding a `main` function to `{file}`")
    } else {
        format!("the main function must be defined at the crate level (in `{file}`)")
    };
    error = if place.is_some() {
        error.label(label)
    } else {
        error.note(label)
    };
    let imported = (0..g.imports.len())
        .map(|i| &g.imports[i])
        .find(|import| import.module == g.root.peek() && import.name == lex::s::MAIN);
    if let Some(import) = imported {
        let mut start = import.tok;
        while g.tok(start - 1) == lex::k::PATH && g.tok(start - 2).kind() != lex::k::GT {
            start -= 2;
        }
        error = error.beside(start, marks::Extent::Import, "non-function item at `crate::main` is found");
    }
    for tok in &elsewhere {
        error = error.remark(Remark {
            level: "note",
            text: "here is a function named `main`".into(),
            places: vec![Labelled { tok: *tok, extent: marks::Extent::Head, label: String::new() }],
            ..Remark::default()
        });
    }
    if elsewhere.is_empty() {
        return error;
    }
    error
        .note("you have one or more functions named `main` not defined at the crate level")
        .help("consider moving the `main` function definitions")
}

/// What is imported as `main`, else the last token of the root file.
#[cold]
pub fn end_of_root(g: &G) -> u32 {
    let named = (0..g.imports.len())
        .map(|i| &g.imports[i])
        .find(|i| i.module == g.root.peek() && i.name == lex::s::MAIN);
    if let Some(i) = named {
        return i.tok;
    }
    last_of_root(g).unwrap_or(0)
}

/// The last token of the root file, which may be its end.
fn last_of_root(g: &G) -> Option<u32> {
    let first = g.cut(g.crates.last()?.tok)?;
    let cuts = g.files.cuts.iter();
    let last = cuts.filter(|c| c.n != 0 && std::ptr::eq(c.file, first.file)).last()?;
    Some(last.base + last.n - 1)
}

pub fn report(g: &G, e: &CompileError) {
    // Of many errors the first decides, and only once.
    static FIRST: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let mut is_told = false;
    let syntax = *FIRST.get_or_init(|| {
        let instead = mac::syntax::first(g).filter(|s| goes_first(g, e, s));
        let ends_all = instead.is_some();
        if let Some(s) = instead.or_else(|| in_other_words(g, e)) {
            tell(g, "error", &s);
            is_told = true;
        }
        ends_all
    });
    if !syntax && !is_told {
        tell(g, "error", e);
    }
}

/// The error of syntax that is told instead of `e`, if there is one.
pub fn syntax_instead(g: &G, e: &CompileError) -> Option<CompileError> {
    // What has a code is not one of syntax alone, and does not end anything.
    mac::syntax::first(g).filter(|s| s.code().is_none() && s.msg != e.msg && goes_first(g, e, s))
}

/// The file and the line where `e` is told.
pub fn line_of(g: &G, e: &CompileError) -> (u32, usize) {
    let mut e = e.clone();
    g.blame(&mut e);
    match e.at {
        Some((f, o)) => (f.rank.load(Relaxed), g.line(f, o).0),
        None => (g.order(e.tok).0, g.place(e.tok).0),
    }
}

/// Is `s`, an error of syntax, told instead of `e`? Not if that is about syntax too and on the same line: it knows more
/// then. Nor if the text cannot be cut into tokens, as with a comment that has no end: rustc does that first.
fn goes_first(g: &G, e: &CompileError, s: &CompileError) -> bool {
    if e.tok == 0 {
        return e.at.is_none();
    }
    // Who misses a `;` has read on up to the next one.
    let reads_on =
        e.msg == crate::blame::NO_SEMI || e.msg == "free function without a body" && s.msg.starts_with("expected ");
    line_of(g, e) != line_of(g, s) || e.code().is_some() || reads_on
}

/// The same as `e`, which misses something, by the other parser: only that knows all that may be there. What comes
/// behind it is told all the same.
pub fn in_other_words(g: &G, e: &CompileError) -> Option<CompileError> {
    if e.tok == 0 || e.code().is_some() {
        return None;
    }
    let misses = |e: &CompileError| mac::syntax::is_of_syntax(&e.msg);
    // What is known as a mistake of its own keeps its words.
    let mut blamed = e.clone();
    g.blame(&mut blamed);
    if blamed.code().is_some() || misses(e) && !misses(&blamed) {
        return None;
    }
    mac::syntax::first(g).filter(|s| (misses(e) || misses(s)) && line_of(g, e) == line_of(g, s))
}

pub fn tell(g: &G, level: &str, e: &CompileError) {
    let told = told_as(g, e);
    told.tell(level);
}

/// `e` with its place, in the words in which it is told.
pub fn told_as(g: &G, e: &CompileError) -> Told {
    let mut e = e.clone();
    g.blame(&mut e);
    // Without a place: that of the crate.
    let tok = g.srcpos(if e.tok == 0 {
        g.crates.last().map_or(0, |c| c.tok)
    } else {
        e.tok
    });
    let (path, (line, column)) = match e.at {
        Some((f, o)) => (f.path, g.line(f, o)),
        None => (g.cut(tok).map_or(&g.path[..], |c| c.file.path), g.place(tok)),
    };
    let msg = if tok != 0 && e.at.is_none() && g.tok(tok) == lex::odd::SUFFIX {
        lex::SUFFIX
    } else {
        &e.msg
    };
    let order = match e.at {
        Some((f, o)) => (f.rank.load(Relaxed), o - f.s),
        None => (g.order(tok).0, g.cut(tok).map_or(0, |c| g.offset(tok) - c.file.s)),
    };
    let turn = unless_wrong(|| crate::fx::operands::turn(g, &e)).flatten();
    let turn =
        turn.map_or((0, Turn::Here), |(operand, turn)| (g.offset(operand).saturating_sub(g.offset(e.tok)), turn));
    Told {
        order,
        turn,
        of_body: false,
        placed: e.tok != 0 || e.at.is_some(),
        of_program: e.tok < crate::X0,
        of_opaque: gives_opaque(g, e.tok),
        derive: g
            .derive_asking(&e)
            .map(|(_, tok)| g.offset(tok).saturating_sub(g.cut(tok).map_or(0, |c| c.file.s))),
        named: if e.code().is_some() {
            Named::at(g, e.tok)
        } else {
            Named::Else
        },
        code: e.code().or_else(|| code_of_lint(&e.msg)),
        msg: msg.to_string(),
        place: format!("\n --> {}:{}:{}", path, line, column),
        parts: parts(g, &e, tok, msg),
        call: if e.at.is_some() && e.spot != tok {
            crate::invocation::call_around(g, tok)
        } else {
            0
        },
        next: e.more.iter().flat_map(|more| &more.next).map(|next| told_as(g, next)).collect(),
    }
}

/// Is token `tok` in the body of a fn whose result is `impl Trait`?
fn gives_opaque(g: &G, tok: u32) -> bool {
    let around = (tok < crate::X0).then(|| crate::around::fn_around(g, tok)).flatten();
    around.is_some_and(|f| !f.asyn && f.opaques.is_some())
}

/// The only lint of rustc that has a code too.
fn code_of_lint(msg: &str) -> Option<String> {
    let is_it = opts::without_lint(msg).1 == Some("bindings_with_variant_name");
    is_it.then(|| "E0170".into())
}

/// What is told of `e` below its first line. It begins at token `tok` if `e.at` does not say otherwise.
#[cold]
fn parts(g: &G, e: &CompileError, tok: u32, msg: &str) -> Vec<Part> {
    let msg = opts::without_lint(msg).0;
    let (extent, usual) = marks::of(msg).unwrap_or((Extent::Token, String::new()));
    let unmet = e.more.as_ref().and_then(|more| more.unmet.as_ref());
    let explained = |unmet| {
        let derives = crate::helps::derived(g, unmet).is_some();
        crate::unimplemented::explained(g, unmet, tok, derives)
    };
    let explained = unmet.and_then(|unmet| unless_wrong(|| explained(unmet)));
    let start = if e.spot == 0 { tok } else { e.spot };
    let mut derived = explained.unwrap_or_else(|| {
        // Of a name in a macro what its text has around it counts.
        if e.has_code("E0599") {
            // All is said already.
            return labels::Derived::default();
        }
        labels::derived(g, msg, if msg.starts_with("cannot find ") { start } else { tok })
    });
    let given = e.more.as_ref().map(|more| more.label.clone()).filter(|label| !label.is_empty());
    let usual = if e.more.as_ref().is_some_and(|more| more.is_unlabelled) {
        String::new()
    } else {
        usual
    };
    let label = derived.label.take().or(given).unwrap_or(usual);
    let label = if e.has_code("E0599") {
        label
    } else {
        crate::closures::shortened(&label)
    };
    let in_text = e.more.as_ref().map_or(&[][..], |more| &more.in_text);
    // What ends in the text that a macro made says nothing of the call, which is shown instead.
    let is_of_macro = |extent: &Extent| matches!(extent, Extent::UpTo(end) if *end >= crate::X0 && start < crate::X0);
    let given_extent = e.more.as_ref().and_then(|more| more.extent);
    let mut extent = given_extent.filter(|extent| !is_of_macro(extent)).unwrap_or(extent);
    extent = crate::sizeless::extent(g, msg, start).unwrap_or(extent);
    let (beside, remarks) = e.more.as_ref().map_or((&[][..], &[][..]), |more| (&more.beside, &more.remarks));
    let (mut beside, mut remarks) = (beside.to_vec(), remarks.to_vec());
    // The same text is said of an operator and of an argument, which is marked as a whole.
    if unmet.is_some() && matches!(extent, Extent::Token) && !crate::spans::ends_operand(g.tok(start - 1)) {
        extent = Extent::Thing;
    }
    if let (Some(unmet), Extent::Thing) = (unmet, extent) {
        extent = crate::spans::extent_of_callee(g, start, unmet.asked).unwrap_or(extent);
        extent = unless_wrong(|| crate::sizeless::extent_of_field(g, start))
            .flatten()
            .unwrap_or(extent);
    }
    if let Some(wanted) = e.more.as_ref().and_then(|more| more.wanted.as_ref()) {
        let reasons = crate::around::reasons(g, start, wanted, &label);
        // `$a: T` of a macro is no place: rustc shows what was given for it.
        let is_parameter = |x: &Labelled| x.tok < crate::X0 && g.src[g.offset(x.tok)] == b'$';
        let known: Vec<u32> = beside.iter().map(|x| x.tok).collect();
        let is_new = |x: &Labelled| !is_parameter(x) && !known.contains(&x.tok);
        beside.extend(reasons.beside.into_iter().filter(is_new));
        remarks.extend(reasons.remarks);
        extent = reasons.extent.unwrap_or(extent);
    }
    // Where the macro was called and where it is defined, if the place is in a definition.
    let mut calls = vec![];
    if e.at.is_some() && e.spot != 0 && e.spot != e.tok && tok != 0 {
        let around = unless_wrong(|| crate::invocation::beside(g, e.spot, crate::invocation::call_around(g, tok)));
        calls = around.unwrap_or_default();
    }
    let of_size = msg.starts_with("the size for values of type `").then(|| g.lang_tr(La::TSIZED));
    // Where a reference is what was meant nothing else is proposed.
    let implementers = unmet
        .filter(|unmet| unmet.borrowed.is_none())
        // This may be told while code is made, but what found the error knew no hidden types.
        .and_then(|unmet| unless_wrong(|| crate::fail::hiding(|| crate::implementers::remark(g, unmet))).flatten());
    let cast = e.more.as_ref().and_then(|more| more.cast.as_ref()).map(|(from, to)| Remark {
        level: "note",
        text: format!("required for the cast from `{from}` to `{to}`"),
        ..Remark::default()
    });
    if let Some(tr) = unmet.map(|unmet| unmet.asked).or(of_size) {
        let of_question = unmet
            .map(|unmet| crate::fx::question_mark::reasons(g, start, unmet))
            .unwrap_or_default();
        beside.extend(of_question.0);
        remarks.splice(0..0, of_question.1);
        let argument = unmet.and_then(|unmet| unmet.argument).unwrap_or(start);
        let reasons = crate::requires::reasons(g, argument, tr, unmet.map_or("", |unmet| &unmet.name));
        beside.extend(reasons.beside);
        let at = remarks.iter().position(|remark| remark.once).unwrap_or(remarks.len());
        let origin = implementers.as_ref().and_then(|remark| crate::implementers::origin(g, remark));
        // What an explanation of its own has said already is not said again.
        let chain = unmet.map_or(vec![], |unmet| unmet.chain.clone()).into_iter();
        let chain = chain.filter(|note| derived.notes.iter().all(|said| said.text != note.text));
        let of_bounds = chain.chain(reasons.remarks).chain(cast.clone());
        remarks.splice(at..at, implementers.into_iter().chain(of_bounds));
        remarks.extend(origin);
    }
    let mut made_by = None;
    if let Some((tr, derive)) = g.derive_asking(e) {
        let label = "in this derive macro expansion".into();
        made_by = Some((tr, Labelled { tok: derive, extent: Extent::Token, label }));
        extent = unless_wrong(|| crate::sizeless::extent_of_field(g, start))
            .flatten()
            .unwrap_or(extent);
    }
    if let Some(other) = e.more.as_ref().and_then(|more| more.other_type.as_ref()) {
        let reasons = crate::requires::reasons_of_type(g, start, other.item);
        beside.extend(reasons.beside);
        remarks.splice(0..0, other.note());
        // Changes come behind all notes.
        let is_last = |remark: &Remark| remark.once || !remark.ways.is_empty();
        let at = remarks.iter().position(is_last).unwrap_or(remarks.len());
        remarks.splice(at..at, reasons.remarks.into_iter().chain(cast));
    }
    let place = match e.at {
        Some((file, start)) if e.spot == 0 => {
            let is_end = start >= file.e || g.src[start] == b'\n';
            let whole = in_text.iter().find(|x| x.primary && x.start == start);
            let end = whole.map_or_else(
                || {
                    if is_end {
                        start
                    } else {
                        crate::mistakes::behind_character(&g.src, start)
                    }
                },
                |x| x.end,
            );
            Stretch { file, start, end }
        }
        _ => match Stretch::of(g, start, extent, msg) {
            Some(place) => place,
            None => return vec![],
        },
    };
    let is_within = |remark: &Remark| remark.text.starts_with("within `");
    let within = remarks.iter().rposition(is_within).map_or(0, |at| at + 2);
    remarks.splice(within..within, crate::sizeless::remarks(g, msg, start, within != 0));
    // Why a lint is on comes last.
    let at = remarks.iter().position(|remark| remark.once).unwrap_or(remarks.len());
    let is_new = |note: &Remark| remarks.iter().all(|remark| remark.text != note.text);
    let notes: Vec<Remark> = marks::notes(msg).into_iter().filter(is_new).collect();
    remarks.splice(at..at, notes);
    let proposals = if given_extent.is_some_and(|extent| is_of_macro(&extent)) {
        // What a macro has made cannot be changed.
        vec![]
    } else {
        let wanted = e.more.as_ref().and_then(|more| more.wanted.as_deref());
        crate::helps::proposals(g, &Wrong { msg, tok: start, label: &label, code: e.code(), wanted, unmet })
    };
    // Of a name in a text like that of `println` the change is within the text.
    let of_name = in_text
        .iter()
        .find(|x| x.primary && g.tok(tok).kind() == lex::k::STR && e.spot == 0);
    let within_text = |mut remark: Remark| {
        for edit in remark
            .ways
            .iter_mut()
            .flatten()
            .filter(|edit| (edit.from, edit.to) == (tok, tok + 1))
        {
            let Some(name) = of_name else { break };
            let (start, end) = marks::stretch(g, tok, Extent::Token, "");
            if name.start < start || name.end > end || edit.with.contains('"') {
                break;
            }
            let source = |from: usize, to: usize| String::from_utf8_lossy(&g.src[from..to]).to_string();
            edit.with = format!("{}{}{}", source(start, name.start), edit.with, source(name.end, end));
        }
        remark
    };
    // What proposes no change is a note as the others.
    let (own_notes, proposals): (Vec<_>, Vec<_>) = proposals.into_iter().partition(|remark| remark.ways.is_empty());
    remarks.splice(0..0, own_notes);
    let of_place = (place.start, place.end);
    let is_place = |x: &InText| x.primary && (x.start, x.end) == of_place;
    let own_label = in_text.iter().find(|x| is_place(x) && !x.label.is_empty());
    let label = own_label.map_or(label, |x| x.label.clone());
    let first = Marked { primary: true, label, ..Marked::at(place) };
    let file = first.place.file;
    let mut marked = vec![first];
    for label in &derived.beside {
        marked.push(Marked { label: label.clone(), ..marked[0].clone() });
    }
    marked.extend(in_text.iter().filter(|x| !is_place(x)).map(|x| Marked {
        primary: x.primary,
        label: x.label.clone(),
        ..Marked::at(Stretch { file, start: x.start, end: x.end })
    }));
    marked.extend(
        derived
            .places
            .iter()
            .chain(&beside)
            .filter_map(|label| Marked::of(g, label, false)),
    );
    let made = if opts::JSON.get().is_some() {
        let place = marked[0].place.clone();
        let of_derive = made_by
            .as_ref()
            .and_then(|(tr, label)| crate::expansions::of_derive(g, *tr, label, &place));
        let others = crate::expansions::of_error(g, msg, start, &place, &beside, &calls);
        of_derive.into_iter().chain(others).collect()
    } else {
        vec![]
    };
    marked.extend(
        calls
            .iter()
            .chain(made_by.as_ref().map(|(_, label)| label))
            .filter_map(|label| Marked::of(g, label, false))
            .map(|x| Marked { of_call: true, ..x }),
    );
    let error = Part { sections: sections(g, marked, &made), ..Part::default() };
    // What is said of a struct that is used as a value comes first, and if that is called it is all.
    let of_types = remarks
        .iter()
        .any(|remark| remark.text.ends_with(" exists in another namespace"));
    let calls_struct = of_types
        && remarks.iter().any(|remark| !remark.ways.is_empty())
        && matches!(extent, Extent::UpTo(end) if end > start + 1);
    let (behind, before) = if calls_struct {
        (vec![], vec![])
    } else if of_types {
        (derived.notes, vec![])
    } else {
        (vec![], derived.notes)
    };
    let own = derived.remark.into_iter().chain(before);
    let mut remarks: Vec<Remark> = own.chain(remarks).chain(behind).chain(proposals).collect();
    // Changes come behind all else.
    remarks.sort_by_key(|remark| !remark.ways.is_empty());
    let remarks = remarks.into_iter().map(within_text).map(|remark| Part {
        level: remark.level,
        text: remark.text,
        once: remark.once,
        sections: {
            let of_place = |(i, label): (usize, &Labelled)| {
                let is_call = label.extent == Extent::Call;
                let marked = Marked::of(g, label, !is_call && (i < remark.primaries.max(1) || remark.all_primary))?;
                Some(Marked { of_call: is_call, ..marked })
            };
            let of_text = |x: &InText| Marked {
                primary: x.primary,
                label: x.label.clone(),
                ..Marked::at(Stretch { file, start: x.start, end: x.end })
            };
            let places = remark.places.iter().enumerate().filter_map(of_place);
            sections(g, places.chain(remark.in_text.iter().map(of_text)).collect(), &made)
        },
        changes: remark.ways.iter().filter_map(|way| change(g, way)).collect(),
        applicability: remark.applicability,
    });
    std::iter::once(error).chain(remarks).collect()
}

/// The lines that these edits change. None if their text is not known, or they are in several files.
fn change(g: &G, edits: &[Edit]) -> Option<Change> {
    let file = g.cut(edits.first()?.from)?.file;
    let of_text = |edit: &Edit| {
        let is_known = |tok: u32| g.old_spot(tok).is_none() && g.cut(tok).is_some_and(|cut| cut.file.s == file.s);
        let end = |tok: u32| g.offset(tok) + g.text_len(tok);
        if !is_known(edit.from) || edit.is_behind && !is_known(edit.from - 1) {
            return None;
        }
        let start = if edit.is_behind {
            end(edit.from - 1)
        } else {
            g.offset(edit.from)
        };
        let end = if edit.to > edit.from {
            end(edit.to - 1)
        } else if edit.is_behind && edit.with == "." {
            // It takes the place of the space before the next word.
            g.offset(edit.from)
        } else {
            start
        };
        Some(Patch { start, end, with: edit.with.clone() })
    };
    let mut patches: Vec<Patch> = edits.iter().map(of_text).collect::<Option<_>>()?;
    patches.sort_by_key(|patch| patch.start);
    let text = &g.src[..file.e];
    let start = line_start(text, file.s, patches[0].start);
    let last = patches[patches.len() - 1].end;
    let end = text[last..].iter().position(|c| *c == b'\n').map_or(file.e, |at| last + at + 1);
    let within = |patch: &Patch| {
        let (mut from, mut with) = (patch.start, &patch.with[..]);
        // Of a number with another type only that is replaced.
        let number = std::str::from_utf8(&text[patch.start..patch.end]).unwrap_or("");
        let suffix = number
            .rfind(['i', 'u', 'f'])
            .filter(|_| number.starts_with(|c: char| c.is_ascii_digit()));
        let mut ends = number.find('.').into_iter().chain(suffix);
        if let Some((at, new)) = ends.find_map(|at| Some((at, with.strip_prefix(&number[..at])?))) {
            (from, with) = (from + at, new);
        }
        Patch { start: from - start, end: patch.end - start, with: with.into() }
    };
    let given: Vec<Patch> = patches.iter().map(within).collect();
    // An attribute goes above the line with its item, which is shown too.
    if let [patch] = &mut patches[..] {
        let before = &text[start..patch.start];
        if patch.with.starts_with("#[") && patch.with.ends_with("]\n") && before.iter().all(u8::is_ascii_whitespace) {
            patch.with.insert_str(0, std::str::from_utf8(before).unwrap());
            (patch.start, patch.end) = (start, start);
        }
    }
    let is_attribute = patches[0].with.trim_start().starts_with("#[");
    for patch in &mut patches {
        (patch.start, patch.end) = (patch.start - start, patch.end - start);
    }
    let text: String = String::from_utf8_lossy(&text[start..end]).into();
    Some(Change {
        path: file.path.into(),
        line: g.line(file, start).0,
        start: start - file.s,
        given,
        text,
        patches,
        is_attribute,
    })
}

/// Where the line begins that has offset `at`.
fn line_start(text: &[u8], file: usize, at: usize) -> usize {
    text[file..at]
        .iter()
        .rposition(|c| *c == b'\n')
        .map_or(file, |newline| file + newline + 1)
}

/// A stretch with what is said beside it.
#[derive(Clone)]
pub struct Marked {
    place: Stretch,
    primary: bool,
    label: String,
    unmarked: bool,
    of_call: bool,
    pub expansion: Option<Box<Expansion>>,
}

impl Marked {
    /// None if the text there is not known.
    fn of(g: &G, label: &Labelled, primary: bool) -> Option<Marked> {
        Some(Marked {
            primary,
            label: label.label.clone(),
            unmarked: label.extent == Extent::Line,
            ..Marked::at(Stretch::of(g, label.tok, label.extent, "")?)
        })
    }
    pub fn at(place: Stretch) -> Marked {
        Marked {
            place,
            primary: false,
            label: String::new(),
            unmarked: false,
            of_call: false,
            expansion: None,
        }
    }
}

/// The lines with these marks, those of each file together. `made`: what macros wrote.
fn sections(g: &G, mut marked: Vec<Marked>, made: &[Made]) -> Vec<Section> {
    for x in marked.iter_mut().filter(|x| !x.of_call) {
        x.expansion = made.iter().find(|made| made.has(&x.place)).map(|made| Box::new(made.by()));
    }
    let mut out = vec![];
    while let Some(next) = marked.first() {
        let file = next.place.file.s;
        let of_file;
        (of_file, marked) = marked.into_iter().partition(|x| x.place.file.s == file);
        out.push(section(g, of_file));
    }
    out
}

/// The lines of a file from the first of these marks to the last.
pub fn section(g: &G, marked: Vec<Marked>) -> Section {
    let file = marked[0].place.file;
    let text = &g.src[..file.e];
    let start = marked.iter().map(|x| x.place.start).min().unwrap().clamp(file.s, file.e);
    let end = marked.iter().map(|x| x.place.end).max().unwrap().clamp(start, file.e);
    let is_newline = |c: &u8| *c == b'\n';
    // The end of the file belongs to its last line, also if that ends with a newline.
    let is_behind_all = start == file.e && text[file.s..].ends_with(b"\n");
    let within = start - is_behind_all as usize;
    let from = text[file.s..within]
        .iter()
        .rposition(is_newline)
        .map_or(file.s, |at| file.s + at + 1);
    let to = text[end..].iter().position(is_newline).map_or(file.e, |at| end + at + 1);
    let mark = |x: Marked| Mark {
        start: x.place.start.clamp(from, to) - from,
        end: x.place.end.clamp(from, to) - from,
        primary: x.primary,
        label: x.label,
        unmarked: x.unmarked,
        of_call: x.of_call,
        expansion: x.expansion,
    };
    Section {
        path: file.path.into(),
        line: g.line(file, within).0,
        start: from - file.s,
        text: String::from_utf8_lossy(&text[from..to]).into(),
        marks: marked.into_iter().map(mark).collect(),
    }
}

/// A stretch of a file.
#[derive(Clone)]
pub struct Stretch {
    pub file: &'static crate::load::File,
    pub start: usize,
    pub end: usize,
}

impl Stretch {
    pub fn of(g: &G, tok: u32, extent: Extent, msg: &str) -> Option<Stretch> {
        let cut = g.cut(tok)?;
        let (start, end) = marks::stretch(g, tok, extent, msg);
        Some(Stretch { file: cut.file, start, end })
    }
}

impl Told {
    fn tell(&self, level: &str) {
        let code = self.code.as_deref().filter(|_| level == "error");
        let parts = self.news();
        opts::tell_with(level, code, &self.msg, &self.drawn(&parts), &parts);
        self.next.iter().for_each(|next| next.tell(level));
    }
    /// All below the first line.
    pub fn below(&self) -> String {
        self.drawn(&self.parts)
    }
    /// The same, without what has been said of another error and is said only once.
    fn news(&self) -> Vec<Part> {
        static SAID: Mutex<Vec<String>> = Mutex::new(vec![]);
        let mut said = SAID.lock().unwrap();
        let mut is_new = |part: &Part| {
            let place = part
                .sections
                .first()
                .map(|section| (&section.path, section.line, &section.marks));
            let this = format!("{} {place:?}", part.text);
            let new = !said.contains(&this);
            if new {
                said.push(this);
            }
            new
        };
        self.parts.iter().filter(|part| !part.once || is_new(part)).cloned().collect()
    }
    fn drawn(&self, parts: &[Part]) -> String {
        if parts.is_empty() {
            self.place.clone()
        } else {
            excerpt::below(parts)
        }
    }
}
