//! The command line: what rustc takes, as far as cargo needs it, and a few options of our own.
use crate::codes;
use crate::excerpt::Part;
use crate::json;

use crate::target::{self, Target};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// What the options say of lints, of names in `cfg` and to the linker. Each crate of a project has its own.
#[derive(Default)]
pub struct Given {
    /// Lints that they turn off or make a warning, `*` for all.
    off: Vec<String>,
    /// What `-F` says.
    pub forbid: Vec<String>,
    pub lints: crate::lint::Said,
    /// Crates given with `--extern nounused:NAME=FILE`: that nothing names them is no lint.
    pub silent: Vec<String>,
    /// If there is something to check.
    pub cfgs: Option<crate::checkcfg::Expected>,
    pub link: crate::linkargs::Args,
}
impl Given {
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
                    .contains(&crate::lex::tok(crate::lex::k::IDENT, n))
            })
        })
}
#[derive(Clone)]
pub struct Opts {
    pub given: std::sync::Arc<Given>,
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
    pub base: Option<String>,
    /// Other libraries to link (`-l`), as in `link::native_libs`.
    pub libs: Vec<(String, u64)>,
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

    /// `-C borrowck`: 0 for no, else one of `fx::borrowck`
    pub bck: u8,
    /// With the verdicts of rustc 1.100 without `-Zpolonius`.
    pub nll: bool,
    /// `-C borrowck=full`
    pub full: bool,
    pub libopt: bool,
    /// May code that is in the image be used?
    pub pre: bool,
    /// `--no-checks`, of a library with its code: made for programs without checks for overflow and `ub_checks()`.
    pub bare: bool,
    /// `--out-dir`, which is made if it is not there.
    pub dir: String,
    /// The program or library that a file for make is about.
    pub about: String,
}
/// Report as cargo wants it: `--error-format=json`; and what was written, for `--json=artifacts`.
pub static JSON: OnceLock<bool> = OnceLock::new();
pub fn error(msg: &str, at: &str) {
    tell("error", msg, at);
}
/// `level`: error or warning.
pub fn tell(level: &str, msg: &str, at: &str) {
    tell_with(level, codes::of(msg).filter(|_| level == "error"), msg, at, &[]);
}
/// Tells what was told, in numbers.
pub fn end_of_report() {
    for (level, text) in codes::summary() {
        eprint!("{}", last_line(level, &text));
    }
}
/// An error behind what was told in numbers.
pub fn last_error(text: &str) {
    eprint!("{}", last_line("error", text));
}
/// One of the last lines, in the form that is asked for.
fn last_line(level: &str, text: &str) -> String {
    let line = if level.is_empty() {
        format!("{text}\n")
    } else {
        format!("{level}: {text}\n\n")
    };
    if JSON.get().is_none() {
        return line;
    }
    json::message(if level.is_empty() { "failure-note" } else { level }, None, text, &[], &line)
}
/// `code`: `E0308`, if the error has one. `at`: what stands below the first line, which `parts` has in pieces.
pub fn tell_with(level: &str, code: Option<&str>, msg: &str, at: &str, parts: &[Part]) {
    codes::count(level, code);
    eprint!("{}", rendered(level, code, msg, at, parts));
}
/// The text for that, in the form that is asked for.
fn rendered(level: &str, code: Option<&str>, msg: &str, at: &str, parts: &[Part]) -> String {
    let head = code.map_or(level.to_string(), |c| format!("{level}[{c}]"));
    let (text, lint) = without_lint(msg);
    let told = format!("{}{at}\n\n", crate::excerpt::headed(&format!("{head}: "), text));
    if JSON.get().is_none() {
        return told;
    }
    // Cargo looks for some lints, as for `unused_crate_dependencies`, whose crates it finds in the message, and tells
    // them in its own way.
    json::message(level, code.or(lint), text, parts, &told)
}
/// What a lint says has its name behind it, as `[dead_code]`: the message without that, and the name.
pub fn without_lint(msg: &str) -> (&str, Option<&str>) {
    let is_name = |n: &str| n.bytes().all(|c| c == b'_' || c.is_ascii_lowercase() || c.is_ascii_digit());
    match msg.strip_suffix(']').and_then(|m| m.rsplit_once(" [")).filter(|x| is_name(x.1)) {
        Some((text, name)) => (text, Some(name)),
        None => (msg, None),
    }
}
/// All that is written if this is the only error.
#[cold]
pub fn only_error(code: Option<&str>, msg: &str, at: &str, parts: &[Part]) -> String {
    let last: String = codes::summary_of_one(code)
        .iter()
        .map(|(level, text)| last_line(level, text))
        .collect();
    rendered("error", code, msg, at, parts) + &last
}
/// Are the crates of `--extern` that nothing names told by `unused`, and not as a lint: `--json=unused-externs`?
pub static EXTERNS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Cargo says itself which dependencies are not needed: it puts together what it hears of all crates of a package.
pub fn unused(level: &str, names: &[String]) {
    eprintln!(
        "{{\"$message_type\":\"unused_extern\",\"lint_level\":\"{level}\",\"unused_extern_names\":[{}]}}",
        names.iter().map(|n| json::string(n)).collect::<Vec<_>>().join(",")
    );
}
/// Tells that `file` is written.
pub fn wrote(file: &str, what: &str) {
    if JSON.get() == Some(&true) {
        eprintln!("{{\"$message_type\":\"artifact\",\"artifact\":{},\"emit\":\"{what}\"}}", json::string(file));
    }
}
/// Where files go that have no name of their own: the directory, the name of the crate for metadata, and what others
/// are named after.
struct Files {
    dir: PathBuf,
    krate: String,
    stem: String,
    extra: String,
}
impl Files {
    /// `from`: the source, or what `-o` says; after that name goes metadata too if the crate has none.
    fn new(dir: &Path, named: Option<&str>, from: &str, extra: &str, output: bool) -> Files {
        let own = if from == "-" {
            "rust_out".into()
        } else {
            Path::new(from).file_stem().unwrap_or_default().to_string_lossy()
        };
        let stem = named.filter(|_| !output).unwrap_or(&own);
        Files {
            dir: dir.into(),
            krate: named.map_or_else(|| own.replace('-', "_"), |n| n.into()),
            stem: format!("{stem}{extra}"),
            extra: extra.into(),
        }
    }
    fn path(&self, file: &str) -> String {
        self.dir.join(file).to_string_lossy().into_owned()
    }
    /// As in rustc: of a name with a dot in it the last part goes.
    fn with(&self, extension: &str) -> String {
        self.dir
            .join(&self.stem)
            .with_extension(extension)
            .to_string_lossy()
            .into_owned()
    }
    /// `name`: that of the crate, which is not that of the file if that has a `-` in it.
    fn of(&self, kind: &str, target: &Target, name: &str) -> String {
        let (name, wasm) = (format!("{name}{}", self.extra), target.arch == target::Arch::Wasm32);
        match kind {
            "bin" if wasm => Path::new(&self.with("")).with_extension("wasm").to_string_lossy().into_owned(),
            "bin" => self.with(""),
            "lib" | "rlib" => self.path(&format!("lib{name}.rlib")),
            "staticlib" => self.path(&format!("lib{name}.a")),
            _ if wasm => self.path(&format!("{name}.wasm")),
            _ => self.path(&format!("lib{name}.{}", if target.name.contains("apple") { "dylib" } else { "so" })),
        }
    }
}
/// What is in a file for a crate type that is not supported. If there were none, cargo would make the crate again each
/// time, and a linker that gets it says that it is no library.
pub const NOT_MADE: &str = "derust makes only the library for Rust of this crate.\n";
/// The source is not written over, and a directory is not in the way.
fn harmless(o: &Opts) {
    use std::os::unix::fs::MetadataExt;
    for f in [&o.bin, &o.rlib, &o.rmeta, &o.dep, &o.ll] {
        let Ok(m) = std::fs::metadata(f) else { continue };
        let same = || {
            std::fs::metadata(&o.input).is_ok_and(|i| (i.dev(), i.ino()) == (m.dev(), m.ino()))
                && std::fs::canonicalize(f).ok() == std::fs::canonicalize(&o.input).ok()
        };
        let what = if m.is_dir() {
            format!(
                "the generated executable for the input file \"{}\" conflicts with the existing directory \"{f}\"",
                o.input
            )
        } else if same() {
            format!("the input file \"{}\" would be overwritten by the generated executable", o.input)
        } else {
            continue;
        };
        error(&what, "");
        std::process::exit(1);
    }
}
fn bad(m: String) -> ! {
    eprintln!("error: {m}");
    std::process::exit(1)
}
const CODEGEN: &str = "borrowck opt ar code-model codegen-units collapse-macro-debuginfo \
    control-flow-guard debug-assertions debuginfo default-linker-libraries dlltool dwarf-version \
    embed-bitcode embed-metadata \
    extra-filename force-frame-pointers force-unwind-tables incremental inline-threshold \
    instrument-coverage jump-tables link-arg link-args link-dead-code link-self-contained linker \
    linker-features linker-flavor linker-plugin-lto llvm-args lto metadata no-prepopulate-passes \
    no-redzone no-stack-check no-vectorize-loops no-vectorize-slp opt-level overflow-checks panic \
    passes prefer-dynamic profile-generate profile-sample-use profile-use relocation-model relro-level \
    remark rpath save-temps soft-float split-debuginfo strip symbol-mangling-version \
    target-cpu target-feature unsafe-allow-abi-mismatch";
const USAGE: &str = "usage: derust INPUT.rs [-o OUTPUT] [--crate-type bin|lib] [--crate-name NAME] [--extern \
    NAME=FILE] [--edition YEAR] [--target T] [--cfg X] [--emit link,metadata,dep-info] [--out-dir DIR] [-C \
    metadata=X] [-C extra-filename=X] [-O | -Oquick | -Omax | -C opt-level=N] [-C opt=+NAME,-NAME] [-C overflow-checks=on|off] [-C \
    debug-assertions=on|off] [-C panic=abort|unwind|immediate-abort] [-g | -C debuginfo=N] [-C \
    strip=none|debuginfo|symbols] [--test] [--print X] [--std real] [--rust-src DIR] [--make-std [TARGET..]] \
    [--licenses] [--image FILE] [-j N] [--dep-info FILE] [--reproducible] [--no-panic-messages] [--no-precompiled] \
    [--time]";

/// The crate type, with its line and column; the name; is it of several types, and one of them for macros?
type Said = (Option<(String, (usize, usize))>, Option<(String, (usize, usize))>, bool);
/// `#![crate_type]` and `#![crate_name]` at the start of a file: whether it is a library must be known before it is
/// read.
fn inner(path: &str) -> Said {
    use std::io::Read;
    let (mut b, mut r) = (vec![], (None, None, false));
    let Ok(mut f) = std::fs::File::open(path) else { return r };
    // Mostly the first piece is enough.
    let mut more = |b: &mut Vec<u8>| (&mut f).take(1 << 14).read_to_end(b).unwrap_or(0) != 0;
    if !more(&mut b) {
        return r;
    }
    loop {
        match heads(&b, &mut r) {
            true => return r,
            false => {
                if !more(&mut b) {
                    return r;
                }
            }
        }
    }
}
/// Returns whether something other than an inner attribute comes within `b`.
fn heads(b: &[u8], r: &mut Said) -> bool {
    let mut p = if b.starts_with(b"\xef\xbb\xbf") { 3 } else { 0 };
    // Behind blanks and comments; the end of `b` if that is within one.
    let skip = |mut p: usize| loop {
        if p >= b.len() {
            return b.len();
        }
        if b[p].is_ascii_whitespace() {
            p += 1;
            continue;
        }
        if b[p..].starts_with(b"//") {
            p += b[p..].iter().position(|c| *c == b'\n').unwrap_or(b.len() - p);
            continue;
        }
        if !b[p..].starts_with(b"/*") {
            return p;
        }
        let mut d = 0;
        loop {
            match b.get(p..p + 2) {
                None => return b.len(),
                Some(b"/*") => {
                    d += 1;
                    p += 2;
                }
                Some(b"*/") => {
                    d -= 1;
                    p += 2;
                    if d == 0 {
                        break;
                    }
                }
                _ => p += 1,
            }
        }
    };
    if b[p..].starts_with(b"#!") {
        let q = skip(p + 2);
        if q >= b.len() {
            return false;
        }
        if b[q] != b'[' {
            p += b[p..].iter().position(|c| *c == b'\n').unwrap_or(b.len() - p);
        }
    }
    loop {
        p = skip(p);
        if p + 1 >= b.len() {
            return false;
        }
        if b[p] != b'#' {
            return true;
        }
        p = skip(p + 1);
        if p >= b.len() {
            return false;
        }
        if b[p] != b'!' {
            return true;
        }
        p = skip(p + 1);
        if p >= b.len() {
            return false;
        }
        if b[p] != b'[' {
            return true;
        }
        let q = skip(p + 1);
        for (n, name) in [("crate_type", false), ("crate_name", true)] {
            if !b[q..].starts_with(n.as_bytes()) {
                continue;
            }
            let e = skip(q + n.len());
            if b.get(e) != Some(&b'=') {
                continue;
            }
            let e = skip(e + 1);
            if b.get(e) != Some(&b'"') {
                continue;
            }
            if let Some(n) = b[e + 1..].iter().position(|c| *c == b'"') {
                let v = String::from_utf8_lossy(&b[e + 1..e + 1 + n]).into_owned();
                r.2 |= !name && r.0.as_ref().is_some_and(|o| (o.0 == "proc-macro") != (v == "proc-macro"));
                let line = b[..q].iter().rposition(|c| *c == b'\n').map_or(0, |i| i + 1);
                let at = (b[..q].iter().filter(|c| **c == b'\n').count() + 1, q - line + 1);
                *(if name { &mut r.1 } else { &mut r.0 }) = Some((v, at));
            }
        }
        let mut d = 0;
        loop {
            p = skip(p);
            match b.get(p) {
                None => return false,
                Some(b'[' | b'(' | b'{') => d += 1,
                Some(b']' | b')' | b'}') => d -= 1,
                Some(b'"') => {
                    p += 1;
                    while p < b.len() && b[p] != b'"' {
                        p += 1 + (b[p] == b'\\') as usize;
                    }
                }
                _ => {}
            }
            p += 1;
            if d == 0 {
                break;
            }
        }
    }
}

/// Does the program get a table with the names of its fns, and one with its lines (`lines.rs`)? Names, unlike with
/// rustc, only if somebody asks: with `-g`, `-C debuginfo` or `-C strip=none`.
fn tables(l: &[(&str, &str)], strip: &str) -> (bool, bool) {
    let info = l
        .iter()
        .rev()
        .find_map(|x| match *x {
            ("-g", _) => Some("2"),
            ("-C", v) => v.strip_prefix("debuginfo="),
            _ => None,
        })
        .unwrap_or("0");
    let info = match info {
        "0" | "none" => (false, false),
        // That is for profilers of code on graphics cards: a backtrace finds nothing of it.
        "line-directives-only" => (true, false),
        "1" | "2" | "limited" | "full" | "line-tables-only" => (true, true),
        v => bad(format!("`-C debuginfo={v}`: 0, none, line-directives-only, line-tables-only, 1, limited, 2 or full")),
    };
    match strip {
        "" => info,
        "debuginfo" => (info.0, false),
        "none" => (true, info.1),
        "symbols" => (false, false),
        v => bad(format!("`-C strip={v}`: none, debuginfo or symbols")),
    }
}
pub fn parse(args: &[String]) -> Opts {
    // (option, its value) and what is not an option.
    let (mut l, mut free): (Vec<(&str, &str)>, Vec<&str>) = (vec![], vec![]);
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        i += 1;
        if a == "-" || !a.starts_with('-') {
            free.push(a);
            continue;
        }
        let mut value = || {
            i += 1;
            args.get(i - 1)
                .unwrap_or_else(|| bad(format!("Argument to option '{}' missing", a.trim_start_matches('-'))))
                .as_str()
        };
        if a.starts_with("--") {
            let (n, v) = a.split_once('=').map_or((a, None), |(n, v)| (n, Some(v)));
            match n {
                "--time"
                | "--map"
                | "--library"
                | "--routines"
                | "--reproducible"
                | "--no-panic-messages"
                | "--no-precompiled"
                | "--no-checks"
                | "--make-std"
                | "--licenses"
                | "--core"
                | "--no-core"
                | "--verbose"
                | "--version"
                | "--help"
                | "--test"
                | "--warnings" => l.push((n, "")),
                "--target"
                | "--cfg"
                | "--check-cfg"
                | "--dep-info"
                | "--reps"
                | "--crate-type"
                | "--crate-name"
                | "--extern"
                | "--edition"
                | "--emit"
                | "--out-dir"
                | "--codegen"
                | "--print"
                | "--error-format"
                | "--json"
                | "--cap-lints"
                | "--color"
                | "--diagnostic-width"
                | "--remap-path-prefix"
                | "--remap-path-scope"
                | "--image"
                | "--std"
                | "--rust-src"
                | "--warn"
                | "--allow"
                | "--deny"
                | "--forbid"
                | "--force-warn" => l.push((if n == "--codegen" { "-C" } else { n }, v.unwrap_or_else(value))),
                _ => bad(format!("unknown option `{a}`\n{USAGE}")),
            }
            continue;
        }
        match a {
            "-g" | "-O" | "-v" | "-V" | "-h" => {
                l.push((a, ""));
                continue;
            }
            "-Oquick" | "-Omax" => {
                l.push(("-O", &a[2..]));
                continue;
            }
            "-vV" | "-Vv" => {
                l.extend([("-v", ""), ("-V", "")]);
                continue;
            }
            _ => {}
        }
        let Some(n) = a
            .get(..2)
            .filter(|n| matches!(*n, "-o" | "-j" | "-C" | "-L" | "-l" | "-W" | "-A" | "-D" | "-F" | "-Z"))
        else {
            bad(format!("unknown option `{a}`\n{USAGE}"))
        };
        let mut v = if a.len() > 2 { &a[2..] } else { value() };
        // `-C debug_assertions` is `-C debug-assertions`.
        if n == "-C" {
            let e = v.find('=').unwrap_or(v.len());
            if v[..e].contains('_') {
                v = String::leak(v[..e].replace('_', "-") + &v[e..]);
            }
        }
        l.push((n, v));
    }
    let all = |n: &str| -> Vec<&str> { l.iter().filter(|x| x.0 == n).map(|x| x.1).collect() };
    let last = |n: &str| all(n).last().copied();
    let has = |n: &str| last(n).is_some();
    // What is made here is a part of the library, or stands on nothing.
    let alone = ["--library", "--no-core", "--routines"].iter().any(|n| has(n));
    // `real` is what all programs have; scripts say it to older compilers.
    match last("--std") {
        None => {}
        Some("real") if !alone => {}
        Some("real") => bad("`--std real` is for programs and their libraries".into()),
        Some("own") => bad("`--std own`: derust has no library of its own any more, programs get that of Rust".into()),
        Some(v) => bad(format!("`--std {v}`: only `real`")),
    }
    let unstable = alone
        || std::env::var("RUSTC_BOOTSTRAP")
            .is_ok_and(|v| v == "1" || last("--crate-name").is_some_and(|n| v.split(',').any(|x| x == n)));
    crate::UNSTABLE.store(unstable, std::sync::atomic::Ordering::Relaxed);
    if all("-Z").contains(&"tiny-const-eval-limit") {
        crate::ceval::LIMIT.store(crate::ceval::TINY, std::sync::atomic::Ordering::Relaxed);
    }
    if has("-Z") && !unstable {
        bad("the option `Z` is only accepted on the nightly compiler".into())
    }
    if all("-C").contains(&"panic=immediate-abort") && !(unstable && all("-Z").contains(&"unstable-options")) {
        bad("`-Cpanic=immediate-abort` requires `-Zunstable-options` and a nightly compiler".into())
    }
    // Names that rustc knows are taken, also those that change nothing here; `opt` is our own.
    if let Some(x) = all("-C")
        .iter()
        .map(|x| x.split('=').next().unwrap())
        .find(|x| !CODEGEN.split(' ').any(|n| n == x.replace('_', "-")))
    {
        bad(format!("unknown codegen option: `{x}`"))
    }
    if let Some(x) = all("--cap-lints")
        .iter()
        .find(|x| !matches!(**x, "allow" | "warn" | "deny" | "forbid"))
    {
        bad(format!("unknown lint level: `{x}`"))
    }
    if has("-h") || has("--help") {
        println!(
            "{USAGE}\n-g, -C debuginfo=1|2 or -C strip=none: names of fns for backtraces and debuggers. Without \
            them there are none, unlike with rustc.\ntargets: {}; without --target: {}",
            target::TARGETS.map(|t| t.name).join(", "),
            target::host().name
        );
        std::process::exit(0);
    }
    if has("-V") || has("--version") {
        let version = crate::realstd::head().0;
        println!("rustc {version} (derust)");
        if has("-v") || has("--verbose") {
            println!(
                "binary: rustc\ncommit-hash: {:016x}\ncommit-date: unknown\nhost: {}\nrelease: {version}",
                crate::image::ID,
                target::host().name
            );
        }
        std::process::exit(0);
    }
    if has("--licenses") {
        use std::io::Write;
        let _ = std::io::stdout().write_all(&crate::realstd::licenses());
        std::process::exit(0);
    }
    // Who writes the program to a pipe must not find it closed, whatever goes wrong from here on: a build script that
    // asks what compiles takes that for its own end.
    if free[..] == ["-"] {
        crate::realstd::patched("-");
    }
    // Of processors for which we make no code, too: the build script of `cpufeatures` always asks about Linux.
    if last("--print") == Some("target-features") {
        if let Some(l) = crate::features::listed(last("--target").unwrap_or(target::host().name)) {
            print!("{l}");
            std::process::exit(0);
        }
    }
    let target = last("--target").map_or(target::host(), |t| {
        target::find(t).unwrap_or_else(|| {
            bad(format!("unknown target `{t}`; known: {}", target::TARGETS.map(|t| t.name).join(", ")))
        })
    });
    if let Some(f) = last("--error-format") {
        if f.starts_with("json") {
            let _ = JSON.set(all("--json").iter().any(|x| x.split(',').any(|x| x == "artifacts")));
            EXTERNS.store(
                all("--json")
                    .iter()
                    .any(|x| x.split(',').any(|x| x.starts_with("unused-externs"))),
                std::sync::atomic::Ordering::Relaxed,
            );
        }
    }
    let mut orders = Given {
        forbid: l
            .iter()
            .filter(|x| matches!(x.0, "-F" | "--forbid"))
            .flat_map(|x| x.1.split(','))
            .map(|x| x.replace('-', "_"))
            .collect(),
        lints: crate::lint::Said::new(&l),
        ..Default::default()
    };
    if has("--check-cfg") && !has("--library") {
        let x = crate::checkcfg::Expected::new(&all("--check-cfg")).unwrap_or_else(|e| bad(e));
        if last("--cap-lints") != Some("allow") {
            orders.cfgs = Some(x);
        }
    }
    if !has("--library") {
        for c in all("--cfg") {
            if let Some(m) = crate::lint::own_cfg(c, &orders.lints) {
                bad(m);
            }
        }
    }
    if has("--make-std") {
        let l: Vec<_> = if free.is_empty() {
            vec![target]
        } else {
            free.iter()
                .map(|t| target::find(t).unwrap_or_else(|| bad(format!("unknown target `{t}`"))))
                .collect()
        };
        if let Err(e) = crate::realstd::make_all(&l, last("--rust-src")) {
            error(&e, "");
            std::process::exit(1)
        }
        std::process::exit(0);
    }
    let codegen = |n: &str| {
        all("-C")
            .iter()
            .rev()
            .find_map(|x| x.split_once('=').filter(|x| x.0 == n).map(|x| x.1.to_string()))
            .unwrap_or_default()
    };
    // For tests of all else, while the borrow checker is written anew: DERUST_BORROWCK says it where the call does not.
    let borrowck = Some(codegen("borrowck"))
        .filter(|x| !x.is_empty())
        .or_else(|| std::env::var("DERUST_BORROWCK").ok())
        .unwrap_or_default();
    let wish: Vec<&str> = all("-C").iter().filter_map(|x| x.strip_prefix("target-feature=")).collect();
    let mut cpu = codegen("target-cpu");
    // The library and the routines are made in advance for all programs, those for the oldest processors too.
    if cpu.is_empty() && !has("--library") && !has("--routines") {
        cpu = crate::features::usual(target.arch).into();
    }
    let features = crate::features::chosen(target.arch, target.base, &cpu, &wish).unwrap_or_else(|e| bad(e));
    let unwind = match codegen("panic").as_str() {
        "" => target.unwinds(),
        v => v == "unwind",
    };
    let (mut types, extra) = (vec![], codegen("extra-filename"));
    for t in all("--crate-type").iter().flat_map(|t| t.split(',')) {
        types.push(t);
    }
    if free.len() > 1 {
        bad(format!("several files given: `{}` and `{}`", free[0], free[1]));
    }
    // What the file itself says about these; the command line comes first.
    let (ty, own, mixed) = free.first().filter(|f| **f != "-").map_or((None, None, false), |f| inner(f));
    // cargo asks with `--print` about all types at once.
    if !has("--print")
        && (types.is_empty() && mixed || types.contains(&"proc-macro") && types.iter().any(|t| *t != "proc-macro"))
    {
        bad("cannot mix `proc-macro` crate type with others".into());
    }
    if let (true, Some((t, at))) = (types.is_empty(), &ty) {
        if !matches!(t.as_str(), "bin" | "lib" | "rlib")
            && !(t == "proc-macro" && !alone)
            && !(t == "cdylib" && target.arch == target::Arch::Wasm32)
        {
            let m = match t.as_str() {
                "sdylib" => "`sdylib` crate type is unstable".into(),
                "dylib" | "staticlib" | "cdylib" | "proc-macro" | "executable" => {
                    format!("unsupported: crate type `{t}`")
                }
                _ => format!("invalid `crate_type` value `{t}`"),
            };
            error(&m, &format!("\n --> {}:{}:{}", free[0], at.0, at.1));
            std::process::exit(1);
        }
        types.push(t);
    }
    if let (Some(a), Some((b, at))) = (last("--crate-name"), &own) {
        if a != b {
            error(
                &format!("`--crate-name` and `#[crate_name]` are required to match, but `{a}` != `{b}`"),
                &format!("\n --> {}:{}:{}", free[0], at.0, at.1),
            );
            std::process::exit(1);
        }
    }
    let own = own.map(|o| o.0);
    let name = last("--crate-name").or(own.as_deref()).map_or_else(
        || {
            free.first().map_or(String::new(), |i| {
                std::path::Path::new(i).file_stem().map_or(String::new(), |s| {
                    if *i == "-" {
                        "rust_out".into()
                    } else {
                        s.to_string_lossy().replace('-', "_")
                    }
                })
            })
        },
        |n| n.into(),
    );
    let named = last("--crate-name").or(own.as_deref());
    let files =
        Files::new(Path::new(last("--out-dir").unwrap_or("")), named, free.first().map_or("", |i| i), &extra, false);
    // The last of these counts, as in rustc; what `-C opt` says comes on top.
    let level = l
        .iter()
        .rev()
        .find_map(|x| match *x {
            ("-O", "") => Some("3"),
            ("-O", level) => Some(level),
            ("-C", v) => v.strip_prefix("opt-level="),
            _ => None,
        })
        .unwrap_or("0");
    let effort = crate::opt::Level::of(level)
        .unwrap_or_else(|| bad(format!("`-C opt-level={level}`: 0, 1, 2, 3, s, z, quick or max")));
    let on = |n: &str| {
        all("-C").iter().rev().find_map(|x| {
            let (a, b) = x.split_once('=').unwrap_or((x, "on"));
            (a == n).then(|| match b {
                "on" | "yes" | "y" | "true" => true,
                "off" | "no" | "n" | "false" => false,
                v => bad(format!("`-C {n}={v}`: on or off")),
            })
        })
    };
    // As in rustc: assertions go when it optimises, and the checks for overflow and of what `unsafe` code promises go
    // where the assertions go.
    let asserts = on("debug-assertions").unwrap_or(level == "0");
    // What is wrong with `#![crate_name]` is said later, with its place.
    if !free.is_empty() && (own.is_none() || has("--print")) {
        if name.is_empty() {
            bad("crate name must not be empty".into());
        }
        if let Some(c) = name.chars().find(|c| !c.is_alphanumeric() && *c != '_') {
            bad(format!("invalid character '{c}' in crate name: `{name}`"));
        }
    }
    if has("--print") {
        // For tools/realstd.sh.
        if last("--print") == Some("std-sum") {
            println!(
                "{:016x}",
                crate::realstd::sum(std::path::Path::new(last("--rust-src").unwrap_or(""))).unwrap_or(0)
            );
            std::process::exit(0);
        }
        for p in all("--print") {
            print(p, target, asserts, unwind, &types, &name, &files, last("-o"), &features);
        }
        std::process::exit(0);
    }
    let Some(input) = free.first() else {
        bad(format!("no input file\n{USAGE}"))
    };
    let test = has("--test");
    // On wasm, a `cdylib` is a program without `main`.
    let cdylib = !test && target.arch == target::Arch::Wasm32 && types.contains(&"cdylib");
    let procmac = types.contains(&"proc-macro") && !alone;
    // cargo asks for all at once: what depends on such a crate only needs the library.
    let mut absent = vec![];
    if types.iter().any(|t| matches!(*t, "lib" | "rlib")) {
        let others = ["cdylib", "staticlib"];
        for kind in &others[(target.arch == target::Arch::Wasm32) as usize..] {
            if !types.contains(kind) {
                continue;
            }
            types.retain(|t| t != kind);
            absent.push(*kind);
            if last("--cap-lints") != Some("allow") {
                tell(
                    "warning",
                    &format!("crate type `{kind}` is not supported: only the library for Rust is made"),
                    "",
                );
            }
        }
    }
    let mut lib = None;
    for t in types {
        let l = match t {
            "bin" => false,
            "cdylib" if cdylib => false,
            "cdylib" | "dylib" | "staticlib" | "proc-macro" if test => false,
            "proc-macro" if procmac => false,
            "lib" | "rlib" => true,
            "sdylib" => bad("`sdylib` crate type is unstable".into()),
            _ => bad(format!("crate type `{t}` is not supported")),
        };
        if lib.is_some_and(|x| x != l) {
            bad("several crate types are not supported".into());
        }
        lib = Some(l);
    }
    let lib = !test && lib.unwrap_or(false);
    let out = last("-o");
    let mut opt = crate::opt::Opt::level(effort);
    if matches!(level, "s" | "z") && target.arch == crate::target::Arch::Wasm32 {
        opt.on |= crate::opt::SMALL;
    }
    let libopt = !all("-C")
        .iter()
        .filter_map(|x| x.strip_prefix("opt="))
        .any(|x| x.split(',').any(|x| !matches!(x, "" | "lib" | "+lib" | "-lib")));
    for x in all("-C") {
        if let Some(x) = x.strip_prefix("opt=") {
            opt.change(x).unwrap_or_else(|e| bad(e));
        }
    }
    if !on("overflow-checks").unwrap_or(asserts) {
        opt.on |= crate::opt::WRAP;
    }
    match codegen("panic").as_str() {
        "" | "abort" | "immediate-abort" => {}
        "unwind" if target.unwinds() => {}
        "unwind" => bad("unsupported: `-C panic=unwind` for this target".into()),
        v => bad(format!("`-C panic={v}`: abort, unwind or immediate-abort")),
    }
    // How a compiler of ours finds things; any other `-Z` means nothing here.
    let limit = |n: &str| {
        all("-Z")
            .iter()
            .rev()
            .find_map(|x| x.strip_prefix(n)?.strip_prefix('='))
            .map_or(crate::crowd::CROWD, |v| v.parse().unwrap_or_else(|_| bad(format!("`-Z {n}={v}` needs a number"))))
    };
    let body_order = match all("-Z").iter().rev().find_map(|x| x.strip_prefix("body-order=")) {
        None | Some("usual") => crate::bodies::Order::Usual,
        Some("back") => crate::bodies::Order::Back,
        Some(v) if v.parse::<u32>().is_ok() => crate::bodies::Order::Mixed(v.parse().unwrap()),
        Some("alone") => crate::bodies::Order::Alone,
        Some(v) => bad(format!("`-Z body-order={v}`: usual, back, alone or a number to shuffle by")),
    };
    let layout = all("-Z").iter().rev().find_map(|x| x.strip_prefix("layout-seed=")).map(|v| {
        v.parse()
            .unwrap_or_else(|_| bad(format!("`-Z layout-seed={v}` needs a number")))
    });
    if layout.is_some() && target.arch == crate::target::Arch::Wasm32 {
        bad("`-Z layout-seed` does nothing for wasm: the engine decides where code goes".into())
    }
    crate::INSIDE.store(has("--library"), std::sync::atomic::Ordering::Relaxed);
    orders.off = if last("--cap-lints").is_some_and(|x| matches!(x, "allow" | "warn")) {
        vec!["*".into()]
    } else {
        l.iter()
            .filter(|x| matches!(x.0, "-A" | "-W" | "--allow" | "--warn" | "--force-warn"))
            .map(|x| x.1.replace('-', "_"))
            .collect()
    };
    if let (true, Some(d)) = (has("--library"), last("--rust-src")) {
        crate::realstd::overlay(d, target, &name);
    }
    if last("--remap-path-scope").is_some_and(|s| s.split(',').any(|x| x == "documentation"))
        && !all("-Z").contains(&"unstable-options")
    {
        bad("remapping `documentation` path scope requested but `-Zunstable-options` not specified".into());
    }
    let mut o = Opts {
        given: Default::default(),
        features,
        nll: borrowck == "nll",
        full: matches!(borrowck.as_str(), "full" | "full-text"),
        bck: if has("--library") {
            0
        } else {
            match borrowck.as_str() {
                "" | "yes" | "on" | "nll" | "full" => crate::fx::borrowck::CHECK,
                "no" | "off" => 0,
                "both" | "text" | "full-text" => {
                    use crate::fx::said::Reading;
                    if borrowck == "both" {
                        Reading::Both
                    } else {
                        Reading::Text
                    }
                    .set();
                    crate::fx::borrowck::CHECK
                }
                "show" => crate::fx::borrowck::SHOW,
                "trail" => crate::fx::borrowck::TRAIL,
                v => bad(format!("`-C borrowck={v}`: yes, no, nll, full, both, text, show or trail")),
            }
        },
        pre: !has("--no-precompiled")
            && (libopt
                || (opt.on | crate::opt::LIB) & !(crate::opt::WRAP | crate::opt::SMALL)
                    == crate::opt::Opt::level(crate::opt::Level::Quick).on),
        bare: has("--no-checks"),
        libopt,
        opt,
        input: input.to_string(),
        target,
        time: has("--time"),
        map: has("--map"),
        routines: has("--routines"),
        repro: has("--reproducible"),
        unwind,
        aborts: !test && !unwind && codegen("panic") != "",
        loud: !has("--no-panic-messages") && codegen("panic") != "immediate-abort",
        symbols: tables(&l, &codegen("strip")).0,
        lines: tables(&l, &codegen("strip")).1 && target.unwinds(),
        outer: alone || last("--cap-lints").is_some(),
        remap: {
            let l: Vec<(String, String)> = all("--remap-path-prefix")
                .iter()
                .map(|x| {
                    x.rsplit_once('=')
                        .map(|(a, b)| (a.into(), b.into()))
                        .unwrap_or_else(|| bad("`--remap-path-prefix` must contain `=` between FROM and TO".into()))
                })
                .collect();
            if last("--remap-path-scope")
                .is_some_and(|s| !s.split(',').any(|x| matches!(x, "macro" | "object" | "all")))
            {
                vec![]
            } else {
                l
            }
        },
        threads: last("-j").map_or(0, |n| n.parse().unwrap_or_else(|_| bad("-j needs a number".into()))),
        reps: last("--reps").map_or(1, |n| n.parse().unwrap_or_else(|_| bad("--reps needs a number".into()))),
        asserts,
        test,
        crowds: (limit("crowd-items"), limit("crowd-impls")),
        body_order,
        layout,
        cfgs: all("--cfg")
            .iter()
            .map(|x| x.to_string())
            .chain(test.then(|| "test".into()))
            .collect(),
        edition: last("--edition").unwrap_or("2021").into(),
        metadata: codegen("metadata"),
        lib,
        cdylib,
        procmac,
        base: last("--image").filter(|x| *x != "none").map(|x| x.into()),
        externs: vec![],
        no_prelude: vec![],
        libs: vec![],
        bin: String::new(),
        rlib: String::new(),
        absent: vec![],
        rmeta: String::new(),
        dep: last("--dep-info").unwrap_or("").into(),
        dir: String::new(),
        ll: String::new(),
        about: String::new(),
        name,
    };
    if !matches!(o.edition.as_str(), "2015" | "2018" | "2021" | "2024") {
        bad(format!("unknown edition `{}`", o.edition));
    }
    *crate::image::DIRS.lock().unwrap() = all("-L")
        .iter()
        .map(|d| d.split_once('=').map_or(*d, |d| d.1).to_string())
        .collect();
    let mut silent = vec![];
    let mut in_prelude = vec![];
    for e in all("--extern") {
        // `[priv,noprelude,..:]name[=file]`
        let (n, f) = e.split_once('=').unwrap_or((e, ""));
        let (how, n) = n.rsplit_once(':').unwrap_or(("", n));
        if how.split(',').any(|x| x == "nounused") {
            silent.push(n.to_string());
        }
        if how.split(',').any(|x| x == "noprelude") {
            o.no_prelude.push(n.into());
        } else {
            in_prelude.push(n);
        }
        // Of the library, for the loop in `drive`.
        if f.is_empty() && !alone && crate::realstd::NAMED.contains(&n) {
            crate::realstd::WANTED
                .lock()
                .unwrap()
                .push(crate::realstd::NAMED.iter().find(|x| **x == n).unwrap());
            continue;
        }
        let f = if !f.is_empty() {
            f.into()
        } else {
            all("-L")
                .iter()
                .map(|d| format!("{}/lib{n}.rlib", d.split_once('=').map_or(*d, |d| d.1)))
                .find(|f| std::path::Path::new(f).exists())
                .unwrap_or_else(|| bad(format!("can't find crate for `{n}`")))
        };
        o.externs.push((n.into(), f));
    }
    orders.silent = silent;
    // Of a crate that is given twice, once without `noprelude`, the name is known.
    o.no_prelude.retain(|n| !in_prelude.contains(&n.as_str()));
    // `[KIND[:MODIFIERS]=]NAME[:RENAME]`
    for l in all("-l") {
        let (k, n) = l.split_once('=').unwrap_or(("dylib", l));
        let k = crate::link::kind(k.split(':').next().unwrap())
            .unwrap_or_else(|| bad(format!("unknown library kind `{k}`, expected one of: static, dylib, framework")));
        if n.is_empty() {
            bad("library name must not be empty".into());
        }
        o.libs.push((n.split_once(':').map_or(n, |x| x.1).into(), k));
    }
    let emit: Vec<(&str, Option<&str>)> = all("--emit")
        .iter()
        .flat_map(|e| e.split(','))
        .map(|e| e.split_once('=').map_or((e, None), |(e, f)| (e, Some(f))))
        .collect();
    let emit = if emit.is_empty() { vec![("link", None)] } else { emit };
    // Files are named as in rustc's `build_output_filenames`: after the crate if its name is given, else after the
    // source or what `-o` says, which counts as it is only for a single kind of output.
    let mut unnamed: Vec<_> = emit.iter().filter(|e| e.1.is_none()).map(|e| e.0).collect();
    unnamed.sort();
    unnamed.dedup();
    if out.is_some() {
        if unnamed.len() > 1 {
            tell(
                "warning",
                "due to multiple output types requested, the explicitly specified output file name will \
                be adapted for each output type",
                "",
            );
        } else if !extra.is_empty() {
            tell("warning", "ignoring -C extra-filename flag due to -o flag", "");
        }
        if has("--out-dir") {
            tell("warning", "ignoring --out-dir flag due to -o flag", "");
        }
    }
    let files = match out {
        Some(f) => Files::new(Path::new(f).parent().unwrap_or(Path::new("")), named, f, &extra, true),
        None => files,
    };
    let single = out.filter(|_| unnamed.len() < 2);
    for (e, f) in emit {
        let given = f.or(single).map(|f| f.to_string());
        match e {
            "link" if lib => {
                o.rlib = given.unwrap_or_else(|| files.of("rlib", target, &o.name));
                o.absent = absent.iter().map(|kind| files.of(kind, target, &o.name)).collect();
            }
            "link" => {
                o.bin = given.unwrap_or_else(|| {
                    files.of(
                        if cdylib {
                            "cdylib"
                        } else if procmac && !test {
                            "proc-macro"
                        } else {
                            "bin"
                        },
                        target,
                        &o.name,
                    )
                })
            }
            "metadata" => o.rmeta = given.unwrap_or_else(|| files.path(&format!("lib{}{extra}.rmeta", files.krate))),
            "dep-info" => o.dep = given.unwrap_or_else(|| files.with("d")),
            "llvm-ir" => o.ll = given.unwrap_or_else(|| files.with("ll")),
            _ => bad(format!("`--emit {e}` is not supported")),
        }
    }
    o.dir = last("--out-dir")
        .filter(|_| !(o.bin.is_empty() && o.rlib.is_empty() && o.rmeta.is_empty()))
        .unwrap_or("")
        .into();
    harmless(&o);
    if !o.bin.is_empty() {
        let given: Vec<(bool, &str)> = all("-C")
            .iter()
            .filter_map(|x| x.split_once('='))
            .filter(|x| matches!(x.0, "link-arg" | "link_arg" | "link-args" | "link_args"))
            .map(|x| (x.0.ends_with('s'), x.1))
            .collect();
        if !given.is_empty() {
            orders.link = crate::linkargs::of(&given);
            let a = &orders.link;
            o.libs.extend(a.libs.iter().cloned());
            crate::image::DIRS.lock().unwrap().extend(a.dirs.iter().cloned());
        }
    }
    o.given = std::sync::Arc::new(orders);
    // `--image`: on that instead, or on `none`.
    if !alone && last("--image").is_none() {
        let failed = |e: String| -> ! {
            error(&e, "");
            std::process::exit(1)
        };
        o.base = Some(
            crate::realstd::image(target, last("--rust-src"), o.opt.has(crate::opt::WRAP) && !o.asserts)
                .unwrap_or_else(|e| failed(e)),
        );
        let named = std::mem::take(&mut *crate::realstd::WANTED.lock().unwrap());
        for (n, c) in [("<test>", "derust_tests")]
            .into_iter()
            .filter(|_| test)
            .chain([("<macros>", "derust_macros")].into_iter().filter(|_| procmac && !test))
            .chain(named.into_iter().map(|n| (n, n)))
        {
            o.externs
                .push((n.into(), crate::realstd::more(c).unwrap_or_else(|e| failed(e))));
            if let Some(b) = crate::realstd::base_with(c) {
                o.base = Some(b.unwrap_or_else(|e| failed(e)));
            }
        }
    }
    o.about = [&o.bin, &o.rlib, &o.rmeta]
        .into_iter()
        .find(|x| !x.is_empty())
        .cloned()
        .unwrap_or_default();
    o
}
fn print(
    what: &str,
    target: &'static Target,
    asserts: bool,
    unwind: bool,
    types: &[&str],
    name: &str,
    files: &Files,
    out: Option<&str>,
    features: &[String],
) {
    match what {
        "cfg" => {
            for c in target.cfgs(asserts, false, false, unwind, features) {
                println!("{c}");
            }
        }
        "crate-name" => println!("{name}"),
        "file-names" => {
            for t in if types.is_empty() { &["bin"] } else { types } {
                let file = match out {
                    Some(o) if *t == "bin" => {
                        if target.arch == target::Arch::Wasm32 {
                            Path::new(o).with_extension("wasm")
                        } else {
                            o.into()
                        }
                    }
                    _ => files.of(t, target, name).into(),
                };
                println!("{}", file.file_name().unwrap_or_default().to_string_lossy());
            }
        } // cargo wants a line for each
        "sysroot" => println!(
            "{}",
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|p| p.to_string_lossy().into_owned()))
                .unwrap_or_default()
        ),
        "target-cpus" => print!("{}", crate::features::processors(target.arch)),
        "target-list" => {
            for t in target::TARGETS {
                println!("{}", t.name);
            }
        }
        // Makes it if it is not there.
        "host-tuple" => println!("{}", target::host().name),
        "deployment-target" if target.os == "macos" => println!("MACOSX_DEPLOYMENT_TARGET=11.0"),
        "deployment-target" => bad("only Apple targets currently support deployment version info".into()),
        "split-debuginfo" => println!("off"),
        "target-libdir" | "native-static-libs" => {}
        _ => bad(format!("`--print {what}` is not supported")),
    }
}
