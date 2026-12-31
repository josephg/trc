//! The command line: what rustc takes, as far as cargo needs it, and a few options of our own.
mod ask;
mod files;
mod head;
mod kinds;
mod messages;
mod others;
pub mod words;

pub use files::NOT_MADE;
pub use messages::*;

use crate::target::{self, Target};
use derust_borrows::Rules;
use files::Files;
use kinds::Kinds;
use others::Externs;
use std::path::Path;
use std::sync::atomic::Ordering::Relaxed;
use words::{Name, Words};

/// What the options say of lints, of names in `cfg` and to the linker. Each crate of a project has its own.
#[derive(Default, Clone)]
pub struct Given {
    /// Lints that they turn off or make a warning, `*` for all.
    off: Vec<String>,
    /// What `-F` says.
    pub forbid: Vec<String>,
    pub lints: crate::lint::Said,
    /// Crates given with `--extern nounused:NAME=FILE`: that nothing names them is no lint.
    pub silent: Vec<String>,
    /// Crates of `--extern` that the go before did not name and that this one is without: they are unused, too.
    pub left_out: Vec<String>,
    /// If there is something to check.
    pub cfgs: Option<crate::checkcfg::Expected>,
    pub link: crate::linkargs::Args,
}
impl Given {
    fn new(words: &Words) -> Given {
        let forbidden = words.all(Name::Forbid).flat_map(|x| x.split(','));
        let mut given = Given {
            forbid: forbidden.map(|x| x.replace('-', "_")).collect(),
            lints: crate::lint::Said::new(words),
            ..Default::default()
        };
        if words.has(Name::Library) {
            return given;
        }
        if words.has(Name::CheckCfg) {
            let names: Vec<&str> = words.all(Name::CheckCfg).collect();
            let expected = crate::checkcfg::Expected::new(&names).unwrap_or_else(|e| bad(e));
            if words.last(Name::CapLints) != Some("allow") {
                given.cfgs = Some(expected);
            }
        }
        if let Some(m) = words.all(Name::Cfg).find_map(|c| crate::lint::own_cfg(c, &given.lints)) {
            bad(m);
        }
        given
    }
    pub fn lint_off(&self, name: &str) -> bool {
        self.off.iter().any(|x| x == "*" || x == name)
    }
}
/// Is a lint that is an error if nothing is said switched off, or does the program say something of it?
#[cold]
pub fn lint_named(g: &crate::glob::G, name: &str) -> bool {
    g.orders.lint_off(name)
        || g.syms.find(name).is_some_and(|n| {
            g.files.own().iter().any(|c| {
                g.toks_at(c.base, c.base + c.n)
                    .any(|t| t == crate::lex::tok(crate::lex::k::IDENT, n))
            })
        })
}
#[derive(Clone)]
pub struct Opts {
    pub given: std::sync::Arc<Given>,
    /// Of `realstd::NAMED`: what the command line names, for `drive` to put below the crate.
    pub parts: Vec<&'static str>,
    pub input: String,
    pub target: &'static Target,
    pub threads: usize,
    pub time: bool,
    pub map: bool,
    pub reps: usize,
    /// Print the routines instead of writing a program, see tools/routines.sh.
    pub routines: bool,
    /// See `features::chosen`.
    pub features: Vec<String>,
    pub cfgs: Vec<String>,
    // `cfg(debug_assertions)`
    pub asserts: bool,
    // `--test`
    pub test: bool,
    /// See `Crowds::limits`.
    pub crowds: (u32, u32),
    /// `-Z core`.
    pub core: CoreTells,
    /// `-Z body-order`.
    pub body_order: crate::bodies::Order,
    /// `-Z layout-seed`.
    pub layout: Option<u64>,
    pub name: String,
    pub lib: bool,
    pub cdylib: bool,
    /// A crate of macros.
    pub procmac: bool,
    pub edition: String,
    pub metadata: String,
    /// Names of crates and where their images are; another image to stand on (`--image`): all crates in it can be
    /// named.
    pub externs: Vec<(String, String)>,
    /// Those that only an `extern crate` finds: `--extern noprelude:name`.
    pub no_prelude: Vec<String>,
    /// Those that are loaded if nobody names them, too: `--extern force:name`.
    pub forced: Vec<String>,
    pub base: Option<String>,
    /// Other libraries to link (`-l`), as in `link::native_libs`.
    pub libs: Vec<(String, crate::link::LibKind)>,
    /// Shall the bytes of a library depend only on what it is made from (`--reproducible`)? Those of a program always
    /// do.
    pub repro: bool,
    /// Do panics say what and where? Not with `--no-panic-messages` or `-C panic=immediate-abort`.
    pub loud: bool,
    /// `-C panic=unwind`, or what is usual on the target.
    pub unwind: bool,
    /// `-C panic=abort` was asked for: a panic ends the program with a signal, not with 101.
    pub aborts: bool,
    /// A crate of others, that nobody here edits: one of the library, or cargo wants no lints of it.
    pub outer: bool,
    /// `--remap-path-prefix` where its scope covers what programs see: `file!()` and the places of panics.
    pub remap: Vec<(String, String)>,
    /// See `tables`.
    pub symbols: bool,
    pub lines: bool,
    /// Files to write; none if empty.
    pub bin: String,
    pub rlib: String,
    /// What else the crate is to be made into, but is not, see `NOT_MADE`.
    pub absent: Vec<String>,
    pub rmeta: String,
    pub dep: String,
    /// `--emit llvm-ir`: see `outputs`.
    pub ll: String,
    /// See `opt.rs`.
    pub opt: crate::opt::Opt,
    /// Are bodies of the library made with the optimisations of `-O`, as they are in its image? Not with `-C opt=`,
    /// which counts for all.
    pub libopt: bool,
    /// May code that is in the image be used?
    pub pre: bool,
    /// `--no-checks`, of a library with its code: made for programs without checks for overflow and `ub_checks()`.
    pub bare: bool,
    /// `--out-dir`, which is made if it is not there.
    pub dir: String,
    /// Where libraries are looked for (`-L`), for `image::DIRS`.
    pub dirs: Vec<String>,
    /// The program or library that a file for make is about.
    pub about: String,
}
/// Reads the command line. What only asks for something is answered here, and what is wrong told: neither comes back.
pub fn parse(args: &[String]) -> Opts {
    let words = Words::read(args);
    check_library(&words);
    let unstable = words.alone()
        || std::env::var("RUSTC_BOOTSTRAP")
            .is_ok_and(|v| v == "1" || words.last(Name::CrateName).is_some_and(|n| v.split(',').any(|x| x == n)));
    crate::UNSTABLE.store(unstable, Relaxed);
    crate::fx::lowering::set_loans(loans(&words));
    if words.all(Name::Unstable).any(|x| x == "tiny-const-eval-limit") {
        crate::ceval::LIMIT.store(crate::ceval::TINY, Relaxed);
    }
    words.check(unstable);
    ask::about_compiler(&words);
    // Who writes the program to a pipe must not find it closed, whatever goes wrong from here on: a build script that
    // asks what compiles takes that for its own end.
    if words.free[..] == ["-"] {
        crate::realstd::text_of("-");
    }
    ask::target_features(&words);
    let target = words.last(Name::Target).map_or(target::host(), |t| {
        target::find(t).unwrap_or_else(|| bad(format!("unknown target `{t}`; known: {}", ask::known_targets())))
    });
    messages::choose_form(&words);
    let mut given = Given::new(&words);
    if words.has(Name::MakeStd) {
        ask::make_library(&words, target);
    }
    let features = features(&words, target);
    if let [first, second, ..] = words.free[..] {
        bad(format!("several files given: `{first}` and `{second}`"));
    }

    let input = words.free.first().copied();
    let file = input.unwrap_or("");
    // What the file itself says; the command line comes first.
    let head = input.filter(|f| *f != "-").map(head::Head::of_file).unwrap_or_default();
    let types = kinds::types(&words, &head, file, target);
    let named = kinds::given_name(&words, &head, file);
    let name = named.map_or_else(|| kinds::name_after(file), |n| n.into());
    let extra = words.codegen("extra-filename").unwrap_or("");
    let files = Files::new(Path::new(words.last(Name::OutDir).unwrap_or("")), named, file, extra, false);
    let level = level(&words);
    let effort = crate::opt::Level::of(level)
        .unwrap_or_else(|| bad(format!("`-C opt-level={level}`: 0, 1, 2, 3, s, z, quick or max")));
    // As in rustc: assertions go when it optimises, and the checks for overflow and of what `unsafe` code promises go
    // where the assertions go.
    let asserts = words.switch("debug-assertions").unwrap_or(level == "0");
    // What is wrong with `#![crate_name]` is said later, with its place.
    if input.is_some() && (head.name.is_none() || words.has(Name::Print)) {
        kinds::check_name(&name);
    }
    let unwind = words.codegen("panic").map_or(target.unwinds(), |v| v == "unwind");
    if words.has(Name::Print) {
        let (types, name, files, features) = (&types[..], &name[..], &files, &features[..]);
        ask::Asked { target, asserts, unwind, types, name, files, features }.answer(&words);
    }
    let Some(input) = input else {
        bad(format!("no input file\n{}", words::USAGE))
    };

    let kinds = Kinds::new(&words, types, target);
    // The compiler runs a proc macro and catches its panics, whatever the programs of the user do. rustc has a warning.
    let unwind = unwind || kinds.procmac;
    let opt = optimisations(&words, level, effort, target, asserts);
    check_panic(&words, target);
    let (body_order, layout) = (body_order(&words), layout_seed(&words, target));
    crate::INSIDE.store(words.has(Name::Library), Relaxed);
    given.off = lints_off(&words);
    if let (true, Some(d)) = (words.has(Name::Library), words.last(Name::RustSrc)) {
        crate::realstd::overlay(d, target, &name);
    }
    check_remap_scope(&words);
    let tables = Tables::new(&words);
    let mut o = Opts {
        given: Default::default(),
        parts: vec![],
        features,
        pre: !words.has(Name::NoPrecompiled) && (opt.lib || as_library(opt.own)),
        bare: words.has(Name::NoChecks),
        libopt: opt.lib,
        opt: opt.own,
        input: input.into(),
        target,
        time: words.has(Name::Time),
        map: words.has(Name::Map),
        routines: words.has(Name::Routines),
        repro: words.has(Name::Reproducible),
        unwind,
        aborts: !kinds.test && !unwind && words.codegen("panic").is_some(),
        loud: !words.has(Name::NoPanicMessages) && words.codegen("panic") != Some("immediate-abort"),
        symbols: tables.symbols,
        lines: tables.lines && target.unwinds(),
        outer: words.alone() || words.has(Name::CapLints),
        remap: remapped(&words),
        threads: number(&words, Name::Threads, "-j").unwrap_or(0),
        reps: number(&words, Name::Reps, "--reps").unwrap_or(1),
        asserts,
        test: kinds.test,
        crowds: (crowd_limit(&words, "crowd-items"), crowd_limit(&words, "crowd-impls")),
        core: core_way(&words),
        body_order,
        layout,
        cfgs: words
            .all(Name::Cfg)
            .chain(kinds.test.then_some("test"))
            .map(|x| x.into())
            .collect(),
        edition: words.last(Name::Edition).unwrap_or("2021").into(),
        metadata: words.codegen("metadata").unwrap_or("").into(),
        lib: kinds.lib,
        cdylib: kinds.cdylib,
        procmac: kinds.procmac,
        base: words.last(Name::Image).filter(|x| *x != "none").map(|x| x.into()),
        externs: vec![],
        no_prelude: vec![],
        forced: vec![],
        libs: vec![],
        bin: String::new(),
        rlib: String::new(),
        absent: vec![],
        rmeta: String::new(),
        dep: words.last(Name::DepInfo).unwrap_or("").into(),
        dir: String::new(),
        dirs: others::dirs(&words).map(|d| d.into()).collect(),
        ll: String::new(),
        about: String::new(),
        name,
    };
    if !matches!(o.edition.as_str(), "2015" | "2018" | "2021" | "2024") {
        bad(format!("unknown edition `{}`", o.edition));
    }
    let externs = Externs::new(&words);
    (o.externs, o.no_prelude, o.forced) = (externs.found, externs.no_prelude, externs.forced);
    given.silent = externs.silent;
    o.libs = others::native(&words);
    files::choose(&words, &mut o, &kinds, files, named);
    if !o.bin.is_empty() {
        given.link = others::link_args(&words);
        o.libs.extend(given.link.libs.iter().cloned());
        o.dirs.extend(given.link.dirs.iter().cloned());
    }
    o.given = std::sync::Arc::new(given);
    others::stand_on_library(&words, &mut o, &kinds, externs.of_std);
    o.about = [&o.bin, &o.rlib, &o.rmeta]
        .into_iter()
        .find(|x| !x.is_empty())
        .cloned()
        .unwrap_or_default();
    o
}
/// `--std real` is what all programs have; scripts say it to older compilers.
fn check_library(words: &Words) {
    match words.last(Name::Std) {
        None => {}
        Some("real") if !words.alone() => {}
        Some("real") => bad("`--std real` is for programs and their libraries".into()),
        Some("own") => bad("`--std own`: derust has no library of its own any more, programs get that of Rust".into()),
        Some(v) => bad(format!("`--std {v}`: only `real`")),
    }
}
/// Whether loans and lifetimes are looked at, and by which rules: `-C borrowck=no` for tests that are about something
/// else. DERUST_BORROWCK says it where the call does not, as with cargo.
fn loans(words: &Words) -> Option<Rules> {
    // The library is right, as rustc has built it.
    if words.alone() {
        return None;
    }
    let asked = words.codegen("borrowck").map(|x| x.to_string());
    let asked = asked.or_else(|| std::env::var("DERUST_BORROWCK").ok()).unwrap_or_default();
    let is_polonius = words.all(Name::Unstable).any(|x| x == "polonius" || x == "polonius=next");
    match &*asked {
        "no" | "off" => None,
        "polonius" => Some(Rules::Polonius),
        "nll" => Some(Rules::Nll),
        "" | "yes" | "on" if is_polonius => Some(Rules::Polonius),
        "" | "yes" | "on" => Some(Rules::Nll),
        other => bad(format!("`-C borrowck={other}`: yes, no, nll or polonius")),
    }
}
/// What the processor can do that the program is for.
fn features(words: &Words, target: &Target) -> Vec<String> {
    let wish: Vec<&str> = words
        .all(Name::Codegen)
        .filter_map(|x| x.strip_prefix("target-feature="))
        .collect();
    // The library and the routines are made in advance for all programs, those for the oldest processors too.
    let old = words.has(Name::Library) || words.has(Name::Routines);
    let usual = if old { "" } else { crate::features::usual(target.arch) };
    let cpu = words.codegen("target-cpu").unwrap_or(usual);
    crate::features::chosen(target.arch, target.base, cpu, &wish).unwrap_or_else(|e| bad(e))
}
/// How much to optimise. The last of these options counts, as in rustc; what `-C opt` says comes on top.
fn level<'a>(words: &'a Words) -> &'a str {
    let level = |(name, value): (Name, &'a str)| match name {
        Name::Optimise if value.is_empty() => Some("3"),
        Name::Optimise => Some(value),
        Name::Codegen => value.strip_prefix("opt-level="),
        _ => None,
    };
    words.in_order().rev().find_map(level).unwrap_or("0")
}
/// See `Opts::opt` and `Opts::libopt`.
struct Optimisations {
    own: crate::opt::Opt,
    lib: bool,
}
fn optimisations(
    words: &Words,
    level: &str,
    effort: crate::opt::Level,
    target: &Target,
    asserts: bool,
) -> Optimisations {
    let mut own = crate::opt::Opt::level(effort);
    if matches!(level, "s" | "z") && target.arch == target::Arch::Wasm32 {
        own.on |= crate::opt::SMALL;
    }
    let mut lib = true;
    for list in words.all(Name::Codegen).filter_map(|x| x.strip_prefix("opt=")) {
        lib &= list.split(',').all(|x| matches!(x, "" | "lib" | "+lib" | "-lib"));
        own.change(list).unwrap_or_else(|e| bad(e));
    }
    if !words.switch("overflow-checks").unwrap_or(asserts) {
        own.on |= crate::opt::WRAP;
    }
    Optimisations { own, lib }
}
/// Are these the optimisations that the code of the library's image was made with?
fn as_library(opt: crate::opt::Opt) -> bool {
    use crate::opt::*;
    (opt.on | LIB) & !(WRAP | SMALL) == Opt::level(Level::Quick).on
}
fn check_panic(words: &Words, target: &Target) {
    match words.codegen("panic") {
        None | Some("abort" | "immediate-abort") => {}
        Some("unwind") if target.unwinds() => {}
        Some("unwind") => bad("unsupported: `-C panic=unwind` for this target".into()),
        Some(v) => bad(format!("`-C panic={v}`: abort, unwind or immediate-abort")),
    }
}
/// These say how a compiler of ours finds things; any other `-Z` means nothing here.
fn crowd_limit(words: &Words, name: &str) -> u32 {
    words
        .unstable(name)
        .map_or(crate::crowd::CROWD, |v| v.parse().unwrap_or_else(|_| bad(format!("`-Z {name}={v}` needs a number"))))
}
/// What is told of the way of bodies through `core/body` and `core/lower`, for tests.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CoreTells {
    #[default]
    Nothing,
    /// How many bodies it took, and why not the others: `-Z core=tell`.
    Counts,
    /// What the borrow checker finds in each body: `-Z core=check`, see `door::survey`.
    Faults,
    /// The same for the bodies of the library: `-Z core=library`.
    FaultsOfLibrary,
    /// What each expression is: `-Z core=facts`, see `door::facts`.
    Facts,
    /// What the declarations of the crate say: `-Z core=declared`, see `door::declared`.
    Declared,
}
fn core_way(words: &Words) -> CoreTells {
    match words.unstable("core") {
        None => CoreTells::Nothing,
        Some("check") => CoreTells::Faults,
        Some("library") => CoreTells::FaultsOfLibrary,
        Some("declared") => CoreTells::Declared,
        Some("facts") => CoreTells::Facts,
        Some("tell") => CoreTells::Counts,
        Some(v) => bad(format!("`-Z core={v}`: check, declared, facts, library or tell")),
    }
}
fn body_order(words: &Words) -> crate::bodies::Order {
    use crate::bodies::Order;
    match words.unstable("body-order") {
        None | Some("usual") => Order::Usual,
        Some("back") => Order::Back,
        Some("alone") => Order::Alone,
        Some(v) => Order::Mixed(
            v.parse()
                .unwrap_or_else(|_| bad(format!("`-Z body-order={v}`: usual, back, alone or a number to shuffle by"))),
        ),
    }
}
fn layout_seed(words: &Words, target: &Target) -> Option<u64> {
    let v = words.unstable("layout-seed")?;
    let seed = v
        .parse()
        .unwrap_or_else(|_| bad(format!("`-Z layout-seed={v}` needs a number")));
    if target.arch == target::Arch::Wasm32 {
        bad("`-Z layout-seed` does nothing for wasm: the engine decides where code goes".into())
    }
    Some(seed)
}
/// See `Given::off`.
fn lints_off(words: &Words) -> Vec<String> {
    if matches!(words.last(Name::CapLints), Some("allow" | "warn")) {
        return vec!["*".into()];
    }
    words
        .in_order()
        .filter(|x| matches!(x.0, Name::Allow | Name::Warn | Name::ForceWarn))
        .map(|x| x.1.replace('-', "_"))
        .collect()
}
fn check_remap_scope(words: &Words) {
    let documentation = |s: &str| s.split(',').any(|x| x == "documentation");
    if words.last(Name::RemapScope).is_some_and(documentation) && !words.unstable_options() {
        bad("remapping `documentation` path scope requested but `-Zunstable-options` not specified".into());
    }
}
/// See `Opts::remap`.
fn remapped(words: &Words) -> Vec<(String, String)> {
    let seen_by_programs = |s: &str| s.split(',').any(|x| matches!(x, "macro" | "object" | "all"));
    let pair = |x: &str| match x.rsplit_once('=') {
        Some((from, to)) => (from.into(), to.into()),
        None => bad("`--remap-path-prefix` must contain `=` between FROM and TO".into()),
    };
    let all = words.all(Name::RemapPrefix).map(pair).collect();
    if words.last(Name::RemapScope).is_none_or(seen_by_programs) {
        all
    } else {
        vec![]
    }
}
fn number(words: &Words, name: Name, written: &str) -> Option<usize> {
    let number = words.last(name)?.parse();
    Some(number.unwrap_or_else(|_| bad(format!("{written} needs a number"))))
}
/// Does the program get a table with the names of its fns, and one with its lines (`lines.rs`)?
struct Tables {
    symbols: bool,
    lines: bool,
}
impl Tables {
    /// Names, unlike with rustc, only if somebody asks: with `-g`, `-C debuginfo` or `-C strip=none`.
    fn new(words: &Words) -> Tables {
        let info = words.in_order().rev().find_map(|(name, value)| match name {
            Name::Debug => Some("2"),
            Name::Codegen => value.strip_prefix("debuginfo="),
            _ => None,
        });
        let (symbols, lines) = match info.unwrap_or("0") {
            "0" | "none" => (false, false),
            // That is for profilers of code on graphics cards: a backtrace finds nothing of it.
            "line-directives-only" => (true, false),
            "1" | "2" | "limited" | "full" | "line-tables-only" => (true, true),
            v => bad(format!(
                "`-C debuginfo={v}`: 0, none, line-directives-only, line-tables-only, 1, limited, 2 or full"
            )),
        };
        match words.codegen("strip") {
            None => Tables { symbols, lines },
            Some("debuginfo") => Tables { symbols, lines: false },
            Some("none") => Tables { symbols: true, lines },
            Some("symbols") => Tables { symbols: false, lines: false },
            Some(v) => bad(format!("`-C strip={v}`: none, debuginfo or symbols")),
        }
    }
}
