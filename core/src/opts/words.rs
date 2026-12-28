//! The words of the command line: which options there are, and what each was given.
use super::messages::bad;
use std::borrow::Cow;

/// An option, whichever way it is written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Name {
    Allow,
    CapLints,
    Cfg,
    CheckCfg,
    Codegen,
    Color,
    Core,
    CrateName,
    CrateType,
    Debug,
    Deny,
    DepInfo,
    DiagnosticWidth,
    Edition,
    Emit,
    ErrorFormat,
    Extern,
    Forbid,
    ForceWarn,
    Help,
    Image,
    Json,
    /// `-l`: a library to link.
    Lib,
    /// We make a part of the library.
    Library,
    Licenses,
    MakeStd,
    Map,
    NoChecks,
    NoCore,
    NoPanicMessages,
    NoPrecompiled,
    Optimise,
    OutDir,
    Output,
    Print,
    RemapPrefix,
    RemapScope,
    Reps,
    Reproducible,
    Routines,
    RustSrc,
    /// `-L`: where libraries are.
    Search,
    Std,
    Target,
    Test,
    Threads,
    Time,
    /// `-Z`.
    Unstable,
    Verbose,
    Version,
    Warn,
    Warnings,
}
use Name::*;

/// Those without a value.
const SWITCHES: &[(&str, Name)] = &[
    ("--core", Core),
    ("--help", Help),
    ("--library", Library),
    ("--licenses", Licenses),
    ("--make-std", MakeStd),
    ("--map", Map),
    ("--no-checks", NoChecks),
    ("--no-core", NoCore),
    ("--no-panic-messages", NoPanicMessages),
    ("--no-precompiled", NoPrecompiled),
    ("--reproducible", Reproducible),
    ("--routines", Routines),
    ("--test", Test),
    ("--time", Time),
    ("--verbose", Verbose),
    ("--version", Version),
    ("--warnings", Warnings),
    ("-O", Optimise),
    ("-V", Version),
    ("-g", Debug),
    ("-h", Help),
    ("-v", Verbose),
];
/// The value of one with two dashes comes behind `=` or as the next word; that of a letter right behind it or as the
/// next word.
const VALUED: &[(&str, Name)] = &[
    ("--allow", Allow),
    ("--cap-lints", CapLints),
    ("--cfg", Cfg),
    ("--check-cfg", CheckCfg),
    ("--codegen", Codegen),
    ("--color", Color),
    ("--crate-name", CrateName),
    ("--crate-type", CrateType),
    ("--deny", Deny),
    ("--dep-info", DepInfo),
    ("--diagnostic-width", DiagnosticWidth),
    ("--edition", Edition),
    ("--emit", Emit),
    ("--error-format", ErrorFormat),
    ("--extern", Extern),
    ("--forbid", Forbid),
    ("--force-warn", ForceWarn),
    ("--image", Image),
    ("--json", Json),
    ("--out-dir", OutDir),
    ("--print", Print),
    ("--remap-path-prefix", RemapPrefix),
    ("--remap-path-scope", RemapScope),
    ("--reps", Reps),
    ("--rust-src", RustSrc),
    ("--std", Std),
    ("--target", Target),
    ("--warn", Warn),
    ("-A", Allow),
    ("-C", Codegen),
    ("-D", Deny),
    ("-F", Forbid),
    ("-L", Search),
    ("-W", Warn),
    ("-Z", Unstable),
    ("-j", Threads),
    ("-l", Lib),
    ("-o", Output),
];
fn find(table: &[(&str, Name)], text: &str) -> Option<Name> {
    table.iter().find(|row| row.0 == text).map(|row| row.1)
}

/// Names of `-C` that rustc knows are taken, also those that change nothing here; `borrowck` and `opt` are our own.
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
pub(super) const USAGE: &str = "usage: derust INPUT.rs [-o OUTPUT] [--crate-type bin|lib] [--crate-name NAME] [--extern \
    NAME=FILE] [--edition YEAR] [--target T] [--cfg X] [--emit link,metadata,dep-info] [--out-dir DIR] [-C \
    metadata=X] [-C extra-filename=X] [-O | -Oquick | -Omax | -C opt-level=N] [-C opt=+NAME,-NAME] [-C overflow-checks=on|off] [-C \
    debug-assertions=on|off] [-C panic=abort|unwind|immediate-abort] [-g | -C debuginfo=N] [-C \
    strip=none|debuginfo|symbols] [--test] [--print X] [--std real] [--rust-src DIR] [--make-std [TARGET..]] \
    [--licenses] [--image FILE] [-j N] [--dep-info FILE] [--reproducible] [--no-panic-messages] [--no-precompiled] \
    [--time]";

/// The command line, cut into options and the rest.
pub struct Words<'a> {
    /// In their order. One without a value has an empty one, but for `-Oquick` and `-Omax`.
    options: Vec<(Name, Cow<'a, str>)>,
    /// What is not an option: files.
    pub free: Vec<&'a str>,
}
impl<'a> Words<'a> {
    pub fn read(args: &'a [String]) -> Words<'a> {
        let mut words = Words { options: vec![], free: vec![] };
        let mut rest = args.iter().map(|a| a.as_str());
        while let Some(word) = rest.next() {
            if word == "-" || !word.starts_with('-') {
                words.free.push(word);
            } else {
                words.option(word, &mut rest);
            }
        }
        words
    }
    /// `rest`: what comes behind `word`.
    fn option(&mut self, word: &'a str, rest: &mut impl Iterator<Item = &'a str>) {
        let long = word.starts_with("--");
        let (name, value) = match word.split_once('=') {
            Some((name, value)) if long => (name, Some(value)),
            _ => (word, None),
        };
        if let Some(switch) = find(SWITCHES, name) {
            return self.options.push((switch, "".into()));
        }
        match word {
            "-Oquick" | "-Omax" => return self.options.push((Optimise, word[2..].into())),
            "-vV" | "-Vv" => return self.options.extend([(Verbose, "".into()), (Version, "".into())]),
            _ => {}
        }
        let (name, value) = match word.get(..2) {
            Some(letter) if !long => (letter, Some(&word[2..]).filter(|v| !v.is_empty())),
            _ => (name, value),
        };
        let Some(option) = find(VALUED, name) else {
            bad(format!("unknown option `{word}`\n{USAGE}"))
        };
        let value = value
            .or_else(|| rest.next())
            .unwrap_or_else(|| bad(format!("Argument to option '{}' missing", word.trim_start_matches('-'))));
        self.options
            .push((option, if name == "-C" { with_dashes(value) } else { value.into() }));
    }
    /// The options and their values, in their order.
    pub fn in_order(&self) -> impl DoubleEndedIterator<Item = (Name, &str)> {
        self.options.iter().map(|(name, value)| (*name, &**value))
    }
    pub fn all(&self, name: Name) -> impl DoubleEndedIterator<Item = &str> {
        self.in_order().filter(move |x| x.0 == name).map(|x| x.1)
    }
    pub fn last(&self, name: Name) -> Option<&str> {
        self.all(name).next_back()
    }
    pub fn has(&self, name: Name) -> bool {
        self.last(name).is_some()
    }
    /// What the last `-C name=..` says, if that is not empty.
    pub fn codegen(&self, name: &str) -> Option<&str> {
        self.valued(Codegen, name).filter(|v| !v.is_empty())
    }
    /// What the last `-Z name=..` says.
    pub fn unstable(&self, name: &str) -> Option<&str> {
        self.valued(Unstable, name)
    }
    fn valued(&self, option: Name, name: &str) -> Option<&str> {
        self.all(option)
            .rev()
            .find_map(|x| x.split_once('=').filter(|x| x.0 == name).map(|x| x.1))
    }
    /// `-C name`, `-C name=on` or `-C name=off`.
    pub fn switch(&self, name: &str) -> Option<bool> {
        let (_, value) = self
            .all(Codegen)
            .rev()
            .map(|x| x.split_once('=').unwrap_or((x, "on")))
            .find(|x| x.0 == name)?;
        match value {
            "on" | "yes" | "y" | "true" => Some(true),
            "off" | "no" | "n" | "false" => Some(false),
            v => bad(format!("`-C {name}={v}`: on or off")),
        }
    }
    /// Is what is made here a part of the library, or does it stand on nothing?
    pub fn alone(&self) -> bool {
        [Library, NoCore, Routines].iter().any(|n| self.has(*n))
    }
    /// `-Z unstable-options`.
    pub fn unstable_options(&self) -> bool {
        self.all(Unstable).any(|x| x == "unstable-options")
    }
    /// Says what is wrong with an option by itself. `unstable`: may unstable options be used?
    pub fn check(&self, unstable: bool) {
        if self.has(Unstable) && !unstable {
            bad("the option `Z` is only accepted on the nightly compiler".into())
        }
        if self.all(Codegen).any(|x| x == "panic=immediate-abort") && !(unstable && self.unstable_options()) {
            bad("`-Cpanic=immediate-abort` requires `-Zunstable-options` and a nightly compiler".into())
        }
        let codegen = self.all(Codegen).map(|x| x.split('=').next().unwrap());
        if let Some(x) = codegen
            .into_iter()
            .find(|x| !CODEGEN.split(' ').any(|n| n == x.replace('_', "-")))
        {
            bad(format!("unknown codegen option: `{x}`"))
        }
        let level = |x: &str| matches!(x, "allow" | "warn" | "deny" | "forbid");
        if let Some(x) = self.all(CapLints).find(|x| !level(x)) {
            bad(format!("unknown lint level: `{x}`"))
        }
    }
}
/// `-C debug_assertions` is `-C debug-assertions`.
fn with_dashes(option: &str) -> Cow<'_, str> {
    let (name, value) = option.split_at(option.find('=').unwrap_or(option.len()));
    if name.contains('_') {
        Cow::Owned(name.replace('_', "-") + value)
    } else {
        Cow::Borrowed(option)
    }
}
